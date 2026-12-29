// The buttons above a document that people change, as they know them from Word, Excel and PowerPoint.
import type { Command, EditorState } from "prosemirror-state";
import { NodeSelection } from "prosemirror-state";
import { redo, undo } from "prosemirror-history";
import { useState } from "react";
import { t } from "../i18n";
import { keyed } from "../system";
import { Icon, Menu, Panel, type IconName, type Item } from "../ui";
import {
  hasLook,
  indent,
  insert,
  listAt,
  newContents,
  newNote,
  newPage,
  outdent,
  setStyle,
  styleAt,
  stylesOf,
  toggle,
  toggleList,
  type Kind,
  type ListKind,
} from "./commands";
import { copyPart, movePart, newCard, newPart, partAt, removePart, speak } from "./parts";
import { schema } from "./schema";
import * as tables from "./tables";

const { nodes } = schema;

export type Run = (command: Command) => void;
type Props = { state: EditorState; kind: Kind; run: Run };

type ToolProps = { icon: IconName; text: string; keys?: string; on?: boolean; disabled?: boolean; onClick: () => void };

function Tool({ icon, text, keys, on, disabled, onClick }: ToolProps) {
  return (
    <button className="icon" aria-label={text} title={keys ? `${text} (${keyed(keys)})` : text} aria-pressed={on} disabled={disabled} onClick={onClick}>
      <Icon name={icon} />
    </button>
  );
}

/** The caret stays in the text when people click on a button. What opens above that is somewhere else on the page. */
const holdCaret = (event: React.MouseEvent) => event.currentTarget.contains(event.target as Element) && event.preventDefault();

/** Takes back what was done last, or does it again. */
export function Steps({ state, run }: Pick<Props, "state" | "run">) {
  return (
    <span className="back-again" onMouseDown={holdCaret}>
      <Tool icon="undo" text={t("Hoàn tác")} keys="Ctrl + Z" disabled={!undo(state)} onClick={() => run(undo)} />
      <Tool icon="redo" text={t("Làm lại")} keys="Ctrl + Y" disabled={!redo(state)} onClick={() => run(redo)} />
    </span>
  );
}

type Act = { text: string; icon: IconName; act: Command };

/** What can be done now, under one heading. */
const possible = (state: EditorState, run: Run, group: string, acts: Act[]): Item[] =>
  acts.filter(({ act }) => act(state)).map(({ act, ...item }) => ({ ...item, group, act: () => run(act) }));

/** What people can do with the table that has the caret. */
export function tableItems(state: EditorState, kind: Kind, run: Run): Item[] {
  const all = (group: string, ...acts: Act[]) => possible(state, run, group, acts);
  const level = tables.groupAt(state);
  return [
    ...all(
      t("Dòng"),
      { text: t("Chèn dòng phía trên"), icon: "rowAbove", act: tables.rowBefore },
      { text: t("Chèn dòng phía dưới"), icon: "rowBelow", act: tables.rowAfter },
      { text: t("Chuyển dòng lên"), icon: "send", act: tables.moveRow(-1) },
      { text: t("Chuyển dòng xuống"), icon: "lower", act: tables.moveRow(1) },
      { text: t("Xóa dòng"), icon: "trash", act: tables.removeRow },
    ),
    ...all(
      t("Cột§table"),
      { text: t("Chèn cột bên trái"), icon: "columnLeft", act: tables.columnBefore },
      { text: t("Chèn cột bên phải"), icon: "columnRight", act: tables.columnAfter },
      { text: t("Chuyển cột sang trái"), icon: "toLeft", act: tables.moveColumn(-1) },
      { text: t("Chuyển cột sang phải"), icon: "toRight", act: tables.moveColumn(1) },
      { text: t("Xóa cột"), icon: "trash", act: tables.removeColumn },
    ),
    ...(kind === "pdf"
      ? all(t("Ô"), { text: t("Gộp ô"), icon: "join", act: tables.joinCells }, { text: t("Tách ô"), icon: "divide", act: tables.splitCell })
      : all(
          t("Nhóm dòng"),
          { text: t("Chèn tên nhóm phía trên"), icon: "group", act: tables.addGroup },
          { text: t("Lên cấp trên"), icon: "outward", act: tables.setGroup(level - 1) },
          { text: t("Xuống cấp dưới"), icon: "inward", act: tables.setGroup(level + 1) },
        )),
    ...all(t("Bảng"), ...(kind === "pdf" ? [{ text: tables.isNamed(state) ? t("Bỏ tên bảng") : t("Đặt tên bảng"), icon: "text" as const, act: tables.nameTable }] : []), {
      text: t("Xóa bảng"),
      icon: "trash",
      act: tables.removeTable,
    }),
  ];
}

const slideItems = (state: EditorState, run: Run): Item[] => {
  const at = partAt(state, "slides");
  return [
    ...possible(state, run, t("Thêm"), [
      { text: t("Slide mới"), icon: "keep", act: newPart("slides") },
      { text: t("Thẻ trên slide này"), icon: "card", act: newCard },
      { text: t("Ghi chú của người nói"), icon: "talk", act: speak },
    ]),
    ...possible(state, run, t("Slide này"), [
      { text: t("Nhân bản"), icon: "duplicate", act: copyPart("slides", at) },
      { text: t("Chuyển lên"), icon: "send", act: movePart("slides", at, -1) },
      { text: t("Chuyển xuống"), icon: "lower", act: movePart("slides", at, 1) },
      { text: t("Xóa slide"), icon: "trash", act: removePart("slides", at) },
    ]),
  ];
};

const [ROWS, COLUMNS] = [8, 8];

/** Chooses how large a new table is. */
function Sizes({ onChoose }: { onChoose: (rows: number, columns: number) => void }) {
  const [[rows, columns], setSize] = useState([0, 0]);
  const step = (event: React.KeyboardEvent) => {
    const by = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -COLUMNS, ArrowDown: COLUMNS }[event.key];
    const all = [...event.currentTarget.children] as HTMLElement[];
    const next = by && all[all.indexOf(document.activeElement as HTMLElement) + by];
    if (!next) return;
    event.preventDefault();
    next.focus();
  };
  return (
    <>
      <p role="status">{rows > 0 ? t("{0} cột × {1} dòng", columns, rows) : t("Chọn cỡ bảng")}</p>
      <div className="sizes" style={{ gridTemplateColumns: `repeat(${COLUMNS}, 1fr)` }} onKeyDown={step} onMouseLeave={() => setSize([0, 0])}>
        {Array.from({ length: ROWS * COLUMNS }, (_, at) => {
          const [row, column] = [Math.floor(at / COLUMNS) + 1, (at % COLUMNS) + 1];
          return (
            <button
              key={at}
              className={row <= rows && column <= columns ? "on" : undefined}
              aria-label={t("Bảng {0} cột, {1} dòng", column, row)}
              onMouseEnter={() => setSize([row, column])}
              onFocus={() => setSize([row, column])}
              onClick={() => onChoose(row, column)}
            />
          );
        })}
      </div>
    </>
  );
}

/** What the caret is in when it is in no paragraph. */
function whereabouts({ selection }: EditorState): string {
  const { type } = selection instanceof NodeSelection ? selection.node : selection.$from.parent;
  if (type === nodes.cell || type === nodes.head || type === nodes.table || type === nodes.row) return t("Trong bảng");
  if (type === nodes.caption) return selection.$from.node(-1).type === nodes.titled ? t("Tên bảng") : t("Tiêu đề khung");
  if (type === nodes.figure) return selection instanceof NodeSelection ? t("Hình") : t("Tên hình");
  if (type === nodes.fact) return t("Trang bìa");
  if (type === nodes.diagram || type === nodes.image) return t("Hình");
  return type === nodes.listing ? t("Đoạn mã") : t("Đang chọn");
}

/** Makes a new part of the document, or changes its tables and slides. */
export function Inserts({ state, kind, run, onPicture }: Props & { onPicture: () => void }) {
  const more = (): Item[] => [
    { text: t("Ảnh"), icon: "picture", act: onPicture },
    ...(kind === "pdf" ? [{ text: t("Khung lưu ý"), icon: "notes" as const, act: () => run(insert(kind, newNote("Lưu ý"))) }] : []),
    { text: t("Sang trang mới"), icon: "pageBreak", act: () => run(insert(kind, newPage())) },
    { text: t("Mục lục"), icon: "contents", act: () => run(insert(kind, newContents())) },
  ];
  const face = (icon: IconName, text: string) => (
    <>
      <Icon name={icon} /> <span>{text}</span>
    </>
  );
  return (
    <div className="toolbar" role="toolbar" aria-label={t("Chèn vào tài liệu")} onMouseDown={holdCaret}>
      {kind === "slides" && (
        <Menu label={t("Slide")} className="quiet" items={() => slideItems(state, run)}>
          {face("present", t("Slide"))} <Icon name="down" />
        </Menu>
      )}
      {tables.isInTable(state) ? (
        <Menu label={t("Bảng")} className="quiet" items={() => tableItems(state, kind, run)}>
          {face("table", t("Bảng"))} <Icon name="down" />
        </Menu>
      ) : (
        <Panel label={t("Chèn bảng")} className="quiet" face={face("table", t("Bảng"))}>
          {(close) => (
            <Sizes
              onChoose={(rows, columns) => {
                close();
                run(insert(kind, tables.newTable(rows, columns, kind === "pdf")));
              }}
            />
          )}
        </Panel>
      )}
      {kind === "word" || kind === "pdf" ? (
        <Menu label={t("Chèn")} className="quiet" items={more}>
          {face("attach", t("Chèn"))} <Icon name="down" />
        </Menu>
      ) : (
        <button className="quiet" aria-label={t("Chèn ảnh")} title={t("Chèn ảnh")} onClick={onPicture}>
          {face("picture", t("Ảnh"))}
        </button>
      )}
    </div>
  );
}

/** How the text looks. */
export function Tools({ state, kind, run }: Props) {
  const styles = stylesOf(state.doc, kind);
  const level = state.selection instanceof NodeSelection ? null : styleAt(state);
  const style = level === null ? whereabouts(state) : (styles.find((one) => one.level === level)?.name ?? t("Tiêu đề nhỏ"));
  const list = listAt(state);
  const look = (icon: IconName, text: string, keys: string, name: "strong" | "em" | "strike") => (
    <Tool icon={icon} text={text} keys={keys} on={hasLook(state, name)} onClick={() => run(toggle(name))} />
  );
  const lines = (icon: IconName, text: string, keys: string, kind: ListKind) => (
    <Tool icon={icon} text={text} keys={keys} on={list === kind} disabled={!list && !toggleList(kind)(state)} onClick={() => run(toggleList(kind))} />
  );
  const styleItems = () =>
    styles
      .filter((one) => one.level === level || setStyle(one.level)(state))
      .map(({ level: own, name }) => ({ text: name, chosen: own === level, act: () => run(setStyle(own)) }));
  return (
    <div className="toolbar formats" role="toolbar" aria-label={t("Định dạng chữ")} onMouseDown={holdCaret}>
      {styles.length > 0 && (
        <span>
          <Menu label={t("Kiểu đoạn")} title={t("Kiểu đoạn: {0}", style)} className="quiet style" items={styleItems}>
            <b>{style}</b> <Icon name="down" />
          </Menu>
        </span>
      )}
      <span>
        {look("bold", t("In đậm"), "Ctrl + B", "strong")}
        {look("italic", t("In nghiêng"), "Ctrl + I", "em")}
        {look("struck", t("Gạch ngang chữ"), "", "strike")}
      </span>
      {kind !== "excel" && (
        <span>
          {lines("list", t("Gạch đầu dòng"), "Ctrl + Shift + 8", "bullets")}
          {lines("numbers", t("Danh sách đánh số"), "Ctrl + Shift + 7", "numbers")}
          <Tool icon="outward" text={t("Giảm cấp")} keys="Shift + Tab" disabled={!list} onClick={() => run(outdent)} />
          <Tool icon="inward" text={t("Tăng cấp")} keys="Tab" disabled={!list || !indent(state)} onClick={() => run(indent)} />
        </span>
      )}
    </div>
  );
}
