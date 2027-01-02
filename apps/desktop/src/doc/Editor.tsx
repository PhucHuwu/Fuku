// The window in which people change a document as they would in Word, Excel or PowerPoint. They never see what its text
// is written in.
import { NodeSelection, Plugin, TextSelection, type Command, type EditorState } from "prosemirror-state";
import { CellSelection } from "prosemirror-tables";
import { EditorView } from "prosemirror-view";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { REVEAL } from "../find";
import { t } from "../i18n";
import { isLetter } from "../logic";
import { choosePictures, keepPicture } from "../pictures";
import { LiveSlide } from "../screens/Slides";
import { loadSettings } from "../settings";
import { isHeld } from "../system";
import { Bubble, Icon, Menu, Problem, SheetTabs, useContextMenu, type Item } from "../ui";
import { edits, placeOf } from "../unfinished";
import { cellAround, insert, kindOf, newPicture, removeThing, setStyle, stylesOf, type Kind } from "./commands";
import { Thing, useDrawn } from "./drawn";
import { begin, placeWith, written, type Start, type Work } from "./editing";
import { looks } from "./looks";
import { pasting } from "./paste";
import { copyPart, goToPart, goToPlace, movePart, moveIn, nameSheet, newPart, partAt, partsOf, removePart } from "./parts";
import { Inserts, Steps, tableItems, Tools, type Run } from "./Tools";

type Props = {
  folder: string;
  name: string;
  start: Start | null;
  onSave: (text: string, version: number) => void;
  onCancel: () => void;
};

type Kept = Work & { text: string };
/** Documents with changes that are not saved, by their place. Everything can still be undone after a look at something else. */
const works = new Map<string, Kept>();

/** After this many milliseconds without a key, the text is kept. */
const PAUSE = 250;

/** Ctrl and Alt with a number choose what a paragraph is. Keyboards that need both keys for a letter still get that. */
const styleKeys = (kind: Kind) =>
  new Plugin({
    props: {
      handleKeyDown: ({ state, dispatch }, event) => {
        const digit = /^(?:Digit|Numpad)(\d)$/.exec(event.code)?.[1];
        if (!digit || !isHeld(event) || !event.altKey || event.getModifierState("AltGraph")) return false;
        const style = stylesOf(state.doc, kind)[Number(digit)];
        if (style) setStyle(style.level)(state, dispatch);
        return style !== undefined;
      },
    },
  });

export function Editor({ folder, name, start, onSave, onCancel }: Props) {
  const place = placeOf(folder, name);
  const kind = kindOf(name);
  const [{ version, before }] = useState(() => edits.of(place)!);
  const [work] = useState((): Kept => {
    const { text } = edits.of(place)!;
    const old = works.get(place);
    return old?.text === text ? old : { ...begin(text, kind), text };
  });
  const [state, setState] = useState(work.state);
  /** A document whose text is known. */
  const [known, setKnown] = useState({ doc: work.state.doc, text: work.text });
  const [asked, setAsked] = useState(false);
  const [problem, setProblem] = useState("");
  const box = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView>(null!);
  const latest = useRef(known);

  const run: Run = (command) => {
    const { state, dispatch } = view.current;
    command(state, dispatch, view.current);
    view.current.focus();
  };
  const [views, drawn] = useDrawn(({ node, at }) => {
    const act = (command: Command) => {
      const own = at();
      if (own === undefined) return;
      const { state, dispatch } = view.current;
      dispatch(state.tr.setSelection(NodeSelection.create(state.doc, own)));
      run(command);
    };
    return <Thing node={node} onMove={(by) => act(moveIn(kind, by))} onRemove={() => act(removeThing)} />;
  });
  const put = async (pictures: () => Promise<string[]>) => {
    setProblem("");
    try {
      for (const path of await pictures()) run(insert(kind, newPicture(path, kind)));
    } catch (error) {
      setProblem(String(error));
    }
  };
  const latestPut = useRef(put);
  latestPut.current = put;

  /** Keeps what the document has become, and returns its text. */
  const keep = (): string => {
    const { doc } = view.current.state;
    if (doc === latest.current.doc) return latest.current.text;
    const text = written(doc, work.paper, kind);
    latest.current = { doc, text };
    setKnown(latest.current);
    if (edits.of(place)) edits.keep(place, { version, before, text });
    return text;
  };

  useLayoutEffect(() => {
    const editor = new EditorView(box.current, {
      state,
      nodeViews: views,
      plugins: [
        styleKeys(kind),
        looks(kind),
        pasting({
          kind,
          onPictures: (files) => void latestPut.current(() => Promise.all(files.map((file) => keepPicture(folder, file)))),
          onLack: () => setProblem(t("Ảnh trong đoạn vừa dán chưa theo vào được. Hãy sao chép từng ảnh rồi dán riêng.")),
        }),
      ],
      attributes: {
        class: kind === "excel" ? "rich" : "paper rich",
        role: "textbox",
        "aria-multiline": "true",
        "aria-label": t("Nội dung tài liệu"),
        spellcheck: String(loadSettings().spelling),
      },
      // Whoever writes sees some of what stands above and below.
      scrollThreshold: 60,
      scrollMargin: 80,
      dispatchTransaction: (change) => {
        const next = editor.state.apply(change);
        editor.updateState(next);
        setState(next);
      },
    });
    view.current = editor;
    if (start) goToPlace(placeWith(editor.state.doc, start))(editor.state, editor.dispatch);
    editor.focus();
    // The pictures above have their place only when React has drawn them.
    const wait = requestAnimationFrame(() => {
      const [caret, frame] = [editor.coordsAtPos(editor.state.selection.head), box.current!.getBoundingClientRect()];
      if (caret.top < frame.top || caret.bottom > frame.bottom - frame.height / 3) box.current!.scrollTop += caret.top - frame.top - frame.height / 3;
    });
    return () => {
      cancelAnimationFrame(wait);
      const text = keep();
      if (edits.of(place)) works.set(place, { paper: work.paper, state: editor.state, text });
      else works.delete(place);
      editor.destroy();
    };
  }, []);

  useEffect(() => {
    if (state.doc === latest.current.doc) return;
    const wait = setTimeout(keep, PAUSE);
    return () => clearTimeout(wait);
  }, [state.doc]);

  useEffect(() => {
    if (kind !== "excel") return;
    const [grid, editor] = [box.current!, view.current];
    /** Whoever looks for words may find them on another sheet. */
    const show = ({ target }: Event) => {
      const at = editor.posAtDOM(target as HTMLElement, 0);
      const index = partsOf(editor.state.doc, kind).findIndex((part) => part.at <= at && at < part.end);
      if (index >= 0 && index !== partAt(editor.state, kind)) goToPart(kind, index)(editor.state, editor.dispatch);
    };
    grid.addEventListener(REVEAL, show);
    return () => grid.removeEventListener(REVEAL, show);
  }, []);

  const isNew = state.doc !== known.doc;
  const isChanged = isNew || known.text !== before;
  const save = () => {
    const text = keep();
    if (text !== before && text.trim()) onSave(text, version);
  };

  const [showMenu, menu] = useContextMenu(t("Việc với bảng"), () => [...clipboardItems(view.current, run, setProblem), ...tableItems(view.current.state, kind, run)]);
  /** A table has a list of its own. Everywhere else, that of the system knows more, such as how to spell a word. */
  const offer = (event: React.MouseEvent) => {
    const { state, dispatch } = view.current;
    const $found = state.doc.resolve(view.current.posAtCoords({ left: event.clientX, top: event.clientY })?.pos ?? 0);
    const cell = cellAround($found);
    if (!cell) return;
    const { selection } = state;
    const isMarked = selection instanceof CellSelection ? selection.ranges.some(({ $from }) => $from.pos === cell.at + 1) : cellAround(selection.$from)?.at === cell.at;
    if (!isMarked) dispatch(state.tr.setSelection(TextSelection.near($found)));
    showMenu(event);
  };

  return (
    <div
      className="editor"
      onContextMenu={(event) => box.current!.contains(event.target as Element) && offer(event)}
      onKeyDown={(event) => {
        if (isHeld(event) && !event.altKey && event.key.toLowerCase() === "s") {
          event.preventDefault();
          if (!event.repeat) save();
        } else if (event.target instanceof HTMLButtonElement && isLetter(event)) view.current.focus();
      }}
    >
      <div className="band">
        <Steps state={state} run={run} />
        <Inserts state={state} kind={kind} run={run} onPicture={() => void put(() => choosePictures(folder))} />
        <div className="finish">
          <span>{t("Đang sửa bản {0}", version)}</span>
          <button className={asked ? "danger" : undefined} onBlur={() => setAsked(false)} onClick={() => (asked || !isChanged ? onCancel() : setAsked(true))}>
            {asked ? t("Bỏ hẳn?") : t("Bỏ thay đổi")}
          </button>
          <button className="primary" title={t("Lưu bản mới (Ctrl + S)")} disabled={!isChanged || (!isNew && !known.text.trim())} onClick={save}>
            {t("Lưu bản mới")}
          </button>
        </div>
        <Tools state={state} kind={kind} run={run} />
      </div>
      {problem && <Problem onClose={() => setProblem("")}>{problem}</Problem>}
      {kind === "slides" && <LiveSlide folder={folder} name={name} text={known.text} at={partAt(state, kind)} />}
      {kind === "excel" ? (
        <div className="workbook">
          <div className="grid body" ref={box} />
          <Sheets state={state} view={view} run={run} />
        </div>
      ) : (
        <div className="body" data-kind={kind} ref={box} />
      )}
      {drawn}
      {menu}
    </div>
  );
}

/** What the clipboard is for. Web views let a page read it only when the user asks for that. */
function clipboardItems(view: EditorView, run: Run, onProblem: (problem: string) => void): Item[] {
  const native = (name: "cut" | "copy") => () => {
    view.focus();
    document.execCommand(name);
  };
  const paste = async () => {
    try {
      const data = new DataTransfer();
      for (const item of await navigator.clipboard.read()) {
        for (const type of item.types) {
          const part = await item.getType(type);
          if (type.startsWith("image/")) data.items.add(new File([part], "picture", { type }));
          else data.setData(type, await part.text());
        }
      }
      view.focus();
      view.dom.dispatchEvent(new ClipboardEvent("paste", { clipboardData: data, bubbles: true, cancelable: true }));
    } catch {
      onProblem(t("Fuku chưa đọc được clipboard. Hãy dán bằng Ctrl + V."));
      run(() => true);
    }
  };
  return [
    ...(view.state.selection.empty
      ? []
      : [
          { text: t("Cắt"), icon: "cut" as const, act: native("cut") },
          { text: t("Sao chép"), icon: "copy" as const, act: native("copy") },
        ]),
    { text: t("Dán"), icon: "paste", act: () => void paste() },
  ];
}

/** Excel allows no more letters in the name of a sheet, and not these ones. */
const [LONGEST_NAME, REFUSED] = [31, /[[\]:*?/\\]/g];

type SheetsProps = { state: EditorState; view: React.RefObject<EditorView>; run: Run };

/** The names of the sheets, with what people can do with them. */
function Sheets({ state, view, run }: SheetsProps) {
  const row = useRef<HTMLDivElement>(null);
  const [naming, setNaming] = useState<DOMRect | null>(null);
  const names = partsOf(state.doc, "excel").map(({ heading }) => heading?.textContent.trim() || "Sheet1");
  const chosen = partAt(state, "excel");
  const tabs = () => [...row.current!.querySelectorAll('[role="tab"]')];
  const go = (at: number) => run(goToPart("excel", at));
  const rename = () => setNaming(tabs()[partAt(view.current.state, "excel")]!.getBoundingClientRect());
  const items = (): Item[] => {
    const { state } = view.current;
    const at = partAt(state, "excel");
    const all: (Item & { can?: Command })[] = [
      { text: t("Đổi tên"), icon: "edit", act: rename },
      { text: t("Nhân bản"), icon: "duplicate", act: () => run(copyPart("excel", at)) },
      { text: t("Chuyển sang trái"), icon: "toLeft", can: movePart("excel", at, -1), act: () => run(movePart("excel", at, -1)) },
      { text: t("Chuyển sang phải"), icon: "toRight", can: movePart("excel", at, 1), act: () => run(movePart("excel", at, 1)) },
      { text: t("Xóa sheet"), icon: "trash", can: removePart("excel", at), act: () => run(removePart("excel", at)) },
    ];
    return all.filter(({ can }) => !can || can(state));
  };
  const [show, menu] = useContextMenu(t("Việc với sheet"), items);
  /** Does something with a sheet whose name was clicked. */
  const at = (event: React.MouseEvent, act: (event: React.MouseEvent) => void) => {
    const index = tabs().indexOf((event.target as Element).closest('[role="tab"]')!);
    if (index < 0) return;
    go(index);
    act(event);
  };
  return (
    <div ref={row} onContextMenu={(event) => row.current!.contains(event.target as Element) && at(event, show)} onDoubleClick={(event) => at(event, rename)}>
      <SheetTabs tabs={names.map((name) => ({ name }))} chosen={chosen} onChoose={go}>
        <button className="icon" aria-label={t("Thêm sheet")} title={t("Thêm sheet")} onClick={() => run(newPart("excel"))}>
          <Icon name="attach" />
        </button>
        <Menu label={t("Việc với sheet")} items={items}>
          <Icon name="more" />
        </Menu>
      </SheetTabs>
      {menu}
      {naming && (
        <SheetName
          at={naming}
          name={names[chosen]!}
          others={names.filter((_, at) => at !== chosen)}
          onDone={(name) => {
            setNaming(null);
            run(name === null ? () => true : nameSheet(chosen, name));
          }}
        />
      )}
    </div>
  );
}

function SheetName({ at, name, others, onDone }: { at: DOMRect; name: string; others: string[]; onDone: (name: string | null) => void }) {
  const [text, setText] = useState(name);
  const isTaken = others.some((one) => one.toLowerCase() === text.trim().toLowerCase());
  return (
    <Bubble label={t("Tên sheet")} at={at} onClose={() => onDone(null)}>
      <form
        className="renaming"
        onSubmit={(event) => {
          event.preventDefault();
          if (text.trim() && !isTaken) onDone(text.trim());
        }}
      >
        <input
          aria-label={t("Tên sheet")}
          value={text}
          maxLength={LONGEST_NAME}
          onFocus={(event) => event.target.select()}
          onChange={(event) => setText(event.target.value.replace(REFUSED, ""))}
        />
        {isTaken && <p role="alert">{t("Đã có sheet tên này.")}</p>}
        <div className="actions">
          <button type="button" onClick={() => onDone(null)}>
            {t("Thôi")}
          </button>
          <button className="primary" disabled={!text.trim() || isTaken}>
            {t("Đổi tên")}
          </button>
        </div>
      </form>
    </Bubble>
  );
}
