import { t } from "../i18n";
import { useEffect, useRef, useState } from "react";
import { api } from "../api";
import { fileName, rulesIn, rulesOf, rulesText, withRules, type Rule } from "../logic";
import { GROUPS } from "../rules";
import { Tabs } from "../shelf";
import { Delete, Icon, Menu, NameInput, Problem, Spinner, type Item } from "../ui";
import { Terms } from "./Terms";

const ASK = t(
  "Đọc các tài liệu của dự án và đề xuất quy ước chung cho các tài liệu sẽ viết: cách gọi tên, cách đánh mã, văn phong, điều bắt buộc phải có, điều không được làm. Mỗi quy ước một dòng ngắn, nêu nguồn nếu có.",
);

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
  /** Groups that the user has just made. Only those with rules are kept. */
  const [made, setMade] = useState<string[]>([]);
  /** The group that gets a name, which is empty for a new one. */
  const [naming, setNaming] = useState<string | null>(null);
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
  const add = (more: Rule[]) => save(withRules(rules!, more));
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
        act: () => void add(more),
      }));
    return items.length > 0 ? items : [{ text: t("Chưa có dự án nào khác có quy ước"), act: () => undefined }];
  };

  const own = [...new Set([...(rules ?? []).map(({ group }) => group), ...made])].filter((name) => !GROUPS.some((group) => group.name === name));
  const groups = [...GROUPS, ...own.map((name) => ({ name, title: name, note: t("Nhóm bạn tự đặt."), examples: [] as string[] }))];
  const group = groups.find(({ name }) => name === chosen) ?? groups[0]!;
  const shown = rules?.filter((rule) => rule.group === group.name) ?? [];
  const examples = group.examples.filter((example) => !rules?.some((rule) => rule.text === example));
  /** Gives a group its name, or another one. */
  const name = (before: string, next: string | null) => {
    setNaming(null);
    if (!next) return;
    setMade([...made.filter((one) => one !== before), next]);
    if (rules!.some((rule) => rule.group === before)) void save(rules!.map((rule) => (rule.group === before ? { ...rule, group: next } : rule)));
    setChosen(next);
  };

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
        ) : rules ? (
          <div className="actions">
            <button title={t("AI đọc tài liệu của dự án rồi đề xuất trong một cuộc trò chuyện mới")} onClick={() => onStart(ASK)}>
              <Icon name="skill" /> {t("Nhờ AI đề xuất")}
            </button>
            <Menu label={t("Chép từ dự án khác")} className="" items={others}>
              <Icon name="copy" /> {t("Chép từ dự án khác")}
            </Menu>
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
      ) : (
        <div className="rules">
          <div className="groups">
            <div role="radiogroup" aria-label={t("Nhóm quy ước")}>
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
            {naming === "" ? (
              <NameInput value="" onDone={(next) => name("", next)} />
            ) : (
              <button className="quiet" onClick={() => setNaming("")}>
                <span>{t("Thêm nhóm")}</span>
                <Icon name="attach" />
              </button>
            )}
          </div>
          <section aria-label={group.title}>
            <header>
              {naming && naming === group.name ? (
                <NameInput value={naming} onDone={(next) => name(naming, next)} />
              ) : (
                <h2>
                  {group.title}
                  {own.includes(group.name) && (
                    <button className="icon" aria-label={t("Đổi tên nhóm")} title={t("Đổi tên nhóm")} onClick={() => setNaming(group.name)}>
                      <Icon name="edit" />
                    </button>
                  )}
                </h2>
              )}
              <p className="muted">{group.note}</p>
            </header>
            <form
              onSubmit={async (event) => {
                event.preventDefault();
                if (added.trim() && (await add([{ group: group.name, text: added.trim() }]))) setAdded("");
              }}
            >
              <input
                aria-label={t("Quy ước mới")}
                title={t("Dán nhiều dòng thì mỗi dòng thành một quy ước")}
                placeholder={group.examples[0] ? t("Ví dụ: {0}", group.examples[0]) : t("Viết quy ước mới")}
                value={added}
                onChange={(event) => setAdded(event.target.value)}
                onPaste={(event) => {
                  const more = rulesOf(event.clipboardData.getData("text/plain"), group.name);
                  if (more.length < 2) return;
                  event.preventDefault();
                  void add(more);
                }}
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
                        <RuleField
                          value={rule.text}
                          onDone={(text) => {
                            setChanging(null);
                            if (text) void save(rules.map((one) => (one === rule ? { ...rule, text } : one)));
                          }}
                        />
                      ) : (
                        <>
                          <span className="rule">{rule.text}</span>
                          <Menu
                            label={t("Chuyển quy ước {0} sang nhóm khác", rule.text)}
                            title={t("Chuyển sang nhóm khác")}
                            items={groups
                              .filter(({ name }) => name !== rule.group)
                              .map(({ name, title }) => ({ text: title, act: () => void save(rules.map((one) => (one === rule ? { ...rule, group: name } : one))) }))}
                          >
                            <Icon name="group" />
                          </Menu>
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
                    <button key={example} onClick={() => void add([{ group: group.name, text: example }])}>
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

/** A rule while the user changes it. */
function RuleField({ value, onDone }: { value: string; onDone: (text: string | null) => void }) {
  const [text, setText] = useState(value);
  const isDone = useRef(false);
  const finish = (next: string | null) => {
    if (isDone.current) return;
    isDone.current = true;
    onDone(next?.trim() || null);
  };
  return (
    <span className="growing" data-text={text}>
      <textarea
        rows={1}
        autoFocus
        aria-label={t("Nội dung quy ước")}
        value={text}
        onFocus={(event) => event.target.setSelectionRange(text.length, text.length)}
        onChange={(event) => setText(event.target.value)}
        onBlur={() => finish(text)}
        onKeyDown={(event) => {
          if (event.nativeEvent.isComposing) return;
          if (event.key === "Escape") finish(null);
          if (event.key !== "Enter" || event.shiftKey) return;
          event.preventDefault();
          finish(text);
        }}
      />
    </span>
  );
}
