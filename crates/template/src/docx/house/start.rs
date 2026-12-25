//! Tells the cover and the pages after it from the content of a document.

use std::sync::LazyLock;

use regex::Regex;

use super::roles::is_title;
use crate::model::{Fixed, Item, Paragraph, loose};

/// Longer ones are sentences. In characters.
const LONGEST_HEADING: usize = 150;

/// How a typed number is written, from the outer levels to the inner ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Form {
    /// Such as "Chương 1".
    Word,
    Roman,
    Letter,
    /// With so many numbers, such as "1.2".
    Decimal(usize),
}

/// The typed number at the start of a heading.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Typed {
    pub form: Form,
    /// What stands before the number, such as "Chương ".
    pub before: String,
    /// What stands right behind it, such as a full stop.
    pub after: String,
    /// Whether the number itself is roman.
    pub roman: bool,
    /// Bytes until the text begins.
    pub length: usize,
}

pub fn typed(text: &str) -> Option<Typed> {
    static NUMBER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"^\s*(?:(?P<word>(?i:chương|phần|mục|chapter|section|part)\s+)(?P<counted>\d+|[IVXLC]+)(?P<a>\s?[.:–-]?)|(?P<roman>[IVX]+)(?P<b>[.)])|(?P<letter>[A-Z])(?P<c>[.)])|(?P<decimal>\d+(?:\.\d+)*)(?P<d>[.)]?))(?:\s+|$)",
        )
        .unwrap()
    });
    let found = NUMBER.captures(text)?;
    let part = |name| found.name(name).map_or("", |part| part.as_str());
    let form = if !part("word").is_empty() {
        Form::Word
    } else if !part("roman").is_empty() {
        Form::Roman
    } else if !part("letter").is_empty() {
        Form::Letter
    } else {
        let numbers = part("decimal").split('.').count();
        // "3 roles" is not the third heading.
        if numbers == 1 && part("d").is_empty() {
            return None;
        }
        Form::Decimal(numbers)
    };
    let counted = part("counted");
    Some(Typed {
        form,
        before: part("word").into(),
        after: ["a", "b", "c", "d"].map(part).concat(),
        roman: form == Form::Roman || counted.starts_with(|char: char| char.is_alphabetic()),
        length: found[0].len(),
    })
}

/// A heading in the body, by style or by hand.
#[derive(Clone, Debug)]
pub struct Heading {
    pub index: usize,
    pub level: u8,
    pub typed: Option<Typed>,
    /// Whether it only looks like one.
    pub by_hand: bool,
}

/// The headings of a document. Bold lines with numbers count when it has no others.
pub fn headings(items: &[Item]) -> Vec<Heading> {
    let lines = || {
        let paragraphs = items.iter().enumerate();
        paragraphs.filter_map(|(index, item)| Some((index, item.paragraph()?)))
    };
    let real: Vec<Heading> = lines()
        .filter(|(_, line)| line.fixed.is_none() && !line.is_blank())
        .filter_map(|(index, line)| {
            Some(Heading {
                index,
                level: line.heading?,
                typed: typed(&line.text),
                by_hand: false,
            })
        })
        .collect();
    let content = real
        .iter()
        .filter(|heading| !is_front(&items[heading.index].plain()));
    if content.count() > 1 {
        return real;
    }
    let typed: Vec<(usize, Typed)> = lines()
        .filter(|(_, line)| is_bold_line(line))
        .filter_map(|(index, line)| Some((index, typed(&line.text)?)))
        .collect();
    let mut forms: Vec<Form> = typed.iter().map(|(_, typed)| typed.form).collect();
    forms.sort();
    forms.dedup();
    let mut all = real;
    all.extend(typed.into_iter().map(|(index, typed)| {
        let level = forms.iter().position(|form| *form == typed.form);
        Heading {
            index,
            level: level.map_or(1, |level| level as u8 + 1).min(9),
            typed: Some(typed),
            by_hand: true,
        }
    }));
    all.sort_by_key(|heading| heading.index);
    all.dedup_by_key(|heading| heading.index);
    all
}

fn is_bold_line(line: &Paragraph) -> bool {
    line.bold
        && line.fixed.is_none()
        && line.heading.is_none()
        && line.text.chars().count() < LONGEST_HEADING
        && !is_entry(&line.text)
}

/// A line of a table of contents that was typed, such as "1. Overview ........ 3".
pub fn is_entry(text: &str) -> bool {
    static ENTRY: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\S\s*(?:\.{3,}|…{2,}|(?:\. ){3,}|\t)\s*\d+\s*$").unwrap());
    ENTRY.is_match(text)
}

/// Headings of pages before the content.
pub fn is_front(text: &str) -> bool {
    static NAMES: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"^(?:mục lục|(?:table of )?contents|(?:bảng )?(?:lịch sử|nhật ký|theo dõi|ghi nhận)(?: \S+){0,3} (?:thay đổi|sửa đổi|phiên bản|cập nhật|tài liệu)|(?:bảng )?theo dõi (?:thay|sửa) đổi|(?:document |revision |version |change )+(?:history|log|control|records?|information|details)|records? of (?:changes?|revisions?)|signature(?: page)?|(?:trang )?(?:ký )?(?:phê )?duyệt(?: tài liệu)?|trang ký|approvals?|(?:document )?approval|(?:thông tin|kiểm soát|quản lý) (?:chung về )?tài liệu|(?:danh (?:mục|sách) (?:các )?)?(?:hình(?: ảnh| vẽ)?|bảng(?: biểu)?)(?:,? (?:và )?(?:hình(?: ảnh| vẽ)?|bảng(?: biểu)?))?|list of (?:figures|tables)|distribution(?: list)?|(?:danh sách )?phân phối(?: tài liệu)?)$",
        )
        .unwrap()
    });
    let text = loose(text);
    let text = typed(&text).map_or(text.as_str(), |typed| &text[typed.length..]);
    NAMES.is_match(text)
}

fn is_contents(item: &Item) -> bool {
    item.paragraph().is_some_and(|line| {
        line.fixed == Some(Fixed::Contents) || (line.heading.is_none() && is_entry(&line.text))
    })
}

/// Where the content begins. Everything before it is kept, everything from there on is only an example.
pub fn begin(items: &[Item]) -> usize {
    let mut content = headings(items);
    content.retain(|heading| !is_front(&items[heading.index].plain()));
    let last = content.last().map_or(0, |heading| heading.index);
    let contents = items[..last].iter().rposition(is_contents);
    if let Some(contents) = contents {
        let after = content.iter().find(|heading| heading.index > contents);
        return after.map_or(items.len(), |heading| heading.index);
    }
    // The title can be the only heading of its level.
    if let [title, first, ..] = &content[..]
        && title.typed.is_none()
        && is_title(&items[title.index].plain())
        && content[1..].iter().all(|other| other.level > title.level)
    {
        return first.index;
    }
    content.first().map_or(items.len(), |first| first.index)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str, heading: Option<u8>, bold: bool) -> Item {
        Item::Paragraph(Paragraph {
            text: text.into(),
            heading,
            bold,
            ..Paragraph::default()
        })
    }

    #[test]
    fn typed_numbers_are_read() {
        for (text, form, before, after) in [
            ("1. Tổng quan", Form::Decimal(1), "", "."),
            ("2.1 Phạm vi", Form::Decimal(2), "", ""),
            ("2.1.3. Ngoài phạm vi", Form::Decimal(3), "", "."),
            ("I. Căn cứ", Form::Roman, "", "."),
            ("A) Phụ lục", Form::Letter, "", ")"),
            ("Chương 2: Yêu cầu", Form::Word, "Chương ", ":"),
        ] {
            let typed = typed(text).unwrap();
            assert_eq!(
                (typed.form, &typed.before[..], &typed.after[..]),
                (form, before, after),
                "{text}"
            );
            assert!(!text[typed.length..].starts_with(' '));
        }
        assert_eq!(typed("3 vai trò"), None);
        assert_eq!(typed("Phạm vi"), None);
    }

    #[test]
    fn pages_before_the_content_are_known() {
        for text in [
            "MỤC LỤC",
            "Lịch sử thay đổi",
            "Bảng ghi nhận thay đổi tài liệu",
            "Record of change",
            "REVISION HISTORY",
            "SIGNATURE PAGE",
            "Danh mục hình ảnh",
            "Phê duyệt tài liệu",
        ] {
            assert!(is_front(text), "{text}");
        }
        for text in [
            "1. Tổng quan",
            "Giới thiệu",
            "Quy trình duyệt",
            "Thay đổi giá",
        ] {
            assert!(!is_front(text), "{text}");
        }
    }

    #[test]
    fn the_content_begins_with_its_first_heading() {
        let real = [
            line("ĐẶC TẢ", None, true),
            line("Lịch sử thay đổi", Some(1), true),
            line("Giới thiệu", Some(1), true),
            line("Phạm vi", Some(2), true),
        ];
        assert_eq!(begin(&real), 2);
        // The title is a heading as well.
        let titled = [
            line("SRS", Some(1), true),
            line("Giới thiệu", Some(2), true),
            line("Phạm vi", Some(2), true),
        ];
        assert_eq!(begin(&titled), 1);
        let typed = [
            line("ĐẶC TẢ", None, true),
            line("MỤC LỤC", None, true),
            line("1. Tổng quan ........ 3", None, false),
            line("1.1. Mục đích\t3", None, true),
            line("", None, false),
            line("1. Tổng quan", None, true),
            line("1.1. Mục đích", None, true),
        ];
        assert_eq!(begin(&typed), 5);
        let levels: Vec<u8> = headings(&typed)
            .iter()
            .map(|heading| heading.level)
            .collect();
        assert_eq!(levels, [1, 2]);
        // An empty form.
        assert_eq!(begin(&[line("[Tên tài liệu]", None, true)]), 1);
    }
}
