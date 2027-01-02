import { language, LANGUAGES, speak, t } from "./i18n";
import logo from "../src-tauri/icons/logo.svg";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import {
  Component,
  createContext,
  isValidElement,
  memo,
  useCallback,
  useContext,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type ReactNode,
} from "react";
import { createPortal, flushSync } from "react-dom";
import Markdown, { defaultUrlTransform, type Components } from "react-markdown";
import remarkGfm from "remark-gfm";
import {
  ArrowUp,
  Award,
  AtSign,
  Bookmark,
  Boxes,
  LibraryBig,
  Store,
  BookOpen,
  Bug,
  ChartBar,
  ChartBarStacked,
  ChartColumn,
  ChartColumnStacked,
  ChartGantt,
  ChartNoAxesColumn,
  ChartPie,
  Check,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  ChevronUp,
  ClipboardList,
  Copy,
  CopyPlus,
  Cpu,
  Database,
  Download,
  Ellipsis,
  ExternalLink,
  Eye,
  EyeOff,
  File,
  DraftingCompass,
  FileCode,
  FileDown,
  GripVertical,
  Hand,
  LockOpen,
  Zap,
  IndentDecrease,
  IndentIncrease,
  FilePlus,
  FileSearch,
  FileSpreadsheet,
  FileText,
  Files,
  Folder,
  FolderOpen,
  Image,
  GitBranch,
  GitCompare,
  ListChecks,
  Keyboard,
  Palette as PaletteIcon,
  Plug,
  User,
  type LucideIcon,
  MessageCircleQuestionMark,
  MessageSquare,
  MessageSquarePlus,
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
  SlidersHorizontal,
  Share2,
  Route,
  Sparkles,
  Table2,
  Square,
  SquareDashedMousePointer,
  SquarePen,
  TableOfContents,
  Trash2,
  TriangleAlert,
  Users,
  Volume2,
  WandSparkles,
  Waypoints,
  Workflow,
  X,
  FoldVertical,
  Archive,
  ArchiveRestore,
  CopyCheck,
  Mail,
  MessagesSquare,
  Gauge,
  KeyRound,
  Laptop,
  TextQuote,
  Undo2,
  UnfoldVertical,
  Shapes,
  BriefcaseBusiness,
  Braces,
  Cable,
  FileCheck2,
  ListRestart,
  ListTree,
  Lock,
  UserRoundCheck,
  Megaphone,
  FilePenLine,
  Swords,
  Lightbulb,
  Milestone,
  CalendarRange,
  Send,
  Combine,
  ChartLine,
  ScrollText,
  TrendingUp,
  ShieldAlert,
  Activity,
  FileDiff,
  BookMarked,
  Handshake,
  UsersRound,
  ShieldCheck,
  FlaskConical,
  Rocket,
  Siren,
  Landmark,
  Network,
  BookText,
  Accessibility,
  MessageSquareQuote,
  PencilRuler,
  Telescope,
  Type,
  LifeBuoy,
  Reply,
  Ticket,
  CircleArrowUp,
  Scale,
  FileLock2,
  ClipboardPenLine,
  TestTubes,
  KanbanSquare,
  FileSearch2,
  Package,
  Cog,
  Brush,
  Headset,
  BadgeCheck,
  FilePen,
  BookA,
  Replace,
  Flag,
  History as HistoryIcon,
  Hourglass,
  FileInput,
  Info,
  Maximize2,
  Minimize2,
  Languages,
  List as ListIcon,
  ListMinus,
  ListPlus,
  Presentation,
  Link2,
  Link2Off,
  Quote,
  Smile,
  SpellCheck,
  SquareSplitHorizontal,
  Grid2x2,
  ArrowDown,
  ArrowDownToLine,
  ArrowLeft,
  ArrowLeftToLine,
  ArrowRight,
  ArrowRightToLine,
  ArrowUpToLine,
  Bold,
  ClipboardPaste,
  ClipboardCheck,
  Ban,
  SkipForward,
  Italic,
  ListOrdered,
  Radar,
  Redo2,
  Scissors,
  SeparatorHorizontal,
  StickyNote,
  Strikethrough,
  TableCellsMerge,
  TableCellsSplit,
} from "lucide-react";
import { Diagram, Drawable } from "./Diagram";
import { DIAGRAMS } from "./diagrams";
import { api } from "./api";
import { isDrawable, tableIn } from "./charts";
import { REVEAL } from "./find";
import { fold as foldRows, groupsAround, groupsOf, hasGroups, isSigned, isSteps, tableRows } from "./grid";
import { citationOf, documentMarks, fileName, fold, kindOf, withPictures, type Citation } from "./logic";
import { linesAt } from "./marks";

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
          {t("Đóng")}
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
        <Problem>{t("Fuku gặp lỗi khi hiện trang này. Tài liệu và cuộc trò chuyện của bạn vẫn còn. {0}", String(this.state.error))}</Problem>
        <div className="actions">
          <button className="primary" onClick={() => location.reload()}>
            {t("Mở lại")}
          </button>
        </div>
      </main>
    );
  }
}

type SheetTab = { name: ReactNode; title?: string; style?: CSSProperties };

/** How much of the next name can be seen beside the chosen one, in pixels. */
const NEXT = 32;

type SheetTabsProps = { tabs: SheetTab[]; chosen: number; onChoose: (at: number) => void; children?: ReactNode };

/** The names of the sheets of a workbook. A row that is too long moves with the wheel and two buttons, and the chosen one is always in sight. */
export function SheetTabs({ tabs, chosen, onChoose, children }: SheetTabsProps) {
  const box = useRef<HTMLDivElement>(null);
  /** Whether there is more on each side. */
  const [more, setMore] = useState([false, false]);
  useEffect(() => {
    const row = box.current!;
    const look = () => setMore([row.scrollLeft > 1, row.scrollLeft < row.scrollWidth - row.clientWidth - 1]);
    const turn = (event: WheelEvent) => {
      if (event.deltaX || row.scrollWidth <= row.clientWidth) return;
      event.preventDefault();
      row.scrollLeft += event.deltaY;
    };
    const size = new ResizeObserver(look);
    size.observe(row);
    row.addEventListener("scroll", look, { passive: true });
    row.addEventListener("wheel", turn, { passive: false });
    return () => {
      size.disconnect();
      row.removeEventListener("scroll", look);
      row.removeEventListener("wheel", turn);
    };
  }, [tabs.length]);
  const isLong = more.some(Boolean);
  useLayoutEffect(() => {
    const row = box.current!;
    const [frame, tab] = [row, row.children[chosen]].map((one) => one?.getBoundingClientRect());
    if (!frame || !tab) return;
    row.scrollLeft += Math.min(0, tab.left - NEXT - frame.left) + Math.max(0, tab.right + NEXT - frame.right);
  }, [chosen, isLong]);
  const go = (side: 0 | 1, label: string) => (
    <button
      className="icon"
      aria-label={label}
      title={label}
      disabled={!more[side]}
      onClick={() => box.current!.scrollBy({ left: (side ? 0.8 : -0.8) * box.current!.clientWidth, behavior: "smooth" })}
    >
      <Icon name={side ? "forward" : "back"} />
    </button>
  );
  return (
    <div className="sheets">
      {isLong && go(0, t("Các sheet trước"))}
      {isLong && go(1, t("Các sheet sau"))}
      <div role="tablist" aria-label="Sheet" ref={box}>
        {tabs.map(({ name, title, style }, at) => (
          <button key={at} className="quiet" role="tab" aria-selected={at === chosen} title={title} style={style} onClick={() => onChoose(at)}>
            {name}
          </button>
        ))}
      </div>
      {children}
    </div>
  );
}

export function Spinner() {
  return <span className="spinner" aria-hidden />;
}

type GrowingProps = {
  label: string;
  value: string;
  placeholder: string;
  className: string;
  disabled: boolean;
  onText: (text: string) => void;
  onEnter?: () => void;
  /** The user wants to delete more than there is. */
  onEmpty?: () => void;
};

/** A field for one line of text, however long it is. Not every web view lets fields grow by themselves. */
export function Growing({ label, value, className, onText, onEnter, onEmpty, ...rest }: GrowingProps) {
  return (
    <span className={`growing ${className}`} data-text={value}>
      <textarea
        rows={1}
        aria-label={label}
        value={value}
        {...rest}
        onChange={(event) => onText(event.target.value.replace(/\s*\n\s*/g, " "))}
        onKeyDown={(event) => {
          if (event.nativeEvent.isComposing) return;
          if (event.key === "Enter") onEnter?.();
          else if (event.key === "Backspace" && !value && onEmpty) onEmpty();
          else return;
          event.preventDefault();
        }}
      />
    </span>
  );
}

/** Asks once more before something is deleted for good. */
export function Delete({ label, text, sure = t("Xóa hẳn?"), onDelete }: { label: string; text?: string; sure?: string; onDelete: () => void }) {
  const [asked, setAsked] = useState(false);
  if (asked) {
    return (
      <button className="danger" autoFocus onBlur={() => setAsked(false)} onClick={onDelete}>
        {sure}
      </button>
    );
  }
  return (
    <button className={text ? "quiet" : "icon"} aria-label={label} title={label} onClick={() => setAsked(true)}>
      {text ?? <Icon name="trash" />}
    </button>
  );
}

const ICONS = {
  approved: BadgeCheck,
  archive: Archive,
  unarchive: ArchiveRestore,
  asked: MessagesSquare,
  select: CopyCheck,
  unread: Mail,
  attach: Plus,
  back: ChevronLeft,
  branch: GitBranch,
  bundle: Boxes,
  library: LibraryBig,
  market: Store,
  chat: SquarePen,
  check: Check,
  close: X,
  code: FileCode,
  comment: MessageSquarePlus,
  review: MessageSquareQuote,
  shorter: ListMinus,
  longer: ListPlus,
  simple: Smile,
  formal: Landmark,
  spelling: SpellCheck,
  testable: FlaskConical,
  table: Table2,
  list: ListIcon,
  diagram: Workflow,
  chart: ChartColumn,
  chartPiled: ChartColumnStacked,
  chartBars: ChartBar,
  chartBarsPiled: ChartBarStacked,
  chartLine: ChartLine,
  chartShare: SquareSplitHorizontal,
  chartRing: ChartPie,
  chartPlan: ChartGantt,
  chartGrid: Grid2x2,
  adjust: SlidersHorizontal,
  grip: GripVertical,
  inward: IndentIncrease,
  outward: IndentDecrease,
  translate: Languages,
  source: Quote,
  cited: Link2,
  uncited: Link2Off,
  region: SquareDashedMousePointer,
  compare: GitCompare,
  impact: Radar,
  conflict: Scale,
  runs: ClipboardCheck,
  blocked: Ban,
  skip: SkipForward,
  contents: TableOfContents,
  copy: Copy,
  cover: BookText,
  duplicate: CopyPlus,
  edit: Pencil,
  download: Download,
  export: FileDown,
  info: Info,
  inspect: ListChecks,
  keep: FilePlus,
  mention: AtSign,
  more: Ellipsis,
  sound: Volume2,
  notes: NotebookPen,
  pin: Pin,
  remember: Bookmark,
  receive: FileInput,
  retry: RotateCcw,
  settings: Settings,
  share: Share2,
  unpin: PinOff,
  document: Files,
  draft: FilePen,
  down: ChevronDown,
  up: ChevronUp,
  expand: Maximize2,
  reduce: Minimize2,
  folder: Folder,
  picture: Image,
  forward: ChevronRight,
  lock: Lock,
  open: FolderOpen,
  launch: ExternalLink,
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
  trace: Waypoints,
  trash: Trash2,
  effort: Gauge,
  look: PaletteIcon,
  keyboard: Keyboard,
  connect: Plug,
  model: Cpu,
  person: User,
  usage: ChartNoAxesColumn,
  private: EyeOff,
  watch: Eye,
  ask: Hand,
  swift: Zap,
  unlocked: LockOpen,
  data: Database,
  computer: Laptop,
  key: KeyRound,
  question: MessageCircleQuestionMark,
  quote: TextQuote,
  undo: Undo2,
  redo: Redo2,
  bold: Bold,
  italic: Italic,
  struck: Strikethrough,
  numbers: ListOrdered,
  text: Type,
  lower: ArrowDown,
  toLeft: ArrowLeft,
  toRight: ArrowRight,
  rowAbove: ArrowUpToLine,
  rowBelow: ArrowDownToLine,
  columnLeft: ArrowLeftToLine,
  columnRight: ArrowRightToLine,
  join: TableCellsMerge,
  divide: TableCellsSplit,
  group: ListTree,
  card: StickyNote,
  pageBreak: SeparatorHorizontal,
  cut: Scissors,
  paste: ClipboardPaste,
  history: HistoryIcon,
  flag: Flag,
  book: BookA,
  replace: Replace,
  shrink: FoldVertical,
  unfold: UnfoldVertical,
  wait: Hourglass,
  warning: TriangleAlert,
  word: FileText,
  present: Presentation,
  write: PenLine,
};

export type IconName = keyof typeof ICONS;

export function Icon({ name }: { name: IconName }) {
  const Glyph = ICONS[name];
  return <Glyph className="glyph" strokeWidth={1.75} fill={name === "stop" ? "currentColor" : "none"} aria-hidden />;
}

/** Those of the shop too, with the kits. */
const SKILL_ICONS: Record<string, LucideIcon> = {
  srs: FileText,
  "use-case-diagram": PersonStanding,
  "user-stories": Users,
  "clarify-requirements": MessageCircleQuestionMark,
  "process-description": Workflow,
  "state-diagram": Route,
  "change-impact": GitCompare,
  "solution-design": DraftingCompass,
  "api-spec": Braces,
  "code-to-spec": FileCode,
  "review-requirements": SearchCheck,
  "review-document": MessageSquareQuote,
  "find-contradictions": Scale,
  "answer-feedback": Reply,
  "test-plan": ClipboardList,
  "test-cases": ListChecks,
  "test-data": Table2,
  "api-tests": Cable,
  traceability: Waypoints,
  "regression-tests": ListRestart,
  "bug-report": Bug,
  "test-report": ChartNoAxesColumn,
  "meeting-minutes": NotebookPen,
  "user-guide": BookOpen,
  slides: Presentation,
  "learn-sample": WandSparkles,
  diagrams: Shapes,
  brd: BriefcaseBusiness,
  "acceptance-record": FileCheck2,
  wbs: ListTree,
  "uat-script": UserRoundCheck,
  "release-notes": Megaphone,
  "write-spec": FilePenLine,
  "competitive-brief": Swords,
  "product-brainstorming": Lightbulb,
  "roadmap-update": Milestone,
  "sprint-planning": CalendarRange,
  "stakeholder-update": Send,
  "synthesize-research": Combine,
  "metrics-review": ChartLine,
  "process-doc": ScrollText,
  "process-optimization": TrendingUp,
  "risk-assessment": ShieldAlert,
  "status-report": Activity,
  "change-request": FileDiff,
  runbook: BookMarked,
  "vendor-review": Handshake,
  "capacity-plan": UsersRound,
  "compliance-tracking": ShieldCheck,
  "testing-strategy": FlaskConical,
  "deploy-checklist": Rocket,
  "incident-response": Siren,
  architecture: Landmark,
  "system-design": Network,
  documentation: BookText,
  "accessibility-review": Accessibility,
  "design-critique": MessageSquareQuote,
  "design-handoff": PencilRuler,
  "user-research": Telescope,
  "ux-copy": Type,
  "kb-article": LifeBuoy,
  "draft-response": Reply,
  "ticket-triage": Ticket,
  "customer-escalation": CircleArrowUp,
  "review-contract": Scale,
  "triage-nda": FileLock2,
  "ba-kit": ClipboardPenLine,
  "tester-kit": TestTubes,
  "pm-kit": KanbanSquare,
  "lookup-kit": FileSearch2,
  "product-management": Package,
  operations: Cog,
  design: Brush,
  "customer-support": Headset,
};

/** A skill that Fuku does not know shows the first letters of its name. */
export function SkillIcon({ id, title }: { id: string; title: string }) {
  const Glyph = SKILL_ICONS[id];
  const letters = title.split(/\s+/).filter(Boolean).slice(0, 2);
  return (
    <span className="tile" aria-hidden>
      {Glyph ? <Glyph className="glyph" strokeWidth={1.75} /> : <b>{letters.map((word) => word[0]!.toUpperCase()).join("")}</b>}
    </span>
  );
}

/** Word files are blue, Excel files green and PowerPoint files orange, as people know them. */
export function FileIcon({ path }: { path: string }) {
  const kind = kindOf(path);
  const Glyph = { word: FileText, sheet: FileSpreadsheet, slides: Presentation, pdf: FileText, picture: Image, code: FileCode, other: File }[kind];
  return (
    <span className={`file ${["word", "sheet", "slides", "pdf"].includes(kind) ? kind : "other"}`}>
      <Glyph className="glyph" strokeWidth={1.75} aria-hidden />
    </span>
  );
}

/** The project whose pictures are shown. */
export const ProjectFolder = createContext("");

type PictureProps = { path: string; text: string; children?: (address: string) => ReactNode };

/** A picture of the project. Anything else is not found. `children` show it in another way. */
export function Picture({ path, text, children }: PictureProps) {
  const folder = useContext(ProjectFolder);
  const [address, setAddress] = useState<string | null>("");
  useEffect(() => {
    let current = true;
    api.picture(folder, path).then(
      (address) => current && setAddress(address),
      () => current && setAddress(null),
    );
    return () => void (current = false);
  }, [folder, path]);
  if (address === null) return <span className="muted">{t("[Thiếu ảnh {0}]", path)}</span>;
  if (!address) return <Spinner />;
  return children ? children(address) : <img src={address} alt={text} />;
}

type Cite = (citation: Citation) => void;

/** The text that something on the screen was made from. */
const Source = createContext("");

type TableProps = { first: number; last: number; kind: "signed" | "numbered" | undefined; grouped: boolean; children: ReactNode };

/** A table. One with figures, days or levels can become a picture where the user may change the document. */
function Table({ first, last, kind, grouped, children }: TableProps) {
  const { onTable } = useContext(Drawable);
  const source = useContext(Source);
  const box = useRef<HTMLDivElement>(null);
  const table = useRef<HTMLTableElement>(null);
  const able = useMemo(() => Boolean(onTable) && !kind && isDrawable(tableIn(source, first, last)), [Boolean(onTable), kind, source, first, last]);
  const [folded, setFolded] = useState<ReadonlySet<string>>(new Set());
  // The rows are drawn elsewhere.
  useLayoutEffect(() => {
    if (grouped) foldRows(table.current!, folded);
  });
  // What the user is brought to may lie in a folded group. With buttons above it, the table is another element.
  useEffect(() => {
    const shown = table.current!;
    const open = ({ target }: Event) => {
      const around = groupsAround(shown, target as Node);
      flushSync(() => setFolded((folded) => (around.some((group) => folded.has(group)) ? new Set([...folded].filter((one) => !around.includes(one))) : folded)));
    };
    shown.addEventListener(REVEAL, open);
    return () => shown.removeEventListener(REVEAL, open);
  }, [able, grouped]);
  const press = ({ target }: React.MouseEvent) => {
    const button = (target as Element).closest(".fold");
    if (!button) return;
    const own = groupsAround(table.current!, button).at(-1)!;
    setFolded((folded) => new Set(folded.has(own) ? [...folded].filter((group) => group !== own) : [...folded, own]));
  };
  const rows = (
    <div className="scroll">
      <table ref={table} className={kind} onClick={grouped ? press : undefined}>
        {children}
      </table>
    </div>
  );
  if (!able && !grouped) return rows;
  const all = folded.size > 0 ? t("Mở các nhóm") : t("Thu gọn các nhóm");
  return (
    <div className="tabled" ref={box}>
      <div className="over">
        {grouped && (
          <button title={all} onClick={() => setFolded(new Set(folded.size > 0 ? [] : groupsOf(table.current!)))}>
            <Icon name={folded.size > 0 ? "unfold" : "shrink"} /> <span>{all}</span>
          </button>
        )}
        {able && (
          <button title={t("Vẽ biểu đồ từ bảng này, không cần AI")} onClick={() => onTable!(linesAt(box.current!, first, last))}>
            <Icon name="chart" /> <span>{t("Vẽ biểu đồ")}</span>
          </button>
        )}
      </div>
      {rows}
    </div>
  );
}

/** Text of the agent. Links do not lead out of the app, and only pictures of the project are shown, as anything from
 * the web could give away content. */
export function Rich({ text, onCite }: { text: string; onCite: Cite }) {
  const latest = useRef(onCite);
  latest.current = onCite;
  const cite = useCallback<Cite>((citation) => latest.current(citation), []);
  return <Text text={text} onCite={cite} />;
}

const PLUGINS = [remarkGfm, documentMarks];
const ROWS = [tableRows];

/** Drawn again only when the text changes. Otherwise text that the user has selected would be lost. */
const Text = memo(function Text({ text, onCite }: { text: string; onCite: Cite }) {
  const components = useMemo(
    (): Components => ({
      a: ({ href, children }) => {
        const citation = citationOf(href);
        if (!citation) return <span title={href}>{children}</span>;
        const range = citation.last > citation.first ? `${citation.first}–${citation.last}` : citation.first;
        return (
          <button className="cite" title={t("Xem nguồn: {0}", citation.path)} onClick={() => onCite(citation)}>
            {fileName(citation.path)} · {range}
          </button>
        );
      },
      img: ({ src, alt }) => <Picture path={decoded(String(src ?? ""))} text={alt ?? ""} />,
      pre: ({ children }) => {
        const code = isValidElement<{ className?: string; children?: ReactNode; "data-lines"?: string }>(children) ? children.props : {};
        const kind = code.className?.replace("language-", "") ?? "";
        return kind in DIAGRAMS ? <Diagram kind={kind} text={String(code.children).trimEnd()} lines={code["data-lines"]} /> : <pre>{children}</pre>;
      },
      table: ({ node, children }) => {
        const kind = node && isSteps(node) ? "numbered" : node && isSigned(node) ? "signed" : undefined;
        return (
          <Table first={node?.position?.start.line ?? 0} last={node?.position?.end.line ?? 0} kind={kind} grouped={Boolean(node && hasGroups(node))}>
            {children}
          </Table>
        );
      },
      // Text has none of its own. This one stands before the name of a group of rows.
      button: () => (
        <button className="fold" aria-label={t("Thu gọn hoặc mở nhóm này")}>
          <Icon name="down" />
        </button>
      ),
    }),
    [onCite],
  );
  return (
    <Source value={text}>
      <Markdown remarkPlugins={PLUGINS} rehypePlugins={ROWS} urlTransform={(url) => (citationOf(url) ? url : defaultUrlTransform(url))} components={components}>
        {withPictures(text)}
      </Markdown>
    </Source>
  );
});

/** Markdown turns paths into addresses. */
function decoded(address: string): string {
  try {
    return decodeURIComponent(address);
  } catch {
    return address;
  }
}

export type Item = {
  text: string;
  /** A second line that says more. */
  note?: string;
  icon?: IconName | React.JSX.Element;
  act: () => void;
  chosen?: boolean;
  level?: number;
  /** Heading above the first item of a group. */
  group?: string;
};

type Box = { top: number; bottom: number; left: number; right: number };

/** Where something fits that opens next to a place in the window. */
function beside({ top, bottom, left, right }: Box, room = 5): React.CSSProperties {
  const down = bottom < innerHeight * 0.6;
  return {
    ...(down ? { top: bottom + room, maxHeight: innerHeight - bottom - 20 } : { bottom: innerHeight - top + room, maxHeight: top - 20 }),
    ...(left < innerWidth / 2 ? { left } : { right: innerWidth - right }),
  };
}

type PopupProps = {
  label: string;
  role: "menu" | "dialog";
  className: string;
  place?: React.CSSProperties;
  steady?: boolean;
  onClose: () => void;
  children: ReactNode;
};

/** Puts the focus on a button. WebKit would forget what the user has marked on the page. */
function focusOn(one: HTMLElement | null | undefined) {
  const selection = getSelection();
  const marked = selection?.rangeCount ? selection.getRangeAt(0).cloneRange() : null;
  one?.focus();
  if (!marked || marked.collapsed || one?.matches("input, textarea") || !selection!.isCollapsed) return;
  selection!.removeAllRanges();
  selection!.addRange(marked);
}

/** Lies above everything else until the user clicks beside it. */
function Popup({ label, role, className, place, steady, onClose, children }: PopupProps) {
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const before = document.activeElement;
    focusOn(box.current?.querySelector<HTMLElement>("input, textarea, select, .primary, button"));
    return () => {
      // What was done here may have put it somewhere else.
      if (role === "dialog" && document.activeElement === document.body && before instanceof HTMLElement) before.focus();
    };
  }, []);
  // It can be wider than the room beside its place.
  useLayoutEffect(() => {
    const popup = box.current!;
    const observer = new ResizeObserver(() => {
      popup.style.translate = "";
      const { left, right } = popup.getBoundingClientRect();
      const by = Math.max(12 - left, Math.min(0, innerWidth - 12 - right));
      if (by !== 0) popup.style.translate = `${by}px`;
    });
    observer.observe(popup);
    return () => observer.disconnect();
  }, []);
  const press = (event: React.KeyboardEvent) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (event.key === "Escape" || (event.key === "Tab" && role === "menu")) onClose();
    else if (step && role === "menu") {
      const all = [...box.current!.querySelectorAll("button")];
      const at = all.indexOf(document.activeElement as HTMLButtonElement);
      focusOn(all.at((at < 0 && step < 0 ? step : at + step) % all.length));
    } else return event.stopPropagation();
    event.preventDefault();
    event.stopPropagation();
  };
  return createPortal(
    <div
      className={place ? "veil" : "veil dim"}
      onMouseDown={(event) => {
        if (event.target !== event.currentTarget) return;
        // What is marked on the page stays marked.
        event.preventDefault();
        if (!steady) onClose();
      }}
      onContextMenu={(event) => {
        if (!(event.target as Element).closest("input, textarea")) event.preventDefault();
      }}
      onKeyDown={press}
    >
      <div className={className} role={role} aria-label={label} style={place} ref={box}>
        {children}
      </div>
    </div>,
    document.body,
  );
}

/** More items than this get a field to search them. What can be done with a document has to stay below: the field would
 * take away what the user has marked there. */
const MANY = 16;

/** Things to do or to choose from. Nothing while they are being loaded. */
function List({ items, onClose }: { items: Item[] | null; onClose: () => void }) {
  const [words, setWords] = useState("");
  const [wide, setWide] = useState(false);
  const field = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const many = items !== null && items.length > MANY;
  // Groups stand side by side when the window is too low for all of them.
  useLayoutEffect(() => {
    const groups = list.current;
    const menu = groups?.parentElement;
    if (!groups || !menu) return;
    // How high they are below each other, also when they stand side by side already.
    groups.classList.remove("wide");
    const low = !many && menu.scrollHeight > menu.clientHeight;
    groups.classList.toggle("wide", low);
    setWide(low);
  }, [items, many]);
  useEffect(() => {
    if (many) field.current?.focus();
  }, [many]);
  if (!items) {
    return (
      <p className="loading" role="status">
        <Spinner /> {t("Đang tải…")}
      </p>
    );
  }
  const found = many ? items.filter(({ text, note, group }) => fold([text, note, group].join(" ")).includes(fold(words))) : items;
  const choose = (item: Item) => {
    onClose();
    item.act();
  };
  const groups: Item[][] = [];
  for (const [index, item] of found.entries()) {
    if (index > 0 && item.group === found[index - 1]!.group) groups.at(-1)!.push(item);
    else groups.push([item]);
  }
  return (
    <>
      {many && (
        <input
          ref={field}
          type="search"
          aria-label={t("Lọc danh sách")}
          placeholder={t("Gõ để lọc")}
          value={words}
          onChange={(event) => setWords(event.target.value)}
          onKeyDown={(event) => event.key === "Enter" && !event.nativeEvent.isComposing && found[0] && choose(found[0])}
        />
      )}
      <div ref={list} className={wide ? "groups wide" : "groups"}>
        {groups.map((items, index) => (
          <section key={index}>
            {items[0]!.group && <h2>{items[0]!.group}</h2>}
            {items.map((item, index) => (
              <button key={index} role="menuitem" style={item.level ? { paddingLeft: 10 + item.level * 14 } : undefined} onClick={() => choose(item)}>
                {typeof item.icon === "string" ? <Icon name={item.icon} /> : item.icon}
                <span>
                  {item.text}
                  {item.note && <small>{item.note}</small>}
                </span>
                {item.chosen && <Icon name="check" />}
              </button>
            ))}
          </section>
        ))}
      </div>
    </>
  );
}

type MenuProps = { label: string; title?: string; className?: string; items: Item[] | (() => Item[] | Promise<Item[]>); children: ReactNode };

/** A button that opens a list of things to do. */
export function Menu({ label, title = label, className = "icon", items, children }: MenuProps) {
  const button = useRef<HTMLButtonElement>(null);
  const [open, setOpen] = useState<{ items: Item[] | null; place: React.CSSProperties } | null>(null);
  const show = () => {
    const place = beside(button.current!.getBoundingClientRect());
    const found = typeof items === "function" ? items() : items;
    if (Array.isArray(found)) return setOpen({ items: found, place });
    setOpen({ items: null, place });
    // The user may have closed it in the meantime.
    void found.then((items) => setOpen((open) => open && { items, place }));
  };
  const close = () => {
    setOpen(null);
    focusOn(button.current);
  };
  // A document may still be loading when its menu is opened. What can be done with it then joins the list.
  const now = Array.isArray(items) ? items : open?.items;
  return (
    <>
      <button ref={button} className={className} aria-label={label} title={title} aria-haspopup="menu" aria-expanded={Boolean(open)} onClick={show}>
        {children}
      </button>
      {open && (
        <Popup key={String(open.items === null)} label={label} role="menu" className="menu" place={open.place} onClose={close}>
          <List items={now ?? null} onClose={close} />
        </Popup>
      )}
    </>
  );
}

/** A list that opens where the user clicks with the right button. Returns what to do on that click, and the list. */
export function useContextMenu(label: string, items: (at: Element) => Item[]): [(event: React.MouseEvent) => void, ReactNode] {
  const [open, setOpen] = useState<{ items: Item[]; place: React.CSSProperties } | null>(null);
  const show = (event: React.MouseEvent) => {
    // Fields have a list of the system, with a dictionary and the clipboard.
    if ((event.target as Element).closest("input, textarea")) return;
    event.preventDefault();
    const { clientX: x, clientY: y } = event;
    setOpen({ items: items(event.currentTarget), place: beside({ top: y, bottom: y, left: x, right: x }, 1) });
  };
  const close = () => setOpen(null);
  const list = open && (
    <Popup label={label} role="menu" className="menu" place={open.place} onClose={close}>
      <List items={open.items} onClose={close} />
    </Popup>
  );
  return [show, list];
}

/** A button that opens something to read, with a few buttons in it. */
export function Panel({ label, className, face, children }: { label: string; className: string; face: ReactNode; children: (close: () => void) => ReactNode }) {
  const button = useRef<HTMLButtonElement>(null);
  const [place, setPlace] = useState<React.CSSProperties | null>(null);
  const close = () => setPlace(null);
  return (
    <>
      <button
        ref={button}
        className={className}
        aria-label={label}
        title={label}
        aria-haspopup="dialog"
        aria-expanded={Boolean(place)}
        onClick={() => setPlace(beside(button.current!.getBoundingClientRect()))}
      >
        {face}
      </button>
      {place && (
        <Popup label={label} role="dialog" className="menu panel" place={place} onClose={close}>
          {children(close)}
        </Popup>
      )}
    </>
  );
}

/** Something small to fill in, next to what it is about. */
export function Bubble({ label, at, onClose, children }: { label: string; at: DOMRect; onClose: () => void; children: ReactNode }) {
  return (
    <Popup label={label} role="dialog" className="menu spotted" place={beside(at)} onClose={onClose}>
      {children}
    </Popup>
  );
}

type DialogProps = {
  title: string;
  /** A click beside it does not close it, as the user has typed something there. */
  steady?: boolean;
  onClose: () => void;
  children: ReactNode;
};

/** All that wait for files. The last one lies above the others. */
const takers: object[] = [];

/** Calls `take` with the files that the user drops on the window, unless something above waits for files too. Returns
 * whether something is being dragged over the window. */
export function useDropped(take: (paths: string[]) => void): boolean {
  const [hovering, setHovering] = useState(false);
  const latest = useRef(take);
  latest.current = take;
  useEffect(() => {
    const own = {};
    takers.push(own);
    const stop = getCurrentWebview().onDragDropEvent(({ payload }) => {
      const mine = takers.at(-1) === own;
      setHovering(mine && (payload.type === "enter" || payload.type === "over"));
      if (mine && payload.type === "drop") latest.current(payload.paths);
    });
    return () => {
      takers.splice(takers.indexOf(own), 1);
      void stop.then((stop) => stop());
    };
  }, []);
  return hovering;
}

/** Asks something in the middle of the window. */
export function Dialog({ title, steady, onClose, children }: DialogProps) {
  return (
    <Popup label={title} role="dialog" className="question" steady={steady} onClose={onClose}>
      <h2>{title}</h2>
      {children}
    </Popup>
  );
}

/** What the user has marked inside of an element. */
export function selected(within: Element): string {
  const selection = getSelection();
  return selection?.anchorNode && within.contains(selection.anchorNode) ? selection.toString().trim() : "";
}

export const copy = (text: string) => navigator.clipboard.writeText(text).catch(() => undefined);

/** Word and most programs for email do not take pictures as SVG. */
function asPng(picture: HTMLImageElement): string | null {
  const { offsetWidth: width, offsetHeight: height } = picture;
  if (!picture.complete || width === 0) return null;
  const canvas = document.createElement("canvas");
  [canvas.width, canvas.height] = [width * 2, height * 2];
  canvas.getContext("2d")!.drawImage(picture, 0, 0, canvas.width, canvas.height);
  return canvas.toDataURL("image/png");
}

/** Copies what is on the screen, so that tables, headings and diagrams arrive in Word or an email. */
export async function copyRich(shown: Element) {
  const page = shown.cloneNode(true) as Element;
  const pictures = [...shown.querySelectorAll("img")];
  page.querySelectorAll("img").forEach((copy, at) => {
    const picture = pictures[at]!;
    const drawn = picture.src.startsWith("data:image/svg") ? asPng(picture) : null;
    if (!drawn) return;
    copy.src = drawn;
    [copy.width, copy.height] = [picture.offsetWidth, picture.offsetHeight];
  });
  // Diagrams are buttons too. The others, such as sources, mean nothing elsewhere.
  page.querySelectorAll("button").forEach((button) => button.replaceWith(...button.querySelectorAll("img")));
  // The lines of tables only come from the style of the app.
  page.querySelectorAll("table").forEach((table) => (table.style.borderCollapse = "collapse"));
  page.querySelectorAll<HTMLElement>("th, td").forEach((cell) => {
    const { dataset } = cell.closest("tr")!;
    const shade = dataset.row ? "#dde1e7" : dataset.level && "#e8eff7";
    cell.style.cssText = `border: 1px solid #a1a1aa; padding: 4px 8px; vertical-align: top${shade ? `; background: ${shade}` : ""}`;
  });
  page.querySelectorAll("tr[hidden]").forEach((row) => row.removeAttribute("hidden"));
  const blob = (type: string, text: string) => new Blob([text], { type });
  // The buttons above diagrams and tables are no part of the text.
  shown.classList.add("bare");
  const text = (shown as HTMLElement).innerText;
  shown.classList.remove("bare");
  const item = () => new ClipboardItem({ "text/html": blob("text/html", page.innerHTML), "text/plain": blob("text/plain", text) });
  try {
    await navigator.clipboard.write([item()]);
  } catch {
    await copy(text);
  }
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
      aria-label={t("Tên mới")}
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

/** The logo of Fuku. Drawn by icons.mjs. */
export const Logo = () => <img className="logo" src={logo} alt="" draggable={false} />;

/** Changes the language where the user sees Fuku for the first time. It is called by its own name. */
export function Speech() {
  const [next, name] = LANGUAGES.find(([one]) => one !== language)!;
  return (
    <button className="quiet speech" lang={next} onClick={() => speak(next)}>
      {name}
    </button>
  );
}
