// Shows what a change would touch before anything is written. Fuku finds the places by ids and words, without the AI.
import { t } from "../i18n";
import { useEffect, useState } from "react";
import { api, type Affected, type Impact as Found, type Subject } from "../api";
import { analyseText, carryOutText, groundsText, isTicked, keyOf, partOf, partsOf, tick, type Part, type Ticked } from "../impact";
import { Shelf, Tabs } from "../shelf";
import { FileIcon, Icon, Problem, type IconName } from "../ui";
import { Naming } from "./Retest";

type Props = {
  folder: string;
  /** Changes with the documents. */
  change: unknown;
  /** A requirement that the user wants to change. */
  about: string | null;
  onBack: () => void;
  onShow: (subject: Subject) => void;
  onAsk: (text: string, skill?: string) => void;
};

type Plan = { text: string; named: string[]; words: string[]; ticked: Ticked };

const ROW = { width: 5000, height: 66 };
/** Milliseconds without a key before Fuku looks for what was typed. */
const PAUSE = 250;
const EMPTY: Plan = { text: "", named: [], words: [], ticked: {} };
/** What the user wants to change in each project, while the app is open. */
const kept = new Map<string, Plan>();

const PARTS: Record<Part, string> = {
  all: t("Tất cả"),
  requirement: t("Yêu cầu"),
  chapter: t("Chương mục"),
  picture: t("Hình vẽ"),
  slide: "Slide",
  test: "Test",
  file: "File",
};

const ICONS: Record<Affected["sort"], IconName> = {
  requirement: "trace",
  chapter: "contents",
  diagram: "diagram",
  screen: "panel",
  slide: "present",
  test: "testable",
  file: "document",
};

export function Impact({ folder, change, about, onBack, onShow, onAsk }: Props) {
  const [plan, setPlan] = useState<Plan>(() => (about ? { ...EMPTY, named: [about] } : (kept.get(folder) ?? EMPTY)));
  const [found, setFound] = useState<Found | null>(null);
  const [part, setPart] = useState<Part>("all");
  const [naming, setNaming] = useState(false);
  const [word, setWord] = useState("");
  const [problem, setProblem] = useState("");
  const { text, named, words, ticked } = plan;
  useEffect(() => void kept.set(folder, plan), [folder, plan]);
  useEffect(() => {
    let current = true;
    const timer = setTimeout(
      () =>
        api.impact(folder, text, named, words).then(
          (found) => {
            if (!current) return;
            setProblem("");
            setFound(found);
          },
          (error) => current && setProblem(String(error)),
        ),
      PAUSE,
    );
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [folder, text, named, words, change]);
  const update = (more: Partial<Plan>) => setPlan((plan) => ({ ...plan, ...more }));

  const places = found?.places ?? [];
  const chosen = places.filter((place) => isTicked(place, ticked));
  const parts = partsOf(places);
  const shownPart = parts.some(({ id }) => id === part) ? part : "all";
  const list = shownPart === "all" ? places : places.filter((place) => partOf(place) === shownPart);
  const asked = named.length + words.length > 0;
  const documents = new Set(places.filter(({ sort }) => sort !== "file").map(({ document }) => document)).size;
  const note =
    !asked || !found
      ? t("Xem một thay đổi đụng tới đâu trước khi sửa. Fuku tự dò, không cần AI.")
      : t("{0} chỗ trong {1} tài liệu. Chỗ viết bằng chữ khác thì nhờ AI phân tích.", places.length, documents);
  const suggested = (found?.suggested ?? []).filter(({ id }) => !named.includes(id));
  const phrases = (found?.phrases ?? []).filter((one) => !words.includes(one));
  const add = (phrase: string) => phrase && !words.includes(phrase) && update({ words: [...words, phrase] });
  const chip = (key: string, shown: string, onRemove: () => void) => (
    <span key={key} className="chip">
      <span>{shown}</span>
      <button className="icon" aria-label={t("Bỏ {0}", shown)} title={t("Bỏ {0}", shown)} onClick={onRemove}>
        <Icon name="close" />
      </button>
    </span>
  );
  return (
    <div className="page fit retest impact">
      <header className="top">
        <button className="icon" aria-label="Traceability" title="Traceability" onClick={onBack}>
          <Icon name="back" />
        </button>
        <div>
          <h1>{t("Ảnh hưởng của thay đổi")}</h1>
          <p className="muted" role="status">
            {note}
          </p>
        </div>
        <div className="actions">
          <button
            disabled={!asked && !text.trim()}
            title={t("AI đọc từng chỗ rồi viết tài liệu phân tích: hiện tại, sau thay đổi, rủi ro")}
            onClick={() => onAsk(analyseText(text, named, words), "change-impact")}
          >
            <Icon name="skill" /> <span>{t("Nhờ AI phân tích")}</span>
          </button>
          <button
            className="primary"
            disabled={chosen.length === 0 || !text.trim()}
            title={text.trim() ? undefined : t("Hãy viết bạn định đổi gì trước")}
            onClick={() => onAsk(carryOutText(text, chosen, found!))}
          >
            {chosen.length > 0 ? t("Nhờ AI sửa {0} chỗ", chosen.length) : t("Nhờ AI sửa")}
          </button>
        </div>
      </header>
      {problem && <Problem onClose={() => setProblem("")}>{problem}</Problem>}
      <input
        className="wanted"
        aria-label={t("Bạn định đổi gì?")}
        placeholder={t("Bạn định đổi gì? Ví dụ: cho hủy lịch trước 12 giờ thay vì 24 giờ")}
        value={text}
        autoFocus
        onChange={(event) => update({ text: event.target.value })}
      />
      <div className="filters about">
        {named.map((id) => chip(id, id, () => update({ named: named.filter((one) => one !== id) })))}
        {words.map((one) => chip(`“${one}”`, `“${one}”`, () => update({ words: words.filter((other) => other !== one) })))}
        {(found?.requirements.length ?? 0) > 0 && (
          <button onClick={() => setNaming(true)}>
            <Icon name="attach" /> {t("Yêu cầu sẽ đổi")}
          </button>
        )}
        <form
          onSubmit={(event) => {
            event.preventDefault();
            add(word.trim());
            setWord("");
          }}
        >
          <input
            aria-label={t("Tìm cả chữ")}
            placeholder={t("Tìm cả chữ, ví dụ: 24 giờ")}
            title={t("Những chữ sẽ không còn đúng sau khi đổi. Gõ rồi bấm Enter để thêm.")}
            value={word}
            onChange={(event) => setWord(event.target.value)}
          />
        </form>
        {(asked || text) && (
          <button className="icon" aria-label={t("Bắt đầu lại")} title={t("Bắt đầu lại")} onClick={() => setPlan(EMPTY)}>
            <Icon name="retry" />
          </button>
        )}
      </div>
      {asked && (suggested.length > 0 || phrases.length > 0) && (
        <div className="filters hints">
          <span className="muted">{t("Có thể cũng liên quan:")}</span>
          {phrases.map((one) => (
            <button key={one} className="chip" onClick={() => add(one)}>
              <Icon name="attach" /> <span>“{one}”</span>
            </button>
          ))}
          {suggested.slice(0, 3).map(({ id, name }) => (
            <button key={id} className="chip" title={name} onClick={() => update({ named: [...named, id] })}>
              <Icon name="attach" /> <span>{`${id} ${name}`}</span>
            </button>
          ))}
        </div>
      )}
      {!found ? null : !asked ? (
        suggested.length > 0 || phrases.length > 0 ? (
          <div className="suggested">
            <h3>{t("Thay đổi này đụng tới đâu? Chọn một hoặc nhiều mục.")}</h3>
            {suggested.map(({ id, name, document }) => (
              <button key={id} onClick={() => update({ named: [id] })}>
                <Icon name="trace" /> <span className="tag code">{id}</span> <span>{name || document}</span>
              </button>
            ))}
            {phrases.map((one) => (
              <button key={one} onClick={() => add(one)}>
                <Icon name="search" /> <span>{t("Mọi chỗ có “{0}”", one)}</span>
              </button>
            ))}
          </div>
        ) : (
          <Nothing
            text={
              text.trim()
                ? t("Fuku chưa đoán được yêu cầu nào. Hãy tự chọn, hoặc tìm theo một chữ có trong tài liệu.")
                : t("Viết thay đổi ở trên, Fuku gợi ý yêu cầu liên quan rồi tìm mọi chỗ bị đụng tới.")
            }
          />
        )
      ) : places.length === 0 ? (
        <Nothing text={t("Không có chỗ nào.")} />
      ) : (
        <>
          <div className="filters">
            <Tabs label={t("Phần cần xem")} chosen={shownPart} onChoose={setPart} tabs={parts.map(({ id, count }) => ({ id, name: PARTS[id], count }))} />
          </div>
          <Shelf key={shownPart} label={t("Chỗ bị ảnh hưởng")} items={list} keyOf={(place) => keyOf(place)} {...ROW}>
            {(place) => (
              <PlaceRow
                place={place}
                ticked={isTicked(place, ticked)}
                onTick={(on) => update({ ticked: tick(ticked, place, on) })}
                onShow={() => onShow(place.within ? { ...place, name: place.within } : place)}
              />
            )}
          </Shelf>
        </>
      )}
      {naming && found && (
        <Naming
          title={t("Yêu cầu sẽ đổi")}
          note={t("Chọn những yêu cầu mà bạn định sửa. Fuku tìm mọi chỗ nhắc tới chúng.")}
          requirements={found.requirements}
          named={named}
          onDone={(named) => {
            update({ named });
            setNaming(false);
          }}
          onClose={() => setNaming(false)}
        />
      )}
    </div>
  );
}

function Nothing({ text }: { text: string }) {
  return (
    <div className="nothing">
      <Icon name="impact" />
      <p>{text}</p>
    </div>
  );
}

function PlaceRow({ place, ticked, onTick, onShow }: { place: Affected; ticked: boolean; onTick: (on: boolean) => void; onShow: () => void }) {
  const { id, name, document, sort, near, why, quote } = place;
  const title = name || id || t("Phần đầu");
  const reasons = groundsText(why);
  return (
    <div className="row">
      {sort === "file" ? (
        <FileIcon path={document} />
      ) : (
        <input type="checkbox" aria-label={t("Sửa {0}", id || title)} checked={ticked} onChange={(event) => onTick(event.target.checked)} />
      )}
      <button className="open" title={[t("Mở {0}", document), reasons, quote].filter(Boolean).join("\n")} onClick={onShow}>
        {id ? <span className="tag code">{id}</span> : sort !== "file" && <Icon name={ICONS[sort]} />}
        <span>
          <strong>{title}</strong>
          <span className="muted">{[reasons, quote].filter(Boolean).join(" · ")}</span>
        </span>
      </button>
      {!near && (
        <span className="tag" title={t("Chỉ liên quan qua một yêu cầu khác, thường không phải sửa")}>
          {t("Gián tiếp")}
        </span>
      )}
      <span className="muted where" title={sort === "file" ? t("File của dự án, Fuku chỉ đọc chứ không sửa") : document}>
        {sort === "file" ? t("Fuku không sửa") : document}
      </span>
    </div>
  );
}
