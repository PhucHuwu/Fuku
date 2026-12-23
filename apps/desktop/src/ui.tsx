import { Component, memo, useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import Markdown, { defaultUrlTransform, type Components } from "react-markdown";
import remarkGfm from "remark-gfm";
import {
  ArrowUp,
  BookOpen,
  Bug,
  ChartNoAxesColumn,
  Check,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  ClipboardList,
  Copy,
  File,
  FileCode,
  FileSearch,
  FileSpreadsheet,
  FileText,
  Files,
  Folder,
  FolderOpen,
  GitCompare,
  ListChecks,
  type LucideIcon,
  MessageCircleQuestionMark,
  NotebookPen,
  PanelLeft,
  PanelRight,
  PenLine,
  Plus,
  Search,
  SearchCheck,
  Sparkles,
  Square,
  SquarePen,
  Trash2,
  TriangleAlert,
  Users,
  WandSparkles,
  Waypoints,
  Workflow,
  X,
} from "lucide-react";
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
  copy: Copy,
  document: Files,
  down: ChevronDown,
  folder: Folder,
  forward: ChevronRight,
  open: FolderOpen,
  panel: PanelLeft,
  preview: PanelRight,
  read: FileSearch,
  search: Search,
  send: ArrowUp,
  skill: Sparkles,
  stop: Square,
  trash: Trash2,
  warning: TriangleAlert,
  write: PenLine,
};

export type IconName = keyof typeof ICONS;

export function Icon({ name }: { name: IconName }) {
  const Glyph = ICONS[name];
  return <Glyph className="glyph" strokeWidth={1.75} fill={name === "stop" ? "currentColor" : "none"} aria-hidden />;
}

const SKILL_ICONS: Record<string, LucideIcon> = {
  srs: FileText,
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
