import { useEffect, useState } from "react";
import { api, type Content, type SectionRow, type Source, type Table } from "../api";
import { citedBy, counts, emptyRow, findPassage, ids, readable, rows, status, text } from "../logic";
import { Spinner, TextArea, useSaveOnLeave } from "../ui";
import type { StepProps } from "./Project";

const MARKS = { missing: "Chưa viết", written: "Chờ duyệt", approved: "Đã duyệt" };

export function ContentStep(props: StepProps) {
  const { view, busy, writing, start, go } = props;
  const { project } = view;
  const first = view.sections.find((section) => status(project, section.id) === "written") ?? view.sections[0]!;
  const [chosen, setChosen] = useState(first.id);
  const section = view.sections.find((section) => section.id === chosen) ?? first;
  const total = counts(view);

  const next = () => {
    const at = view.sections.indexOf(section);
    const rest = [...view.sections.slice(at + 1), ...view.sections.slice(0, at)];
    const waiting = rest.find((section) => status(project, section.id) === "written");
    if (waiting) setChosen(waiting.id);
  };

  let group: string | null = null;
  return (
    <div className="content">
      <aside>
        <p className="muted">
          Đã duyệt {total.approved}/{view.sections.length} mục
        </p>
        {total.missing > 0 && !busy && (
          <button className="primary" onClick={() => void start({ step: "write" })}>
            Viết {total.missing} mục còn thiếu
          </button>
        )}
        <ul>
          {view.sections.map((section) => {
            const heading = section.group !== group ? section.group : null;
            const leaving = group !== null && section.group === null;
            group = section.group;
            const state = status(project, section.id);
            return (
              <li key={section.id} className={leaving ? "apart" : undefined}>
                {heading && <h4>{heading}</h4>}
                <button className={section.id === chosen ? "entry now" : "entry"} aria-current={section.id === chosen || undefined} onClick={() => setChosen(section.id)}>
                  {writing === section.id ? <Spinner /> : <span className={`mark ${state}`} role="img" aria-label={MARKS[state]} title={MARKS[state]} />}
                  {section.title}
                </button>
              </li>
            );
          })}
        </ul>
        {total.missing === 0 && total.written === 0 && (
          <button className="primary" onClick={() => go("export")}>
            Xuất Word
          </button>
        )}
      </aside>
      {project.sections[section.id] ? (
        <Editor key={section.id} {...props} section={section} onApproved={next} />
      ) : (
        <div className="empty">
          <h2>{section.title}</h2>
          <p className="muted">{writing === section.id ? "AI đang viết mục này." : "Mục này chưa được viết."}</p>
        </div>
      )}
    </div>
  );
}

function Editor({ view, section, busy, writing, reload, start, attempt, onApproved }: StepProps & { section: SectionRow; onApproved: () => void }) {
  const { project } = view;
  const written = project.sections[section.id]!;
  const [content, setContent] = useState<Content>(written.content);
  const [assumptions, setAssumptions] = useState(written.assumptions);
  const [wish, setWish] = useState("");
  const [passage, setPassage] = useState<string | null>(null);
  const saved = JSON.stringify([written.content, written.assumptions]);
  useEffect(() => {
    const [content, assumptions] = JSON.parse(saved);
    setContent(content);
    setAssumptions(assumptions);
  }, [saved]);
  const changed = JSON.stringify([content, assumptions]) !== saved;
  const locked = busy && (writing === section.id || writing === null);

  const save = () =>
    attempt(async () => {
      if (changed) await api.saveSection(project.id, section.id, content, assumptions.filter((text) => text.trim()));
      await reload();
    });

  // Nothing typed may get lost when the user goes to another section or step.
  useSaveOnLeave(async () => changed && (await save()));

  async function approve() {
    if (!(await save())) return;
    const done = await attempt(async () => {
      await api.approveSection(project.id, section.id, !written.approved || changed);
      await reload();
    });
    if (done && !written.approved) onApproved();
  }

  async function rewrite() {
    if (await save()) {
      await start({ step: "rewrite", section: section.id, wish: wish.trim() });
      setWish("");
    }
  }

  const cited = citedBy(section, project);
  return (
    <>
      <article>
        <div className="bar">
          <h2>{section.title}</h2>
          {changed && (
            <button disabled={locked} onClick={() => void save()}>
              Lưu
            </button>
          )}
          <button className={written.approved && !changed ? "" : "primary"} disabled={locked} onClick={() => void approve()}>
            {written.approved && !changed ? "Bỏ duyệt" : "Duyệt"}
          </button>
        </div>
        <fieldset disabled={locked}>
          {section.shape.fields.map((field) => (
            <label key={field.name} title={field.guide}>
              {field.label}
              {field.long ? (
                <TextArea value={text(content, field.name)} onChange={(event) => setContent({ ...content, [field.name]: event.target.value })} />
              ) : (
                <TextArea min={1} value={text(content, field.name)} onChange={(event) => setContent({ ...content, [field.name]: event.target.value.replace(/\n/g, " ") })} />
              )}
            </label>
          ))}
          {section.shape.tables.map((table) => (
            <TableEditor key={table.name} table={table} section={section} content={content} onChange={setContent} onPassage={setPassage} />
          ))}
        </fieldset>
        <form
          className="wish"
          onSubmit={(event) => {
            event.preventDefault();
            void rewrite();
          }}
        >
          <input aria-label="Nhờ AI sửa mục này" placeholder="Nhờ AI sửa mục này, ví dụ: thêm trường hợp mất mạng" value={wish} onChange={(event) => setWish(event.target.value)} />
          <button type="submit" disabled={busy || !wish.trim()}>
            Sửa bằng AI
          </button>
        </form>
      </article>
      <aside className="evidence">
        <h3>Điểm cần xác nhận</h3>
        {assumptions.map((assumption, index) => (
          <div key={index} className="assumption">
            <TextArea min={1} aria-label="Điểm cần xác nhận" disabled={locked} value={assumption} onChange={(event) => setAssumptions(assumptions.with(index, event.target.value))} />
            <button className="quiet" disabled={locked} title="Đã xác nhận, bỏ khỏi danh sách" onClick={() => setAssumptions(assumptions.toSpliced(index, 1))}>
              Đã rõ
            </button>
          </div>
        ))}
        {assumptions.length === 0 && <p className="muted">Không có.</p>}
        <h3>Nguồn của mục này</h3>
        <Evidence sources={view.sources} cited={cited} chosen={passage} />
      </aside>
    </>
  );
}

function Evidence({ sources, cited, chosen }: { sources: Source[]; cited: string[]; chosen: string | null }) {
  useEffect(() => {
    if (chosen) document.getElementById(`passage-${chosen}`)?.scrollIntoView({ block: "nearest" });
  }, [chosen]);
  if (cited.length === 0) return <p className="muted">Không có đoạn nguồn nào. Hãy kiểm tra kỹ mục này.</p>;
  return (
    <dl className="passages">
      {cited.map((id) => {
        const found = findPassage(sources, id);
        return (
          <div key={id} id={`passage-${id}`} className={id === chosen ? "chosen" : undefined}>
            <dt>
              {readable(id)}
              <span className="muted">
                {" "}
                · {found ? found.source.name : "đã bị bỏ"}
                {found?.passage.place && `, ${found.passage.place}`}
              </span>
            </dt>
            <dd>{found?.passage.text}</dd>
          </div>
        );
      })}
    </dl>
  );
}

type TableEditorProps = { table: Table; section: SectionRow; content: Content; onChange: (content: Content) => void; onPassage: (id: string) => void };

function TableEditor({ table, section, content, onChange, onPassage }: TableEditorProps) {
  const all = rows(content, table.name);
  const change = (next: typeof all) => onChange({ ...content, [table.name]: next });
  return (
    <div className="table">
      <h3>{table.label}</h3>
      <table>
        <thead>
          <tr>
            {table.columns.map((column) => (
              <th key={column.name} title={column.guide}>
                {column.label}
              </th>
            ))}
            <th aria-label="Thao tác" />
          </tr>
        </thead>
        <tbody>
          {all.map((row, index) => (
            <tr key={index}>
              {table.columns.map((column) => {
                const value = row[column.name] ?? "";
                if (column.name === table.code) return <td key={column.name}>{value ? <span className="tag">{value}</span> : "Mới"}</td>;
                if (column.name === table.citations) {
                  return (
                    <td key={column.name}>
                      {ids(value).map((id) => (
                        <button key={id} type="button" className="chip" onClick={() => onPassage(id)}>
                          {readable(id)}
                        </button>
                      ))}
                      {ids(value).length === 0 && <span className="unsure">Cần xác nhận</span>}
                    </td>
                  );
                }
                return (
                  <td key={column.name}>
                    <TextArea min={1} aria-label={column.label} value={value} onChange={(event) => change(all.with(index, { ...row, [column.name]: event.target.value }))} />
                  </td>
                );
              })}
              <td>
                <button type="button" className="quiet" onClick={() => change(all.toSpliced(index, 1))}>
                  Bỏ
                </button>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      <button type="button" className="quiet" onClick={() => change([...all, emptyRow(section.shape, table.name)])}>
        + Thêm dòng
      </button>
    </div>
  );
}
