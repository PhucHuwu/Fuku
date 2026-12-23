import { Component, isValidElement, memo, useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import Markdown, { defaultUrlTransform, type Components } from "react-markdown";
import remarkGfm from "remark-gfm";
import {
  ArrowUp,
  Award,
  AtSign,
  BookOpen,
  Bug,
  ChartNoAxesColumn,
  Check,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  ClipboardList,
  Copy,
  CopyPlus,
  Ellipsis,
  File,
  FileCode,
  FileSearch,
  FileSpreadsheet,
  FileText,
  Files,
  Folder,
  FolderOpen,
  Image,
  GitCompare,
  ListChecks,
  type LucideIcon,
  MessageCircleQuestionMark,
  MessageSquare,
  Minus,
  NotebookPen,
  Pencil,
  Pin,
  PinOff,
  PanelLeft,
  PanelRight,
  PenLine,
  PersonStanding,
  Plus,
  RotateCcw,
  Search,
  SearchCheck,
  Settings,
  Sparkles,
  Square,
  SquarePen,
  TableOfContents,
  Trash2,
  TriangleAlert,
  Users,
  WandSparkles,
  Waypoints,
  Workflow,
  X,
} from "lucide-react";
import { Diagram } from "./Diagram";
import { citationOf, documentMarks, fileName, type Citation } from "./logic";

export function Problem({ children, onClose }: { children: ReactNode; onClose?: () => void }) {
  const box = useRef<HTMLDivElement>(null);
  // Without the braces, React would take what the browser returns for a function that cleans up.
  useEffect(() => {
    box.current?.scrollIntoView({ block: "nearest" });
  }, [children]);
  return (
    <div className="notice problem" role="alert" ref={box}>
      <Icon name="warning" />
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
  attach: Plus,
  back: ChevronLeft,
  chat: SquarePen,
  check: Check,
  close: X,
  code: FileCode,
  compare: GitCompare,
  contents: TableOfContents,
  copy: Copy,
  duplicate: CopyPlus,
  edit: Pencil,
  inspect: ListChecks,
  mention: AtSign,
  more: Ellipsis,
  notes: NotebookPen,
  pin: Pin,
  retry: RotateCcw,
  settings: Settings,
  unpin: PinOff,
  document: Files,
  down: ChevronDown,
  folder: Folder,
  picture: Image,
  forward: ChevronRight,
  open: FolderOpen,
  panel: PanelLeft,
  preview: PanelRight,
  professional: Award,
  read: FileSearch,
  search: Search,
  send: ArrowUp,
  skill: Sparkles,
  smaller: Minus,
  stop: Square,
  talk: MessageSquare,
  trash: Trash2,
  warning: TriangleAlert,
  word: FileText,
  write: PenLine,
};

export type IconName = keyof typeof ICONS;

export function Icon({ name }: { name: IconName }) {
  const Glyph = ICONS[name];
  return <Glyph className="glyph" strokeWidth={1.75} fill={name === "stop" ? "currentColor" : "none"} aria-hidden />;
}

const SKILL_ICONS: Record<string, LucideIcon> = {
  srs: FileText,
  "use-case-diagram": PersonStanding,
  "user-stories": Users,
  "clarify-requirements": MessageCircleQuestionMark,
  "process-description": Workflow,
  "change-impact": GitCompare,
  "code-to-spec": FileCode,
  "review-requirements": SearchCheck,
  "test-plan": ClipboardList,
  "test-cases": ListChecks,
  traceability: Waypoints,
  "bug-report": Bug,
  "test-report": ChartNoAxesColumn,
  "meeting-minutes": NotebookPen,
  "user-guide": BookOpen,
  "learn-sample": WandSparkles,
};

export function SkillIcon({ id }: { id: string }) {
  const Glyph = SKILL_ICONS[id] ?? Sparkles;
  return (
    <span className="tile">
      <Glyph className="glyph" strokeWidth={1.75} aria-hidden />
    </span>
  );
}

const CODE = /\.(c|cpp|cs|css|go|html?|java|jsx?|json|kt|php|py|rb|rs|scss|sh|sql|swift|tsx?|vue|xml|ya?ml)$/i;

/** Word files are blue and Excel files green, as people know them. */
export function FileIcon({ path }: { path: string }) {
  const [kind, Glyph] = /\.(xlsx?|csv)$/i.test(path)
    ? (["sheet", FileSpreadsheet] as const)
    : /\.docx?$/i.test(path)
      ? (["word", FileText] as const)
      : /\.pdf$/i.test(path)
        ? (["pdf", FileText] as const)
        : (["other", CODE.test(path) ? FileCode : File] as const);
  return (
    <span className={`file ${kind}`}>
      <Glyph className="glyph" strokeWidth={1.75} aria-hidden />
    </span>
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
      pre: ({ children }) => {
        const code = isValidElement<{ className?: string; children?: ReactNode }>(children) ? children.props : {};
        return code.className === "language-usecase" ? <Diagram text={String(code.children).trimEnd()} /> : <pre>{children}</pre>;
      },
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

export type Item = { text: string; icon?: IconName; act: () => void; /** Asks once more. */ danger?: boolean; chosen?: boolean; level?: number };

type MenuProps = { label: string; className?: string; items: Item[] | (() => Item[]); children: ReactNode };

/** A button that opens a list of things to do. */
export function Menu({ label, className = "icon", items, children }: MenuProps) {
  const button = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const [open, setOpen] = useState<{ items: Item[]; place: React.CSSProperties } | null>(null);
  const [asked, setAsked] = useState<string | null>(null);
  const show = () => {
    const { top, bottom, left, right } = button.current!.getBoundingClientRect();
    const down = bottom < innerHeight * 0.6;
    const place = {
      ...(down ? { top: bottom + 5, maxHeight: innerHeight - bottom - 20 } : { bottom: innerHeight - top + 5, maxHeight: top - 20 }),
      ...(left < innerWidth / 2 ? { left } : { right: innerWidth - right }),
    };
    setAsked(null);
    setOpen({ items: typeof items === "function" ? items() : items, place });
  };
  const close = () => {
    setOpen(null);
    button.current?.focus();
  };
  useEffect(() => {
    if (open) list.current?.querySelector("button")?.focus();
  }, [open]);
  const press = (event: React.KeyboardEvent) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (event.key === "Escape" || event.key === "Tab") close();
    else if (step) {
      const all = [...list.current!.querySelectorAll("button")];
      all.at((all.indexOf(document.activeElement as HTMLButtonElement) + step) % all.length)?.focus();
    } else return;
    event.preventDefault();
    event.stopPropagation();
  };
  return (
    <>
      <button ref={button} className={className} aria-label={label} title={label} aria-haspopup="menu" aria-expanded={Boolean(open)} onClick={show}>
        {children}
      </button>
      {open &&
        createPortal(
          <div className="veil" onMouseDown={(event) => event.target === event.currentTarget && close()} onKeyDown={press}>
            <div className="menu" role="menu" aria-label={label} style={open.place} ref={list}>
              {open.items.map(({ text, icon, act, danger, chosen, level }, index) => (
                <button
                  key={index}
                  role="menuitem"
                  className={danger ? "risky" : undefined}
                  style={level ? { paddingLeft: 10 + level * 14 } : undefined}
                  onClick={() => {
                    if (danger && asked !== text) return setAsked(text);
                    close();
                    act();
                  }}
                >
                  {icon && <Icon name={icon} />}
                  <span>{asked === text ? "Xóa hẳn?" : text}</span>
                  {chosen && <Icon name="check" />}
                </button>
              ))}
            </div>
          </div>,
          document.body,
        )}
    </>
  );
}

/** Asks for a new name. Nothing when the user changed their mind. */
export function NameInput({ value, onDone }: { value: string; onDone: (name: string | null) => void }) {
  const [text, setText] = useState(value);
  const done = useRef(false);
  const finish = (name: string | null) => {
    if (done.current) return;
    done.current = true;
    const next = name?.trim();
    onDone(next && next !== value ? next : null);
  };
  return (
    <input
      className="name"
      aria-label="Tên mới"
      autoFocus
      value={text}
      onFocus={(event) => event.target.select()}
      onChange={(event) => setText(event.target.value)}
      onBlur={() => finish(text)}
      onKeyDown={(event) => {
        if (event.nativeEvent.isComposing) return;
        if (event.key === "Enter") finish(text);
        if (event.key === "Escape") finish(null);
      }}
    />
  );
}
