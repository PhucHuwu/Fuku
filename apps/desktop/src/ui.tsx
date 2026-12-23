import { Component, memo, useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import Markdown, { defaultUrlTransform, type Components } from "react-markdown";
import remarkGfm from "remark-gfm";
import { citationOf, documentMarks, fileName, type Citation } from "./logic";

export function Problem({ children, onClose }: { children: ReactNode; onClose?: () => void }) {
  const box = useRef<HTMLDivElement>(null);
  // Without the braces, React would take what the browser returns for a function that cleans up.
  useEffect(() => {
    box.current?.scrollIntoView({ block: "nearest" });
  }, [children]);
  return (
    <div className="notice problem" role="alert" ref={box}>
      <div>{children}</div>
      {onClose && (
        <button className="quiet" onClick={onClose}>
          Đóng
        </button>
      )}
    </div>
  );
}

/** Shown instead of an empty window when a screen has a bug. */
export class Safe extends Component<{ children: ReactNode }, { error: unknown }> {
  state = { error: null };
  static getDerivedStateFromError(error: unknown) {
    return { error };
  }
  render() {
    if (this.state.error === null) return this.props.children;
    return (
      <main className="page narrow">
        <Problem>Fuku gặp lỗi khi hiện trang này. Tài liệu và cuộc trò chuyện của bạn vẫn còn. {String(this.state.error)}</Problem>
        <div className="actions">
          <button className="primary" onClick={() => location.reload()}>
            Mở lại
          </button>
        </div>
      </main>
    );
  }
}

export function Spinner() {
  return <span className="spinner" aria-hidden />;
}

/** Asks once more before something is deleted. */
export function Delete({ label, onDelete }: { label: string; onDelete: () => void }) {
  const [asked, setAsked] = useState(false);
  if (asked) {
    return (
      <button className="danger" autoFocus onBlur={() => setAsked(false)} onClick={onDelete}>
        Xóa hẳn?
      </button>
    );
  }
  return (
    <button className="icon" aria-label={label} title={label} onClick={() => setAsked(true)}>
      <Icon name="trash" />
    </button>
  );
}

const ICONS = {
  plus: "M12 5v14M5 12h14",
  chat: "M4 5h16v11H9l-5 4z",
  document: "M6 3h8l4 4v14H6zM14 3v4h4M9 12h6M9 16h6",
  skill: "M12 3l2.6 5.6 6 .7-4.4 4.2 1.1 6L12 16.6 6.7 19.500l1.1-6L3.4 9.300l6-.7z",
  folder: "M3 6h6l2 2h10v11H3z",
  plug: "M9 3v5M15 3v5M6 8h12v3a6 6 0 0 1-12 0zM12 17v4",
  trash: "M5 7h14M10 7V4h4v3M7 7l1 13h8l1-13",
  attach: "M19 11l-7.5 7.500a4.5 4.5 0 0 1-6.4-6.400L13 4.300a3 3 0 0 1 4.2 4.200l-7.7 7.700a1.5 1.5 0 0 1-2.1-2.100L14 7.5",
  send: "M12 19V5M6 11l6-6 6 6",
  stop: "M7 7h10v10H7z",
  close: "M6 6l12 12M18 6L6 18",
  back: "M15 5l-7 7 7 7",
  forward: "M9 5l7 7-7 7",
};

export function Icon({ name }: { name: keyof typeof ICONS }) {
  return (
    <svg className="glyph" viewBox="0 0 24 24" fill={name === "stop" ? "currentColor" : "none"} aria-hidden>
      <path d={ICONS[name]} stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}

type Cite = (citation: Citation) => void;

/** Text of the agent. Links do not lead out of the app, and pictures are not loaded, as both could give away content. */
export function Rich({ text, onCite }: { text: string; onCite: Cite }) {
  const latest = useRef(onCite);
  latest.current = onCite;
  const cite = useCallback<Cite>((citation) => latest.current(citation), []);
  return <Text text={text} onCite={cite} />;
}

const PLUGINS = [remarkGfm, documentMarks];

/** Drawn again only when the text changes. Otherwise text that the user has selected would be lost. */
const Text = memo(function Text({ text, onCite }: { text: string; onCite: Cite }) {
  const components = useMemo(
    (): Components => ({
      a: ({ href, children }) => {
        const citation = citationOf(href);
        if (!citation) return <span title={href}>{children}</span>;
        const range = citation.last > citation.first ? `${citation.first}–${citation.last}` : citation.first;
        return (
          <button className="cite" title={`Xem nguồn: ${citation.path}`} onClick={() => onCite(citation)}>
            {fileName(citation.path)} · {range}
          </button>
        );
      },
      img: ({ alt }) => <span>{alt}</span>,
      table: ({ children }) => (
        <div className="scroll">
          <table>{children}</table>
        </div>
      ),
    }),
    [onCite],
  );
  return (
    <Markdown remarkPlugins={PLUGINS} urlTransform={(url) => (citationOf(url) ? url : defaultUrlTransform(url))} components={components}>
      {text}
    </Markdown>
  );
});
