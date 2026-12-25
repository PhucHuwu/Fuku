//! Reads what the slides of a PowerPoint file say. Their look does not matter here.

use crate::{
    model::{Result, TemplateError},
    ooxml::{
        dom::{Dom, Node},
        package::Package,
    },
};

/// What stands on a slide, in the order in which the file has it, but with the title first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SlideText {
    pub title: String,
    /// The text of a shape, or one row of a table with ` | ` between its cells.
    pub texts: Vec<String>,
    /// What the speaker says.
    pub notes: String,
}

/// Placeholders that repeat the same on every slide.
const REPEATED: [&str; 4] = ["sldNum", "ftr", "dt", "hdr"];
/// Older programs find the same content there once more, as a picture.
const AGAIN: &str = "Fallback";

pub fn read_slides(data: &[u8]) -> Result<Vec<SlideText>> {
    let mut package = Package::open(data)?;
    let main = package.main_part()?;
    let root = package.root(&main)?;
    if !package.dom.is(root, "presentation") {
        return Err(TemplateError::new("File không phải bài trình chiếu."));
    }
    let relations = package.relationships(&main);
    let listed = package.dom.child(root, "sldIdLst");
    let listed = listed.map(|list| package.dom.children_named(list, "sldId"));
    let parts: Vec<String> = listed
        .unwrap_or_default()
        .into_iter()
        .filter_map(|slide| {
            // It has an id of its own next to the one that leads to the slide.
            let name = package.dom.link_name(slide)?;
            let mut attributes = package.dom.attributes(slide).iter();
            let (_, id) = attributes.find(|(key, _)| **key == *name)?;
            let relation = relations.iter().find(|relation| relation.id == *id)?;
            Some(relation.target.clone())
        })
        .collect();
    parts.iter().map(|part| slide(&mut package, part)).collect()
}

fn slide(package: &mut Package, part: &str) -> Result<SlideText> {
    let root = package.root(part)?;
    let mut read = SlideText::default();
    let shapes = package.dom.descend(root, |name| name == AGAIN);
    for shape in shapes {
        let dom = &package.dom;
        match dom.name(shape) {
            "sp" => {
                let kind = kind(dom, shape);
                let text = said(dom, shape);
                if text.is_empty() || REPEATED.contains(&kind) {
                    continue;
                }
                if matches!(kind, "title" | "ctrTitle") && read.title.is_empty() {
                    read.title = text.replace('\n', " ");
                } else {
                    read.texts.push(text);
                }
            }
            "tr" => {
                let cells = dom.children_named(shape, "tc").into_iter();
                let cells = cells.map(|cell| said(dom, cell).replace('\n', " "));
                let cells: Vec<String> = cells.filter(|text| !text.is_empty()).collect();
                read.texts
                    .extend((!cells.is_empty()).then(|| cells.join(" | ")));
            }
            // The words of a SmartArt drawing are in a part of their own.
            "relIds" => {
                let id = dom.attr(shape, "dm").unwrap_or_default().to_string();
                let relations = package.relationships(part);
                let relation = relations.iter().find(|relation| relation.id == id);
                let Some(target) = relation.map(|relation| &relation.target) else {
                    continue;
                };
                if let Ok(root) = package.root(target) {
                    let dom = &package.dom;
                    let points = dom.find(root, &["pt"]).into_iter();
                    let texts = points.map(|point| said(dom, point));
                    read.texts.extend(texts.filter(|text| !text.is_empty()));
                }
            }
            _ => {}
        }
    }
    for (_, root) in package.related_roots(part, "notesSlide")? {
        let dom = &package.dom;
        let shapes = dom.find(root, &["sp"]).into_iter();
        let notes = shapes.filter(|&shape| kind(dom, shape) == "body");
        let notes: Vec<String> = notes.map(|shape| said(dom, shape)).collect();
        read.notes = notes.join("\n").trim().into();
    }
    Ok(read)
}

/// What a placeholder is for. Empty for other shapes, and for ones that take anything.
fn kind(dom: &Dom, shape: Node) -> &str {
    let holder = dom.path(shape, &["nvSpPr", "nvPr", "ph"]);
    holder
        .and_then(|holder| dom.attr(holder, "type"))
        .unwrap_or_default()
}

/// The paragraphs inside of something, one a line.
fn said(dom: &Dom, within: Node) -> String {
    let paragraphs = dom.find(within, &["p"]).into_iter();
    let lines = paragraphs.map(|paragraph| {
        let pieces = dom.descend(paragraph, |_| false).into_iter();
        let words: String = pieces
            .map(|piece| match dom.name(piece) {
                "t" => dom.text(piece),
                "br" => " ".into(),
                "tab" => " ".into(),
                _ => String::new(),
            })
            .collect();
        words.trim().to_string()
    });
    let lines: Vec<String> = lines.filter(|line| !line.is_empty()).collect();
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Write as _};

    use zip::{ZipWriter, write::SimpleFileOptions};

    use super::*;

    const RELATION: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

    fn file(parts: &[(&str, String)]) -> Vec<u8> {
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, text) in parts {
            zip.start_file(*name, SimpleFileOptions::default()).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    fn relations(all: &[(&str, &str, &str)]) -> String {
        let all = all.iter().map(|(id, kind, target)| {
            format!(r#"<Relationship Id="{id}" Type="{RELATION}/{kind}" Target="{target}"/>"#)
        });
        format!("<Relationships>{}</Relationships>", all.collect::<String>())
    }

    fn shape(kind: &str, paragraphs: &[&str]) -> String {
        let text = paragraphs
            .iter()
            .map(|text| format!("<a:p><a:r><a:t>{text}</a:t></a:r></a:p>"));
        format!(
            r#"<p:sp><p:nvSpPr><p:nvPr>{kind}</p:nvPr></p:nvSpPr><p:txBody>{}</p:txBody></p:sp>"#,
            text.collect::<String>()
        )
    }

    fn deck(slides: &[&str]) -> Vec<u8> {
        let list = (1..=slides.len())
            .rev()
            .map(|n| format!(r#"<p:sldId id="{}" r:id="s{n}"/>"#, 255 + n));
        let targets: Vec<(String, String)> = (1..=slides.len())
            .map(|n| (format!("s{n}"), format!("slides/slide{n}.xml")))
            .collect();
        let links: Vec<_> = targets
            .iter()
            .map(|(id, target)| (&id[..], "slide", &target[..]))
            .collect();
        let mut parts = vec![
            ("[Content_Types].xml".to_string(), "<Types/>".to_string()),
            (
                "_rels/.rels".into(),
                relations(&[("r1", "officeDocument", "ppt/presentation.xml")]),
            ),
            (
                "ppt/presentation.xml".into(),
                format!(
                    r#"<p:presentation xmlns:p="p" xmlns:r="r"><p:sldIdLst>{}</p:sldIdLst></p:presentation>"#,
                    list.collect::<String>()
                ),
            ),
            (
                "ppt/_rels/presentation.xml.rels".into(),
                relations(&links),
            ),
            (
                "ppt/slides/_rels/slide1.xml.rels".into(),
                relations(&[
                    ("r1", "notesSlide", "../notesSlides/notesSlide1.xml"),
                    ("r2", "diagramData", "../diagrams/data1.xml"),
                ]),
            ),
            (
                "ppt/notesSlides/notesSlide1.xml".into(),
                format!(
                    r#"<p:notes xmlns:p="p" xmlns:a="a">{}{}</p:notes>"#,
                    shape(r#"<p:ph type="body" idx="1"/>"#, &["Chào mọi người", "Mời hỏi"]),
                    shape(r#"<p:ph type="sldNum"/>"#, &["1"])
                ),
            ),
            (
                "ppt/diagrams/data1.xml".into(),
                r#"<d:dataModel xmlns:d="d" xmlns:a="a"><d:ptLst><d:pt type="doc"/><d:pt><d:t><a:p><a:r><a:t>Tiếp nhận</a:t></a:r></a:p></d:t></d:pt><d:pt><d:t><a:p><a:r><a:t>Phân loại</a:t></a:r></a:p></d:t></d:pt></d:ptLst></d:dataModel>"#
                    .into(),
            ),
        ];
        for (index, shapes) in slides.iter().enumerate() {
            parts.push((
                format!("ppt/slides/slide{}.xml", index + 1),
                format!(
                    r#"<p:sld xmlns:p="p" xmlns:a="a" xmlns:r="r" xmlns:m="m"><p:cSld><p:spTree>{shapes}</p:spTree></p:cSld></p:sld>"#
                ),
            ));
        }
        let parts: Vec<(&str, String)> = parts
            .iter()
            .map(|(name, text)| (&name[..], text.clone()))
            .collect();
        file(&parts)
    }

    #[test]
    fn slides_are_read_in_the_order_of_the_show() {
        let title = |text: &str| shape(r#"<p:ph type="title"/>"#, &[text]);
        let (first, second) = (title("Một"), title("Hai"));
        let read = read_slides(&deck(&[&first, &second])).unwrap();
        let titles: Vec<&str> = read.iter().map(|slide| &slide.title[..]).collect();
        assert_eq!(titles, ["Hai", "Một"]);
    }

    #[test]
    fn texts_tables_drawings_and_notes_are_found_wherever_they_are() {
        let shapes = [
            shape("", &["Trên tiêu đề", "Dòng hai"]),
            shape(r#"<p:ph type="title"/>"#, &["Quy trình"]),
            shape(r#"<p:ph type="sldNum"/>"#, &["7"]),
            format!("<p:grpSp><p:grpSp>{}</p:grpSp></p:grpSp>", shape("", &["Trong nhóm"])),
            "<p:graphicFrame><a:tbl><a:tr><a:tc><a:txBody><a:p><a:r><a:t>UC01</a:t></a:r></a:p></a:txBody></a:tc><a:tc><a:txBody><a:p><a:r><a:t>Mượn</a:t></a:r><a:br/><a:r><a:t>Trả</a:t></a:r></a:p></a:txBody></a:tc></a:tr></a:tbl></p:graphicFrame>".into(),
            r#"<m:AlternateContent><m:Choice><p:graphicFrame><d:relIds xmlns:d="d" r:dm="r2"/></p:graphicFrame></m:Choice><m:Fallback>"#.to_string()
                + &shape("", &["Tiếp nhận"])
                + "</m:Fallback></m:AlternateContent>",
        ];
        let read = read_slides(&deck(&[&shapes.concat()])).unwrap();
        assert_eq!(read[0].title, "Quy trình");
        assert_eq!(
            read[0].texts,
            [
                "Trên tiêu đề\nDòng hai",
                "Trong nhóm",
                "UC01 | Mượn Trả",
                "Tiếp nhận",
                "Phân loại"
            ]
        );
        assert_eq!(read[0].notes, "Chào mọi người\nMời hỏi");
    }

    #[test]
    fn other_files_are_refused() {
        assert!(read_slides(b"x").is_err());
        let word = file(&[
            ("[Content_Types].xml", "<Types/>".into()),
            (
                "_rels/.rels",
                relations(&[("r1", "officeDocument", "word/document.xml")]),
            ),
            ("word/document.xml", r#"<w:document xmlns:w="w"/>"#.into()),
        ]);
        assert!(read_slides(&word).is_err());
    }
}
