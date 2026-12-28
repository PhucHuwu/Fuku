// One short row for all there is to say about a document, so that the document itself keeps the room.
import { t } from "./i18n";
import { createContext, useContext, useEffect, useMemo, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { Icon } from "./ui";

type Row = { box: HTMLElement | null; open: string | null; setOpen: (name: string | null) => void };

const Strip = createContext<Row | null>(null);

/** Whether notes have a row to go to. Without one, what they say has to stand on the page. */
export const useStrip = () => useContext(Strip) !== null;

/** Shows the row above what it holds. Each `Note` in it goes there, wherever it is. */
export function WithNotes({ children }: { children: ReactNode }) {
  const [box, setBox] = useState<HTMLElement | null>(null);
  const [open, setOpen] = useState<string | null>(null);
  useEffect(() => {
    if (!box || !open) return;
    const press = ({ target }: Event) => {
      // What was pressed may be gone from the page by now.
      if (target instanceof Node && target.isConnected && !box.contains(target)) setOpen(null);
    };
    document.addEventListener("pointerdown", press);
    return () => document.removeEventListener("pointerdown", press);
  }, [box, open]);
  const row = useMemo(() => ({ box, open, setOpen }), [box, open]);
  return (
    <Strip value={row}>
      <div className="strip" role="group" aria-label={t("Lưu ý về tài liệu")} ref={setBox} />
      {children}
    </Strip>
  );
}

/** The order in the row. What is wrong comes first. */
const ORDER = ["problem", "saved", "old", "proposal", "edits", "points", "stale", "outdated", "comments", "pages", "hints", "sources"] as const;

type Props = {
  name: (typeof ORDER)[number];
  icon: Parameters<typeof Icon>[0]["name"];
  tone?: "good" | "to-answer" | "warn" | "bad";
  /** A few words. */
  label: string;
  /** Stands for the label when there are many notes and little room. */
  brief?: string | number;
  /** The whole sentence. */
  title: string;
  /** What a click does, when there is nothing to open. */
  act?: () => void;
  /** Whether it is open when it comes. */
  start?: boolean;
  beside?: ReactNode;
  close?: { label: string; act: () => void };
  /** What a click opens above the document. */
  children?: ReactNode;
};

export function Note({ name, icon, tone, label, brief, title, act, start = false, beside, close, children }: Props) {
  const { box, open, setOpen } = useContext(Strip)!;
  useEffect(() => {
    if (start) setOpen(name);
  }, [start, name, setOpen]);
  if (!box) return null;
  const shown = !act && open === name;
  return createPortal(
    <div
      className={`strip-note ${tone ?? ""}`}
      data-note={name}
      style={{ order: ORDER.indexOf(name) }}
      onKeyDown={(event) => {
        if (event.key !== "Escape" || event.defaultPrevented || !shown) return;
        event.preventDefault();
        setOpen(null);
      }}
    >
      <button className="quiet" title={title} aria-expanded={act ? undefined : shown} onClick={act ?? (() => setOpen(shown ? null : name))}>
        <Icon name={icon} />
        <span role="status" data-brief={brief}>
          {label}
        </span>
      </button>
      {beside}
      {close && (
        <button className="icon" aria-label={close.label} title={close.label} onClick={close.act}>
          <Icon name="close" />
        </button>
      )}
      {shown && (
        <div className="strip-panel" role="group" aria-label={title}>
          {children}
        </div>
      )}
    </div>,
    box,
  );
}
