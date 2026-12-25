// What the agent has changed in its last answer, until the user has seen it.
import { useEffect, useMemo, useState } from "react";
import { api, type Document } from "../api";
import { compare, type Comparison } from "../changes";
import type { Edits } from "../marks";
import { loadSettings } from "../settings";
import { Icon } from "../ui";
import { placeOf, unseen } from "../unfinished";

type Found = { document: Document; comparison: Comparison };
export type Edited = { units: number; edits: Edits; onSeen: () => void };

/** Only knows the changes that the agent has made since Fuku was started. */
export function useEdited(folder: string, document: Document | null): Edited | null {
  const [found, setFound] = useState<Found | null>(null);
  const [seen, setSeen] = useState<Document | null>(null);
  const place = document && placeOf(folder, document.name);
  const wanted =
    document && place && document !== seen && document.version > 1 && document.version === document.latest && document.origin?.by === "agent" && unseen.has(place);
  useEffect(() => {
    if (!document || !wanted || !loadSettings().showEdits) return;
    let current = true;
    api.document(folder, document.name, document.version - 1).then(
      (before) => current && setFound({ document, comparison: compare(before.text, document.text, document.name.endsWith(".pdf")) }),
      // It is only a hint.
      () => undefined,
    );
    return () => void (current = false);
  }, [folder, document, wanted]);
  return useMemo(() => {
    // The next text may be on the screen before its changes are known.
    if (!found || !wanted || !place || found.document !== document || found.comparison.units === 0) return null;
    const { units, places } = found.comparison;
    return {
      units,
      edits: { places, text: document.text, latex: document.name.endsWith(".pdf") },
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
  const go = (by: 1 | -1) => {
    const next = at === null ? (by > 0 ? 0 : units - 1) : (at + by + units) % units;
    setAt(next);
    onGo(next);
  };
  return (
    <div className="notice asks edits" role="status">
      <Icon name="edit" />
      <div>{at === null ? `AI vừa sửa ${units} chỗ` : `Chỗ sửa ${at + 1}/${units}`}</div>
      <span className="arrows">
        <button className="icon" aria-label="Chỗ sửa trước" title="Chỗ sửa trước" onClick={() => go(-1)}>
          <Icon name="up" />
        </button>
        <button className="icon" aria-label="Chỗ sửa sau" title="Chỗ sửa sau" onClick={() => go(1)}>
          <Icon name="down" />
        </button>
      </span>
      <button title="Xem trước và sau khi sửa, bỏ chỗ không ưng" onClick={onOpen}>
        So sánh
      </button>
      <button className="icon" aria-label="Đã xem các chỗ sửa" title="Đã xem" onClick={onClose}>
        <Icon name="close" />
      </button>
    </div>
  );
}
