//! Shows Office files as Word, Excel and PowerPoint would, without these programs.

mod chart;
pub(crate) mod color;
pub(crate) mod drawing;
mod look;
pub(crate) mod media;
mod outline;
pub mod page;
mod reckon;
pub(crate) mod shape;
mod sheets;
mod slides;
pub(crate) mod words;

use std::collections::HashMap;

use serde::Serialize;

use crate::{
    docx::{read::DocxFile, viewer::Viewer},
    model::{Result, TemplateError},
    ooxml::package::Package,
};
use media::Pictures;
use page::{Block, Line, Page};
pub use sheets::{Book, Plain, PlainRow, plain, sheets};
pub use slides::{Deck, slides};

/// The text of a Word file. Where its pages end depends on the letters, so whoever shows it finds that out.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Paper {
    /// Each of them goes on on as many pages as its text needs.
    pub pages: Vec<Page>,
    /// What stands at the end of the pages, by the numbers that the text uses for them.
    pub notes: Vec<Vec<Block>>,
    /// By the names that the pages use.
    #[serde(skip)]
    pub pictures: Pictures,
}

pub fn word(data: &[u8]) -> Result<Paper> {
    let mut package = Package::open(data)?;
    let main = package.main_part()?;
    let root = package.root(&main)?;
    let body = package.dom.child(root, "body");
    let body = body.ok_or_else(|| TemplateError::new("File Word không có nội dung."))?;
    // Texts have the names that they have when the file is only read. For that it is cleaned, which would remove the
    // table of contents here. Both times the parts are read in the same order, so their elements are the same.
    let named = DocxFile::open(data).map_or(HashMap::new(), |file| file.nodes);
    let dom = &package.dom;
    let inside: HashMap<_, _> = dom
        .find(body, &["p", "tr"])
        .into_iter()
        .map(|node| (node, ()))
        .collect();
    let ids = named
        .into_iter()
        .filter(|(_, node)| inside.contains_key(node));
    let ids = ids.map(|(id, node)| (node, id)).collect();
    let mut viewer = Viewer::new(&mut package, &main, ids, HashMap::new())?;
    viewer.stamped = true;
    let mut pages = viewer.pages(body);
    let [notes, last] = viewer.notes();
    if let Some(page) = pages.last_mut().filter(|_| !last.is_empty()) {
        let room = page.width - page.margins[1] - page.margins[3];
        page.body.push(Block::Line(Box::new(Line {
            align: "left",
            before: 12.0,
            after: 6.0,
            leading: 1.0,
            right: room * 0.67,
            rules: [Some("0.5pt solid #000000".into()), None, None, None],
            size: 4.0,
            ..Line::default()
        })));
        page.body.extend(last.into_iter().flatten());
    }
    Ok(Paper {
        pages,
        notes,
        pictures: viewer.pictures,
    })
}

#[cfg(test)]
mod tests {
    use super::{page::*, *};
    use crate::testing::{file, relations};

    const SPACES: &str = r#"xmlns:w="w" xmlns:r="r" xmlns:wp="wp" xmlns:a="a" xmlns:pic="pic""#;

    fn paragraph(style: &str, text: &str) -> String {
        format!(
            r#"<w:p><w:pPr><w:pStyle w:val="{style}"/></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>"#
        )
    }

    fn document(body: &str) -> Paper {
        let styles = format!(
            r#"<w:styles {SPACES}><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Times New Roman"/><w:sz w:val="26"/></w:rPr></w:rPrDefault></w:docDefaults><w:style w:type="paragraph" w:styleId="H1"><w:name w:val="heading 1"/><w:pPr><w:spacing w:before="240" w:after="120"/><w:outlineLvl w:val="0"/></w:pPr><w:rPr><w:b/><w:color w:val="1F4E79"/><w:sz w:val="32"/></w:rPr></w:style></w:styles>"#
        );
        let notes = format!(
            r#"<w:footnotes {SPACES}><w:footnote w:id="2"><w:p><w:r><w:t>Theo hợp đồng</w:t></w:r></w:p></w:footnote></w:footnotes>"#
        );
        let header = format!(
            r#"<w:hdr {SPACES}><w:p><w:r><w:t xml:space="preserve">Trang </w:t></w:r><w:fldSimple w:instr=" PAGE "><w:r><w:t>9</w:t></w:r></w:fldSimple></w:p></w:hdr>"#
        );
        let data = file(&[
            (
                "_rels/.rels",
                &relations(&[("r1", "officeDocument", "word/document.xml")]),
            ),
            (
                "word/_rels/document.xml.rels",
                &relations(&[
                    ("r1", "styles", "styles.xml"),
                    ("r2", "footnotes", "footnotes.xml"),
                    ("r3", "header", "header1.xml"),
                    ("p1", "image", "media/image1.png"),
                ]),
            ),
            (
                "word/document.xml",
                &format!("<w:document {SPACES}><w:body>{body}</w:body></w:document>"),
            ),
            ("word/styles.xml", &styles),
            ("word/footnotes.xml", &notes),
            ("word/header1.xml", &header),
            ("word/media/image1.png", "a picture"),
        ]);
        word(&data).unwrap()
    }

    fn lines(blocks: &[Block]) -> Vec<&Line> {
        let lines = blocks.iter().filter_map(|block| match block {
            Block::Line(line) => Some(line.as_ref()),
            Block::Table(_) => None,
        });
        lines.collect()
    }

    #[test]
    fn a_word_file_is_shown_with_the_names_that_its_paragraphs_have() {
        let body = [
            r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText>TOC \o "1-3"</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>Phạm vi, 1</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#,
            &paragraph("H1", "Phạm vi"),
            r#"<w:p><w:r><w:t>Hai kho</w:t></w:r><w:r><w:footnoteReference w:id="2"/></w:r></w:p>"#,
            r#"<w:tbl><w:tblGrid><w:gridCol w:w="2000"/><w:gridCol w:w="4000"/></w:tblGrid><w:tr><w:trPr><w:tblHeader/></w:trPr><w:tc><w:tcPr><w:shd w:fill="D9E2F3"/></w:tcPr><w:p><w:r><w:t>Mã</w:t></w:r></w:p></w:tc><w:tc><w:p/></w:tc></w:tr></w:tbl>"#,
            r#"<w:p><w:r><w:drawing><wp:inline><wp:extent cx="1270000" cy="635000"/><a:graphic><a:graphicData><pic:pic><pic:blipFill><a:blip r:embed="p1"/></pic:blipFill></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>"#,
            r#"<w:sectPr><w:headerReference w:type="default" r:id="r3"/><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1134" w:bottom="1440" w:left="1701" w:header="720" w:footer="720"/></w:sectPr>"#,
        ];
        let paper = document(&body.concat());
        let [page] = &paper.pages[..] else {
            panic!("{} pages", paper.pages.len());
        };
        assert_eq!((page.width.round(), page.height.round()), (595.0, 842.0));
        assert_eq!(page.margins, [72.0, 56.7, 72.0, 85.05]);
        let [contents, heading, text, picture] = &lines(&page.body)[..] else {
            panic!("{:?}", page.body);
        };
        // The table of contents is shown, although it is left out where the text of the file is read.
        assert_eq!((&contents.words()[..], &contents.id), ("Phạm vi, 1", &None));
        assert_eq!(
            (&heading.words()[..], heading.heading),
            ("Phạm vi", Some(1))
        );
        assert!(heading.id.as_deref().is_some_and(|id| id.starts_with('b')));
        assert_eq!((heading.before, heading.after), (12.0, 6.0));
        let Some(Piece::Text(letters)) = heading.pieces.first() else {
            panic!("{heading:?}");
        };
        assert_eq!(
            (letters.size, letters.bold, letters.color.as_deref()),
            (16.0, true, Some("#1F4E79"))
        );
        // The text has the number of its note, which stands at the end of the page.
        let Some(Piece::Text(sign)) = text.pieces.last() else {
            panic!("{text:?}");
        };
        assert_eq!((sign.note, sign.raise), (Some(0), Some("super")));
        assert!(lines(&paper.notes[0])[0].words().ends_with("Theo hợp đồng"));
        let Some(Piece::Thing(thing)) = picture.pieces.first() else {
            panic!("{picture:?}");
        };
        assert_eq!(
            ([thing.width, thing.height], thing.flow),
            ([100.0, 50.0], Flow::Inline)
        );
        assert_eq!(
            paper.pictures[thing.picture.as_ref().unwrap()],
            b"a picture"
        );
        let grid = page.body.iter().find_map(|block| match block {
            Block::Table(grid) => Some(grid),
            Block::Line(_) => None,
        });
        let grid = grid.unwrap();
        assert_eq!(grid.widths, [100.0, 200.0]);
        assert!(grid.rows[0].head && grid.rows[0].id.is_some());
        assert_eq!(grid.rows[0].cells[0].fill.as_deref(), Some("#D9E2F3"));
        // The header counts the pages.
        let Some(Piece::Text(number)) = lines(&page.header)[0].pieces.last() else {
            panic!("{:?}", page.header);
        };
        assert_eq!(number.varies, Some(Varies::Page));
    }

    #[test]
    fn a_section_can_have_another_paper() {
        let section = |more: &str, sides: [u32; 2]| {
            format!(
                r#"<w:sectPr>{more}<w:pgSz w:w="{}" w:h="{}"/></w:sectPr>"#,
                sides[0], sides[1]
            )
        };
        let body = format!(
            "{}<w:p><w:pPr>{}</w:pPr></w:p>{}{}",
            paragraph("", "Một"),
            section("", [12000, 16000]),
            paragraph("", "Hai"),
            section(
                r#"<w:pgNumType w:start="1" w:fmt="lowerRoman"/>"#,
                [16000, 12000]
            ),
        );
        let paper = document(&body);
        let sizes: Vec<_> = paper
            .pages
            .iter()
            .map(|page| (page.width, page.height))
            .collect();
        assert_eq!(sizes, [(600.0, 800.0), (800.0, 600.0)]);
        let last = &paper.pages[1];
        assert_eq!((last.starts, &last.count[..]), (Some(1), "lowerRoman"));
    }

    #[test]
    fn other_files_are_refused() {
        assert!(word(b"x").is_err() && sheets(b"x").is_err() && slides(b"x").is_err());
    }
}
