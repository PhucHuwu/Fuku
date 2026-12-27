import { TextSelection } from "prosemirror-state";
import { expect, test } from "vitest";
import { hasLook, insert, move, newContents, newNote, newPage, newPicture, removeThing, setStyle, styleAt, toggle, toggleList } from "./commands";
import { desk } from "./desk";
import { placeWith } from "./editing";
import { copyPart, goToPart, goToPlace, moveIn, movePart, nameSheet, newCard, newPart, partAt, partsOf, removePart, speak } from "./parts";
import { addGroup, columnAfter, isNamed, joinCells, moveColumn, moveRow, nameTable, newTable, removeColumn, removeRow, removeTable, rowAfter, rowBefore, splitCell } from "./tables"; // prettier-ignore

test("what nobody touches stays letter by letter", () => {
  const text = "# Tên\n\nMột dòng\nrồi hai  dòng.\n\n* a\n* b\n\n| A | B |\n|:--|--:|\n|  1 | x |\n";
  expect(desk(text).text).toBe(text);
  expect(desk(text).at("Tên").type(" mới").text).toBe(text.replace("# Tên", "# Tên mới"));
  // The end of a line is a space for whoever writes.
  expect(desk(text).at("rồi hai").type("<Backspace>").text).toBe(text.replace("Một dòng\nrồi hai  dòng.", "Một dòng rồi ha  dòng."));
});

test("words, paragraphs and lines", () => {
  expect(desk("Một hai.\n").at("Một").type(" rưỡi<Enter>rồi").shown).toBe("Một rưỡi\n\nrồi‸ hai.");
  expect(desk("Một hai.\n").at("hai.").type("<Enter><Enter>ba").shown).toBe("Một hai.\n\nba‸");
  expect(desk("Một hai.\n").at("Một").type("<Shift-Enter>").shown).toBe("Một<br>‸ hai.");
  expect(desk("# Tên\n\nMột.\n").at("Tên").type("<Enter>Mới").shown).toBe("# Tên\n\nMới‸\n\nMột.");
  expect(desk("# Tên\n\nMột.\n").before("Tên").type("<Enter>").shown).toBe("# ‸Tên\n\nMột.");
});

test("paragraphs are joined where that says something", () => {
  expect(desk("Một.\n\nHai.\n").before("Hai").type("<Backspace>").shown).toBe("Một.‸Hai.");
  expect(desk("Một.\n\nHai.\n").at("Một.").type("<Delete>").shown).toBe("Một.‸Hai.");
  // Behind a heading, the words get its style, as in Word. An empty one only disappears.
  expect(desk("## Tên\n\nHai.\n").before("Hai").type("<Backspace>").shown).toBe("## Tên‸Hai.");
  expect(desk("Một.\n\n## Tên\n").at("Một.").type("<Enter>").before("Tên").type("<Backspace>").shown).toBe("Một.\n\n## ‸Tên");
  expect(desk("Một.\n\n## Tên\n").at("Một.").type("<Enter><Delete>").shown).toBe("Một.\n\n## ‸Tên");
  // Behind a list, they belong to its last item.
  expect(desk("- a\n- b\n\nHai.\n").before("Hai").type("<Backspace>").shown).toBe("- a\n- b‸Hai.");
  expect(desk("- a\n- b\n\nHai.\n").at("b").type("<Delete>").shown).toBe("- a\n- b‸Hai.");
  expect(desk("Một.\n\n- a\n- b\n").at("Một.").type("<Delete>").shown).toBe("Một.‸a\n\n- b");
  // What nobody sees stays.
  expect(desk("Một.\n\n<!-- ghi chú -->\n\nHai.\n").before("Hai").type("<Backspace>").shown).toBe("Một.‸Hai.\n\n<!-- ghi chú -->");
  // At the beginning of the document, a heading becomes text.
  expect(desk("# Tên\n\nMột.\n").before("Tên").type("<Backspace>").shown).toBe("‸Tên\n\nMột.");
  expect(desk("Một.\n").before("Một").type("<Backspace>").shown).toBe("‸Một.");
});

test("a text does not run into the one below when it changes its kind", () => {
  expect(desk("## A\nMột.\n").at("A").do(setStyle(0)).text).toBe("A\n\nMột.\n");
  expect(desk("\\section{A}\nMột.\n", "pdf").at("A").do(setStyle(0)).text).toBe("A\n\nMột.\n");
  // Nor does a list whose first item is empty now.
  expect(desk("- a\n  - b\n  - c\n").at("b").type("<Backspace>").text).toBe("- a\n\n  -\n  - c\n");
  // Lines of code keep their ends in a text.
  expect(desk("Một\n\n```\na\nb\n```\n").mark("ột", "a").type("<Delete>").text).toBe("M<br>b\n");
  expect(desk("## A\n").at("A").type(" #").text).toBe("## A \\#\n");
});

test("a key never takes away what is not in sight", () => {
  const book = "Trước\n\n| A | B |\n|---|---|\n| 1 | x |\n\nSau.\n";
  expect(desk(book).before("Sau").type("<Backspace>").shown).toBe(book.replace("| 1 | x |", "| 1 | x‸ |").trimEnd());
  expect(desk(book).at("Trước").type("<Delete>").shown).toBe(book.replace("| A |", "| ‸A |").trimEnd());
  expect(desk(book).before("A").type("<Backspace>").shown).toBe(book.replace("| A |", "| ‸A |").trimEnd());
  expect(desk(book).at("x").type("<Delete>").text).toBe(book);
  const deck = "Một.\n\n---\n\n[TOC]\n\n```states\nA -> B\n```\n\nHai.\n";
  expect(desk(deck).at("Một.").type("<Delete>").shown).toBe("Một.‸\n\n[TOC]\n\n```states\nA -> B\n```\n\nHai.");
  // The first key selects a picture, and the second one takes it away.
  expect(desk(deck).before("Hai").type("<Backspace>").shown).toBe(`[diagram] ${deck}`);
  expect(desk(deck).before("Hai").type("<Backspace><Backspace>").text).toBe("Một.\n\n---\n\n[TOC]\n\nHai.\n");
});

test("signs that nobody sees do not stop a key", () => {
  const text = "Một<!-- a --> hai.\n";
  expect(desk(text).before(" hai").type("<Backspace>").text).toBe("Mộ<!-- a --> hai.\n");
  expect(desk(text).at("Một").type("<Delete>").text).toBe("Một<!-- a -->hai.\n");
  expect(desk("Trước.\n\n<b>Hai</b>.\n").before("Hai").type("<Backspace>").text).toBe("Trước.<b>Hai</b>.\n");
});

test("styles of paragraphs", () => {
  const text = "# Tên\n\nMột.\n\n- a\n- b\n- c\n\nHai.\n";
  expect(desk(text).at("Một").do(setStyle(2)).shown).toBe("# Tên\n\n## Một‸.\n\n- a\n- b\n- c\n\nHai.");
  expect(desk(text).at("Tên").do(setStyle(0)).shown).toBe("Tên‸\n\nMột.\n\n- a\n- b\n- c\n\nHai.");
  // A heading stands in no list, and several paragraphs can become one at once.
  expect(desk(text).at("b").do(setStyle(3)).shown).toBe("# Tên\n\nMột.\n\n- a\n\n### b‸\n\n- c\n\nHai.");
  expect(desk(text).mark("Một", "Hai").do(setStyle(2)).text).toBe("# Tên\n\n## Một.\n\n## a\n\n## b\n\n## c\n\n## Hai.\n");
  expect(desk(text).at("Tên").can(setStyle(1))).toBe(false);
  expect(styleAt(desk(text).at("Tên").work.state)).toBe(1);
  expect(styleAt(desk(text).at("b").work.state)).toBe(0);
  expect(styleAt(desk("| A |\n|---|\n| 1 |\n").at("1").work.state)).toBe(null);
  expect(desk("| A |\n|---|\n| 1 |\n").at("1").can(setStyle(1))).toBe(false);
});

test("bold, italic and crossed out", () => {
  expect(desk("Một hai ba.\n").mark("hai").do(toggle("strong")).text).toBe("Một **hai** ba.\n");
  expect(desk("Một **hai** ba.\n").mark("hai").do(toggle("strong")).text).toBe("Một hai ba.\n");
  expect(desk("Một.\n").at("Một").type("<Ctrl-b> hai<Ctrl-b> ba").text).toBe("Một **hai** ba.\n");
  expect(desk("Một.\n").mark("Một").type("<Ctrl-i>").do(toggle("strike")).text).toBe("*~~Một~~*.\n");
  expect(hasLook(desk("Một **hai** ba.\n").mark("hai").work.state, "strong")).toBe(true);
  expect(hasLook(desk("Một **hai** ba.\n").mark("hai", "ba").work.state, "strong")).toBe(false);
  expect(hasLook(desk("Một **hai** ba.\n").at("ha").work.state, "strong")).toBe(true);
});

test("lists begin and end as in Word", () => {
  expect(desk("Một.\n").at("Một.").type("<Enter>- a<Enter>b<Enter><Enter>Hết").shown).toBe("Một.\n\n- a\n- b\n\nHết‸");
  expect(desk("Một.\n").at("Một.").type("<Enter>1. a<Enter>b").shown).toBe("Một.\n\n1. a\n2. b‸");
  expect(desk("Một.\n").at("Một.").type("<Enter>3) a<Enter>b").shown).toBe("Một.\n\n3. a\n4. b‸");
  expect(desk("- a\n- b\n").at("a").type("<Enter><Tab>a1<Enter>a2<Enter><Enter>").shown).toBe("- a\n  - a1\n  - a2\n- ‸\n- b");
  expect(desk("- a\n- b\n- c\n").at("b").type("<Tab>").shown).toBe("- a\n  - b‸\n- c");
  expect(desk("- a\n  - b\n- c\n").at("b").type("<Shift-Tab>").shown).toBe("- a\n- b‸\n- c");
  // The first Backspace takes away the sign in front, and the second one joins the paragraphs.
  expect(desk("- a\n- b\n- c\n").before("b").type("<Backspace>").shown).toBe("- a\n\n‸b\n\n- c");
  expect(desk("- a\n- b\n- c\n").before("b").type("<Backspace><Backspace>").shown).toBe("- a‸b\n- c");
  // What comes after a paragraph is counted on.
  expect(desk("1. a\n2. b\n3. c\n4. d\n").at("b").type("<Enter><Enter>Giữa").shown).toBe("1. a\n2. b\n\nGiữa‸\n\n3. c\n4. d");
  // A sign can also be what somebody wants to write.
  expect(desk("Một.\n").at("Một.").type("<Enter>- <Backspace>").shown).toBe("Một.\n\n\\- ‸");
  // One that was typed as a dash within a text is none.
  expect(desk("Một.\n").at("Một.").type(" - hai").text).toBe("Một. - hai\n");
});

test("the buttons for lists", () => {
  const text = "Một.\n\nHai.\n\nBa.\n";
  expect(desk(text).mark("Một", "Hai").do(toggleList("bullets")).text).toBe("- Một.\n- Hai.\n\nBa.\n");
  expect(desk(text).mark("Một", "Hai").do(toggleList("bullets"), toggleList("numbers")).text).toBe("1. Một.\n2. Hai.\n\nBa.\n");
  expect(desk(text).mark("Một", "Hai").do(toggleList("bullets"), toggleList("bullets")).text).toBe(text);
  expect(desk("## Một\n").at("Một").do(toggleList("numbers")).text).toBe("1. Một\n");
  expect(desk("| A |\n|---|\n| 1 |\n").at("1").can(toggleList("bullets"))).toBe(false);
});

test("something new comes below the paragraph with the caret", () => {
  const text = "Một.\n\nHai.\n";
  expect(desk(text).at("Mộ").do(insert("word", newPage())).shown).toBe("Một.\n\n---\n\n‸Hai.");
  expect(desk(text).at("Hai.").do(insert("word", newPage())).shown).toBe("Một.\n\nHai.\n\n---\n\n‸");
  expect(desk(text).at("Hai.").type("<Enter>").do(insert("word", newContents())).type("Ba").shown).toBe("Một.\n\nHai.\n\n[TOC]\n\nBa‸");
  expect(
    desk(text)
      .at("Một.")
      .do(insert("word", newTable(2, 2)))
      .type("A<Tab>B<Tab>1").shown,
  ).toBe("Một.\n\n| A | B |\n|---|---|\n| 1‸ |  |\n\nHai.");
  expect(
    desk(text)
      .at("Một.")
      .do(insert("word", newPicture("anh/man-hinh.png", "word"))).shown,
  ).toBe("Một.\n\n![](anh/man-hinh.png)\n\n‸Hai.");
  // It belongs to the item of a list, but never to a cell.
  expect(
    desk("- a\n- b\n")
      .at("a")
      .do(insert("word", newPicture("a.png", "word"))).text,
  ).toBe("- a\n\n  ![](a.png)\n- b\n");
  expect(desk("- a\n- b\n").at("a").do(insert("word", newPage())).shown).toBe("- a\n- b\n\n---\n\n‸");
  expect(
    desk("| A |\n|---|\n| 1 |\n\nHai.\n")
      .at("1")
      .do(insert("word", newPicture("a.png", "word"))).shown,
  ).toBe("| A |\n|---|\n| 1 |\n\n![](a.png)\n\n‸Hai.");
});

test("paragraphs, items and rows move with a key", () => {
  const text = "# A\n\nMột.\n\n<!-- x -->\n\n- a\n- b\n";
  expect(desk(text).at("Một.").type("<Alt-Shift-ArrowUp>").shown).toBe("Một.‸\n\n# A\n\n<!-- x -->\n\n- a\n- b");
  expect(desk(text).at("Một.").type("<Alt-Shift-ArrowDown>").shown).toBe("# A\n\n<!-- x -->\n\n- a\n- b\n\nMột.‸");
  expect(desk(text).at("b").type("<Alt-Shift-ArrowUp>").shown).toBe("# A\n\nMột.\n\n<!-- x -->\n\n- b‸\n- a");
  expect(desk(text).at("a").can(move(-1))).toBe(false);
});

test("a picture takes its name along", () => {
  const [drawing, name] = ["```states\nA -> B\n```", "*Hình 1. Vòng đời*"];
  const chosen = () => desk(`Một.\n\n${drawing}\n\n${name}\n\nHai.\n\n![](a.png)\n\n*Hình 2. Màn hình*\n\nBa.\n`).before("Hình 1").type("<Backspace>");
  const picture = "![](a.png)\n\n*Hình 2. Màn hình*";
  expect(chosen().shown).toMatch(/^\[diagram\]/);
  expect(chosen().do(move(-1)).text).toBe(`${drawing}\n\n${name}\n\nMột.\n\nHai.\n\n${picture}\n\nBa.\n`);
  expect(chosen().do(move(1)).text).toBe(`Một.\n\nHai.\n\n${drawing}\n\n${name}\n\n${picture}\n\nBa.\n`);
  // It never comes between another picture and its name.
  expect(chosen().do(move(1), move(1)).text).toBe(`Một.\n\nHai.\n\n${picture}\n\n${drawing}\n\n${name}\n\nBa.\n`);
  expect(chosen().do(removeThing).text).toBe(`Một.\n\nHai.\n\n${picture}\n\nBa.\n`);
});

test("the caret begins where the user was reading", () => {
  const { doc } = desk("# Tên\n\nKhách đặt lịch.\n\n## Hai\n\n| Mã | Tên |\n|---|---|\n| BR01 | Khách đặt lịch. |\n");
  const holder = (words: string, share: number) => doc.resolve(placeWith(doc, { words, share })).parent;
  expect(holder("Khách đặt lịch", 0.2).type.name).toBe("paragraph");
  expect(holder("Khách đặt lịch", 0.9).type.name).toBe("cell");
  expect(holder("  ", 0).type.name).toBe("doc");
  // Something that cannot hold a caret is passed over.
  const deck = "```states\nA -> B\n```\n\nMột.\n";
  expect(desk(deck).shown).toBe("```states\nA -> B\n```\n\n‸Một.");
  expect(desk(deck).do(goToPlace(999)).shown).toBe("```states\nA -> B\n```\n\nMột.‸");
});

test("undo goes back step by step", () => {
  const text = "- a\n- b\n- c\n";
  expect(desk(text).before("b").type("<Backspace><Ctrl-z>").text).toBe(text);
  expect(desk(text).before("b").type("<Backspace><Ctrl-z><Ctrl-y>").text).toBe("- a\n\nb\n\n- c\n");
});

const CASES = `| STT | Mã | Bước |
|---|---|---|
| # Đăng nhập |
| 1 | TC-01 | Mở |
| 2 | TC-02 | Nhập |
| # Tìm sách |
| 3 | TC-03 | Gõ |

Mã TC-07 đã bỏ.
`;

test("rows of a table are counted and get the next code", () => {
  expect(desk(CASES).at("Mở").do(rowAfter).type("Đọc").text).toBe(
    CASES.replace("| 2 | TC-02 | Nhập |", "| 2 | TC-08 | Đọc |\n| 3 | TC-02 | Nhập |").replace("| 3 | TC-03", "| 4 | TC-03"),
  );
  expect(desk(CASES).at("Mở").do(rowBefore).shown).toBe(
    CASES.replace("| 1 | TC-01 | Mở |\n| 2 |", "| 1 | TC-08 | ‸ |\n| 2 | TC-01 | Mở |\n| 3 |").replace("| 3 | TC-03", "| 4 | TC-03").trimEnd(),
  );
  expect(desk(CASES).at("Nhập").do(removeRow).text).toBe(CASES.replace("| 2 | TC-02 | Nhập |\n", "").replace("| 3 | TC-03", "| 2 | TC-03"));
  // At the end, Tab makes a new row.
  expect(desk(CASES).at("Gõ").type("<Tab>Chọn").text).toBe(CASES.replace("| 3 | TC-03 | Gõ |", "| 3 | TC-03 | Gõ |\n| 4 | TC-08 | Chọn |"));
  // Without an order, nothing is counted.
  expect(desk("| A | B |\n|---|---|\n| 5 | x |\n| 9 | y |\n").at("x").do(rowAfter).text).toBe("| A | B |\n|---|---|\n| 5 | x |\n|  |  |\n| 9 | y |\n");
  expect(desk("| STT | Tên |\n|---|---|\n| 1 | x |\n").at("x").do(rowAfter).text).toBe("| STT | Tên |\n|---|---|\n| 1 | x |\n| 2 |  |\n");
});

test("numbers that begin again in each group", () => {
  const text = "| No | A |\n|---|---|\n| # Một |\n| 1 | x |\n| 2 | y |\n| # Hai |\n| 1 | z |\n";
  expect(desk(text).at("x").do(rowAfter).text).toBe(text.replace("| 2 | y |", "| 2 |  |\n| 3 | y |"));
  expect(desk(text).at("z").do(rowBefore).text).toBe(text.replace("| 1 | z |", "| 1 |  |\n| 2 | z |"));
});

test("rows move, but not above the names of the columns", () => {
  expect(desk(CASES).at("Mở").do(moveRow(1)).text).toBe(CASES.replace("| 1 | TC-01 | Mở |\n| 2 | TC-02 | Nhập |", "| 1 | TC-02 | Nhập |\n| 2 | TC-01 | Mở |"));
  expect(desk(CASES).at("Gõ").do(moveRow(-1)).text).toBe(CASES.replace("| # Tìm sách |\n| 3 | TC-03 | Gõ |", "| 3 | TC-03 | Gõ |\n| # Tìm sách |"));
  expect(desk(CASES).at("Đăng nhập").can(moveRow(-1))).toBe(false);
  expect(desk(CASES).at("Gõ").can(moveRow(1))).toBe(false);
  expect(desk(CASES).at("STT").can(rowBefore)).toBe(false);
  expect(desk(CASES).at("STT").can(moveRow(1))).toBe(false);
});

test("the name of a table and those of its columns stay what they are", () => {
  const text = "| Bảng giá | |\n|---|---|\n| **Tên** | **Giá** |\n| Vé | 5 |\n";
  const shown = desk(text).at("Tên").type("<Backspace><Backspace><Backspace>Loại").text;
  expect(shown).toBe(text.replace("**Tên**", "**Loại**"));
  const heads = desk(shown).doc.firstChild!.children.map((row) => row.children.map(({ type }) => type.name).join());
  expect(heads).toEqual(["head", "head,head", "cell,cell"]);
  // Words that stand alone in their row are only that.
  const typed = desk("| A | B |\n|---|---|\n|  | y |\n").at("A").type("<Tab><Tab># x<Tab><Delete>").text;
  expect(desk(typed).doc.firstChild!.lastChild!.attrs.group).toBe(0);
  expect(desk(typed).doc.firstChild!.lastChild!.textContent.replace("\u200b", "")).toBe("# x");
  expect(desk(desk("| A | B |\n|---|---|\n| `x` |  |\n").at("x").type("# ").text).doc.firstChild!.lastChild!.attrs.group).toBe(0);
});

test("columns", () => {
  const text = "| A | B |\n|---|--:|\n| # Nhóm |\n| 1 | x |\n";
  expect(desk(text).at("A").do(columnAfter).at("1").type("<Tab>mới").text).toBe("| A |  | B |\n|---|---|---:|\n| # Nhóm |\n| 1 | mới | x |\n");
  expect(desk(text).at("x").do(columnAfter).text).toBe("| A | B |  |\n|---|---:|---|\n| # Nhóm |\n| 1 | x |  |\n");
  expect(desk(text).at("x").do(removeColumn).text).toBe("| A |\n|---|\n| Nhóm |\n| 1 |\n");
  expect(desk(text).at("x").do(moveColumn(-1)).text).toBe("| B | A |\n|---:|---|\n| # Nhóm |\n| x | 1 |\n");
  expect(desk(text).at("x").can(moveColumn(1))).toBe(false);
  expect(desk(text).at("Nhóm").can(removeColumn)).toBe(false);
  // A table without columns is none.
  expect(desk("Một.\n\n| A |\n|---|\n| 1 |\n").at("1").do(removeColumn).shown).toBe("Một.\n\n‸");
});

test("groups of rows and the names of the columns", () => {
  expect(desk(CASES).at("Nhập").do(addGroup).type("Sai").text).toBe(CASES.replace("| 2 | TC-02", "| # Sai |\n| 2 | TC-02"));
  expect(desk(CASES).at("Mã").can(addGroup)).toBe(false);
  // The name of a group cannot tell what the columns are.
  expect(desk(CASES).at("STT").can(removeRow)).toBe(false);
  const text = "| A | B |\n|---|---|\n| 1 | x |\n";
  expect(desk(text).at("A").do(removeRow).text).toBe("| 1 | x |\n|---|---|\n");
  expect(desk(`Một.\n\n${text}`).at("A").do(removeTable).shown).toBe("Một.\n\n‸");
});

test("cells of a table are cleared but not joined", () => {
  const text = "| A | B |\n|---|---|\n| 1 | x |\n| 2 | y |\n";
  expect(desk(text).cells("1", "y").type("<Delete>").text).toBe("| A | B |\n|---|---|\n|  |  |\n|  |  |\n");
  expect(desk(text).cells("1", "y").do(removeRow).text).toBe("| A | B |\n|---|---|\n");
  expect(desk(text).cells("A", "2").do(removeColumn).text).toBe("| B |\n|---|\n| x |\n| y |\n");
  expect(desk(text).at("x").type("<Enter>z").text).toBe(text.replace("x |", "x<br>z |"));
});

const BOOK = `# Kịch bản kiểm thử

## Đăng nhập

| STT | Bước |
|---|---|
| 1 | Mở |
| 2 | Nhập |

## Tìm sách

| STT | Bước |
|---|---|
| 1 | Gõ |
`;

test("a sheet is like one in Excel", () => {
  const book = () => desk(BOOK, "excel");
  expect(partsOf(book().doc, "excel").map(({ heading }) => heading?.textContent)).toEqual(["Đăng nhập", "Tìm sách"]);
  expect(book().shown).toBe(BOOK.replace("| STT", "| ‸STT").trimEnd());
  // Enter goes down, and makes one new row at the end that is not written when it stays empty.
  expect(book().at("Mở").type("<Enter>").shown).toBe(BOOK.replace("Nhập", "Nhập‸").trimEnd());
  expect(book().at("Nhập").type("<Enter>Bấm").text).toBe(BOOK.replace("| 2 | Nhập |", "| 2 | Nhập |\n| 3 | Bấm |"));
  expect(book().at("Nhập").type("<Enter><Enter><Enter>").text).toBe(BOOK);
  expect(book().at("Nhập").type("<Enter>").shown).toBe(BOOK.replace("| 2 | Nhập |", "| 2 | Nhập |\n| 3 | ‸ |").trimEnd());
  expect(book().at("Nhập").type("<Alt-Enter>rồi bấm").text).toBe(BOOK.replace("Nhập", "Nhập<br>rồi bấm"));
  // All is all of the table.
  expect(book().at("Nhập").type("<Ctrl-a><Delete>").text).toBe(
    BOOK.replace("| STT | Bước |\n|---|---|\n| 1 | Mở |\n| 2 | Nhập |", "|  |  |\n|---|---|\n|  |  |\n|  |  |"),
  );
});

test("sheets are added, named, copied, moved and removed", () => {
  const book = (index = 0) => desk(BOOK, "excel").do(goToPart("excel", index));
  expect(partAt(book(1).work.state, "excel")).toBe(1);
  // A new one has the columns of the one before it, and the caret stands where the first words are missing.
  const added = "## Sheet3\n\n| STT | Bước |\n|---|---|\n";
  expect(book().do(newPart("excel")).text).toBe(BOOK.replace("## Tìm sách", `${added}\n## Tìm sách`));
  expect(book().do(newPart("excel")).type("Mở").shown).toBe(BOOK.replace("## Tìm sách", `${added}| 1 | Mở‸ |\n\n## Tìm sách`).trimEnd());
  expect(book(1).do(nameSheet(1, " Tra cứu ")).text).toBe(BOOK.replace("## Tìm sách", "## Tra cứu"));
  expect(book().can(nameSheet(1, " "))).toBe(false);
  expect(book(1).do(copyPart("excel", 1)).text).toBe(`${BOOK}\n## Tìm sách (2)\n\n| STT | Bước |\n|---|---|\n| 1 | Gõ |\n`);
  const turned = "# Kịch bản kiểm thử\n\n## Tìm sách\n\n| STT | Bước |\n|---|---|\n| 1 | Gõ |\n\n## Đăng nhập\n\n| STT | Bước |\n|---|---|\n| 1 | Mở |\n| 2 | Nhập |\n";
  expect(
    book(1)
      .at("Gõ")
      .do(movePart("excel", 1, -1)).shown,
  ).toBe(turned.replace("Gõ", "Gõ‸").trimEnd());
  expect(
    book()
      .at("Mở")
      .do(movePart("excel", 0, 1)).shown,
  ).toBe(turned.replace("Mở", "Mở‸").trimEnd());
  expect(book().can(movePart("excel", 0, -1))).toBe(false);
  expect(book(1).do(removePart("excel", 1)).shown).toBe(BOOK.slice(0, BOOK.indexOf("\n## Tìm")).replace("| STT", "| ‸STT").trimEnd());
  expect(desk("| A |\n|---|\n| 1 |\n", "excel").can(removePart("excel", 0))).toBe(false);
  // One without a name gets one when it is not the first any more.
  expect(desk("| A |\n|---|\n| 1 |\n\n# Hai\n\n| B |\n|---|\n", "excel").do(movePart("excel", 0, 1)).text).toBe(
    "# Hai\n\n| B |\n|---|\n\n# Sheet1\n\n| A |\n|---|\n| 1 |\n",
  );
});

test("the caret stays in its sheet", () => {
  const book = desk(BOOK, "excel").at("Nhập");
  const { state } = book.work;
  const other = state.doc.content.size - 4;
  book.work.state = state.apply(state.tr.setSelection(TextSelection.create(state.doc, other)));
  expect(partAt(book.work.state, "excel")).toBe(0);
  expect(partAt(book.type("<Ctrl-PageDown>").work.state, "excel")).toBe(1);
  expect(partAt(book.type("<Ctrl-PageDown><Ctrl-PageUp>").work.state, "excel")).toBe(0);
  expect(desk("# A\n\nMột.\n\n# B\n\nHai.\n", "excel").at("Một.").type("<Delete>").text).toBe("# A\n\nMột.\n\n# B\n\nHai.\n");
  expect(desk("# A\n\nMột.\n\n# B\n\nHai.\n", "excel").before("Một").type("<Backspace>").text).toBe("# A\n\nMột.\n\n# B\n\nHai.\n");
});

const DECK = `# Thư viện

Tháng 12

## Mượn sách

- Tối đa 3 cuốn

> Nhắc về hạn trả.

## Kết quả

### 500

lượt mượn

### 20

cuốn mới
`;

test("slides are added, copied, moved and removed", () => {
  const deck = () => desk(DECK, "slides");
  expect(partsOf(deck().doc, "slides").length).toBe(3);
  expect(deck().at("Tối đa").do(newPart("slides")).type("Trả sách<Enter>- Đúng hạn").shown).toBe(
    DECK.replace("## Kết quả", "## Trả sách\n\n- Đúng hạn‸\n\n## Kết quả").trimEnd(),
  );
  expect(deck().at("Tối đa").do(copyPart("slides", 1)).text).toBe(DECK.replace("## Kết quả", "## Mượn sách\n\n- Tối đa 3 cuốn\n\n> Nhắc về hạn trả.\n\n## Kết quả"));
  expect(deck().at("Tối đa").do(removePart("slides", 1)).text).toBe(DECK.replace("## Mượn sách\n\n- Tối đa 3 cuốn\n\n> Nhắc về hạn trả.\n\n", ""));
  const [first, ...others] = DECK.split(/\n(?=## )/) as [string, string, string];
  expect(deck().at("Mượn sách").type("<Alt-Shift-ArrowDown>").shown).toBe([first, others[1]!, others[0]!.trimEnd()].join("\n").replace("Mượn sách", "Mượn sách‸"));
});

test("what belongs to a slide moves within it", () => {
  const deck = () => desk("# Bìa\n\n## A\n\nMột.\n\n- a\n\n## Sau\n\nHai.\n", "slides");
  const below = deck().at("Một.").do(moveIn("slides", 1));
  expect(below.text).toBe("# Bìa\n\n## A\n\n- a\n\nMột.\n\n## Sau\n\nHai.\n");
  expect(below.can(moveIn("slides", 1))).toBe(false);
  // Its title takes all of it along, but not above the first slide of all.
  const above = deck().at("Sau").do(moveIn("slides", -1));
  expect(above.text).toBe("# Bìa\n\n## Sau\n\nHai.\n\n## A\n\nMột.\n\n- a\n");
  expect(deck().at("Bìa").can(moveIn("slides", -1))).toBe(false);
});

test("a slide keeps its boxes", () => {
  const deck = () => desk(DECK, "slides");
  // Behind a title people go on below it.
  expect(deck().at("Mượn").type("<Enter>").shown).toBe(DECK.replace("## Mượn sách", "## Mượn\n\n‸ sách").trimEnd());
  expect(deck().before("Tối đa").type("<Backspace><Backspace>").shown).toBe(DECK.replace("- Tối", "Tối").replace("Mượn sách", "Mượn sách‸").trimEnd());
  expect(deck().at("Tháng 12").type("<Delete>").text).toBe(DECK);
  expect(deck().before("Mượn sách").type("<Backspace>").text).toBe(DECK);
  // It may stay without a title for now.
  const untitled = deck().at("Tối đa").do(newPart("slides")).text;
  expect(untitled).toBe(DECK.replace("## Kết quả", "##\n\n## Kết quả"));
  expect(partsOf(desk(untitled, "slides").doc, "slides").length).toBe(4);
  // One in which there is nothing goes away.
  expect(deck().at("Tối đa").do(newPart("slides")).type("<Backspace>").shown).toBe(DECK.replace("hạn trả.", "hạn trả.‸").trimEnd());
});

test("cards and what the speaker says", () => {
  const deck = () => desk(DECK, "slides");
  expect(deck().at("lượt").do(newCard).type("7<Enter>ngày").text).toBe(DECK.replace("### 20", "### 7\n\nngày\n\n### 20"));
  expect(deck().at("Kết quả").do(newCard).type("7").text).toBe(`${DECK}\n### 7\n`);
  expect(deck().at("Mượn sách").do(newCard).type("7").text).toBe(DECK.replace("> Nhắc", "### 7\n\n> Nhắc"));
  expect(deck().at("20").type("<Alt-Shift-ArrowUp>").text).toBe(DECK.replace("### 500\n\nlượt mượn\n\n### 20\n\ncuốn mới", "### 20\n\ncuốn mới\n\n### 500\n\nlượt mượn"));
  expect(deck().at("Mượn sách").do(speak).type(" Hết.").text).toBe(DECK.replace("hạn trả.", "hạn trả. Hết."));
  expect(deck().at("lượt").do(speak).type("Cảm ơn.").text).toBe(`${DECK}\n> Cảm ơn.\n`);
});

const LATEX = String.raw`\section{Giới thiệu}\label{sec:mo-dau}

Một \textbf{hai} ba, xem \autoref{tab:quyen}.

\begin{datatable}[Quyền\label{tab:quyen}]{W{.12}|X}{\textbf{STT} & \textbf{Tên}}
1 & Thủ thư \\\hline
2 & Học sinh \\\hline
\end{datatable}

\begin{itemize}
  \item Mượn
  \item Trả
\end{itemize}
`;

test("a professional document is changed in the same way", () => {
  const paper = () => desk(LATEX, "pdf");
  expect(paper().text).toBe(LATEX);
  expect(paper().at("ba").type("<Enter>50% & hơn").text).toContain("\\textbf{hai} ba\n\n50\\% \\& hơn, xem \\autoref{tab:quyen}.\n\n\\begin{datatable}");
  expect(paper().at("Thủ thư").do(rowAfter).type("Khách").text).toContain("1 & Thủ thư \\\\\\hline\n2 & Khách \\\\\\hline\n3 & Học sinh \\\\\\hline\n");
  expect(paper().at("Trả").type("<Enter><Enter>Hết.").text).toMatch(/\\item Trả\s*\\end\{itemize\}\n\nHết\.\n$/);
  // The name of a table is taken away when it is empty.
  expect(isNamed(paper().at("Thủ thư").work.state)).toBe(true);
  expect(paper().at("Thủ thư").do(nameTable).text).not.toContain("Quyền");
  expect(paper().mark("Quyền").type("<Backspace><Backspace>").text).toBe(paper().at("Thủ thư").do(nameTable).text);
  expect(
    paper()
      .at("Giới thiệu")
      .type("<Enter>")
      .do(insert("pdf", newTable(2, 2, true)))
      .type("Tên<Enter>A").text,
  ).toContain("{Tên}");
  expect(
    paper()
      .at("b")
      .do(insert("pdf", newNote("Lưu ý")))
      .type("Nhớ.").text,
  ).toMatch(/\\begin\{callout\}\[Lưu ý\]\s*Nhớ\.\s*\\end\{callout\}/);
});

test("cells of a professional table can be joined and split", () => {
  const paper = () => desk(LATEX, "pdf");
  const joined = paper().cells("Thủ thư", "Học sinh").do(joinCells);
  expect(joined.text).toContain("\\multirow{2}");
  expect(joined.at("Học sinh").do(splitCell).text).not.toContain("\\multirow");
  expect(paper().at("1").can(joinCells)).toBe(false);
});
