//! Fuku's own covers. They are forms like the files of a company, so documents come into them in the same way.

use std::{collections::BTreeSet, fmt::Write as _};

use fuku_template::house::Role;
use serde::{Deserialize, Serialize};

use crate::{
    Result, pictures,
    slides::shades,
    word::{File, Look, PAPER, drawing, numbering, styles},
};

/// How far an area goes over the edge of the page, so that no line stays white.
const BEYOND: usize = 60;
const WHITE: &str = "FFFFFF";
const BLACK: &str = "000000";
/// Of small letters beside the facts.
const GREY: &str = "5A6572";
/// Of thin lines between them.
const LINE: &str = "D5DBE2";
/// Largest logo, in points.
const LOGO: (f32, f32) = (190.0, 58.0);
/// What stands on a cover beside its names, in this order.
const FACTS: [Role; 9] = [
    Role::Customer,
    Role::ProjectCode,
    Role::Code,
    Role::Version,
    Role::Date,
    Role::Status,
    Role::Author,
    Role::Reviewer,
    Role::Approver,
];
/// Of the columns with version, day, person and content, in percent of the page.
const HISTORY: [(&str, usize); 4] = [
    ("Phiên bản", 15),
    ("Ngày", 16),
    ("Người viết", 23),
    ("Nội dung thay đổi", 46),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Design {
    /// Everything in the middle.
    Plain,
    /// With a large area in one colour.
    Modern,
    /// Like the papers of offices in Vietnam.
    Official,
}

pub(crate) struct Cover<'a> {
    pub design: Design,
    pub look: &'a Look,
    /// Such as `#1f3a5f`.
    pub color: &'a str,
    /// End of the file name, and the content.
    pub logo: Option<(&'static str, Vec<u8>)>,
    /// What is known about the document. A cover shows nothing else.
    pub known: &'a BTreeSet<Role>,
    /// Letters of the longest line of its title.
    pub title: usize,
    pub history: bool,
    pub contents: bool,
}

/// How letters look.
#[derive(Clone, Copy)]
struct Ink<'a> {
    /// In points.
    size: f32,
    color: &'a str,
    bold: bool,
    caps: bool,
}

/// How a line stands on the page. Lengths are in points.
#[derive(Clone, Copy)]
struct Place {
    align: &'static str,
    before: f32,
    after: f32,
    /// From the left and from the right.
    sides: (f32, f32),
}

const CENTER: Place = Place {
    align: "center",
    before: 0.0,
    after: 0.0,
    sides: (0.0, 0.0),
};

const fn ink(size: f32, color: &str) -> Ink<'_> {
    Ink {
        size,
        color,
        bold: false,
        caps: false,
    }
}

const fn bold(size: f32, color: &str) -> Ink<'_> {
    Ink {
        bold: true,
        ..ink(size, color)
    }
}

/// In twentieths of a point.
fn units(points: f32) -> i32 {
    (points * 20.0).round() as i32
}

/// A text that the facts of a document replace.
fn blank(role: Role) -> String {
    format!("[{}]", role.name())
}

fn letters(ink: Ink) -> String {
    let size = (ink.size * 2.0) as u32;
    format!(
        r#"{}{}<w:color w:val="{}"/><w:sz w:val="{size}"/><w:szCs w:val="{size}"/>"#,
        if ink.bold { "<w:b/>" } else { "" },
        if ink.caps { "<w:caps/>" } else { "" },
        ink.color
    )
}

fn line(text: &str, place: Place, ink: Ink) -> String {
    let run = if text.starts_with('<') {
        // A picture.
        text.to_string()
    } else {
        format!(
            r#"<w:r><w:rPr>{}</w:rPr><w:t xml:space="preserve">{text}</w:t></w:r>"#,
            letters(ink)
        )
    };
    let (left, right) = place.sides;
    format!(
        r#"<w:p><w:pPr><w:spacing w:before="{}" w:after="{}" w:line="264" w:lineRule="auto"/><w:ind w:left="{}" w:right="{}"/><w:jc w:val="{}"/><w:rPr>{}</w:rPr></w:pPr>{run}</w:p>"#,
        units(place.before),
        units(place.after),
        units(left),
        units(right),
        place.align,
        letters(ink),
    )
}

/// Empty room of a height, in points.
fn gap(height: f32) -> String {
    let height = units(height.max(1.0));
    format!(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="{height}" w:lineRule="exact"/><w:rPr><w:sz w:val="2"/></w:rPr></w:pPr></w:p>"#
    )
}

struct Cell<'a> {
    width: usize,
    /// How many columns it goes over.
    columns: usize,
    fill: Option<&'a str>,
    align: &'static str,
    content: String,
}

/// Rows with the least height of each, in points. `more` is about the whole table, such as its lines.
fn table(widths: &[usize], indent: i32, more: &str, rows: &[(f32, Vec<Cell>)]) -> String {
    let grid: String = widths
        .iter()
        .map(|width| format!(r#"<w:gridCol w:w="{width}"/>"#))
        .collect();
    let place = if indent == 0 {
        r#"<w:jc w:val="center"/>"#.to_string()
    } else {
        format!(r#"<w:tblInd w:w="{indent}" w:type="dxa"/>"#)
    };
    let mut xml = format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="{}" w:type="dxa"/>{place}{more}<w:tblLayout w:type="fixed"/><w:tblCellMar><w:left w:w="0" w:type="dxa"/><w:right w:w="0" w:type="dxa"/></w:tblCellMar></w:tblPr><w:tblGrid>{grid}</w:tblGrid>"#,
        widths.iter().sum::<usize>()
    );
    for (height, cells) in rows {
        let _ = write!(
            xml,
            r#"<w:tr><w:trPr><w:cantSplit/><w:trHeight w:val="{}" w:hRule="atLeast"/></w:trPr>"#,
            units(*height)
        );
        for cell in cells {
            let _ = write!(
                xml,
                r#"<w:tc><w:tcPr><w:tcW w:w="{}" w:type="dxa"/>"#,
                cell.width
            );
            if cell.columns > 1 {
                let _ = write!(xml, r#"<w:gridSpan w:val="{}"/>"#, cell.columns);
            }
            if let Some(fill) = cell.fill {
                let _ = write!(
                    xml,
                    r#"<w:shd w:val="clear" w:color="auto" w:fill="{fill}"/>"#
                );
            }
            let _ = write!(
                xml,
                r#"<w:vAlign w:val="{}"/></w:tcPr>{}</w:tc>"#,
                cell.align, cell.content
            );
        }
        xml.push_str("</w:tr>");
    }
    xml.push_str("</w:tbl>");
    xml
}

impl Cover<'_> {
    /// A Word file with places in brackets. The document comes behind its last line.
    pub fn form(&self) -> Result<Vec<u8>> {
        let (color, tint) = shades(self.color);
        let (color, tint) = (color.trim_start_matches('#'), tint.trim_start_matches('#'));
        let (cover, below) = match self.design {
            Design::Plain => (self.plain(color), None),
            Design::Modern => (self.modern(color, tint), None),
            Design::Official => (self.official(), Some(date_below())),
        };
        let edges = if below.is_some() {
            r#"<w:footerReference w:type="default" r:id="footer2"/>"#
        } else {
            ""
        };
        let around = if self.design == Design::Official {
            FRAME
        } else {
            ""
        };
        let (cover_page, page) = (self.section(edges, around), {
            let edges = r#"<w:headerReference w:type="default" r:id="header1"/><w:footerReference w:type="default" r:id="footer1"/>"#;
            self.section(edges, "")
        });
        let mut body = format!(
            r#"{cover}<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="20" w:lineRule="exact"/><w:rPr><w:sz w:val="2"/></w:rPr>{cover_page}</w:pPr></w:p>"#
        );
        if self.history {
            body.push_str(&self.changes());
        }
        if self.contents {
            body.push_str(&front_heading("MỤC LỤC"));
            body.push_str(r#"<w:p><w:pPr><w:pStyle w:val="TOC1"/></w:pPr><w:r><w:fldChar w:fldCharType="begin" w:dirty="true"/></w:r><w:r><w:instrText xml:space="preserve"> TOC \o "1-3" \h \z \u </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>…</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#);
        }
        body.push_str(&page);
        let size = self.look.size * 2 + 6;
        let heading = format!(
            r#"<w:style w:type="paragraph" w:customStyle="1" w:styleId="FrontHeading"><w:name w:val="Front Heading"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:qFormat/><w:pPr><w:keepNext/><w:spacing w:before="240" w:after="200"/><w:jc w:val="center"/></w:pPr><w:rPr><w:b/><w:sz w:val="{size}"/><w:szCs w:val="{size}"/></w:rPr></w:style></w:styles>"#
        );
        let styles = styles(self.look, self.look.width()).replace("</w:styles>", &heading);
        let mut stories = self.look.stories();
        stories.extend(below.map(|below| ("footer2", below)));
        File {
            body: &body,
            styles: &styles,
            numbering: &numbering(&[]),
            stories: &stories,
            pictures: self.logo.as_slice(),
        }
        .packed()
    }

    fn section(&self, edges: &str, around: &str) -> String {
        let (top, left, right) = self.look.sides();
        format!(
            r#"<w:sectPr>{edges}<w:pgSz w:w="{PAPER}" w:h="16838"/><w:pgMar w:top="{top}" w:right="{right}" w:bottom="{top}" w:left="{left}" w:header="709" w:footer="567" w:gutter="0"/>{around}</w:sectPr>"#
        )
    }

    fn knows(&self, role: Role) -> bool {
        self.known.contains(&role)
    }

    fn facts(&self, without: &[Role]) -> Vec<Role> {
        let facts = FACTS.into_iter();
        facts
            .filter(|role| self.knows(*role) && !without.contains(role))
            .collect()
    }

    /// The picture as a part of a line, and its height.
    fn logo(&self) -> Option<(String, f32)> {
        let (_, data) = self.logo.as_ref()?;
        let (width, height) = pictures::size(data)?;
        let (width, height) = (width.max(1) as f32, height.max(1) as f32);
        let scale = (LOGO.0 / width).min(LOGO.1 / height);
        let (width, height) = (width * scale, height * scale);
        Some((drawing(1, (width, height), "Logo"), height))
    }

    /// Logo and company in the middle, and how high they are.
    fn above(&self) -> (String, f32) {
        let mut xml = String::new();
        let mut used = 0.0;
        if let Some((logo, height)) = self.logo() {
            let place = Place {
                after: 10.0,
                ..CENTER
            };
            xml.push_str(&line(&logo, place, ink(12.0, BLACK)));
            used += height + 13.0;
        }
        if self.knows(Role::Company) {
            let letters = Ink {
                caps: true,
                ..bold(14.0, BLACK)
            };
            xml.push_str(&line(&blank(Role::Company), CENTER, letters));
            used += 18.0;
        }
        (xml, used)
    }

    fn plain(&self, color: &str) -> String {
        let (mut xml, used) = self.above();
        xml.push_str(&gap(210.0 - used));
        xml.push_str(&line(&blank(Role::Title), CENTER, bold(28.0, color)));
        if self.knows(Role::Project) {
            let place = Place {
                before: 10.0,
                ..CENTER
            };
            xml.push_str(&line(&blank(Role::Project), place, ink(18.0, "333333")));
        }
        let facts = self.facts(&[]);
        xml.push_str(&gap(90.0 - facts.len().saturating_sub(6) as f32 * 14.0));
        let lines = format!(
            r#"<w:tblBorders><w:top w:val="single" w:sz="4" w:space="0" w:color="{LINE}"/><w:bottom w:val="single" w:sz="4" w:space="0" w:color="{LINE}"/><w:insideH w:val="single" w:sz="4" w:space="0" w:color="{LINE}"/></w:tblBorders>"#
        );
        xml.push_str(&beside(&facts, GREY, &lines, 24.0));
        xml
    }

    /// A large area with the names goes from side to side, and the facts stand on a lighter one below it.
    fn modern(&self, color: &str, tint: &str) -> String {
        let (_, left, right) = self.look.sides();
        let sides = (left as f32 / 20.0, right as f32 / 20.0);
        let logo = self.logo();
        let company = self.knows(Role::Company).then(|| {
            let place = Place {
                align: if logo.is_some() { "right" } else { "left" },
                ..CENTER
            };
            line(&blank(Role::Company), place, bold(12.0, "333333"))
        });
        let logo = logo.map(|(logo, _)| {
            let place = Place {
                align: "left",
                ..CENTER
            };
            line(&logo, place, ink(12.0, BLACK))
        });
        let width = self.look.width();
        let halves = [width * 2 / 5, width - width * 2 / 5];
        let cells = [logo, company].into_iter().flatten().collect::<Vec<_>>();
        let widths = if cells.len() == 2 {
            &halves[..]
        } else {
            &[width][..]
        };
        let cells = cells.into_iter().zip(widths).map(|(content, &width)| Cell {
            width,
            columns: 1,
            fill: None,
            align: "center",
            content,
        });
        let cells: Vec<Cell> = cells.collect();
        let mut xml = if cells.is_empty() {
            gap(62.0)
        } else {
            table(widths, 0, "", &[(62.0, cells)])
        };
        xml.push_str(&gap(34.0));
        let third = width / 3;
        let columns = [left + third, third, PAPER + BEYOND - left - 2 * third];
        let across = |fill, height, align, content| {
            let cell = Cell {
                width: PAPER + BEYOND,
                columns: 3,
                fill: Some(fill),
                align,
                content,
            };
            (height, vec![cell])
        };
        let place = Place {
            align: "left",
            sides,
            ..CENTER
        };
        let mut names = line(&blank(Role::Title), place, bold(32.0, WHITE));
        if self.knows(Role::Project) {
            let place = Place {
                before: 10.0,
                ..place
            };
            names.push_str(&line(&blank(Role::Project), place, ink(18.0, WHITE)));
        }
        names.push_str(&gap(34.0));
        let mut rows = vec![across(color, 270.0, "bottom", names)];
        // The people begin a row of their own.
        let facts = self.facts(&[]);
        let (people, others): (Vec<Role>, Vec<Role>) =
            facts.into_iter().partition(|role| role.is_person());
        for group in others.chunks(3).chain(people.chunks(3)) {
            let cell = |(at, &width): (usize, &usize)| {
                let place = Place {
                    sides: if at == 0 { (sides.0, 8.0) } else { (0.0, 8.0) },
                    before: 16.0,
                    ..place
                };
                let content = group.get(at).map(|&role| {
                    let name = line(role.name(), place, ink(10.0, GREY));
                    let place = Place {
                        before: 2.0,
                        ..place
                    };
                    name + &line(&blank(role), place, bold(12.5, "222222"))
                });
                Cell {
                    width,
                    columns: 1,
                    fill: Some(tint),
                    align: "top",
                    content: content.unwrap_or_else(|| gap(1.0)),
                }
            };
            let cells = columns.iter().enumerate().map(cell).collect();
            rows.push((46.0, cells));
        }
        if rows.len() > 1 {
            rows.push(across(tint, 18.0, "top", gap(1.0)));
        }
        xml.push_str(&table(&columns, -(left as i32), "", &rows));
        xml
    }

    fn official(&self) -> String {
        let width = self.look.width();
        let halves = [width * 2 / 5, width - width * 2 / 5];
        let strong = |size| bold(size, BLACK);
        let mut office = String::new();
        if self.knows(Role::Company) {
            let letters = Ink {
                caps: true,
                ..strong(12.0)
            };
            office.push_str(&line(&blank(Role::Company), CENTER, letters));
        }
        if self.knows(Role::Code) {
            let place = Place {
                before: 3.0,
                ..CENTER
            };
            let text = format!("Số: {}", blank(Role::Code));
            office.push_str(&line(&text, place, ink(12.0, BLACK)));
        }
        let mut motto = line("CỘNG HÒA XÃ HỘI CHỦ NGHĨA VIỆT NAM", CENTER, strong(12.0));
        motto.push_str(&line("Độc lập – Tự do – Hạnh phúc", CENTER, strong(13.0)));
        motto.push_str(r#"<w:p><w:pPr><w:pBdr><w:top w:val="single" w:sz="6" w:space="1" w:color="000000"/></w:pBdr><w:spacing w:before="40" w:after="0" w:line="120" w:lineRule="exact"/><w:ind w:left="1050" w:right="1050"/><w:rPr><w:sz w:val="2"/></w:rPr></w:pPr></w:p>"#);
        let cell = |width, content| Cell {
            width,
            columns: 1,
            fill: None,
            align: "top",
            content,
        };
        let mut xml = if office.is_empty() {
            motto
        } else {
            let cells = vec![cell(halves[0], office), cell(halves[1], motto)];
            table(&halves, 0, "", &[(40.0, cells)])
        };
        let logo = self.logo();
        let used = logo.as_ref().map_or(0.0, |(_, height)| height + 30.0);
        if let Some((logo, _)) = logo {
            let place = Place {
                before: 30.0,
                ..CENTER
            };
            xml.push_str(&line(&logo, place, ink(12.0, BLACK)));
        }
        xml.push_str(&gap(165.0 - used));
        let size = match self.title {
            ..=26 => 26.0,
            27..=31 => 22.0,
            _ => 20.0,
        };
        let title = Ink {
            caps: true,
            ..strong(size)
        };
        xml.push_str(&line(&blank(Role::Title), CENTER, title));
        if self.knows(Role::Project) {
            let place = Place {
                before: 12.0,
                ..CENTER
            };
            xml.push_str(&line(&blank(Role::Project), place, strong(17.0)));
        }
        let facts = self.facts(&[Role::Code, Role::Date]);
        xml.push_str(&gap(80.0 - facts.len().saturating_sub(4) as f32 * 10.0));
        xml.push_str(&beside(&facts, BLACK, "", 23.0));
        xml
    }

    /// The history of the document, with an empty row that shows how the others look.
    fn changes(&self) -> String {
        let width = self.look.width();
        let columns = HISTORY.map(|(name, share)| (name, width * share / 100));
        let grid = columns.map(|(_, width)| format!(r#"<w:gridCol w:w="{width}"/>"#));
        let cells = |head: bool| {
            let cell = |(name, width): (&str, usize)| {
                let (fill, run) = if head {
                    let run = format!("<w:r><w:rPr><w:b/></w:rPr><w:t>{name}</w:t></w:r>");
                    (
                        r#"<w:shd w:val="clear" w:color="auto" w:fill="EEF0F3"/>"#,
                        run,
                    )
                } else {
                    ("", String::new())
                };
                format!(
                    r#"<w:tc><w:tcPr><w:tcW w:w="{width}" w:type="dxa"/>{fill}</w:tcPr><w:p><w:pPr><w:pStyle w:val="TableText"/></w:pPr>{run}</w:p></w:tc>"#
                )
            };
            columns.map(cell).concat()
        };
        format!(
            r#"{}<w:tbl><w:tblPr><w:tblStyle w:val="TableGrid"/><w:tblW w:w="{width}" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr><w:tblGrid>{}</w:tblGrid><w:tr><w:trPr><w:cantSplit/><w:tblHeader/></w:trPr>{}</w:tr><w:tr><w:trPr><w:cantSplit/></w:trPr>{}</w:tr></w:tbl><w:p><w:pPr><w:pStyle w:val="TableText"/></w:pPr></w:p>"#,
            front_heading("LỊCH SỬ THAY ĐỔI"),
            grid.concat(),
            cells(true),
            cells(false),
        )
    }
}

/// Around the first page of an official paper.
const FRAME: &str = r#"<w:pgBorders w:offsetFrom="page"><w:top w:val="double" w:sz="6" w:space="28" w:color="000000"/><w:left w:val="double" w:sz="6" w:space="28" w:color="000000"/><w:bottom w:val="double" w:sz="6" w:space="28" w:color="000000"/><w:right w:val="double" w:sz="6" w:space="28" w:color="000000"/></w:pgBorders>"#;

/// Stands at the end of the first page.
fn date_below() -> String {
    let place = Place {
        after: 22.0,
        ..CENTER
    };
    line("Ngày … tháng … năm …", place, bold(13.0, BLACK))
}

fn front_heading(text: &str) -> String {
    format!(
        r#"<w:p><w:pPr><w:pStyle w:val="FrontHeading"/></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>"#
    )
}

/// Every fact behind its name.
fn beside(facts: &[Role], color: &str, lines: &str, height: f32) -> String {
    let widths = (2700, 4100);
    let row = |&role: &Role| {
        let place = Place {
            align: "left",
            before: 3.0,
            after: 3.0,
            sides: (4.0, 4.0),
        };
        let cell = |width, content| Cell {
            width,
            columns: 1,
            fill: None,
            align: "center",
            content,
        };
        let name = line(role.name(), place, ink(12.0, color));
        let value = line(&blank(role), place, bold(12.0, BLACK));
        (height, vec![cell(widths.0, name), cell(widths.1, value)])
    };
    let rows: Vec<_> = facts.iter().map(row).collect();
    if rows.is_empty() {
        return String::new();
    }
    table(&[widths.0, widths.1], 0, lines, &rows)
}
