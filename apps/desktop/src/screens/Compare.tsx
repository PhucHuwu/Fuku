// What is different between two versions of a document, shown in the document itself.
import { t } from "../i18n";
import { useEffect, useMemo, useRef, useState } from "react";
import { api, type Document, type Told } from "../api";
import { compare } from "../changes";
import { countingOf } from "../doc/numbers";
import { languageOf, toldText } from "../doc/text";
import { DocumentText } from "../doc/View";
import { Icon, Problem } from "../ui";

/** Leads from one place that is different to the next one. */
export function Arrows({ at, count, onGo }: { at: number | null; count: number; onGo: (at: number) => void }) {
  const go = (by: 1 | -1) => onGo(at === null ? (by > 0 ? 0 : count - 1) : (at + by + count) % count);
  return (
    <span className="arrows">
      <button className="icon" aria-label={t("Chỗ sửa trước")} title={t("Chỗ sửa trước")} onClick={() => go(-1)}>
        <Icon name="up" />
      </button>
      <button className="icon" aria-label={t("Chỗ sửa sau")} title={t("Chỗ sửa sau")} onClick={() => go(1)}>
        <Icon name="down" />
      </button>
    </span>
  );
}

type Props = {
  folder: string;
  document: Document;
  /** Compares this version with the newest one, instead of the version in sight with the one before. */
  since: number | null;
  /** Saves what is left when some of the changes are taken back. */
  onSave: (text: string, version: number) => void;
  onClose: () => void;
};

const NOTHING: ReadonlySet<number> = new Set();

export function Compare({ folder, document, since, onSave, onClose }: Props) {
  const { name, latest } = document;
  const proposed = document.proposal === document.version;
  const [from, setFrom] = useState(since ?? Math.max(1, document.version - 1));
  const [to, setTo] = useState(since ? latest : Math.max(2, document.version));
  const [texts, setTexts] = useState<[string, string] | null>(null);
  const [problem, setProblem] = useState("");
  const [whole, setWhole] = useState(false);
  /** Where the user has gone with the arrows. */
  const [at, setAt] = useState<number | null>(null);
  /** What the user does not want, by its number. Only the newest version can be changed. */
  const [dropped, setDropped] = useState(NOTHING);
  const body = useRef<HTMLDivElement>(null);
  useEffect(() => {
    let current = true;
    Promise.all([from, to].map((version) => api.document(folder, name, version))).then(
      ([before, after]) => {
        if (!current) return;
        setTexts([before!.text, after!.text]);
        setDropped(NOTHING);
        setAt(null);
      },
      (error) => current && setProblem(String(error)),
    );
    return () => void (current = false);
  }, [folder, name, from, to]);
  const comparison = useMemo(() => texts && compare(...texts, languageOf(name)), [texts, name]);
  useEffect(() => {
    const place = at === null ? null : body.current!.querySelector(`[data-unit="${at}"]`);
    // A row can be longer than what is in sight.
    (place?.matches("tr") ? (place.querySelector("ins, del") ?? place) : place)?.scrollIntoView({ block: "center" });
  }, [at]);
  const units = comparison?.units ?? 0;
  const open = to === latest && from < to && units > 0;
  const turn = (unit: number) => setDropped((dropped) => new Set(dropped.has(unit) ? [...dropped].filter((one) => one !== unit) : [...dropped, unit]));
  const versions = (label: string, value: number, change: (version: number) => void) => (
    <select aria-label={label} value={value} onChange={(event) => change(Number(event.target.value))}>
      {Array.from({ length: latest }, (_, index) => (
        <option key={index} value={index + 1}>
          {t("Bản {0}", index + 1)}
        </option>
      ))}
    </select>
  );
  return (
    <>
      <div className="band">
        <span className="pair">
          {versions(t("Bản trước khi sửa"), from, setFrom)} <Icon name="forward" /> {versions(t("Bản sau khi sửa"), to, setTo)}
        </span>
        <button onClick={onClose}>{t("Xong")}</button>
      </div>
      {units > 0 && (
        <div className="band places">
          <strong>{at === null ? t("{0} chỗ khác nhau", units) : t("Chỗ sửa {0}/{1}", at + 1, units)}</strong>
          <Arrows at={at} count={units} onGo={setAt} />
          <label className="check">
            <input type="checkbox" checked={whole} onChange={(event) => setWhole(event.target.checked)} /> {t("Hiện cả tài liệu")}
          </label>
        </div>
      )}
      {open && dropped.size > 0 && (
        <div className="band">
          <span>{t("Đang bỏ {0}/{1} chỗ", dropped.size, units)}</span>
          <button onClick={() => setDropped(NOTHING)}>{t("Giữ lại hết")}</button>
          <button className="primary" onClick={() => onSave(comparison!.without(dropped), latest)}>
            {proposed ? t("Đồng ý phần còn lại") : t("Lưu bản mới")}
          </button>
        </div>
      )}
      {problem && <Problem>{problem}</Problem>}
      <div className="body compared" ref={body}>
        {comparison && units === 0 && (
          <p className="muted">{comparison.same ? t("Hai bản giống nhau.") : t("Nội dung hai bản giống nhau, chỉ khác cách viết bên trong.")}</p>
        )}
        {open && <p className="muted">{t("Không ưng chỗ nào thì bấm Bỏ, chỗ đó về như bản trước.")}</p>}
        {comparison && units > 0 && (
          <div className={name.endsWith(".xlsx") ? "paper tabular" : "paper"}>
            <DocumentText
              key={`${from} ${to}`}
              doc={comparison.doc}
              counting={countingOf(name)}
              whole={whole}
              here={at}
              dropped={dropped}
              onTurn={open ? turn : undefined}
            />
          </div>
        )}
      </div>
    </>
  );
}

/** What is different in what a document says about something, for reading only. */
export function Difference({ before, now }: { before: Told | null; now: Told | null }) {
  const { doc } = useMemo(() => compare(before ? toldText(before) : "", now ? toldText(now) : "", "lines"), [before, now]);
  return (
    <div className="compared">
      <DocumentText doc={doc} />
    </div>
  );
}
