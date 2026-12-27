// Shows a document that was read, or two versions of it in one: what is new in green, what is gone in red.
import type { Mark, Node } from "prosemirror-model";
import { createContext, Fragment, useContext, useMemo, useState, type CSSProperties, type ReactNode } from "react";
import { countsRows, widthOf } from "../changes";
import { Diagram } from "../Diagram";
import { t } from "../i18n";
import type { Citation } from "../logic";
import { Picture } from "../ui";
import { numbersOf, type Counting } from "./numbers";
import { schema, shortCite, type Change } from "./schema";

const { nodes, marks } = schema;

type Shown = {
  counting: Counting;
  /** Whether the only heading of the first kind is the title. */
  isTitled: boolean;
  /** What stands before headings and names. */
  numbers: ReadonlyMap<Node, string>;
  /** The first part of each place that is different. */
  firsts: ReadonlyMap<number, Node>;
  /** The places that are taken back. */
  dropped: ReadonlySet<number>;
  /** Takes a place back, or keeps it after all. */
  onTurn: ((unit: number) => void) | null;
  /** Whether everything is shown, not only what is close to something different. */
  whole: boolean;
  /** The place where the user is. */
  here: number | null;
};

const Shown = createContext<Shown>(null!);

const changeOf = (node: Node) => node.attrs.change as Change | null;

const changes = new WeakMap<Node, boolean>();
/** Whether something is different in a part. */
function hasChange(node: Node): boolean {
  if (node.isText || node.isLeaf) return Boolean(changeOf(node));
  const known = changes.get(node);
  if (known !== undefined) return known;
  const found = Boolean(changeOf(node)) || (!node.inlineContent && node.children.some(hasChange));
  changes.set(node, found);
  return found;
}

type Props = {
  doc: Node;
  counting?: Counting;
  whole?: boolean;
  here?: number | null;
  dropped?: ReadonlySet<number>;
  onTurn?: (unit: number) => void;
};

const NONE: ReadonlySet<number> = new Set();

export function DocumentText({ doc, counting = null, whole = false, here = null, dropped = NONE, onTurn }: Props) {
  const numbers = useMemo(() => new Map(numbersOf(doc, counting).map(({ node, text }) => [node, text])), [doc, counting]);
  const firsts = useMemo(() => {
    const found = new Map<number, Node>();
    doc.descendants((node) => {
      const change = node.isText ? null : changeOf(node);
      if (change && !found.has(change.unit)) found.set(change.unit, node);
      return !node.isTextblock;
    });
    return found;
  }, [doc]);
  const isTitled = !counting && doc.children.filter(({ type, attrs }) => type === nodes.heading && attrs.level === 1).length === 1;
  return (
    <Shown value={{ counting, isTitled, numbers, firsts, dropped, onTurn: onTurn ?? null, whole, here }}>
      <div className="rich">
        <Blocks nodes={doc.children} outside />
      </div>
    </Shown>
  );
}

/** Takes a place back or keeps it. It stands at the first part of the place. */
function Turn({ of, unit }: { of: Node; unit: number }) {
  const { firsts, dropped, onTurn } = useContext(Shown);
  if (!onTurn || firsts.get(unit) !== of) return null;
  const word = dropped.has(unit) ? t("Giữ lại") : t("Bỏ");
  return (
    <button className="turn" aria-label={t("{0} chỗ sửa {1}", word, unit + 1)} onClick={() => onTurn(unit)}>
      {word}
    </button>
  );
}

/** The class of something that is different, and the number of its place. */
function useMarked(change: Change | null, className = ""): { className?: string; "data-unit"?: number } {
  const { dropped, here } = useContext(Shown);
  if (!change) return className ? { className } : {};
  const states = `${dropped.has(change.unit) ? " dropped" : ""}${here === change.unit ? " here" : ""}`;
  return { className: `${className} ${change.mark}${states}`.trim(), "data-unit": change.unit };
}

/** What is shown: parts, and how many are left out between them. */
type Piece = { at: number; node: Node } | { at: number; hidden: number };

/** Leaves out what is the same, and far from everything that is different. */
function useShortened(all: readonly Node[], isNear: (at: number) => boolean): [Piece[], (at: number) => void] {
  const { whole } = useContext(Shown);
  const [opened, setOpened] = useState<ReadonlySet<number>>(new Set());
  const pieces: Piece[] = [];
  for (let at = 0; at < all.length; ) {
    let end = at;
    while (end < all.length && !whole && !isNear(end)) end += 1;
    const hidden = end - at;
    if (hidden === 0) pieces.push({ at, node: all[at++]! });
    // A line that tells about one short line is no shorter.
    else if (opened.has(at) || (hidden === 1 && all[at]!.textContent.length < 80 && all[at]!.type !== nodes.diagram))
      for (; at < end; at += 1) pieces.push({ at, node: all[at]! });
    else {
      pieces.push({ at, hidden });
      at = end;
    }
  }
  return [pieces, (at) => setOpened((opened) => new Set([...opened, at]))];
}

const Gap = ({ children, onOpen }: { children: ReactNode; onOpen: () => void }) => (
  <button className="skipped" title={t("Hiện phần này")} onClick={onOpen}>
    {children}
  </button>
);

const isShort = (node: Node | undefined) => node?.type === nodes.paragraph || node?.type === nodes.heading || node?.type === nodes.caption;

/** Parts below each other. `outside` is for those of the whole document. */
function Blocks({ nodes: all, outside }: { nodes: readonly Node[]; outside?: boolean }) {
  const near = useMemo(() => {
    const near = all.map((node, at) => !outside || hasChange(node) || (isShort(node) && [all[at - 1], all[at + 1]].some((other) => other && hasChange(other))));
    // The heading above tells where in the document this is.
    all.forEach((node, at) => {
      if (!hasChange(node)) return;
      const heading = all.slice(0, at).findLastIndex(({ type }) => type === nodes.heading);
      if (heading >= 0) near[heading] = true;
    });
    return near;
  }, [all, outside]);
  const [pieces, open] = useShortened(all, (at) => near[at]!);
  const groups: { key: number; unit: number | null; nodes: Node[]; hidden: number }[] = [];
  for (const piece of pieces) {
    const [node, hidden] = "node" in piece ? [piece.node, 0] : [null, piece.hidden];
    const unit = (node && changeOf(node)?.unit) ?? null;
    const last = groups.at(-1);
    if (node && unit !== null && last?.unit === unit) last.nodes.push(node);
    else groups.push({ key: piece.at, unit, nodes: node ? [node] : [], hidden });
  }
  return groups.map(({ key, unit, nodes, hidden }) => {
    if (hidden > 0) {
      return (
        <Gap key={key} onOpen={() => open(key)}>
          {t("{0} phần giống nhau", hidden)}
        </Gap>
      );
    }
    return unit === null ? <Block key={key} node={nodes[0]!} /> : <Place key={key} unit={unit} nodes={nodes} />;
  });
}

/** Everything that belongs to one place that is different. */
function Place({ unit, nodes }: { unit: number; nodes: Node[] }) {
  const kinds = new Set(nodes.map((node) => changeOf(node)!.mark));
  const [mark] = kinds;
  const own = useMarked({ mark: kinds.size > 1 ? "changed" : mark!, unit }, "place");
  return (
    <div {...own}>
      <Turn of={nodes[0]!} unit={unit} />
      {nodes.map((node, at) => (kinds.size > 1 ? <Side key={at} node={node} /> : <Block key={at} node={node} />))}
    </div>
  );
}

/** One of two parts, of which one took the place of the other. */
function Side({ node }: { node: Node }) {
  const { mark } = changeOf(node)!;
  const isDrawn = node.type === nodes.diagram || node.type === nodes.figure;
  return (
    <div className={mark === "removed" ? "was" : "is"}>
      {isDrawn && <small>{mark === "removed" ? t("Trước") : t("Sau")}</small>}
      <Block node={node} />
    </div>
  );
}

const Number = ({ node }: { node: Node }) => {
  const { counting, numbers } = useContext(Shown);
  const number = numbers.get(node);
  return number ? <span className={counting === "slides" ? "tag" : "number"}>{number} </span> : null;
};

function Block({ node }: { node: Node }) {
  const { counting, isTitled } = useContext(Shown);
  const { attrs, type } = node;
  const words = () => <Words nodes={node.children} />;
  switch (type) {
    case nodes.heading: {
      const Tag = `h${attrs.level as 1 | 2 | 3 | 4 | 5 | 6}` as const;
      return (
        <Tag className={isTitled && attrs.level === 1 ? "main" : undefined}>
          <Number node={node} />
          {words()}
        </Tag>
      );
    }
    case nodes.bullets:
    case nodes.numbers:
      return <List node={node} />;
    case nodes.frame:
      if (attrs.look === "quote") {
        return (
          <blockquote>
            {counting === "slides" && <small>{t("Ghi chú của người nói")}</small>}
            <Blocks nodes={node.children} />
          </blockquote>
        );
      }
      return (
        <div className={attrs.look as string}>
          <Blocks nodes={node.children} />
        </div>
      );
    case nodes.listing:
      return <pre>{words()}</pre>;
    case nodes.caption:
      return (
        <p className="caption">
          <Number node={node} />
          {words()}
        </p>
      );
    case nodes.titled:
      return (
        <div className="titled">
          <Blocks nodes={[node.child(0)]} />
          <Table node={node.child(1)} />
        </div>
      );
    case nodes.figure:
      return (
        <figure>
          <Drawing kind={attrs.kind as string} text={attrs.text as string} />
          {node.childCount > 0 && (
            <figcaption>
              <Number node={node} />
              {words()}
            </figcaption>
          )}
        </figure>
      );
    case nodes.diagram:
      return <Diagram kind={attrs.kind as string} text={attrs.text as string} />;
    case nodes.contents:
      return <p className="automatic">{t("Mục lục được tạo khi xuất file")}</p>;
    case nodes.page_break:
      return (
        <div className="page-break">
          <span>{t("Sang trang mới")}</span>
        </div>
      );
    case nodes.other:
      return <p className="automatic">{attrs.label as string}</p>;
    case nodes.unseen:
      return null;
    case nodes.cover:
      return <div className="title-page">{node.children.map((fact, at) => (fact.childCount > 0 ? <Fact key={at} node={fact} /> : null))}</div>;
    case nodes.table:
      return <Table node={node} />;
    default:
      return <p>{words()}</p>;
  }
}

/** A picture, a diagram, or a drawing that only the finished PDF has. */
export function Drawing({ kind, text }: { kind: string; text: string }) {
  if (kind === "picture") return <Picture path={text} text="" />;
  if (kind === "drawing") return <p className="automatic">{t("Hình vẽ này hiện khi dựng PDF")}</p>;
  return <Diagram kind={kind} text={text} />;
}

function Fact({ node }: { node: Node }) {
  const change = changeOf(node);
  return (
    <div data-label={node.attrs.label} {...useMarked(change)}>
      {change && <Turn of={node} unit={change.unit} />}
      <Words nodes={node.children} />
    </div>
  );
}

function List({ node }: { node: Node }) {
  const { attrs, children } = node;
  const isNear = (at: number) => !hasChange(node) || [at - 1, at, at + 1].some((one) => children[one] && hasChange(children[one]));
  const [pieces, open] = useShortened(children, isNear);
  let number = (attrs.start as number | undefined) ?? 1;
  const items = pieces.map((piece) => {
    if ("hidden" in piece) {
      number += piece.hidden;
      return (
        <li key={piece.at} className="alike">
          <Gap onOpen={() => open(piece.at)}>{t("{0} mục giống nhau", piece.hidden)}</Gap>
        </li>
      );
    }
    const isGone = changeOf(piece.node)?.mark === "removed";
    return <Item key={piece.at} node={piece.node} number={node.type === nodes.numbers ? (isGone ? number : number++) : undefined} />;
  });
  if (node.type === nodes.numbers) return <ol style={attrs.style ? { listStyleType: attrs.style as string } : undefined}>{items}</ol>;
  return <ul className={(attrs.style as string | null) ?? undefined}>{items}</ul>;
}

function Item({ node, number }: { node: Node; number: number | undefined }) {
  const change = changeOf(node);
  return (
    <li value={number} {...useMarked(change)}>
      {change && <Turn of={node} unit={change.unit} />}
      <Blocks nodes={node.children} />
    </li>
  );
}

function Table({ node }: { node: Node }) {
  const { onTurn } = useContext(Shown);
  const rows = node.children;
  const width = widthOf(rows);
  const isFull = (row: Node) => row.childCount === 1 && width > 1;
  /** The names above the rows, and that of the table. */
  const isHead = (row: Node) => row.firstChild?.type === nodes.head;
  const near = useMemo(() => {
    if (!rows.some(hasChange)) return rows.map(() => true);
    const near = rows.map((row, at) => isHead(row) || [rows[at - 1], row, rows[at + 1]].some((one) => one && hasChange(one)));
    rows.forEach((row, at) => {
      if (!hasChange(row)) return;
      const group = rows.slice(0, at).findLastIndex(({ attrs }) => attrs.group > 0);
      if (group >= 0) near[group] = true;
    });
    return near;
  }, [rows]);
  const [pieces, open] = useShortened(rows, (at) => near[at]!);
  // The buttons of rows stand beside the table.
  const beside = Boolean(onTurn) && rows.some((row) => changeOf(row));
  const depths = [...new Set(rows.map(({ attrs }) => attrs.group as number).filter(Boolean))].sort((one, other) => one - other);
  return (
    <div className="scroll">
      <table className={countsRows(rows, 0, width) ? "numbered" : undefined}>
        <tbody>
          {pieces.map((piece) => {
            if ("hidden" in piece) {
              return (
                <tr key={piece.at} className="alike">
                  {beside && <td className="beside" />}
                  <td colSpan={width}>
                    <Gap onOpen={() => open(piece.at)}>{t("{0} dòng giống nhau", piece.hidden)}</Gap>
                  </td>
                </tr>
              );
            }
            const { group } = piece.node.attrs as { group: number };
            return (
              <Row key={piece.at} node={piece.node} beside={beside} isName={isHead(piece.node) && isFull(piece.node)} level={group ? depths.indexOf(group) : null} />
            );
          })}
        </tbody>
      </table>
    </div>
  );
}

function Row({ node, beside, isName, level }: { node: Node; beside: boolean; isName: boolean; level: number | null }) {
  const change = changeOf(node);
  const own = useMarked(change);
  return (
    <tr {...own} data-row={isName ? "title" : undefined} data-level={level ?? undefined}>
      {beside && <td className="beside">{change && <Turn of={node} unit={change.unit} />}</td>}
      {node.children.map((cell, at) => (
        <Cell key={at} node={cell} row={change?.unit ?? null} level={level} />
      ))}
    </tr>
  );
}

function Cell({ node, row, level }: { node: Node; row: number | null; level: number | null }) {
  const { colspan, rowspan, align } = node.attrs;
  const change = changeOf(node);
  // Whatever happened to its row is shown there.
  const isOwn = change !== null && change.unit !== row;
  const own = useMarked(isOwn ? change : null);
  const Tag = node.type === nodes.head ? "th" : "td";
  const style: CSSProperties = { ...(align && { textAlign: align }), ...(level && { paddingLeft: `${level * 1.1 + 0.6}em` }) };
  return (
    <Tag {...own} colSpan={colspan > 1 ? colspan : undefined} rowSpan={rowspan > 1 ? rowspan : undefined} style={style}>
      {isOwn && <Turn of={node} unit={change.unit} />}
      <Words nodes={node.children} />
    </Tag>
  );
}

const isMark = ({ type }: Mark) => type === marks.added || type === marks.removed;

/** Text with everything that stands in its lines. What is new or gone is one piece, whatever is in it. */
function Words({ nodes: all }: { nodes: readonly Node[] }) {
  const { dropped } = useContext(Shown);
  const runs: { mark: Mark | undefined; nodes: Node[] }[] = [];
  for (const node of all) {
    const mark = node.marks.find(isMark);
    const last = runs.at(-1);
    if (last && (last.mark === mark || (mark && last.mark?.eq(mark)))) last.nodes.push(node);
    else runs.push({ mark, nodes: [node] });
  }
  return runs.map(({ mark, nodes }, at) => {
    const inside = nodes.map((node, at) => <Word key={at} node={node} />);
    if (!mark) return <Fragment key={at}>{inside}</Fragment>;
    const Tag = mark.type === marks.added ? "ins" : "del";
    return (
      <Tag key={at} className={dropped.has(mark.attrs.unit as number) ? "dropped" : undefined}>
        {inside}
      </Tag>
    );
  });
}

function Word({ node }: { node: Node }): ReactNode {
  const { attrs } = node;
  let shown: ReactNode = node.text;
  if (node.type === nodes.line_break) return <br />;
  if (node.type === nodes.soft_break) return " ";
  if (node.type === nodes.cite) {
    shown = (
      <span className="cite" title={t("Nguồn: {0}", attrs.path as string)}>
        {shortCite(attrs as Citation)}
      </span>
    );
  } else if (node.type === nodes.image) shown = <Picture path={attrs.path as string} text={attrs.text as string} />;
  else if (node.type === nodes.sign) shown = attrs.label as string;
  for (const mark of node.marks) {
    if (mark.type === marks.strong) shown = <strong>{shown}</strong>;
    else if (mark.type === marks.em) shown = <em>{shown}</em>;
    else if (mark.type === marks.strike) shown = <s>{shown}</s>;
    else if (mark.type === marks.code) shown = <code>{shown}</code>;
    else if (mark.type === marks.look && mark.attrs.style) shown = <span style={styleOf(mark.attrs.style as string)}>{shown}</span>;
  }
  return shown;
}

/** React wants a style in parts. */
const styleOf = (written: string): CSSProperties =>
  Object.fromEntries(
    written
      .split(";")
      .map((one) => one.split(":").map((part) => part.trim()))
      .filter(([name, value]) => name && value)
      .map(([name, value]) => [name!.replace(/-(\w)/g, (_, letter: string) => letter.toUpperCase()), value]),
  );
