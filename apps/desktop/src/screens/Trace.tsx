// Which requirements have tests, and what was written before a requirement was changed. Fuku compares the ids without the AI.
import { t } from "../i18n";
import { useEffect, useState } from "react";
import { api, type Link, type Loose, type Quality, type Subject, type Told, type Traced, type Tracing } from "../api";
import { fileName, fold } from "../logic";
import { askWhere, loadSettings } from "../settings";
import { Shelf, Tabs } from "../shelf";
import { clearText, isTested, isUntested, kindOfId, looseText, remarksText, staleLinks, subjectName, testsText, tieText, updateText } from "../trace";
import { Dialog, FileIcon, Icon, Menu, Problem } from "../ui";
import { Difference } from "./Compare";
import { Impact } from "./Impact";

export type TracePart = "all" | "untested" | "stale" | "loose" | "weak";

type Props = {
  folder: string;
  part: TracePart;
  onPart: (part: TracePart) => void;
  /** Changes with the documents. */
  change: unknown;
  /** Leads to the place in a document. */
  onShow: (subject: Subject) => void;
  /** Puts a request in the message box, with a skill. */
  onAsk: (text: string, skill?: string) => void;
};

const ROW = { width: 5000, height: 62 };
/** Links that are shown next to a requirement when there is room. The others are in the menu. */
const SHOWN = 3;

const EMPTY: Record<TracePart, string> = {
  all: t("Không có mã nào như vậy."),
  untested: t("Yêu cầu nào cũng đã có test."),
  stale: t("Không có chỗ nào viết theo yêu cầu cũ."),
  weak: t("Yêu cầu nào cũng viết rõ."),
  loose: t("Test nào cũng gắn với một yêu cầu, và mã nào được nhắc tới cũng có."),
};

export function Trace({ folder, part, onPart, change, onShow, onAsk }: Props) {
  const [tracing, setTracing] = useState<Tracing | null>(null);
  const [qualities, setQualities] = useState<Quality[]>([]);
  const [words, setWords] = useState("");
  const [kind, setKind] = useState("");
  const [opened, setOpened] = useState<string | null>(null);
  const [problem, setProblem] = useState("");
  const [exported, setExported] = useState("");
  const [again, setAgain] = useState(0);
  /** The user plans a change, maybe of a certain requirement. */
  const [planning, setPlanning] = useState<{ about: string | null } | null>(null);
  useEffect(() => {
    let current = true;
    const load = () =>
      Promise.all([api.tracing(folder), api.qualities(folder)]).then(
        ([tracing, qualities]) => {
          if (!current) return;
          setTracing(tracing);
          setQualities(qualities);
        },
        (error) => current && setProblem(String(error)),
      );
    void load();
    // The user comes back from another program, where files may have changed.
    addEventListener("focus", load);
    return () => {
      current = false;
      removeEventListener("focus", load);
    };
  }, [folder, change, again]);
  const attempt = async (work: () => Promise<unknown>) => {
    try {
      setProblem("");
      await work();
    } catch (error) {
      setProblem(String(error));
    }
  };
  if (planning) return <Impact folder={folder} change={change} about={planning.about} onBack={() => setPlanning(null)} onShow={onShow} onAsk={onAsk} />;
  if (!tracing) return <div className="page fit">{problem && <Problem>{problem}</Problem>}</div>;

  const { items, loose, tests } = tracing;
  const [untested, stale] = [items.filter(isUntested), items.filter((item) => staleLinks(item).length > 0)];
  const wanted = fold(words).split(/\s+/).filter(Boolean);
  const fits = ({ id, name, document }: Subject) =>
    (!kind || kindOfId(id) === kind) && wanted.every((word) => [id, name, document].some((text) => fold(text).includes(word)));
  const found = { all: items, untested, stale, loose: [], weak: [] }[part].filter((item) => fits(item) || item.links.some((link) => !kind && fits(link)));
  const lost = loose.filter(fits);
  const weak = qualities.filter(({ remarks }) => remarks.length > 0);
  const unclear = weak.filter(fits);
  const kinds = [...new Set((part === "loose" ? loose : part === "weak" ? weak : items).map(({ id }) => kindOfId(id)).filter(Boolean))];
  const testable = items.filter((item) => item.testable);
  const done = testable.filter(isTested).length;
  const current = [part, words, kind].join("|");
  const open = opened !== null && items.find(({ id }) => id === opened);
  const confirm = (links: Link[], requirement: string) =>
    attempt(async () => {
      await api.confirmLinks(
        folder,
        links.map(({ document, id }) => ({ document, id, requirement })),
      );
      setAgain((count) => count + 1);
    });
  const save = () =>
    attempt(async () => {
      const file = await askWhere(`Traceability matrix ${fileName(folder)}.xlsx`, "Excel");
      if (!file) return;
      await api.exportTracing(folder, file);
      setExported(file);
      if (loadSettings().openAfter) await api.openFile(file);
    });

  return (
    <div className="page fit">
      <header className="top">
        <div>
          <h1>Traceability</h1>
          <p className="muted">{t("Yêu cầu nào đã có test, chỗ nào viết theo yêu cầu cũ. Fuku tự đối chiếu theo mã, không tốn token.")}</p>
        </div>
        <div className="actions">
          {part === "untested" && untested.length > 0 && (
            <button className="primary" onClick={() => onAsk(testsText(untested, items), "test-cases")}>
              <Icon name="skill" /> {t("Nhờ AI viết test")}
            </button>
          )}
          {part === "stale" && stale.length > 0 && (
            <button className="primary" onClick={() => onAsk(updateText(stale))}>
              <Icon name="skill" /> {t("Nhờ AI cập nhật")}
            </button>
          )}
          {part === "loose" && loose.length > 0 && (
            <button className="primary" onClick={() => onAsk(tieText(loose))}>
              <Icon name="skill" /> {t("Nhờ AI gắn lại")}
            </button>
          )}
          {part === "weak" && weak.length > 0 && (
            <button className="primary" onClick={() => onAsk(clearText(unclear.length > 0 ? unclear : weak))}>
              <Icon name="skill" /> {t("Nhờ AI viết lại")}
            </button>
          )}
          {items.length > 0 && (
            <button title={t("Viết bạn định đổi gì, Fuku chỉ ra mọi chỗ bị đụng tới trước khi sửa")} onClick={() => setPlanning({ about: null })}>
              <Icon name="impact" /> {t("Xem ảnh hưởng")}
            </button>
          )}
          {items.length > 0 && (
            <button onClick={() => void save()}>
              <Icon name="export" /> {t("Xuất Excel")}
            </button>
          )}
        </div>
      </header>
      {problem && <Problem onClose={() => setProblem("")}>{problem}</Problem>}
      {exported && (
        <div className="notice good">
          <div>{t("Đã lưu {0}.", fileName(exported))}</div>
          <button onClick={() => void attempt(() => api.openFile(exported))}>{t("Mở file")}</button>
          <button onClick={() => void attempt(() => api.showFile(exported))}>{t("Mở thư mục")}</button>
          <button className="icon" aria-label={t("Đóng thông báo")} onClick={() => setExported("")}>
            <Icon name="close" />
          </button>
        </div>
      )}
      {items.length === 0 ? (
        <Nothing text={t("Chưa có mã nào để đối chiếu. Fuku đọc các mã như UC01, BR02, TC_001 ở đầu mục hoặc đầu dòng bảng trong tài liệu.")} />
      ) : (
        <>
          <div className="coverage">
            <progress aria-label={t("Yêu cầu đã có test")} max={testable.length} value={done} />
            <span>
              <strong>
                {done}/{testable.length}
              </strong>{" "}
              {t("yêu cầu đã có test")}
            </span>
            <span className="muted">{t("{0} test", tests)}</span>
            {qualities.length > 0 && (
              <span className="muted" title={t("Theo các quy tắc viết yêu cầu của INCOSE và EARS")}>
                {t("{0}/{1} yêu cầu viết rõ", qualities.length - weak.length, qualities.length)}
              </span>
            )}
          </div>
          <div className="filters">
            <Tabs
              label={t("Phần cần xem")}
              chosen={part}
              onChoose={(part) => {
                onPart(part);
                setKind("");
              }}
              tabs={[
                { id: "all", name: t("Tất cả"), count: items.length },
                { id: "untested", name: t("Chưa có test"), count: untested.length },
                { id: "stale", name: t("Cần xem lại"), count: stale.length },
                { id: "loose", name: t("Chưa gắn đúng"), count: loose.length },
                { id: "weak", name: t("Chưa rõ"), count: weak.length },
              ]}
            />
            <input type="search" aria-label={t("Tìm mã")} placeholder={t("Tìm theo mã hoặc tên")} value={words} onChange={(event) => setWords(event.target.value)} />
            {(kinds.length > 1 || kind) && (
              <select aria-label={t("Loại mã")} value={kind} onChange={(event) => setKind(event.target.value)}>
                <option value="">{t("Mọi loại mã")}</option>
                {kinds.map((kind) => (
                  <option key={kind}>{kind}</option>
                ))}
              </select>
            )}
          </div>
          {part === "loose" ? (
            lost.length === 0 ? (
              <Nothing text={loose.length > 0 ? EMPTY.all : EMPTY.loose} />
            ) : (
              <Shelf key={current} label={t("Chỗ chưa gắn đúng yêu cầu")} items={lost} keyOf={(one) => `${one.document}\n${one.id}\n${one.name}`} {...ROW}>
                {(one) => <LooseRow one={one} onShow={onShow} />}
              </Shelf>
            )
          ) : part === "weak" ? (
            unclear.length === 0 ? (
              <Nothing text={weak.length > 0 ? EMPTY.all : EMPTY.weak} />
            ) : (
              <Shelf key={current} label={t("Yêu cầu nên viết lại")} items={unclear} keyOf={(one) => `${one.document}\n${one.id}`} {...ROW} height={80}>
                {(one) => (
                  <div className="row wrap" title={remarksText(one)}>
                    <Lead subject={one} note={`${remarksText(one)} · ${one.document}`} onShow={onShow} />
                  </div>
                )}
              </Shelf>
            )
          ) : found.length === 0 ? (
            <Nothing text={words || kind ? EMPTY.all : EMPTY[part]} />
          ) : (
            <Shelf key={current} label={t("Yêu cầu")} items={found} keyOf={({ id }) => id} {...ROW}>
              {(item) => <ItemRow item={item} onShow={onShow} onOpen={() => setOpened(item.id)} onPlan={() => setPlanning({ about: item.id })} />}
            </Shelf>
          )}
        </>
      )}
      {open && staleLinks(open).length > 0 && (
        <Changed
          folder={folder}
          item={open}
          onShow={(subject) => {
            setOpened(null);
            onShow(subject);
          }}
          onConfirm={(links) => void confirm(links, open.id)}
          onAsk={() => {
            setOpened(null);
            onAsk(updateText([open]));
          }}
          onClose={() => setOpened(null)}
        />
      )}
    </div>
  );
}

function Nothing({ text }: { text: string }) {
  return (
    <div className="nothing">
      <Icon name="trace" />
      <p>{text}</p>
    </div>
  );
}

/** Leads to what is described. */
function Lead({ subject, note, onShow }: { subject: Subject; note: string; onShow: (subject: Subject) => void }) {
  const { id, name, document } = subject;
  return (
    <button className="open" title={t("Mở {0}", document)} onClick={() => onShow(subject)}>
      {id ? <span className="tag code">{id}</span> : <FileIcon path={document} />}
      <span>
        <strong>{name || id}</strong>
        <span className="muted">{note}</span>
      </span>
    </button>
  );
}

function ItemRow({ item, onShow, onOpen, onPlan }: { item: Traced; onShow: (subject: Subject) => void; onOpen: () => void; onPlan: () => void }) {
  const { id, document, links, testable } = item;
  const [stale, count] = [staleLinks(item).length, links.filter(({ test }) => test).length];
  return (
    <div className="row">
      <Lead subject={item} note={document} onShow={onShow} />
      {links.length > 0 && (
        <span className={links.length > SHOWN ? "links" : "links few"}>
          {links.slice(0, SHOWN).map((link, index) => (
            <button key={index} className={link.since === null ? undefined : "late"} title={`${link.name} · ${link.document}`} onClick={() => onShow(link)}>
              {subjectName(link)}
            </button>
          ))}
          <Menu
            label={t("Nơi nhắc tới {0}", id)}
            className="more"
            items={links.map((link) => ({
              text: [link.id, link.name].filter(Boolean).join(" "),
              note: link.since === null ? undefined : t("Viết theo yêu cầu cũ"),
              group: link.document,
              act: () => onShow(link),
            }))}
          >
            <span className="rest">+{links.length - SHOWN}</span>
            <span className="whole">{t("{0} chỗ", links.length)}</span>
          </Menu>
        </span>
      )}
      {stale > 0 ? (
        <button className="late" title={t("Xem yêu cầu đã đổi thế nào")} onClick={onOpen}>
          {t("Cần xem lại {0} chỗ", stale)}
        </button>
      ) : count > 0 ? (
        <span className="tag approved">{t("{0} test", count)}</span>
      ) : testable ? (
        <span className="tag warn">{t("Chưa có test")}</span>
      ) : (
        <span className="muted" title={t("Chưa test nào nhắc tới loại mã này")}>
          {t("Không test riêng")}
        </span>
      )}
      <button className="icon" aria-label={t("Nếu đổi {0}", id)} title={t("Đổi {0} thì đụng tới đâu?", id)} onClick={onPlan}>
        <Icon name="impact" />
      </button>
    </div>
  );
}

function LooseRow({ one, onShow }: { one: Loose; onShow: (subject: Subject) => void }) {
  return (
    <div className="row">
      <Lead subject={one} note={`${one.document} · ${looseText(one)}`} onShow={onShow} />
    </div>
  );
}

type ChangedProps = {
  folder: string;
  item: Traced;
  onShow: (subject: Subject) => void;
  /** These still fit. */
  onConfirm: (links: Link[]) => void;
  onAsk: () => void;
  onClose: () => void;
};

/** How a requirement has changed, and what was written before that. */
function Changed({ folder, item, onShow, onConfirm, onAsk, onClose }: ChangedProps) {
  const { id, name, document } = item;
  const stale = staleLinks(item);
  const since = Math.min(...stale.map((link) => link.since!));
  const [texts, setTexts] = useState<[Told, Told] | null>(null);
  const [problem, setProblem] = useState("");
  useEffect(() => {
    let current = true;
    Promise.all([api.tracedText(folder, document, id, since), api.tracedText(folder, document, id, null)]).then(
      (texts) => current && setTexts(texts),
      (error) => current && setProblem(String(error)),
    );
    return () => void (current = false);
  }, [folder, document, id, since]);
  return (
    <Dialog title={`${id} ${name}`} onClose={onClose}>
      <p className="muted">{t("Đã đổi trong {0} so với bản {1}:", document, since)}</p>
      {problem && <Problem>{problem}</Problem>}
      <div className="body">{texts && <Difference before={texts[0]} now={texts[1]} />}</div>
      <p className="muted">{t("{0} chỗ viết theo yêu cầu cũ:", stale.length)}</p>
      <ul className="stale">
        {stale.map((link, index) => (
          <li key={index} className="row">
            <Lead subject={link} note={link.document} onShow={onShow} />
            {stale.length > 1 && (
              <button aria-label={t("{0} vẫn đúng", subjectName(link))} onClick={() => onConfirm([link])}>
                {t("Vẫn đúng")}
              </button>
            )}
          </li>
        ))}
      </ul>
      <div className="actions">
        <button className="primary" onClick={onAsk}>
          <Icon name="skill" /> {t("Nhờ AI cập nhật")}
        </button>
        <button title={t("Không cần sửa gì. Fuku thôi nhắc cho tới khi yêu cầu lại đổi.")} onClick={() => onConfirm(stale)}>
          {stale.length > 1 ? t("Tất cả vẫn đúng") : t("Vẫn đúng")}
        </button>
      </div>
    </Dialog>
  );
}
