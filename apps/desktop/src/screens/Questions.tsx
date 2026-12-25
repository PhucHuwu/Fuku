// What is open in all documents. The user answers it, or sends it to the customer as an Excel file and brings back the answers.
import { open as pick } from "@tauri-apps/plugin-dialog";
import { useEffect, useState } from "react";
import { api, type Answered, type Asked, type Questions as Found, type Reply } from "../api";
import { decidedOf, give, giveAll, givenTo, keepDecided, matched, people, posed, recorded, unaskedText } from "../asked";
import { AGREED, choicesOf, decidedText, fileName, fold, when } from "../logic";
import { askWhere, loadSettings } from "../settings";
import { Shelf, Tabs } from "../shelf";
import { copy, Dialog, Icon, Menu, Problem, useDropped, type Item } from "../ui";
import { answers } from "../unfinished";

type Part = "listed" | "assumed" | "answered";

type Props = {
  folder: string;
  /** Changes with the documents. */
  change: unknown;
  /** Leads to the place in a document. */
  onShow: (asked: Asked) => void;
  /** Sends a request in a new conversation right away. */
  onSend: (text: string) => Promise<unknown>;
  /** Puts a request in the message box. */
  onAsk: (text: string) => void;
  /** Tells what was done, and how to take it back. */
  onUndo: (text: string, act: () => unknown) => void;
};

const ROW = { width: 5000, height: 96, dense: 132 };

const EMPTY: Record<Part, string> = {
  listed: "Không còn câu nào chờ trả lời.",
  assumed: "Không có chỗ nào AI tự giả định.",
  answered: "Chưa có câu nào được trả lời. Khi bạn gửi AI cập nhật, câu trả lời được ghi lại ở đây.",
};

export function Questions({ folder, change, onShow, onSend, onAsk, onUndo }: Props) {
  const [found, setFound] = useState<Found | null>(null);
  const [chosen, setPart] = useState<Part | null>(null);
  const [words, setWords] = useState("");
  const [document, setDocument] = useState("");
  const [problem, setProblem] = useState("");
  const [exported, setExported] = useState("");
  const [sending, setSending] = useState(false);
  const [again, setAgain] = useState(0);
  /** Answers from a file to something that no document asks. */
  const [unasked, setUnasked] = useState<Reply[]>([]);
  answers.useChanges();
  useEffect(() => {
    let current = true;
    api.questions(folder).then(
      (found) => current && setFound(found),
      (error) => current && setProblem(String(error)),
    );
    return () => void (current = false);
  }, [folder, change, again]);
  const attempt = async (work: () => Promise<unknown>) => {
    try {
      setProblem("");
      await work();
    } catch (error) {
      setProblem(String(error));
    }
  };
  const bring = (file: string) =>
    attempt(async () => {
      const { open } = await api.questions(folder);
      const { known, unknown } = await api.readReplies(folder, file);
      const given = matched(open, known);
      setUnasked(unknown);
      if (given.length === 0) return;
      setPart(given.some(({ asked }) => !asked.remark) ? "listed" : "assumed");
      setWords("");
      setDocument("");
      const from = people(given.map(({ by }) => by));
      onUndo(`Đã điền ${given.length} câu trả lời${from && ` của ${from}`}`, giveAll(folder, given));
    });
  const hovering = useDropped(([file]) => file && void bring(file));
  if (!found) return <div className="page fit">{problem && <Problem>{problem}</Problem>}</div>;

  const { open, answered } = found;
  const names = [...new Set([...open, ...answered].flatMap(({ documents }) => documents))].sort((a, b) => a.localeCompare(b, "vi"));
  const within = ({ documents }: { documents: string[] }) => !document || documents.includes(document);
  const wanted = fold(words).split(/\s+/).filter(Boolean);
  const has = (...texts: (string | null)[]) => wanted.every((word) => texts.some((text) => text && fold(text).includes(word)));
  const here = open.filter(within);
  const [listed, assumed] = [here.filter(({ remark }) => !remark), here.filter(({ remark }) => remark)];
  const past = answered.filter(within);
  const part = chosen ?? (listed.length > 0 || assumed.length === 0 ? "listed" : "assumed");
  const shown = part === "answered" ? [] : { listed, assumed }[part].filter((one) => has(one.text, one.place, givenTo(folder, one).answer, ...one.documents));
  const told = past.filter((one) => has(one.question, one.answer, one.by, one.place, ...one.documents));
  const decided = decidedOf(folder, here);
  const empty = here.filter((one) => !givenTo(folder, one).answer.trim());
  const proposed = empty.filter((one) => !one.remark && choicesOf(one).proposed);
  const guessed = empty.filter(({ remark }) => remark);

  const send = async () => {
    setSending(true);
    await attempt(async () => {
      await onSend(decidedText(decided));
      await keepDecided(folder, decided);
      for (const { point } of decided) give(folder, point as Asked, "");
    });
    setSending(false);
  };
  const save = (some: Asked[]) =>
    attempt(async () => {
      const file = await askWhere(`Q&A – ${fileName(folder)}.xlsx`, "Excel");
      if (!file) return;
      await api.exportQuestions(folder, [...some.map((one) => posed(one, givenTo(folder, one))), ...past.map(recorded)], file);
      setExported(file);
      if (loadSettings().openAfter) await api.openFile(file);
    });
  const choose = () =>
    attempt(async () => {
      const file = await pick({ title: "Chọn file khách đã trả lời", filters: [{ name: "Excel, Word", extensions: ["xlsx", "docx"] }] });
      if (file) await bring(file);
    });
  const forget = (one: Answered) =>
    attempt(async () => {
      const again = () => setAgain((count) => count + 1);
      await api.forgetAnswer(folder, one);
      again();
      onUndo("Đã xóa một câu trả lời", () => api.keepAnswers(folder, [one]).then(again));
    });
  const item = (when: unknown, item: Item): Item[] => (when ? [item] : []);
  const files: Item[] = [
    ...item(listed.length > 0, { text: "Điểm cần xác nhận", note: `${listed.length} câu`, icon: "question", act: () => void save(listed) }),
    ...item(assumed.length > 0, {
      text: listed.length > 0 ? "Cả chỗ AI tự giả định" : "Chỗ AI tự giả định",
      note: `${listed.length + assumed.length} câu`,
      icon: "inspect",
      act: () => void save([...listed, ...assumed]),
    }),
    ...item(past.length > 0, { text: "Chỉ câu đã trả lời", note: `${past.length} câu`, icon: "history", act: () => void save([]) }),
  ];
  const more: Item[] = [
    ...item(proposed.length > 0, {
      text: "Theo mọi đề xuất",
      note: `${proposed.length} câu chưa trả lời`,
      icon: "check",
      act: () =>
        void giveAll(
          folder,
          proposed.map((asked) => ({ asked, answer: choicesOf(asked).proposed! })),
        ),
    }),
    ...item(guessed.length > 0, {
      text: "Đồng ý mọi chỗ AI giả định",
      note: `${guessed.length} chỗ chưa xem`,
      icon: "check",
      act: () =>
        void giveAll(
          folder,
          guessed.map((asked) => ({ asked, answer: AGREED })),
        ),
    }),
    ...item(decided.length > 0, {
      text: "Xóa câu trả lời chưa gửi",
      icon: "close",
      act: () =>
        onUndo(
          `Đã xóa ${decided.length} câu trả lời chưa gửi`,
          giveAll(
            folder,
            decided.map(({ point }) => ({ asked: point as Asked, answer: "" })),
          ),
        ),
    }),
  ];
  const current = [part, words, document].join("|");

  return (
    <div className="page fit">
      {hovering && <div className="drop">Thả file khách đã trả lời</div>}
      <header className="top">
        <div>
          <h1>Q&A</h1>
          <p className="muted">Điều AI chưa chắc trong mọi tài liệu. Trả lời ngay ở đây, hoặc xuất ra Excel cho khách điền rồi nhập lại.</p>
        </div>
        <div className="actions">
          {files.length > 0 && (
            <Menu label="Xuất cho khách" title="File Excel có ô để khách điền" className="" items={files}>
              <Icon name="export" /> Xuất cho khách
            </Menu>
          )}
          {names.length > 0 && (
            <button title="Kéo file vào trang này cũng được" onClick={() => void choose()}>
              <Icon name="open" /> Nhập trả lời
            </button>
          )}
          {decided.length > 0 && (
            <button className="primary" disabled={sending} onClick={() => void send()}>
              <Icon name="skill" /> Gửi AI cập nhật ({decided.length})
            </button>
          )}
          {more.length > 0 && (
            <Menu label="Trả lời nhanh" items={more}>
              <Icon name="more" />
            </Menu>
          )}
        </div>
      </header>
      {problem && <Problem onClose={() => setProblem("")}>{problem}</Problem>}
      {exported && (
        <div className="notice good">
          <div>Đã lưu {fileName(exported)}.</div>
          <button onClick={() => void attempt(() => api.openFile(exported))}>Mở file</button>
          <button onClick={() => void attempt(() => api.showFile(exported))}>Mở thư mục</button>
          <button className="icon" aria-label="Đóng thông báo" onClick={() => setExported("")}>
            <Icon name="close" />
          </button>
        </div>
      )}
      {names.length === 0 ? (
        <Nothing text="Chưa có câu hỏi nào. Khi viết tài liệu, AI ghi điều chưa chắc vào mục Điểm cần xác nhận, và Fuku gom lại ở đây." />
      ) : (
        <>
          <div className="filters">
            <Tabs
              label="Phần cần xem"
              chosen={part}
              onChoose={setPart}
              tabs={[
                { id: "listed", name: "Cần xác nhận", count: listed.length },
                { id: "assumed", name: "AI tự giả định", count: assumed.length },
                { id: "answered", name: "Đã trả lời", count: past.length },
              ]}
            />
            <input type="search" aria-label="Tìm câu hỏi" placeholder="Tìm trong câu hỏi và trả lời" value={words} onChange={(event) => setWords(event.target.value)} />
            {(names.length > 1 || document) && (
              <select aria-label="Tài liệu" value={document} onChange={(event) => setDocument(event.target.value)}>
                <option value="">Mọi tài liệu</option>
                {names.map((name) => (
                  <option key={name}>{name}</option>
                ))}
              </select>
            )}
          </div>
          {(part === "answered" ? told : shown).length === 0 ? (
            <Nothing text={words || document ? "Không có câu nào như vậy." : EMPTY[part]} />
          ) : part === "answered" ? (
            <Shelf key={current} label="Câu đã trả lời" items={told} keyOf={(one) => `${one.question}\n${one.answer}`} {...ROW}>
              {(one) => <PastRow one={one} onForget={() => void forget(one)} />}
            </Shelf>
          ) : (
            <Shelf key={current} label="Câu hỏi" items={shown} keyOf={(one) => `${one.documents[0]}\n${one.text}`} {...ROW}>
              {(one) => <OpenRow asked={one} given={givenTo(folder, one)} onAnswer={(answer) => give(folder, one, answer)} onShow={() => onShow(one)} />}
            </Shelf>
          )}
        </>
      )}
      {unasked.length > 0 && (
        <Unasked
          replies={unasked}
          onAsk={() => {
            void keepDecided(
              folder,
              unasked.map(({ question, answer, by }) => ({
                point: { text: question, place: "", options: [], proposal: null, remark: false },
                documents: [],
                answer,
                by: by ?? undefined,
              })),
            );
            onAsk(unaskedText(unasked));
          }}
          onClose={() => setUnasked([])}
        />
      )}
    </div>
  );
}

function Nothing({ text }: { text: string }) {
  return (
    <div className="nothing">
      <Icon name="question" />
      <p>{text}</p>
    </div>
  );
}

/** Where a question stands. */
const placed = (documents: string[], place: string) =>
  [documents[0], place, documents.length > 1 && `và ${documents.length - 1} tài liệu khác`].filter(Boolean).join(" · ");

type OpenRowProps = { asked: Asked; given: { answer: string; by: string | null }; onAnswer: (answer: string) => void; onShow: () => void };

function OpenRow({ asked, given: { answer, by }, onAnswer, onShow }: OpenRowProps) {
  const { text, place, documents, before, proposal } = asked;
  const { choices, proposed } = choicesOf(asked);
  return (
    <div className={answer.trim() ? "row posed done" : "row posed"}>
      <div className="ask-for">
        <p title={text}>{text}</p>
        <button className="quiet" title={`Xem trong tài liệu\n${documents.join("\n")}`} onClick={onShow}>
          <span>{placed(documents, place)}</span>
          <Icon name="forward" />
        </button>
      </div>
      <div className="reply">
        <div>
          <textarea
            aria-label={`Trả lời: ${text}`}
            placeholder={proposal ? `Đề xuất: ${proposal}` : "Câu trả lời"}
            value={answer}
            onChange={(event) => onAnswer(event.target.value)}
          />
          {choices.length > 0 && (
            <Menu
              label={`Câu trả lời có sẵn: ${text}`}
              title="Chọn câu trả lời có sẵn"
              items={choices.map((choice) => ({
                text: choice,
                note: choice === proposed ? "AI đề xuất" : undefined,
                chosen: choice === answer,
                act: () => onAnswer(choice === answer ? "" : choice),
              }))}
            >
              <Icon name="down" />
            </Menu>
          )}
        </div>
        {by ? (
          <span className="muted">{by} trả lời</span>
        ) : (
          before &&
          !answer.trim() && (
            <button className="quiet" title={`Dùng lại: ${before.answer}`} onClick={() => onAnswer(before.answer)}>
              <span>
                Lần trước{before.by && ` (${before.by})`}: {before.answer}
              </span>
            </button>
          )
        )}
      </div>
    </div>
  );
}

function PastRow({ one, onForget }: { one: Answered; onForget: () => void }) {
  const { question, answer, by, documents, place, time } = one;
  return (
    <div className="row posed">
      <div className="ask-for">
        <p title={question}>{question}</p>
        <span className="muted" title={documents.join("\n")}>
          {placed(documents, place)}
        </span>
      </div>
      <div className="reply">
        <p title={answer}>{answer}</p>
        <span className="muted">{[by, when(time)].filter(Boolean).join(" · ")}</span>
      </div>
      <Menu
        label={`Tùy chọn cho câu trả lời: ${question}`}
        title="Tùy chọn"
        items={[
          { text: "Sao chép", icon: "copy", act: () => void copy(`${question}\n→ ${answer}`) },
          { text: "Xóa khỏi danh sách", icon: "trash", act: onForget },
        ]}
      >
        <Icon name="more" />
      </Menu>
    </div>
  );
}

/** Answers in a file to something that no document asks. They may still matter. */
function Unasked({ replies, onAsk, onClose }: { replies: Reply[]; onAsk: () => void; onClose: () => void }) {
  return (
    <Dialog title={`${replies.length} câu không khớp câu nào đang mở`} onClose={onClose}>
      <p className="muted">Khách có thể trả lời thêm, hoặc tài liệu đã đổi từ khi bạn xuất file.</p>
      <ul className="unasked">
        {replies.map(({ question, answer, by }, index) => (
          <li key={index}>
            <span className="muted">{question}</span>
            <span>
              {answer} {by && <b className="tag">{by}</b>}
            </span>
          </li>
        ))}
      </ul>
      <div className="actions">
        <button className="primary" onClick={onAsk}>
          <Icon name="skill" /> Nhờ AI xử lý
        </button>
        <button className="quiet" onClick={onClose}>
          Bỏ qua
        </button>
      </div>
    </Dialog>
  );
}
