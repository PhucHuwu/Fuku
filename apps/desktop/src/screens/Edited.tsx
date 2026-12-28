// What the agent has changed in its last answer, until the user has seen it.
import { t } from "../i18n";
import { useEffect, useMemo, useState } from "react";
import { api, type Document } from "../api";
import { compare, type Comparison } from "../changes";
import { languageOf } from "../doc/text";
import type { Edits } from "../marks";
import { loadSettings } from "../settings";
import { Note } from "../strip";
import { Icon } from "../ui";
import { placeOf, unseen } from "../unfinished";
import { Arrows } from "./Compare";

type Found = { document: Document; comparison: Comparison };
export type Edited = { units: number; edits: Edits; onSeen: () => void };

/** Only knows the changes that the agent has made since Fuku was started. */
export function useEdited(folder: string, document: Document | null): Edited | null {
  const [found, setFound] = useState<Found | null>(null);
  const [seen, setSeen] = useState<Document | null>(null);
  const place = document && placeOf(folder, document.name);
  const proposed = document !== null && document.proposal === document.version;
  const wanted =
    document &&
    place &&
    document.version > 1 &&
    (proposed || (document !== seen && document.version === document.latest && document.origin?.by === "agent" && unseen.has(place)));
  useEffect(() => {
    if (!document || !wanted || !(proposed || loadSettings().showEdits)) return;
    let current = true;
    api.document(folder, document.name, document.version - 1).then(
      (before) => current && setFound({ document, comparison: compare(before.text, document.text, languageOf(document.name)) }),
      // It is only a hint.
      () => undefined,
    );
    return () => void (current = false);
  }, [folder, document, wanted, proposed]);
  return useMemo(() => {
    // The next text may be on the screen before its changes are known.
    if (!found || !wanted || !place || found.document !== document || found.comparison.units === 0) return null;
    const { units, places } = found.comparison;
    return {
      units,
      edits: { places, latex: languageOf(document.name) === "latex" },
      onSeen: () => {
        unseen.delete(place);
        setSeen(document);
      },
    };
  }, [found, wanted, place, document]);
}

type Props = {
  units: number;
  /** Leads to one of the changes. */
  onGo: (unit: number) => void;
  onOpen: () => void;
  onClose: () => void;
};

/** Tells what the agent has changed, and leads from one place to the next. */
export function EditedNotice({ units, onGo, onOpen, onClose }: Props) {
  const [at, setAt] = useState<number | null>(null);
  const go = (next: number) => {
    setAt(next);
    onGo(next);
  };
  return (
    <Note
      name="edits"
      icon="edit"
      tone="good"
      label={at === null ? t("{0} chỗ sửa", units) : t("Chỗ sửa {0}/{1}", at + 1, units)}
      brief={at === null ? units : `${at + 1}/${units}`}
      title={`${t("AI vừa sửa {0} chỗ", units)}\n${t("Xem trước và sau khi sửa, bỏ chỗ không ưng")}`}
      act={onOpen}
      beside={<Arrows at={at} count={units} onGo={go} />}
      close={{ label: t("Đã xem các chỗ sửa"), act: onClose }}
    />
  );
}

type ProposedProps = {
  /** Nothing when there is nothing to compare with. */
  units: number | null;
  first: boolean;
  onGo: (unit: number) => void;
  onOpen: () => void;
  onDecide: (accepted: boolean) => void;
};

/** Asks the user about what the agent proposes, while they look at it. */
export function ProposedNotice({ units, first, onGo, onOpen, onDecide }: ProposedProps) {
  const [at, setAt] = useState<number | null>(null);
  const go = (next: number) => {
    setAt(next);
    onGo(next);
  };
  const said = first ? t("AI đề xuất viết tài liệu này") : units === null ? t("AI đề xuất sửa tài liệu này") : t("AI đề xuất sửa {0} chỗ", units);
  return (
    <div className="notice asks proposed" role="status">
      <Icon name="ask" />
      <div>{at === null || units === null ? said : t("Chỗ sửa {0}/{1}", at + 1, units)}</div>
      {units !== null && <Arrows at={at} count={units} onGo={go} />}
      <span className="choices">
        {!first && (
          <button title={`${t("Chọn từng chỗ")}\n${t("Xem trước và sau khi sửa, bỏ chỗ không ưng")}`} onClick={onOpen}>
            <Icon name="compare" /> <span>{t("Chọn từng chỗ")}</span>
          </button>
        )}
        <button onClick={() => onDecide(false)}>{t("Từ chối")}</button>
        <button className="primary" onClick={() => onDecide(true)}>
          {t("Đồng ý")}
        </button>
      </span>
    </div>
  );
}
