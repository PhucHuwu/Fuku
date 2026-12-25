//! What the rows of a table are for. Most of them hold cells, but some only name what stands below them.

use crate::{
    layout::signed,
    markdown::{Span, plain},
};

pub(crate) type Cell = Vec<Span>;

/// Groups lie in each other at most this deep, like headings.
const DEEPEST: usize = 6;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Row<'a> {
    /// A name above the whole table: the only words of its first row.
    Title(Cell),
    /// The names of the columns.
    Head(&'a [Cell]),
    /// The name of the rows below it, up to the next one of its level or of a higher one. Level 0 is the highest.
    /// It is written like a heading in one cell, and the other cells are empty: `| ## Textbox Email | | |`.
    Group(usize, Cell),
    Cells(&'a [Cell]),
}

impl Row<'_> {
    /// Whether it is repeated on every page.
    pub(crate) fn on_top(&self) -> bool {
        matches!(self, Self::Title(_) | Self::Head(_))
    }

    /// What it says, with bars between its cells.
    pub(crate) fn text(&self) -> String {
        match self {
            Self::Title(name) | Self::Group(_, name) => plain(name),
            Self::Head(cells) | Self::Cells(cells) => {
                let cells = cells.iter().map(|cell| plain(cell));
                cells.collect::<Vec<_>>().join(" | ")
            }
        }
    }

    /// What lies behind its words. The deeper a group, the lighter it is.
    pub(crate) fn shade(&self) -> Option<u32> {
        const GROUPS: [u32; 4] = [0xDC_E6_F2, 0xE8_EF_F7, 0xF3_F6_FA, 0xF9_FA_FC];
        match self {
            Self::Title(_) => Some(0xDD_E1_E7),
            Self::Head(_) => Some(0xEE_F0_F3),
            Self::Group(level, _) => Some(GROUPS[(*level).min(GROUPS.len() - 1)]),
            Self::Cells(_) => None,
        }
    }
}

/// A table with the parts that are drawn in their own way.
pub(crate) struct Grid<'a> {
    /// How many columns it has.
    pub width: usize,
    pub rows: Vec<Row<'a>>,
}

impl<'a> Grid<'a> {
    pub(crate) fn of(table: &'a [Vec<Cell>]) -> Self {
        let mut rows = Vec::with_capacity(table.len());
        let mut rest = table;
        if let Some((first, others)) = table.split_first()
            && group(first).is_none()
        {
            rest = others;
            match filled(first) {
                // Markdown needs a first row, but this one says nothing.
                0 => {}
                // Not everybody has to sign a paper.
                1 if first.len() > 1 && !is_empty(&first[0]) && !signed(table) => {
                    rows.push(Row::Title(first[0].clone()));
                    if let Some(names) = others.first().filter(|row| are_names(row)) {
                        rows.push(Row::Head(names));
                        rest = &others[1..];
                    }
                }
                _ => rows.push(Row::Head(first)),
            }
        }
        rows.extend(rest.iter().map(|row| match group(row) {
            Some((level, name)) => Row::Group(level, name),
            None => Row::Cells(row),
        }));
        // A table may start with `##`, or leave one out.
        let levels = rows.iter().filter_map(|row| match row {
            Row::Group(level, _) => Some(*level),
            _ => None,
        });
        let mut levels: Vec<usize> = levels.collect();
        levels.sort_unstable();
        levels.dedup();
        for row in &mut rows {
            if let Row::Group(level, _) = row {
                *level = levels.binary_search(level).unwrap_or(0);
            }
        }
        Self {
            width: table.iter().map(Vec::len).max().unwrap_or(0),
            rows,
        }
    }

    /// The names of the columns, when it has any.
    pub(crate) fn head(&self) -> Option<&'a [Cell]> {
        self.rows.iter().find_map(|row| match row {
            Row::Head(names) => Some(*names),
            _ => None,
        })
    }

    /// The rows below the names of the columns, each with the groups around it from the outer one on.
    pub(crate) fn grouped(&self) -> Vec<(Vec<String>, &'a [Cell])> {
        let mut around: Vec<(usize, String)> = Vec::new();
        let mut found = Vec::new();
        for row in &self.rows {
            match row {
                Row::Group(level, name) => {
                    around.retain(|(other, _)| other < level);
                    around.push((*level, plain(name).trim().into()));
                }
                Row::Cells(cells) => {
                    let names = around.iter().map(|(_, name)| name.clone());
                    found.push((names.collect(), *cells));
                }
                Row::Title(_) | Row::Head(_) => {}
            }
        }
        found
    }

    /// The rows that have a cell for every column, with the names of the columns.
    pub(crate) fn cells(&self) -> impl Iterator<Item = &'a [Cell]> {
        self.rows.iter().filter_map(|row| match row {
            Row::Head(cells) | Row::Cells(cells) => Some(*cells),
            Row::Title(_) | Row::Group(..) => None,
        })
    }
}

pub(crate) fn is_empty(cell: &Cell) -> bool {
    cell.iter().all(|span| span.text.trim().is_empty())
}

fn filled(row: &[Cell]) -> usize {
    row.iter().filter(|cell| !is_empty(cell)).count()
}

/// Whether these are the names of columns: several cells, and all of their words are bold.
fn are_names(row: &[Cell]) -> bool {
    let words = |span: &&Span| !span.text.trim().is_empty();
    let bold = row.iter().flatten().filter(words).all(|span| span.bold);
    filled(row) > 1 && bold
}

/// How many `#` a row has, and the name after them, when it is the start of a group.
pub(crate) fn group(row: &[Cell]) -> Option<(usize, Cell)> {
    let mut cells = row.iter().filter(|cell| !is_empty(cell));
    let (Some(cell), None) = (cells.next(), cells.next()) else {
        return None;
    };
    let first = cell.first().filter(|span| !span.code)?;
    let text = first.text.trim_start();
    let name = text.trim_start_matches('#');
    let level = text.len() - name.len();
    if row.len() < 2 || !(1..=DEEPEST).contains(&level) || !name.starts_with(char::is_whitespace) {
        return None;
    }
    let mut cell = cell.clone();
    cell[0].text = name.trim_start().into();
    cell.retain(|span| !span.text.is_empty());
    (!is_empty(&cell)).then_some((level, cell))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Files,
        markdown::{Block, parse},
    };

    fn table(text: &str) -> Vec<Vec<Cell>> {
        let folder = tempfile::tempdir().unwrap();
        let parsed = parse(text, &Files::open(folder.path()).unwrap());
        match parsed.blocks.into_iter().next() {
            Some(Block::Table(rows)) => rows,
            other => panic!("not a table: {other:?}"),
        }
    }

    /// Every row in short.
    fn shown(text: &str) -> Vec<String> {
        let cells = |cells: &[Cell]| {
            let cells = cells.iter().map(|cell| plain(cell));
            cells.collect::<Vec<_>>().join("/")
        };
        let table = table(text);
        let row = |row: &Row| match row {
            Row::Title(name) => format!("title {}", plain(name)),
            Row::Head(names) => format!("head {}", cells(names)),
            Row::Group(level, name) => format!("{level} {}", plain(name)),
            Row::Cells(row) => cells(row),
        };
        Grid::of(&table).rows.iter().map(row).collect()
    }

    #[test]
    fn rows_can_name_the_group_that_follows() {
        // The empty cells of such a row need not be written.
        let text = "| Mã | Mục đích | Kết quả |\n|---|---|---|\n| ## Giao diện |\n| #### Textbox **Email** | | |\n| TC_01 | Bỏ trống | Báo lỗi |\n| | #### Nút Lưu | |\n| TC_02 | Bấm | Lưu được |";
        assert_eq!(
            shown(text),
            [
                "head Mã/Mục đích/Kết quả",
                "0 Giao diện",
                "1 Textbox Email",
                "TC_01/Bỏ trống/Báo lỗi",
                "1 Nút Lưu",
                "TC_02/Bấm/Lưu được"
            ]
        );
        let table = table(text);
        let grid = Grid::of(&table);
        assert_eq!((grid.width, grid.cells().count()), (3, 3));
        assert_eq!(grid.head().map(<[Cell]>::len), Some(3));
        // A table may do without names of columns.
        assert_eq!(
            shown("| # Đăng nhập | |\n|---|---|\n| Email | Bắt buộc |"),
            ["0 Đăng nhập", "Email/Bắt buộc"]
        );
    }

    #[test]
    fn other_rows_with_a_hash_or_with_one_cell_stay_as_they_are() {
        let rows = "| #1 | | |\n| # | | |\n| `# x` | | |\n| ####### x | | |\n| # A | b | |\n| **Tổng** | | |";
        let text = format!("| Mã | Tên | Số |\n|---|---|---|\n{rows}");
        assert_eq!(
            shown(&text)[1..],
            ["#1//", "#//", "# x//", "####### x//", "# A/b/", "Tổng//"]
        );
        assert_eq!(
            shown("| Việc |\n|---|\n| # A |"),
            ["head Việc", "# A"],
            "one column has no others that could be empty"
        );
    }

    #[test]
    fn a_table_can_have_a_name_above_its_columns() {
        let text = "| Request body | | |\n|---|---|---|\n| **STT** | **Tên trường** | **Kiểu** |\n| 1 | email | String |";
        assert_eq!(
            shown(text),
            [
                "title Request body",
                "head STT/Tên trường/Kiểu",
                "1/email/String"
            ]
        );
        // The rows below it need no names.
        let text = "| Đầu vào | |\n|---|---|\n| email | String |";
        assert_eq!(shown(text), ["title Đầu vào", "email/String"]);
        // Nobody writes a row without words on purpose.
        let text = "| | |\n|---|---|\n| Dự án | An Tâm |";
        assert_eq!(shown(text), ["Dự án/An Tâm"]);
        // The first column of a comparison has no name, and a table with one column has nothing to span.
        let text = "| | Bản cũ |\n|---|---|\n| Hạn hủy | 24 giờ |";
        assert_eq!(shown(text), ["head /Bản cũ", "Hạn hủy/24 giờ"]);
        let text = "| Rủi ro |\n|---|\n| Trễ hạn |";
        assert_eq!(shown(text), ["head Rủi ro", "Trễ hạn"]);
        let text = "| Người lập | |\n|---|---|\n| (Ký, ghi rõ họ tên) | (Ký) |";
        assert_eq!(shown(text)[0], "head Người lập/");
    }

    #[test]
    fn rows_know_the_groups_around_them() {
        let table = table(
            "| Mã | Mục đích |\n|---|---|\n| 0 | |\n| # Giao diện |\n| 1 | |\n| ## Email |\n| 2 | |\n| ## Mật khẩu |\n| 3 | |\n| # Bảo mật |\n| 4 | |",
        );
        let rows = Grid::of(&table).grouped();
        let shown = rows
            .iter()
            .map(|(around, cells)| format!("{} {}", plain(&cells[0]), around.join(" > ")));
        assert_eq!(
            shown.collect::<Vec<_>>(),
            [
                "0 ",
                "1 Giao diện",
                "2 Giao diện > Email",
                "3 Giao diện > Mật khẩu",
                "4 Bảo mật"
            ]
        );
    }
}
