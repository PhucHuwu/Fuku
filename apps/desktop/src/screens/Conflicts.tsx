// Places of the project that disagree, with the quotes next to each other. The user says what is right.
import { t } from "../i18n";
import { useEffect, useState } from "react";
import { api, type Conflict, type Stand } from "../api";
import { decide, decisionOn, followed, keepSettled, pairOf, settledOf, settledText, toldText } from "../conflicts";
import { fileName, fold, when } from "../logic";
import { Shelf, Tabs } from "../shelf";
import { copy, Dialog, FileIcon, Icon, Menu, Problem } from "../ui";
import { answers } from "../unfinished";
import type { Shown } from "./Preview";

type Props = {
  folder: string;
  /** Changes with the documents. */
  change: unknown;
  /** Leads to a place in a document or a file. */
  onShow: (shown: Shown) => void;
  /** Sends a request in a new conversation right away. */
  onSend: (text: string) => Promise<unknown>;
  /** Puts a request in the message box, with a skill. */
  onAsk: (text: string, skill: string) => void;
  /** Tells what was done, and how to take it back. */
  onUndo: (text: string, act: () => unknown) => void;
};

const ROW = { width: 5000, height: 190, dense: 192 };

const EMPTY: Record<Stand, string> = {
  open: t("Không còn chỗ nào chờ bạn chốt."),
  settled: t("Chưa có chỗ nào được chốt."),
  dismissed: t("Chưa có chỗ nào bị bỏ qua."),
};

export function Conflicts({ folder, change, onShow, onSend, onAsk, onUndo }: Props) {
  const [all, setAll] = useState<Conflict[] | null>(null);
  const [part, setPart] = useState<Stand>("open");
  const [words, setWords] = useState("");
  const [opened, setOpened] = useState<number | null>(null);
  const [problem, setProblem] = useState("");
  const [sending, setSending] = useState(false);
  const [again, setAgain] = useState(0);
  answers.useChanges();
  useEffect(() => {
    let current = true;
    const load = () =>
      void api.conflicts(folder).then(
        (all) => current && setAll(all),
        (error) => current && setProblem(String(error)),
      );
    load();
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
  if (!all) return <div className="page fit">{problem && <Problem>{problem}</Problem>}</div>;

  const parts = Object.groupBy(all, ({ stand }) => stand);
  const { open = [] } = parts;
  const wanted = fold(words).split(/\s+/).filter(Boolean);
  const has = ({ about, effect, sides }: Conflict) => {
    const text = fold([about, effect, ...sides.flatMap(({ source, quote, says }) => [source, quote, says])].join(" "));
    return wanted.every((word) => text.includes(word));
  };
  const shown = (parts[part] ?? []).filter(has);
  const settled = settledOf(folder, open);
  const whole = all.find(({ id }) => id === opened);
  const reload = () => setAgain((count) => count + 1);

  const find = () => onAsk(t("Tìm chỗ mâu thuẫn giữa các file và tài liệu của dự án"), "find-contradictions");
  const send = async () => {
    setSending(true);
    await attempt(async () => {
      await onSend(settledText(settled));
      await keepSettled(folder, settled);
    });
    setSending(false);
  };
  const move = (one: Conflict, stand: Stand, text: string) =>
    attempt(async () => {
      const put = ({ id, decision }: Conflict, stand: Stand) => api.settleConflicts(folder, [{ id, stand, decision }]).then(reload);
      await put(one, stand);
      onUndo(text, () => put(one, one.stand));
    });
  const lead = ({ sides, spots }: Conflict, at: number) => {
    const { source, quote } = sides[at]!;
    const spot = spots[at];
    setOpened(null);
    if (spot?.document) onShow({ kind: "document", name: source, version: null, point: { place: "", text: quote } });
    else onShow({ kind: "file", path: source, first: spot?.range?.[0], last: spot?.range?.[1] });
  };
  const choose = (one: Conflict, decision: string) => decide(folder, one, decision === decisionOn(folder, one) ? "" : decision);
  const details = (one: Conflict, shown: number[]) => ({
    one,
    shown,
    decision: one.stand === "open" ? decisionOn(folder, one) : one.decision,
    onLead: (at: number) => lead(one, at),
    onChoose: (decision: string) => choose(one, decision),
  });

  return (
    <div className="page fit">
      <header className="top">
        <div>
          <h1>{t("Mâu thuẫn")}</h1>
          <p className="muted">{t("Những chỗ các file và tài liệu nói khác nhau. AI tìm, Fuku kiểm câu trích có thật, bạn chốt bên nào đúng.")}</p>
        </div>
        {all.length > 0 && (
          <div className="actions">
            <button onClick={find}>
              <Icon name="search" /> {t("Tìm thêm")}
            </button>
            {settled.length > 0 && (
              <button className="primary" disabled={sending} onClick={() => void send()}>
                <Icon name="skill" /> {t("Gửi AI cập nhật ({0})", settled.length)}
              </button>
            )}
          </div>
        )}
      </header>
      {problem && <Problem onClose={() => setProblem("")}>{problem}</Problem>}
      {all.length === 0 ? (
        <div className="nothing">
          <Icon name="conflict" />
          <p>{t("Chưa tìm lần nào, hoặc chưa thấy chỗ nào nói khác nhau.")}</p>
          <button className="primary" onClick={find}>
            <Icon name="skill" /> {t("Nhờ AI tìm")}
          </button>
        </div>
      ) : (
        <>
          <div className="filters">
            <Tabs
              label={t("Phần cần xem")}
              chosen={part}
              onChoose={setPart}
              tabs={[
                { id: "open", name: t("Cần chốt"), count: open.length },
                { id: "settled", name: t("Đã chốt"), count: parts.settled?.length ?? 0 },
                { id: "dismissed", name: t("Bỏ qua"), count: parts.dismissed?.length ?? 0 },
              ]}
            />
            <input
              type="search"
              aria-label={t("Tìm chỗ mâu thuẫn")}
              placeholder={t("Tìm trong nội dung và tên nguồn")}
              value={words}
              onChange={(event) => setWords(event.target.value)}
            />
          </div>
          {shown.length === 0 ? (
            <div className="nothing">
              <Icon name="conflict" />
              <p>{words ? t("Không có chỗ nào như vậy.") : EMPTY[part]}</p>
            </div>
          ) : (
            <Shelf key={`${part}|${words}`} label={t("Chỗ mâu thuẫn")} items={shown} keyOf={({ id }) => String(id)} {...ROW}>
              {(one) => (
                <div className={decisionOn(folder, one).trim() ? "row conflict done" : "row conflict"}>
                  <header>
                    <button className="quiet" title={one.effect || one.about} onClick={() => setOpened(one.id)}>
                      <strong>{one.about}</strong>
                    </button>
                    <Marks one={one} />
                    {one.sides.length > 2 && (
                      <button className="quiet" onClick={() => setOpened(one.id)}>
                        {t("Xem cả {0} nguồn", one.sides.length)}
                      </button>
                    )}
                    <Menu
                      label={t("Tùy chọn cho {0}", one.about)}
                      title={t("Tùy chọn")}
                      items={[
                        { text: t("Xem đầy đủ"), icon: "expand", act: () => setOpened(one.id) },
                        { text: t("Sao chép"), icon: "copy", act: () => void copy(toldText(one)) },
                        one.stand === "open"
                          ? { text: t("Không phải mâu thuẫn"), icon: "close", act: () => void move(one, "dismissed", t("Đã bỏ qua “{0}”", one.about)) }
                          : { text: t("Xem xét lại"), icon: "undo", act: () => void move(one, "open", t("Đã đưa “{0}” về phần cần chốt", one.about)) },
                      ]}
                    >
                      <Icon name="more" />
                    </Menu>
                  </header>
                  <Sides {...details(one, pairOf(one.sides))} />
                  <Decision {...details(one, [])} />
                </div>
              )}
            </Shelf>
          )}
        </>
      )}
      {whole && (
        <Dialog title={whole.about} onClose={() => setOpened(null)}>
          <div className="conflict full">
            <Marks one={whole} />
            {whole.effect && <p>{whole.effect}</p>}
            <Sides {...details(whole, [...whole.sides.keys()])} />
            {whole.proposal && <p className="muted">{t("AI đề xuất: {0}", whole.proposal)}</p>}
            <Decision {...details(whole, [])} told />
          </div>
        </Dialog>
      )}
    </div>
  );
}

function Marks({ one: { serious, spots, stand } }: { one: Conflict }) {
  const changed = stand === "open" && spots.includes(null);
  if (!serious && !changed) return null;
  return (
    <span className="marks">
      {serious && (
        <span className="tag warn" title={t("Nên chốt trước")}>
          {t("Quan trọng")}
        </span>
      )}
      {changed && (
        <span className="tag" title={t("Một nguồn không còn câu này. Có thể mâu thuẫn đã hết, hãy xem lại.")}>
          {t("Nguồn đã đổi")}
        </span>
      )}
    </span>
  );
}

type DetailProps = {
  one: Conflict;
  /** The numbers of the sides to show. */
  shown: number[];
  decision: string;
  onLead: (at: number) => void;
  onChoose: (decision: string) => void;
};

function Sides({ one: { about, sides, spots, stand }, shown, decision, onLead, onChoose }: DetailProps) {
  return (
    <div className="sides">
      {shown.map((at) => {
        const side = sides[at]!;
        const { source, quote, says } = side;
        const spot = spots[at];
        const chosen = decision === followed(side);
        return (
          <section key={at} className={chosen ? "chosen" : undefined}>
            <button className="quiet" title={spot ? t("Mở {0}", source) : t("Câu này không còn trong {0}", source)} onClick={() => onLead(at)}>
              <FileIcon path={source} />
              <span>
                {fileName(source)}
                {spot?.place && <small> · {spot.place}</small>}
              </span>
            </button>
            <strong title={says}>{says}</strong>
            <q className={spot ? undefined : "lost"} title={quote}>
              {quote}
            </q>
            {stand === "open" && (
              <button className="right" aria-pressed={chosen} aria-label={t("{0}: theo {1}", about, fileName(source))} onClick={() => onChoose(followed(side))}>
                {chosen && <Icon name="check" />} {t("Bên này đúng")}
              </button>
            )}
          </section>
        );
      })}
    </div>
  );
}

/** `told` when the proposal can be read above. */
function Decision({ one, decision, onChoose, told }: DetailProps & { told?: boolean }) {
  const { about, proposal, stand, time } = one;
  if (stand === "dismissed") return null;
  if (stand === "settled")
    return (
      <p className="decided" title={decision}>
        <Icon name="check" /> {t("Đã chốt: {0}", decision)} <span className="muted">· {when(time)}</span>
      </p>
    );
  return (
    <input
      type="text"
      aria-label={t("Chốt: {0}", about)}
      title={proposal && t("AI đề xuất: {0}", proposal)}
      placeholder={proposal && !told ? t("AI đề xuất: {0}", proposal) : t("Hoặc tự ghi điều đúng")}
      value={decision}
      onChange={(event) => onChoose(event.target.value)}
    />
  );
}
