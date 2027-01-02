//! Notes that people leave in a PDF file: what they marked, struck out or wrote on a page.

use std::{collections::HashMap, panic::catch_unwind};

use fuku_template::{Remark, Spot};
use pdf_extract::{
    Dictionary, Document, MediaBox, Object, ObjectId, OutputDev, OutputError, Transform,
    decode_text_string, output_doc_page,
};

/// The letters on a page, from the lower left corner, in points.
#[derive(Default)]
struct Letters(Vec<Letter>);

struct Letter {
    x: f64,
    y: f64,
    width: f64,
    size: f64,
    text: String,
}

type Drawn = Result<(), OutputError>;

impl OutputDev for Letters {
    fn begin_page(&mut self, _: u32, _: &MediaBox, _: Option<(f64, f64, f64, f64)>) -> Drawn {
        Ok(())
    }
    fn end_page(&mut self) -> Drawn {
        Ok(())
    }
    fn output_character(
        &mut self,
        place: &Transform,
        width: f64,
        _: f64,
        size: f64,
        text: &str,
    ) -> Drawn {
        let size = size * place.m11.hypot(place.m12);
        self.0.push(Letter {
            x: place.m31,
            y: place.m32,
            width: width * size,
            size,
            text: text.into(),
        });
        Ok(())
    }
    fn begin_word(&mut self) -> Drawn {
        Ok(())
    }
    fn end_word(&mut self) -> Drawn {
        Ok(())
    }
    fn end_line(&mut self) -> Drawn {
        Ok(())
    }
}

/// Left, bottom, right, top.
#[derive(Clone, Copy, Debug)]
struct Area(f64, f64, f64, f64);

impl Area {
    fn around(points: &[f64]) -> Option<Self> {
        let of = |from: usize| points.iter().skip(from).step_by(2).copied();
        let least = |from| of(from).fold(f64::INFINITY, f64::min);
        let most = |from| of(from).fold(f64::NEG_INFINITY, f64::max);
        (points.len() >= 4).then(|| Self(least(0), least(1), most(0), most(1)))
    }

    fn holds(&self, letter: &Letter) -> bool {
        let Self(left, bottom, right, top) = *self;
        // Letters stand on their line, a little above the lower edge of what is marked.
        let (x, y) = (letter.x + letter.width / 2.0, letter.y + letter.size * 0.25);
        (left..=right).contains(&x) && (bottom..=top).contains(&y)
    }
}

impl Letters {
    fn text<'a>(letters: impl Iterator<Item = &'a Letter>) -> String {
        let mut text = String::new();
        let mut last: Option<&Letter> = None;
        for letter in letters {
            if let Some(last) = last {
                let apart = letter.x - (last.x + last.width) > last.size * 0.15;
                if apart || (letter.y - last.y).abs() > last.size * 0.5 {
                    text.push(' ');
                }
            }
            text.push_str(&letter.text);
            last = Some(letter);
        }
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    fn inside(&self, areas: &[Area]) -> String {
        let marked = |letter: &&Letter| areas.iter().any(|area| area.holds(letter));
        Self::text(self.0.iter().filter(marked))
    }

    /// The line at the height of a note that marks nothing.
    fn beside(&self, area: Area) -> String {
        let middle = f64::midpoint(area.1, area.3);
        let far = |letter: &Letter| (letter.y + letter.size * 0.25 - middle).abs();
        let closest = self.0.iter().min_by(|a, b| far(a).total_cmp(&far(b)));
        let Some(closest) = closest else {
            return String::new();
        };
        let same = |letter: &&Letter| (letter.y - closest.y).abs() < closest.size * 0.4;
        Self::text(self.0.iter().filter(same))
    }
}

/// A note as it is written in the file.
struct Note {
    id: Option<ObjectId>,
    /// What it answers, or what it belongs to.
    parent: Option<ObjectId>,
    kind: Vec<u8>,
    by: String,
    text: String,
    areas: Vec<Area>,
    place: Option<Area>,
}

fn numbers(document: &Document, object: &Object) -> Vec<f64> {
    let list = document.dereference(object).ok();
    let list = list.and_then(|(_, list)| list.as_array().ok());
    let numbers = list.into_iter().flatten();
    numbers
        .filter_map(|one| one.as_float().ok().map(f64::from))
        .collect()
}

fn note(document: &Document, id: Option<ObjectId>, all: &Dictionary) -> Option<Note> {
    let text = |key: &[u8]| {
        let (_, value) = document.dereference(all.get(key).ok()?).ok()?;
        let text = decode_text_string(value).ok()?;
        Some(text.replace('\r', "\n").trim().to_string())
    };
    let kind = all.get(b"Subtype").ok()?.as_name().ok()?.to_vec();
    // Links, fields of forms, the windows of notes, and marks such as "read" are no notes.
    let other = [&b"Link"[..], b"Popup", b"Widget"].contains(&&kind[..]);
    if other || all.has(b"StateModel") {
        return None;
    }
    let quads = all.get(b"QuadPoints").ok();
    let quads = quads.map(|quads| numbers(document, quads));
    let areas = quads.unwrap_or_default();
    let place = all.get(b"Rect").ok().map(|rect| numbers(document, rect));
    Some(Note {
        id,
        parent: all.get(b"IRT").ok().and_then(|one| one.as_reference().ok()),
        kind,
        by: text(b"T").unwrap_or_default(),
        text: text(b"Contents").unwrap_or_default(),
        areas: areas.chunks_exact(8).filter_map(Area::around).collect(),
        place: place.and_then(|place| Area::around(&place)),
    })
}

/// All notes of a page, in the order in which they were made.
fn notes(document: &Document, page: ObjectId) -> Vec<Note> {
    let list = document.get_dictionary(page).ok();
    let list = list.and_then(|page| page.get(b"Annots").ok());
    let list = list.and_then(|list| document.dereference(list).ok());
    let list = list.and_then(|(_, list)| list.as_array().ok());
    let read = |one: &Object| {
        let id = one.as_reference().ok();
        let (_, all) = document.dereference(one).ok()?;
        note(document, id, all.as_dict().ok()?)
    };
    list.into_iter().flatten().filter_map(read).collect()
}

/// Notes with what belongs to them. A replacement consists of two: the new words, and what they stand for.
fn remarks(notes: Vec<Note>, letters: &Letters) -> Vec<Remark> {
    let struck = |note: &Note| note.kind == b"StrikeOut";
    let mut all: Vec<Note> = Vec::new();
    let mut threads: HashMap<ObjectId, usize> = HashMap::new();
    let mut replaced = Vec::new();
    for note in notes {
        let first = note.parent.and_then(|parent| threads.get(&parent).copied());
        let at = first.unwrap_or(all.len());
        threads.extend(note.id.map(|id| (id, at)));
        let Some(first) = first else {
            all.push(note);
            replaced.push(false);
            continue;
        };
        let known = &mut all[first];
        if struck(&note) && known.kind == b"Caret" {
            known.areas = note.areas;
            replaced[first] = true;
        } else if !note.text.is_empty() {
            let answer = match &note.by[..] {
                "" => note.text,
                by => format!("{by}: {}", note.text),
            };
            known.text = format!("{}\n{answer}", known.text).trim().into();
        }
    }
    let told = |(note, replaced): (Note, bool)| {
        let text = match (&note.text[..], replaced) {
            ("", true) => "Bỏ phần này".into(),
            ("", false) if struck(&note) => "Bỏ phần này".into(),
            ("", false) => return None,
            (text, true) => format!("Thay bằng “{text}”"),
            (text, false) if note.kind == b"Caret" => format!("Thêm “{text}” vào đây"),
            (text, false) => text.into(),
        };
        let marked = letters.inside(&note.areas);
        let beside = note.place.filter(|_| marked.is_empty());
        Some(Remark {
            answers: Vec::new(),
            spot: Some(Spot::Words {
                paragraph: beside.map_or(String::new(), |place| letters.beside(place)),
                marked,
                row: Vec::new(),
            }),
            by: note.by,
            text,
        })
    };
    all.into_iter().zip(replaced).filter_map(told).collect()
}

/// Nothing when the file cannot be read.
pub(crate) fn read(data: &[u8]) -> Option<Vec<Remark>> {
    let read = || {
        let mut document = Document::load_mem(data).ok()?;
        if document.is_encrypted() {
            document.decrypt("").ok()?;
        }
        let mut found = Vec::new();
        for (number, page) in document.get_pages() {
            let notes = notes(&document, page);
            if notes.is_empty() {
                continue;
            }
            let mut letters = Letters::default();
            // Without the letters, the notes still say something.
            let _ = output_doc_page(&document, &mut letters, number);
            found.extend(remarks(notes, &letters));
        }
        Some(found)
    };
    // The reader gives up on some broken files with a panic.
    catch_unwind(read).ok().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A page with some lines, and annotations.
    fn page(lines: &[&str], annotations: &[&str]) -> Vec<u8> {
        let line = |(at, text): (usize, &&str)| {
            format!("BT /F1 10 Tf 72 {} Td ({text}) Tj ET\n", 700 - 20 * at)
        };
        let drawn: String = lines.iter().enumerate().map(line).collect();
        let first = 6;
        let list: Vec<String> = (0..annotations.len())
            .map(|at| format!("{} 0 R", first + at))
            .collect();
        let mut objects = vec![
            "<</Type/Catalog/Pages 2 0 R>>".to_string(),
            "<</Type/Pages/Kids[3 0 R]/Count 1>>".into(),
            format!(
                "<</Type/Page/Parent 2 0 R/MediaBox[0 0 595 842]/Contents 4 0 R/Resources<</Font<</F1 5 0 R>>>>/Annots[{}]>>",
                list.join(" ")
            ),
            format!("<</Length {}>>\nstream\n{drawn}endstream", drawn.len()),
            "<</Type/Font/Subtype/Type1/BaseFont/Courier/Encoding/WinAnsiEncoding>>".into(),
        ];
        objects.extend(
            annotations
                .iter()
                .map(|one| format!("<</Type/Annot{one}>>")),
        );
        let (mut file, mut places) = (String::from("%PDF-1.7\n"), Vec::new());
        for (at, object) in objects.iter().enumerate() {
            places.push(file.len());
            file += &format!("{} 0 obj\n{object}\nendobj\n", at + 1);
        }
        let start = file.len();
        file += &format!("xref\n0 {}\n0000000000 65535 f \n", places.len() + 1);
        for place in &places {
            file += &format!("{place:010} 00000 n \n");
        }
        file += &format!(
            "trailer\n<</Size {}/Root 1 0 R>>\nstartxref\n{start}\n%%EOF",
            places.len() + 1
        );
        file.into_bytes()
    }

    /// Letters of Courier at 10 points are 6 points wide.
    fn marked(line: usize, first: usize, last: usize) -> String {
        let (left, right) = (72 + 6 * first, 72 + 6 * last);
        let (bottom, top) = (697 - 20 * line, 709 - 20 * line);
        format!(
            "/Rect[{left} {bottom} {right} {top}]/QuadPoints[{left} {top} {right} {top} {left} {bottom} {right} {bottom}]"
        )
    }

    #[test]
    fn notes_in_a_pdf_come_with_the_words_that_they_mark() {
        let data = page(
            &["Huy truoc 24 gio.", "Moi ca 20 phut."],
            &[
                &format!(
                    "/Subtype/Highlight{}/T(Lan)/Contents(Sao lai 24?)",
                    marked(0, 10, 16)
                ),
                "/Subtype/Popup/Rect[0 0 9 9]/Parent 6 0 R",
                &format!(
                    "/Subtype/Text{}/T(Minh)/IRT 6 0 R/Contents<FEFF0110 00FA006E0067>",
                    marked(0, 0, 1)
                ),
                "/Subtype/Text/Rect[30 676 50 696]/T(Lan)/Contents(Thieu ca toi)",
                &format!("/Subtype/Caret{}/T(Hoa)/Contents(30)", marked(1, 7, 9)),
                &format!(
                    "/Subtype/StrikeOut{}/T(Hoa)/IRT 10 0 R/IT/StrikeOutTextEdit",
                    marked(1, 7, 9)
                ),
                &format!("/Subtype/StrikeOut{}/T(Hoa)", marked(1, 0, 6)),
                &format!("/Subtype/Highlight{}/T(Hoa)", marked(1, 0, 3)),
                "/Subtype/Link/Rect[0 0 9 9]/Contents(x)",
            ],
        );
        let found = read(&data).unwrap();
        let found: Vec<_> = found
            .iter()
            .map(|remark| {
                let Some(Spot::Words {
                    marked, paragraph, ..
                }) = &remark.spot
                else {
                    panic!("{remark:?}");
                };
                (
                    &marked[..],
                    &paragraph[..],
                    &remark.by[..],
                    &remark.text[..],
                )
            })
            .collect();
        assert_eq!(
            found,
            [
                ("24 gio", "", "Lan", "Sao lai 24?\nMinh: Đúng"),
                ("", "Moi ca 20 phut.", "Lan", "Thieu ca toi"),
                ("20", "", "Hoa", "Thay bằng “30”"),
                ("Moi ca", "", "Hoa", "Bỏ phần này"),
            ]
        );
        assert_eq!(read(b"%PDF-1.4 broken"), None);
        assert_eq!(read(&page(&["Khong co gi"], &[])), Some(vec![]));
    }
}
