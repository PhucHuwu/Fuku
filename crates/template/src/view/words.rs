//! Text in shapes. Excel and PowerPoint store it in the same way.

use super::{
    color::Color,
    page::{Block, Line, Piece, Text, add, join},
    shape::{Theme, emu, is_on},
};
use crate::{
    docx::house::numbers::{numeral, sign},
    ooxml::dom::{Dom, Node},
};

/// Levels of lists.
const LEVELS: usize = 9;

/// Reads the text of one shape.
pub struct Words<'v> {
    pub dom: &'v Dom,
    pub theme: &'v Theme,
    /// Formats of the levels, the strongest first.
    pub lists: Vec<Node>,
    /// The colour that the style of the shape gives.
    pub color: Option<Color>,
    /// Whether the letters are bold where nothing else is said.
    pub strong: bool,
    /// In points, for text about which nothing is said.
    pub size: f32,
    /// How much smaller the letters are so that all of them fit, and how much closer the lines.
    pub scale: f32,
    pub tight: f32,
    /// Of the slide.
    pub number: Option<usize>,
}

/// A number like `12000`, which stands for 12 percent, or `12%`.
pub fn share(value: Option<&str>) -> Option<f32> {
    let value = value?;
    match value.strip_suffix('%') {
        Some(value) => Some(value.parse::<f32>().ok()? / 100.0),
        None => Some(value.parse::<f32>().ok()? / 100_000.0),
    }
}

impl Words<'_> {
    /// The paragraphs of a body.
    pub fn blocks(&self, body: Node) -> Vec<Block> {
        let mut counts: [(u32, String); LEVELS] = Default::default();
        let mut blocks = Vec::new();
        for paragraph in self.dom.children_named(body, "p") {
            let line = self.line(paragraph, &mut counts);
            add(&mut blocks, Block::Line(line.into()));
        }
        blocks
    }

    /// Whether there is anything to read.
    pub fn is_empty(&self, body: Node) -> bool {
        let texts = self.dom.find(body, &["t"]);
        texts.into_iter().all(|text| self.dom.text(text).is_empty())
    }

    /// Where the formatting of a paragraph can stand, the strongest first, without its own.
    fn styles(&self, level: usize) -> Vec<Node> {
        let name = format!("lvl{}pPr", level + 1);
        let named = |name: &str| {
            let places = self.lists.iter();
            let places = places.filter_map(|&list| self.dom.child(list, name));
            places.collect::<Vec<_>>()
        };
        let mut places = named(&name);
        places.extend(named("defPPr"));
        places
    }

    fn line(&self, paragraph: Node, counts: &mut [(u32, String); LEVELS]) -> Line {
        let dom = self.dom;
        let own = dom.child(paragraph, "pPr");
        let level = own.and_then(|own| dom.attr(own, "lvl")?.parse::<usize>().ok());
        let level = level.unwrap_or(0).min(LEVELS - 1);
        let styles = self.styles(level);
        let places: Vec<Node> = own.into_iter().chain(styles.iter().copied()).collect();
        let letters: Vec<Node> = styles
            .iter()
            .filter_map(|&style| dom.child(style, "defRPr"))
            .collect();
        let value = |name: &str| places.iter().find_map(|&place| dom.attr(place, name));
        let space = |name: &str| {
            let space = places.iter().find_map(|&place| dom.child(place, name))?;
            let part = |name: &str| dom.value(space, &[name]);
            match part("spcPts") {
                Some(points) => Some((points.parse::<f32>().ok()? / 100.0, true)),
                None => Some((share(part("spcPct"))?, false)),
            }
        };
        let mut pieces = Vec::new();
        self.read(paragraph, &letters, &mut pieces);
        let end = dom.child(paragraph, "endParaRPr");
        let empty = pieces.is_empty();
        let usual = self.ink(end, &letters);
        let first = pieces.iter().find_map(|piece| match piece {
            Piece::Text(text) => Some(text.clone()),
            _ => None,
        });
        let first = first.unwrap_or_else(|| usual.clone());
        let label = if empty {
            None
        } else {
            self.bullet(&places, level, &first, counts)
        };
        let around = |name: &str| {
            space(name).map_or(0.0, |(space, fixed)| {
                let lines = if fixed { 1.0 } else { first.size * 1.2 };
                space * lines * self.scale.min(1.0)
            })
        };
        let (leading, fixed) = space("lnSpc").unwrap_or((1.0, false));
        let side = |name: &str| emu(value(name)).unwrap_or(0.0);
        Line {
            align: match value("algn") {
                Some("ctr") => "center",
                Some("r") => "right",
                Some("just" | "justLow" | "dist" | "thaiDist") => "justify",
                _ => "left",
            },
            before: around("spcBef"),
            after: around("spcAft"),
            leading: if fixed {
                leading * self.scale
            } else {
                (leading - self.tight).max(0.5)
            },
            fixed,
            left: side("marL"),
            right: side("marR"),
            first: side("indent"),
            label,
            size: first.size,
            font: first.font.clone(),
            pieces: join(pieces),
            ..Line::default()
        }
    }

    fn read(&self, parent: Node, letters: &[Node], pieces: &mut Vec<Piece>) {
        let dom = self.dom;
        for node in dom.children(parent) {
            let own = dom.child(node, "rPr");
            let text = match dom.name(node) {
                "r" => dom.child(node, "t").map(|text| dom.text(text)),
                "br" => Some("\n".into()),
                "fld" => {
                    let slide = dom.attr(node, "type") == Some("slidenum");
                    let number = self.number.filter(|_| slide);
                    let own = dom.child(node, "t").map(|text| dom.text(text));
                    number.map(|number| number.to_string()).or(own)
                }
                // Formulas, in the only way in which they are text.
                "AlternateContent" | "m" | "oMathPara" => {
                    let node = dom.child(node, "Choice").unwrap_or(node);
                    let texts = dom.find(node, &["t"]).into_iter();
                    Some(texts.map(|text| dom.text(text)).collect())
                }
                _ => None,
            };
            let Some(text) = text.filter(|text| !text.is_empty()) else {
                continue;
            };
            for (index, part) in text.split('\t').enumerate() {
                if index > 0 {
                    pieces.push(Piece::Tab {
                        stop: None,
                        align: "left",
                        leader: false,
                    });
                }
                if !part.is_empty() {
                    pieces.push(Piece::Text(Text {
                        text: part.into(),
                        ..self.ink(own, letters)
                    }));
                }
            }
        }
    }

    /// The look of some letters.
    fn ink(&self, own: Option<Node>, styles: &[Node]) -> Text {
        let dom = self.dom;
        let places: Vec<Node> = own.into_iter().chain(styles.iter().copied()).collect();
        let value = |name: &str| places.iter().find_map(|&place| dom.attr(place, name));
        let number = |name: &str| value(name).and_then(|value| value.parse::<f32>().ok());
        let color = |place: Node| {
            let fill = self.theme.fill(dom, place)?;
            fill.css().filter(|css| !css.contains("gradient"))
        };
        let link = own.is_some_and(|own| dom.child(own, "hlinkClick").is_some());
        // What stands in the text itself is stronger than the style of the shape. All else is weaker.
        let styled = || self.color.map(|color| color.to_string());
        let usual = || styles.iter().find_map(|&place| color(place));
        let color = own.and_then(color).or_else(|| {
            let link = link.then(|| self.theme.palette.named("hlink")).flatten();
            link.map(|color| color.to_string())
                .or_else(styled)
                .or_else(usual)
        });
        let font = places.iter().find_map(|&place| {
            let name = dom.attr(dom.child(place, "latin")?, "typeface")?;
            self.theme.font(name)
        });
        let back = places.iter().find_map(|&place| {
            let back = dom.child(place, "highlight")?;
            self.theme.palette.color(dom, back, None)
        });
        let raise = number("baseline").unwrap_or(0.0);
        let size = number("sz").map_or(self.size, |size| size / 100.0) * self.scale;
        Text {
            text: String::new(),
            size: (size * 10.0).round() / 10.0,
            font: font.or_else(|| self.theme.fonts[1].clone()),
            color,
            back: back.map(|back| back.to_string()),
            bold: value("b").map_or(self.strong, |bold| is_on(Some(bold))),
            italic: is_on(value("i")),
            underline: link || value("u").is_some_and(|line| line != "none"),
            strike: value("strike").is_some_and(|line| line != "noStrike"),
            caps: value("cap") == Some("all"),
            small_caps: value("cap") == Some("small"),
            raise: if raise > 0.0 {
                Some("super")
            } else {
                (raise < 0.0).then_some("sub")
            },
            spread: number("spc").unwrap_or(0.0) / 100.0,
            ..Text::default()
        }
    }

    /// The sign or the number before a paragraph.
    fn bullet(
        &self,
        places: &[Node],
        level: usize,
        text: &Text,
        counts: &mut [(u32, String); LEVELS],
    ) -> Option<Text> {
        const KINDS: [&str; 4] = ["buNone", "buChar", "buAutoNum", "buBlip"];
        let dom = self.dom;
        let kind = places.iter().find_map(|&place| {
            let mut inside = dom.children(place).into_iter();
            inside.find(|&node| KINDS.contains(&dom.name(node)))
        });
        // A list goes on after deeper ones, but not after a text without a number.
        counts[level + 1..].fill_with(Default::default);
        let numbered = kind.filter(|&kind| dom.is(kind, "buAutoNum"));
        let Some(kind) = kind.filter(|&kind| !dom.is(kind, "buNone")) else {
            counts[level] = Default::default();
            return None;
        };
        let named = |name: &str| places.iter().find_map(|&place| dom.child(place, name));
        let font = named("buFont").and_then(|font| dom.attr(font, "typeface"));
        let label = if numbered.is_some() {
            let way = dom.attr(kind, "type").unwrap_or("arabicPeriod");
            let start = dom
                .attr(kind, "startAt")
                .and_then(|start| start.parse().ok());
            let (count, last) = &mut counts[level];
            if last != way {
                (*count, *last) = (start.unwrap_or(1) - 1, way.into());
            }
            *count += 1;
            written(*count, way)
        } else {
            counts[level] = Default::default();
            let signs = font.is_some_and(is_signs);
            let own = dom.attr(kind, "char").and_then(|sign| sign.chars().next());
            let own = own.unwrap_or('•');
            let own = match u32::from(own) {
                code @ 0x20..=0xff if signs => char::from_u32(0xf000 + code).unwrap_or(own),
                _ => own,
            };
            sign(own).to_string()
        };
        // The signs of fonts for signs are written with letters that every font has. Others stand for those of the theme.
        let own = font.filter(|font| !font.starts_with('+') && !is_signs(font));
        let size = named("buSzPct").and_then(|size| share(dom.attr(size, "val")));
        let color = named("buClr").and_then(|color| self.theme.palette.color(dom, color, None));
        Some(Text {
            text: label,
            size: text.size * size.unwrap_or(1.0),
            color: color.map(|color| color.to_string()).or(text.color.clone()),
            font: own.map(Into::into).or(text.font.clone()),
            bold: text.bold && numbered.is_some(),
            ..Text::default()
        })
    }
}

/// Whether the letters of a font are signs.
fn is_signs(font: &str) -> bool {
    font == "Symbol" || font.starts_with("Wingdings") || font == "Webdings"
}

/// A number as PowerPoint writes it, such as `a)` for `alphaLcParenR`.
fn written(number: u32, way: &str) -> String {
    let kind = match way {
        _ if way.starts_with("alphaLc") => "lowerLetter",
        _ if way.starts_with("alphaUc") => "upperLetter",
        _ if way.starts_with("romanLc") => "lowerRoman",
        _ if way.starts_with("romanUc") => "upperRoman",
        _ => "decimal",
    };
    let number = numeral(number, kind);
    match way {
        _ if way.ends_with("ParenBoth") => format!("({number})"),
        _ if way.ends_with("ParenR") => format!("{number})"),
        _ if way.ends_with("Period") => format!("{number}."),
        _ => number,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blocks(list: &str, body: &str) -> Vec<Line> {
        let mut dom = Dom::default();
        let list = dom
            .parse(&format!("<a:lstStyle>{list}</a:lstStyle>"))
            .unwrap();
        let body = dom.parse(&format!("<p:txBody>{body}</p:txBody>")).unwrap();
        let words = Words {
            dom: &dom,
            theme: &Theme::default(),
            lists: vec![list],
            color: Color::read("112233"),
            strong: false,
            size: 18.0,
            scale: 1.0,
            tight: 0.0,
            number: Some(7),
        };
        let blocks = words.blocks(body).into_iter();
        blocks
            .map(|block| match block {
                Block::Line(line) => *line,
                Block::Table(_) => panic!("there is no table"),
            })
            .collect()
    }

    #[test]
    fn text_takes_what_its_level_says() {
        let list = concat!(
            r#"<a:lvl1pPr algn="ctr"><a:defRPr sz="2800" b="1"/></a:lvl1pPr>"#,
            r#"<a:lvl2pPr marL="457200" indent="-228600"><a:buChar char="–"/><a:defRPr sz="2000"/></a:lvl2pPr>"#,
        );
        let lines = blocks(
            list,
            concat!(
                r#"<a:p><a:r><a:rPr b="0"/><a:t>Đặt </a:t></a:r><a:r><a:rPr b="0"/><a:t>lịch</a:t></a:r></a:p>"#,
                r#"<a:p><a:pPr lvl="1"/><a:r><a:rPr><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></a:rPr><a:t>Trang </a:t></a:r><a:fld type="slidenum"><a:t>1</a:t></a:fld></a:p>"#,
                r#"<a:p><a:pPr lvl="1"/></a:p>"#,
            ),
        );
        let Piece::Text(first) = &lines[0].pieces[0] else {
            panic!()
        };
        assert_eq!((lines[0].align, lines[0].pieces.len()), ("center", 1));
        assert_eq!((first.size, first.bold), (28.0, false));
        assert_eq!(first.color.as_deref(), Some("#112233"));
        assert_eq!(lines[1].words(), "Trang 7");
        assert_eq!((lines[1].left, lines[1].first), (36.0, -18.0));
        assert_eq!(lines[1].label.as_ref().unwrap().text, "–");
        assert!(lines[2].label.is_none());
    }

    #[test]
    fn lists_are_counted() {
        let numbered = |level: usize, way: &str, text: &str| {
            format!(
                r#"<a:p><a:pPr lvl="{level}"><a:buAutoNum type="{way}"/></a:pPr><a:r><a:t>{text}</a:t></a:r></a:p>"#
            )
        };
        let body = [
            numbered(0, "arabicPeriod", "a"),
            numbered(1, "alphaLcParenR", "b"),
            numbered(1, "alphaLcParenR", "c"),
            numbered(0, "arabicPeriod", "d"),
            numbered(1, "alphaLcParenR", "e"),
            "<a:p><a:r><a:t>f</a:t></a:r></a:p>".into(),
            numbered(0, "romanUcPeriod", "g"),
            r#"<a:p><a:pPr><a:buFont typeface="Wingdings"/><a:buChar char="ü"/></a:pPr><a:r><a:t>h</a:t></a:r></a:p>"#.into(),
        ];
        let labels = blocks("", &body.concat())
            .into_iter()
            .map(|line| line.label.map_or(String::new(), |label| label.text));
        let labels: Vec<String> = labels.collect();
        assert_eq!(labels, ["1.", "a)", "b)", "2.", "a)", "", "I.", "✓"]);
    }
}
