import { LOCALE, t } from "../i18n";
import { useEffect, useState } from "react";
import { api } from "../api";
import { fileName, rulesIn, rulesText, withRules, type Rule } from "../logic";
import { GROUPS } from "../rules";
import { Tabs } from "../shelf";
import { Delete, Icon, Menu, NameInput, Problem, Spinner, type Item } from "../ui";
import { Terms } from "./Terms";

const ASK = t(
  "Đọc các tài liệu của dự án và đề xuất quy ước chung cho các tài liệu sẽ viết: cách gọi tên, cách đánh mã, văn phong, điều bắt buộc phải có, điều không được làm. Mỗi quy ước một dòng ngắn, nêu nguồn nếu có.",
);
const LONGEST = 10_000;

const ASK_TERMS = t(
  "Đọc các tài liệu của dự án rồi lập danh sách thuật ngữ: từ nào phải dùng thống nhất, nghĩa trong dự án này, và các từ khác đang được viết thay cho nó. Chỉ lấy từ có trong tài liệu. Cho tôi xem danh sách trước, tôi đồng ý thì lưu.",
);

type Props = {
  folder: string;
  /** Changes with the documents. */
  change: unknown;
  /** Starts a conversation with this text. */
  onStart: (text: string) => void;
  /** Words were replaced in documents, which had these versions before. */
  onReplaced: (count: number, changed: [string, number][]) => void;
};

/** What the agent keeps to in every conversation of this project. */
export function Instructions({ folder, change, onStart, onReplaced }: Props) {
  const [part, setPart] = useState<"rules" | "terms">("rules");
  const [adding, setAdding] = useState(false);
  const [rules, setRules] = useState<Rule[] | null>(null);
  const [chosen, setChosen] = useState(GROUPS[0]!.name);
  const [added, setAdded] = useState("");
  const [changing, setChanging] = useState<Rule | null>(null);
  /** The rules as one text, while the user writes them like that. */
  const [text, setText] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);
  const [problem, setProblem] = useState("");
  useEffect(() => {
    api.instructions(folder).then(
      (text) => setRules(rulesIn(text)),
      (error) => setProblem(String(error)),
    );
  }, [folder]);

  const save = async (next: Rule[]) => {
    const before = rules;
    setRules(next);
    setSaved(false);
    setProblem("");
    try {
      await api.saveInstructions(folder, rulesText(next));
      setSaved(true);
      return true;
    } catch (error) {
      setRules(before);
      setProblem(String(error));
      return false;
    }
  };
  const add = (group: string, text: string) => save(withRules(rules!, [{ group, text }]));
  /** Other projects that have rules of their own. */
  const others = async (): Promise<Item[]> => {
    const recent = (await api.recentProjects().catch(() => [])).filter((other) => other !== folder);
    const found = await Promise.all(recent.map(async (other) => [other, rulesIn(await api.instructions(other).catch(() => ""))] as const));
    const items = found
      .filter(([, rules]) => rules.length > 0)
      .map(([other, more]) => ({
        text: fileName(other),
        note: t("{0} quy ước", more.length),
        icon: "folder" as const,
        act: () => void save(withRules(rules!, more)),
      }));
    return items.length > 0 ? items : [{ text: t("Chưa có dự án nào khác có quy ước"), act: () => undefined }];
  };

  // Headings the user has made up get a place of their own.
  const own = [...new Set(rules?.map(({ group }) => group))].filter((name) => !GROUPS.some((group) => group.name === name));
  const groups = [...GROUPS, ...own.map((name) => ({ name, title: name, note: t("Nhóm bạn tự đặt."), examples: [] as string[] }))];
  const group = groups.find(({ name }) => name === chosen) ?? groups[0]!;
  const shown = rules?.filter((rule) => rule.group === group.name) ?? [];
  const examples = group.examples.filter((example) => !rules?.some((rule) => rule.text === example));

  return (
    <div className="page fit">
      <header className="top">
        <div>
          <h1>{t("Quy ước dự án")}</h1>
          <p className="muted">
            {part === "rules"
              ? t("Đặt một lần, AI làm theo trong mọi cuộc trò chuyện của dự án này.")
              : t("Mọi tài liệu gọi cùng một thứ bằng cùng một từ. Fuku chỉ ra chỗ viết khác.")}
          </p>
        </div>
        {part === "terms" ? (
          <div className="actions">
            <button title={t("AI đọc tài liệu của dự án rồi đề xuất trong một cuộc trò chuyện mới")} onClick={() => onStart(ASK_TERMS)}>
              <Icon name="skill" /> {t("Nhờ AI lập")}
            </button>
            <button className="primary" onClick={() => setAdding(true)}>
              <Icon name="book" /> {t("Thêm thuật ngữ")}
            </button>
          </div>
        ) : rules && text === null ? (
          <div className="actions">
            <button title={t("AI đọc tài liệu của dự án rồi đề xuất trong một cuộc trò chuyện mới")} onClick={() => onStart(ASK)}>
              <Icon name="skill" /> {t("Nhờ AI đề xuất")}
            </button>
            <Menu label={t("Chép từ dự án khác")} className="" items={others}>
              <Icon name="copy" /> {t("Chép từ dự án khác")}
            </Menu>
            <button onClick={() => setText(rulesText(rules))}>
              <Icon name="write" /> {t("Sửa dạng văn bản")}
            </button>
          </div>
        ) : null}
      </header>
      <div className="filters">
        <Tabs
          label={t("Phần của quy ước")}
          chosen={part}
          onChoose={setPart}
          tabs={[
            { id: "rules", name: t("Quy ước"), count: rules?.length },
            { id: "terms", name: t("Thuật ngữ") },
          ]}
        />
      </div>
      {problem && <Problem onClose={() => setProblem("")}>{problem}</Problem>}
      {part === "terms" ? (
        <Terms folder={folder} change={change} adding={adding} onAdded={() => setAdding(false)} onReplaced={onReplaced} />
      ) : !rules ? (
        !problem && <Spinner />
      ) : text !== null ? (
        <>
          <textarea
            className="notes fill"
            aria-label={t("Quy ước dạng văn bản")}
            placeholder={t("## Đánh mã\n- Use case đánh mã UC-001")}
            value={text}
            onChange={(event) => setText(event.target.value)}
          />
          <div className="actions">
            <button
              className="primary"
              disabled={text.length > LONGEST}
              onClick={async () => {
                if (await save(rulesIn(text))) setText(null);
              }}
            >
              {t("Lưu quy ước")}
            </button>
            <button onClick={() => setText(null)}>{t("Hủy")}</button>
            <span className="muted">
              {t("Mỗi dòng một quy ước, dòng bắt đầu bằng ## là tên nhóm. {0}/{1} chữ.", text.length.toLocaleString(LOCALE), LONGEST.toLocaleString(LOCALE))}
            </span>
          </div>
        </>
      ) : (
        <div className="rules">
          <div className="groups" role="radiogroup" aria-label={t("Nhóm quy ước")}>
            {groups.map(({ name, title }) => {
              const many = rules.filter((rule) => rule.group === name).length;
              return (
                <button
                  key={name}
                  role="radio"
                  aria-checked={name === group.name}
                  onClick={() => {
                    setChosen(name);
                    setChanging(null);
                  }}
                >
                  <span>{title}</span>
                  {many > 0 && <small>{many}</small>}
                </button>
              );
            })}
          </div>
          <section aria-label={group.title}>
            <header>
              <h2>{group.title}</h2>
              <p className="muted">{group.note}</p>
            </header>
            <form
              onSubmit={async (event) => {
                event.preventDefault();
                if (added.trim() && (await add(group.name, added.trim()))) setAdded("");
              }}
            >
              <input
                aria-label={t("Quy ước mới")}
                placeholder={group.examples[0] ? t("Ví dụ: {0}", group.examples[0]) : t("Viết quy ước mới")}
                value={added}
                onChange={(event) => setAdded(event.target.value)}
              />
              <button className="primary" disabled={!added.trim()}>
                {t("Thêm")}
              </button>
            </form>
            <div className="fill scroll">
              {shown.length > 0 && (
                <ul className="list">
                  {shown.map((rule) => (
                    <li key={rule.text}>
                      {changing === rule ? (
                        <NameInput
                          value={rule.text}
                          onDone={(text) => {
                            setChanging(null);
                            if (text) void save(rules.map((one) => (one === rule ? { ...rule, text } : one)));
                          }}
                        />
                      ) : (
                        <>
                          <span className="rule">{rule.text}</span>
                          <button className="icon" aria-label={t("Sửa quy ước {0}", rule.text)} title={t("Sửa")} onClick={() => setChanging(rule)}>
                            <Icon name="edit" />
                          </button>
                          <Delete label={t("Xóa quy ước {0}", rule.text)} onDelete={() => void save(rules.filter((one) => one !== rule))} />
                        </>
                      )}
                    </li>
                  ))}
                </ul>
              )}
              {examples.length > 0 && (
                <div className="suggested">
                  <h3>{t("Gợi ý, bấm để thêm")}</h3>
                  {examples.map((example) => (
                    <button key={example} onClick={() => void add(group.name, example)}>
                      <Icon name="attach" /> <span>{example}</span>
                    </button>
                  ))}
                </div>
              )}
            </div>
            <p className="muted" role="status">
              {saved ? t("Đã lưu. AI áp dụng từ tin nhắn tiếp theo.") : rules.length > 0 ? t("{0} quy ước đang áp dụng.", rules.length) : t("Chưa có quy ước nào.")}
            </p>
          </section>
        </div>
      )}
    </div>
  );
}
