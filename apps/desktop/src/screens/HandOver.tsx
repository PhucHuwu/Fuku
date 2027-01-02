// Writes a document for another program: tests for tools for testing, stories for tools for planning, pages for browsers.
import { t } from "../i18n";
import { Fragment, useEffect, useMemo, useState } from "react";
import { api, type Handed, type Holds, type Process, type Program, type Wishes } from "../api";
import { load, save } from "../kept";
import { weight } from "../logic";
import { askWhere, loadSettings } from "../settings";
import { Dialog, Icon, Problem, Spinner } from "../ui";

type Target = {
  program: Program;
  name: string;
  group: string;
  about: string;
  /** What the user does there. */
  how?: string[];
};

const TARGETS: Target[] = [
  {
    program: "azure_tests",
    name: "Azure DevOps",
    group: t("Quản lý test"),
    about: t("File Excel cho Azure Test Plans, mỗi bước một dòng."),
    how: [
      t("Trong Test Plans, chọn test plan rồi chọn test suite."),
      t("Chọn Import test cases from CSV/XLSX và chọn file."),
      t("Xem lại các cột đã khớp rồi bấm Import."),
    ],
  },
  {
    program: "testrail",
    name: "TestRail",
    group: t("Quản lý test"),
    about: t("File CSV cho TestRail, mỗi bước một dòng."),
    how: [
      t("Trong Test Cases, chọn Import Cases, Import from CSV, template Test Case (Steps)."),
      t("Chọn Test cases use multiple rows, cột nhận biết test mới là Title."),
      t("Ghép từng cột với trường cùng tên."),
    ],
  },
  {
    program: "xray",
    name: "Xray (Jira)",
    group: t("Quản lý test"),
    about: t("File CSV cho Test Case Importer của Xray, mỗi bước một dòng."),
    how: [t("Mở Test Case Importer của Xray và chọn CSV."), t("Ghép Issue ID với cột TCID, các cột còn lại theo tên.")],
  },
  {
    program: "zephyr",
    name: "Zephyr Scale",
    group: t("Quản lý test"),
    about: t("File CSV cho Zephyr Scale, mỗi bước một dòng."),
    how: [t("Trong trang test case của Zephyr, chọn import từ file CSV."), t("Ghép từng cột với trường cùng tên.")],
  },
  {
    program: "steps",
    name: t("Công cụ khác"),
    group: t("Quản lý test"),
    about: t("File Excel cho qTest, PractiTest, Qase hay công cụ nào cho bạn tự ghép cột. Mỗi bước một dòng."),
    how: [t("Khi nhập, ghép từng cột với trường của công cụ đó."), t("Các dòng cùng ID là một test case.")],
  },
  {
    program: "jira",
    name: "Jira",
    group: t("Quản lý công việc"),
    about: t("File CSV có epic, story và bug, nối sẵn với nhau."),
    how: [t("Trong Jira, chọn import issue từ CSV."), t("Ghép từng cột với trường cùng tên."), t("Ở Description, đừng tick Map field value.")],
  },
  {
    program: "azure_boards",
    name: "Azure Boards",
    group: t("Quản lý công việc"),
    about: t("File CSV có work item cha và con, nối sẵn với nhau."),
    how: [t("Chọn Boards, Queries, Import work items. Bạn cần quyền Project Administrator."), t("Chọn file rồi bấm Import."), t("Xem lại rồi bấm Save items.")],
  },
  {
    program: "gherkin",
    name: "Gherkin (.feature)",
    group: "Automation test",
    about: t("Mỗi test case hoặc acceptance criteria thành một scenario cho Cucumber, Reqnroll, Behave…"),
    how: [t("Chép file vào thư mục feature của dự án automation test.")],
  },
  {
    program: "web",
    name: t("Trang web (.html)"),
    group: t("Trang web, wiki"),
    about: t("Cả tài liệu trong một file có mục lục và hình. Mở được bằng mọi trình duyệt, kể cả trên điện thoại."),
  },
  {
    program: "prototype",
    name: "Prototype (.html)",
    group: t("Trang web, wiki"),
    about: t("Các wireframe trong một file bấm được, nối với nhau theo screen flow. Khách hàng mở bằng trình duyệt, không cần cài gì."),
    how: [
      t("Gửi file cho khách hàng. Họ bấm nút, mục menu và dòng trong bảng để chuyển màn hình."),
      t("Bấm vào số trên màn hình để đọc mô tả lấy từ bảng dưới wireframe."),
      t("Nếu một nút dẫn tới nhiều màn hình, người xem chọn điều xảy ra."),
    ],
  },
  { program: "markdown", name: "Markdown (.md)", group: t("Trang web, wiki"), about: t("Cho wiki, GitHub, GitLab… Hình được để riêng trong thư mục images.") },
];

/** The first one is what new projects in Azure DevOps start with in most companies. */
const PROCESSES: [Process, string][] = [
  ["agile", "Agile"],
  ["scrum", "Scrum"],
  ["basic", "Basic"],
  ["cmmi", "CMMI"],
];

/** What fits a document with these things in it. */
export function targetsFor({ screens, tests, criteria, kinds }: Holds): Target[] {
  const fits = ({ group, program }: Target) =>
    program === "prototype"
      ? screens > 0
      : group === t("Quản lý test")
        ? tests > 0
        : group === t("Quản lý công việc")
          ? kinds.length > 0
          : group === "Automation test"
            ? tests + criteria > 0
            : true;
  return TARGETS.filter(fits);
}

/** What the user has chosen for a project. */
type Kept = Partial<Pick<Wishes, "area" | "process" | "ids" | "vietnamese">> & { program?: Program };
const KEPT = "handover";

type Props = {
  folder: string;
  name: string;
  version: number | null;
  onSaved: (file: string) => void;
  onClose: () => void;
};

export function HandOver({ folder, name, version, onSaved, onClose }: Props) {
  const kept = useMemo(() => load<Record<string, Kept>>(KEPT, {})[folder] ?? {}, [folder]);
  const [holds, setHolds] = useState<Holds | null>(null);
  const [program, setProgram] = useState<Program>("web");
  const [wishes, setWishes] = useState<Wishes>({
    area: "",
    process: "agile",
    ids: true,
    vietnamese: false,
    ...kept,
    kinds: [],
    sources: loadSettings().withSources,
  });
  const [handed, setHanded] = useState<Handed | null>(null);
  const [problem, setProblem] = useState("");
  const [saving, setSaving] = useState(false);
  const wish = (change: Partial<Wishes>) => setWishes((wishes) => ({ ...wishes, ...change }));

  useEffect(() => {
    api.holds(folder, name, version).then(
      (holds) => {
        const fitting = targetsFor(holds).map(({ program }) => program);
        setProgram(kept.program && fitting.includes(kept.program) ? kept.program : fitting[0]!);
        wish({ kinds: holds.kinds.filter(({ usual }) => usual).map(({ name }) => name) });
        setHolds(holds);
      },
      (error) => setProblem(String(error)),
    );
  }, [folder, name, version, kept]);

  useEffect(() => {
    if (!holds) return;
    let gone = false;
    // The user may still be typing.
    const wait = setTimeout(async () => {
      try {
        const handed = await api.handOver(folder, name, version, program, wishes);
        if (!gone) setHanded(handed);
      } catch (error) {
        if (!gone) setProblem(String(error));
      }
    }, 150);
    return () => {
      gone = true;
      clearTimeout(wait);
    };
  }, [holds, folder, name, version, program, wishes]);

  const choose = (next: Program) => {
    if (next !== program) setHanded(null);
    setProblem("");
    setProgram(next);
  };
  const turn = (kind: string, on: boolean) => wish({ kinds: holds!.kinds.map(({ name }) => name).filter((one) => (one === kind ? on : wishes.kinds.includes(one))) });
  const targets = holds ? targetsFor(holds) : [];
  const target = TARGETS.find((one) => one.program === program)!;
  const work = target.group === t("Quản lý công việc");
  const stem = name.replace(/\.[^.]+$/, "");
  const saveIt = async () => {
    setProblem("");
    setSaving(true);
    try {
      const plain = target.group === t("Trang web, wiki") || program === "gherkin";
      const own = program === "prototype" ? " prototype" : "";
      const called = program === "steps" ? t("từng bước") : target.name.replace(/ \(.*/, "");
      const file = await askWhere(`${stem}${plain ? own : ` (${called})`}.${handed!.ending}`, target.name);
      if (file) {
        await api.handOver(folder, name, version, program, wishes, file);
        const { area, process, ids, vietnamese } = wishes;
        save(KEPT, { ...load(KEPT, {}), [folder]: { program, area, process, ids, vietnamese } satisfies Kept });
        onSaved(file);
        return;
      }
    } catch (error) {
      setProblem(String(error));
    }
    setSaving(false);
  };

  return (
    <Dialog title={t("Đưa {0} sang công cụ khác", name)} onClose={onClose}>
      {!holds ? (
        problem ? (
          <Problem>{problem}</Problem>
        ) : (
          <p className="loading">
            <Spinner /> {t("Đang đọc tài liệu…")}
          </p>
        )
      ) : (
        <div className="handover">
          <div className="groups" role="radiogroup" aria-label={t("Công cụ")}>
            {targets.map((one, index) => (
              <Fragment key={one.program}>
                {one.group !== targets[index - 1]?.group && <h3>{one.group}</h3>}
                <button className="quiet" role="radio" aria-checked={one.program === program} onClick={() => choose(one.program)}>
                  {one.name}
                </button>
              </Fragment>
            ))}
          </div>
          <div className="into">
            <p>{target.about}</p>
            <div className="wishes">
              {program === "azure_tests" && (
                <label className="wish">
                  <span>Area Path</span>
                  <input
                    value={wishes.area}
                    placeholder={t("Tên project trong Azure DevOps, ví dụ Thu vien\\Web")}
                    spellCheck={false}
                    onChange={(event) => wish({ area: event.target.value })}
                  />
                </label>
              )}
              {program === "azure_boards" && (
                <label className="wish">
                  <span>{t("Process của project")}</span>
                  <select value={wishes.process} onChange={(event) => wish({ process: event.target.value as Process })}>
                    {PROCESSES.map(([process, name]) => (
                      <option key={process} value={process}>
                        {name}
                      </option>
                    ))}
                  </select>
                </label>
              )}
              {(work || (program === "gherkin" && holds.tests === 0)) && holds.kinds.length > 1 && (
                <div className="wish" role="group" aria-label={t("Đưa sang")}>
                  <span>{t("Đưa sang")}</span>
                  {holds.kinds.map((kind) => (
                    <label key={kind.name}>
                      <input
                        type="checkbox"
                        checked={wishes.kinds.includes(kind.name)}
                        // Without any, Fuku would choose.
                        disabled={wishes.kinds.length === 1 && wishes.kinds[0] === kind.name}
                        onChange={(event) => turn(kind.name, event.target.checked)}
                      />
                      {kind.name} ({kind.count})
                    </label>
                  ))}
                </div>
              )}
              {(work || (target.group === t("Quản lý test") && program !== "steps")) && (
                <label>
                  <input type="checkbox" checked={wishes.ids} onChange={(event) => wish({ ids: event.target.checked })} />
                  {t("Ghi mã ở đầu tiêu đề")}
                </label>
              )}
              {program === "gherkin" && (
                <label>
                  <input type="checkbox" checked={wishes.vietnamese} onChange={(event) => wish({ vietnamese: event.target.checked })} />
                  {t("Dùng từ khóa tiếng Việt: Cho, Khi, Thì")}
                </label>
              )}
              {program === "web" && (
                <label>
                  <input type="checkbox" checked={wishes.sources} onChange={(event) => wish({ sources: event.target.checked })} />
                  {t("Kèm nguồn trích dẫn")}
                </label>
              )}
            </div>
            {problem ? (
              <Problem>{problem}</Problem>
            ) : !handed ? (
              <p className="loading">
                <Spinner /> {t("Đang tạo file…")}
              </p>
            ) : (
              <Look handed={handed} live={program === "prototype"} />
            )}
            {target.how && (
              <details className="how">
                <summary>{t("Cách dùng file này")}</summary>
                <ol>
                  {target.how.map((step) => (
                    <li key={step}>{step}</li>
                  ))}
                </ol>
              </details>
            )}
          </div>
        </div>
      )}
      <div className="actions">
        <button className="primary" disabled={!handed || saving || Boolean(problem)} onClick={() => void saveIt()}>
          <Icon name="export" /> {t("Lưu file")}
        </button>
        <button className="quiet" onClick={onClose}>
          {t("Hủy")}
        </button>
        {handed && !problem && <span className="muted end">{[handed.counts, `.${handed.ending}`, weight(handed.size)].filter(Boolean).join(" · ")}</span>}
      </div>
    </Dialog>
  );
}

/** In a frame without an address of its own, links to a place on the page would open the app there. */
const within = (page: string) => page.replaceAll('href="#', 'href="about:srcdoc#');

/** How a file starts, and what the user should know about it. */
function Look({ handed: { ending, rows, text, remarks }, live }: { handed: Handed; live: boolean }) {
  const [head, ...rest] = rows;
  const notes = remarks.length > 0 && (
    <ul className="remarks">
      {remarks.map((remark) => (
        <li key={remark}>{remark}</li>
      ))}
    </ul>
  );
  // It may not do anything here, and following its links would leave it, except for those within a prototype.
  if (ending === "html")
    return (
      <>
        {notes}
        <div className="peek whole" data-live={live || undefined}>
          {text && <iframe title={live ? "Prototype" : t("Trang web")} sandbox="" srcDoc={live ? within(text) : text} tabIndex={live ? 0 : -1} />}
        </div>
      </>
    );
  return (
    <>
      {notes}
      {head && (
        <div className="peek" role="region" aria-label={t("Các dòng đầu")} tabIndex={0}>
          <table>
            <thead>
              <tr>
                {head.map((name) => (
                  <th key={name}>{name}</th>
                ))}
              </tr>
            </thead>
            <tbody>
              {rest.map((row, index) => (
                <tr key={index}>
                  {row.map((cell, at) => (
                    <td key={at}>
                      <div>{cell}</div>
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      {text && (
        <pre className="peek" role="region" aria-label={t("Phần đầu của file")} tabIndex={0}>
          {text}
        </pre>
      )}
    </>
  );
}
