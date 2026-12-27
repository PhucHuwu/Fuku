//! What shapes and their lines look like. Word, Excel and PowerPoint store this in the same way.

use super::{
    color::{Color, Palette},
    outline::{Outline, outline, tips},
    page::Thing,
};
use crate::ooxml::dom::{Dom, Node};

/// Of drawings, for one point.
const EMU: f32 = 12_700.0;

/// The colours, fonts and ways to draw that all parts of a file share.
#[derive(Clone, Debug, Default)]
pub struct Theme {
    pub palette: Palette,
    /// Of headings and of text.
    pub fonts: [Option<String>; 2],
    fills: Vec<Node>,
    lines: Vec<Node>,
    behind: Vec<Node>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Fill {
    None,
    Flat(Color),
    /// As the web writes backgrounds, and one colour that is close to it.
    Shaded(String, Color),
    /// The id of a picture in the part that the shape belongs to.
    Picture(String),
}

impl Fill {
    pub fn css(&self) -> Option<String> {
        match self {
            Self::Flat(color) => Some(color.to_string()),
            Self::Shaded(shades, _) => Some(shades.clone()),
            Self::None | Self::Picture(_) => None,
        }
    }

    fn color(&self) -> Option<Color> {
        match self {
            Self::Flat(color) | Self::Shaded(_, color) => Some(*color),
            Self::None | Self::Picture(_) => None,
        }
    }
}

/// The line around a shape.
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke<'d> {
    pub color: Color,
    /// In points.
    pub thick: f32,
    pub dashes: Vec<f32>,
    tips: [Option<&'d str>; 2],
}

/// From the units of drawings to points.
pub fn emu(value: Option<&str>) -> Option<f32> {
    let value = value?.parse::<f32>().ok()?;
    Some((value / EMU * 10.0).round() / 10.0)
}

/// Where a shape stands, how large it is, and how it is turned. In points and degrees.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame {
    pub at: [f32; 2],
    pub size: [f32; 2],
    pub turn: f32,
    pub flip: [bool; 2],
}

/// From an `xfrm` element.
pub fn frame(dom: &Dom, node: Node) -> Frame {
    let pair = |name: &str, sides: [&str; 2]| {
        let pair = dom.child(node, name);
        sides
            .map(|side| emu(dom.attr(pair?, side)))
            .map(|side| side.unwrap_or(0.0))
    };
    let turn = dom
        .attr(node, "rot")
        .and_then(|turn| turn.parse::<f32>().ok());
    Frame {
        at: pair("off", ["x", "y"]),
        size: pair("ext", ["cx", "cy"]),
        turn: turn.unwrap_or(0.0) / 60_000.0,
        flip: ["flipH", "flipV"].map(|name| is_on(dom.attr(node, name))),
    }
}

/// How the shapes inside of a group are stretched to its size: what is added to a place, and what it is multiplied by.
pub fn stretch(dom: &Dom, node: Node) -> impl Fn(Frame) -> Frame + use<> {
    let own = frame(dom, node);
    let value = |name: &str, side: &str| {
        let pair = dom.child(node, name);
        emu(pair.and_then(|pair| dom.attr(pair, side))).unwrap_or(0.0)
    };
    let start = [value("chOff", "x"), value("chOff", "y")];
    let inner = [value("chExt", "cx"), value("chExt", "cy")];
    let scale = [0, 1].map(|side| {
        if inner[side] > 0.0 {
            own.size[side] / inner[side]
        } else {
            1.0
        }
    });
    move |inside: Frame| Frame {
        at: [0, 1].map(|side| (inside.at[side] - start[side]) * scale[side]),
        size: [0, 1].map(|side| inside.size[side] * scale[side]),
        ..inside
    }
}

pub fn is_on(value: Option<&str>) -> bool {
    matches!(value, Some("1" | "true" | "on"))
}

impl Theme {
    /// From the root of a theme.
    pub fn read(dom: &Dom, root: Node) -> Self {
        let list = |name: &str| {
            let list = dom.find(root, &[name]).first().copied();
            list.map_or(Vec::new(), |list| dom.children(list))
        };
        let font = |kind: &str| {
            let font = dom.find(root, &[kind]).first().copied()?;
            let name = dom.attr(dom.child(font, "latin")?, "typeface")?;
            (!name.is_empty()).then(|| name.to_string())
        };
        Self {
            palette: Palette::read(dom, root),
            fonts: ["majorFont", "minorFont"].map(font),
            fills: list("fillStyleLst"),
            lines: list("lnStyleLst"),
            behind: list("bgFillStyleLst"),
        }
    }

    /// The name of a font. Those of the theme are written as `+mj-lt` and `+mn-lt`.
    pub fn font(&self, name: &str) -> Option<String> {
        match name {
            "" => None,
            _ if name.starts_with("+mj") => self.fonts[0].clone(),
            _ if name.starts_with("+mn") => self.fonts[1].clone(),
            _ => Some(name.into()),
        }
    }

    /// What an element says about the fill of something. Nothing if it leaves that to others.
    pub fn fill(&self, dom: &Dom, holder: Node) -> Option<Fill> {
        let mut own = dom.children(holder).into_iter();
        own.find_map(|node| self.paint(dom, node, None))
    }

    /// `own` is the colour that a fill of the theme leaves open.
    fn paint(&self, dom: &Dom, node: Node, own: Option<Color>) -> Option<Fill> {
        let color = |holder: Node| self.palette.color(dom, holder, own);
        match dom.name(node) {
            "noFill" => Some(Fill::None),
            "solidFill" => color(node).map(Fill::Flat),
            "gradFill" => {
                let stops = dom.child(node, "gsLst");
                let stops = stops.map_or(Vec::new(), |list| dom.children_named(list, "gs"));
                let mut stops: Vec<(f32, Color)> = stops
                    .into_iter()
                    .filter_map(|stop| {
                        let at = dom.attr(stop, "pos")?.parse::<f32>().ok()?;
                        Some((at / 1000.0, color(stop)?))
                    })
                    .collect();
                stops.sort_by(|(one, _), (other, _)| one.total_cmp(other));
                let middle = stops.first()?.1.mixed(stops.last()?.1, 0.5);
                let shades: Vec<String> = stops
                    .iter()
                    .map(|(at, color)| format!("{color} {at:.0}%"))
                    .collect();
                let shades = shades.join(", ");
                let line = dom.child(node, "lin");
                let line = line.and_then(|line| dom.attr(line, "ang")?.parse::<f32>().ok());
                Some(Fill::Shaded(
                    if dom.child(node, "path").is_some() {
                        format!("radial-gradient({shades})")
                    } else {
                        let angle = line.unwrap_or(5_400_000.0) / 60_000.0 + 90.0;
                        format!("linear-gradient({angle:.0}deg, {shades})")
                    },
                    middle,
                ))
            }
            "pattFill" => {
                let side = |name: &str| dom.child(node, name).and_then(color);
                let front = side("fgClr").unwrap_or(Color::BLACK);
                let back = side("bgClr").unwrap_or(Color::WHITE);
                let kind = dom.attr(node, "prst").unwrap_or_default();
                let share = kind
                    .strip_prefix("pct")
                    .and_then(|share| share.parse().ok());
                let share: f32 = share.unwrap_or(if kind.starts_with("dk") { 50.0 } else { 25.0 });
                Some(Fill::Flat(back.mixed(front, share / 100.0)))
            }
            "blipFill" => {
                let picture = dom.child(node, "blip")?;
                let id = dom.attr(picture, "embed")?;
                Some(Fill::Picture(id.into()))
            }
            _ => None,
        }
    }

    /// A fill of the theme by its number, with the colour that a shape takes for it.
    pub fn styled(&self, dom: &Dom, reference: Node) -> Option<Fill> {
        let number: usize = dom.attr(reference, "idx")?.parse().ok()?;
        let own = self.palette.color(dom, reference, None);
        let fill = match number {
            0 | 1000 => return Some(Fill::None),
            1..1000 => self.fills.get(number - 1),
            _ => self.behind.get(number - 1001),
        };
        match fill {
            Some(&fill) => self.paint(dom, fill, own),
            None => own.map(Fill::Flat),
        }
    }

    /// The line of a shape: what stands in its format, and behind that what its style says.
    pub fn stroke<'d>(
        &self,
        dom: &'d Dom,
        own: Option<Node>,
        style: Option<Node>,
    ) -> Option<Stroke<'d>> {
        let reference = style.and_then(|style| dom.child(style, "lnRef"));
        let number = reference.and_then(|line| dom.attr(line, "idx")?.parse::<usize>().ok());
        let themed = number
            .and_then(|number| self.lines.get(number.checked_sub(1)?))
            .copied();
        let phantom = reference.and_then(|line| self.palette.color(dom, line, None));
        let places = [own, themed];
        let mut places = places.into_iter().flatten();
        let fill = places
            .clone()
            .find_map(|place| {
                let mut inside = dom.children(place).into_iter();
                inside.find_map(|node| self.paint(dom, node, phantom))
            })
            .or_else(|| phantom.filter(|_| number != Some(0)).map(Fill::Flat))?;
        let color = fill.color()?;
        let wide = places.clone().find_map(|place| emu(dom.attr(place, "w")));
        let thick = wide.unwrap_or(0.75).max(0.25);
        let dash = places.find_map(|place| dom.value(place, &["prstDash"]));
        let strokes: &[f32] = match dash.unwrap_or("solid") {
            "dot" | "sysDot" => &[1.0, 1.5],
            "sysDash" => &[3.0, 1.5],
            "dash" => &[4.0, 3.0],
            "lgDash" => &[8.0, 3.0],
            "dashDot" | "sysDashDot" => &[4.0, 3.0, 1.0, 3.0],
            "lgDashDot" => &[8.0, 3.0, 1.0, 3.0],
            "lgDashDotDot" | "sysDashDotDot" => &[8.0, 3.0, 1.0, 3.0, 1.0, 3.0],
            _ => &[],
        };
        let tip = |name: &str| dom.attr(dom.child(own?, name)?, "type");
        Some(Stroke {
            color,
            thick,
            dashes: strokes.iter().map(|length| length * thick).collect(),
            tips: [tip("headEnd"), tip("tailEnd")],
        })
    }

    /// A shape without its text: its outline, its fill and its line. A picture that fills it stays with its id. Of
    /// the formats, the first one that says something counts.
    pub fn shape(&self, dom: &Dom, formats: &[Node], style: Option<Node>, size: [f32; 2]) -> Thing {
        let mut thing = Thing {
            width: size[0],
            height: size[1],
            ..Thing::default()
        };
        let known = |&&format: &&Node| {
            let mut known = ["prstGeom", "custGeom"].iter();
            known.any(|name| dom.child(format, name).is_some())
        };
        let known = formats.iter().find(known);
        let look = known.map_or_else(Outline::default, |&format| outline(dom, format, size));
        let fill = formats.iter().find_map(|&format| self.fill(dom, format));
        let fill = fill.or_else(|| {
            let style = dom.child(style?, "fillRef")?;
            self.styled(dom, style)
        });
        if let Some(fill) = fill.filter(|_| !look.open) {
            thing.fill = fill.css();
            if let Fill::Picture(id) = fill {
                thing.picture = Some(id);
            }
        }
        let line = formats.iter().find_map(|&format| dom.child(format, "ln"));
        if let Some(stroke) = self.stroke(dom, line, style) {
            thing.line = Some(stroke.color.to_string());
            thing.thick = stroke.thick;
            if let Some(path) = &look.path {
                thing.tips = tips(path, stroke.tips, stroke.thick);
            }
            thing.dashes = stroke.dashes;
        }
        thing.round = look.room;
        thing.path = look.path;
        thing.inner = look.inner;
        thing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const THEME: &str = concat!(
        r#"<a:theme><a:themeElements><a:clrScheme name="x">"#,
        r#"<a:dk1><a:sysClr val="windowText" lastClr="000000"/></a:dk1><a:lt1><a:sysClr val="window" lastClr="FFFFFF"/></a:lt1>"#,
        r#"<a:accent1><a:srgbClr val="4472C4"/></a:accent1></a:clrScheme>"#,
        r#"<a:fontScheme name="x"><a:majorFont><a:latin typeface="Cambria"/></a:majorFont>"#,
        r#"<a:minorFont><a:latin typeface="Calibri"/></a:minorFont></a:fontScheme>"#,
        r#"<a:fmtScheme name="x"><a:fillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:fillStyleLst>"#,
        r#"<a:lnStyleLst><a:ln w="6350"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln></a:lnStyleLst>"#,
        r#"<a:bgFillStyleLst><a:solidFill><a:schemeClr val="phClr"><a:tint val="95000"/></a:schemeClr></a:solidFill></a:bgFillStyleLst>"#,
        r#"</a:fmtScheme></a:themeElements></a:theme>"#,
    );
    const STYLE: &str = concat!(
        r#"<p:style><a:lnRef idx="1"><a:schemeClr val="accent1"><a:shade val="50000"/></a:schemeClr></a:lnRef>"#,
        r#"<a:fillRef idx="1"><a:schemeClr val="accent1"/></a:fillRef></p:style>"#,
    );

    fn shown(format: &str, styled: bool) -> Thing {
        let mut dom = Dom::default();
        let root = dom.parse(THEME).unwrap();
        let theme = Theme::read(&dom, root);
        let format = dom.parse(&format!("<p:spPr>{format}</p:spPr>")).unwrap();
        let style = dom.parse(STYLE).unwrap();
        theme.shape(&dom, &[format], styled.then_some(style), [100.0, 40.0])
    }

    #[test]
    fn a_shape_looks_as_its_style_says() {
        let shape = shown(r#"<a:prstGeom prst="rect"/>"#, true);
        assert_eq!(shape.fill.as_deref(), Some("#4472C4"));
        assert!((shape.thick - 0.5).abs() < 0.01);
        assert!(shape.line.is_some());
        let plain = shown(r#"<a:prstGeom prst="rect"/>"#, false);
        assert_eq!((plain.fill, plain.line), (None, None));
        let own = shown(
            r#"<a:prstGeom prst="rect"/><a:noFill/><a:ln w="25400"><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill><a:prstDash val="dash"/></a:ln>"#,
            true,
        );
        assert_eq!((own.fill, own.line), (None, Some("#FF0000".into())));
        assert_eq!((own.thick, own.dashes), (2.0, vec![8.0, 6.0]));
    }

    #[test]
    fn shades_and_pictures_fill_a_shape() {
        let shades = concat!(
            r#"<a:prstGeom prst="rect"/><a:gradFill><a:gsLst><a:gs pos="100000"><a:srgbClr val="000000"/></a:gs>"#,
            r#"<a:gs pos="0"><a:srgbClr val="FFFFFF"/></a:gs></a:gsLst><a:lin ang="0"/></a:gradFill>"#,
        );
        let fill = "linear-gradient(90deg, #FFFFFF 0%, #000000 100%)";
        assert_eq!(shown(shades, false).fill.as_deref(), Some(fill));
        let picture =
            r#"<a:prstGeom prst="rect"/><a:blipFill><a:blip r:embed="rId3"/></a:blipFill>"#;
        assert_eq!(shown(picture, true).picture.as_deref(), Some("rId3"));
    }

    #[test]
    fn groups_stretch_what_is_inside() {
        let mut dom = Dom::default();
        let group = dom
            .parse(concat!(
                r#"<a:xfrm><a:off x="127000" y="0"/><a:ext cx="1270000" cy="635000"/>"#,
                r#"<a:chOff x="254000" y="0"/><a:chExt cx="2540000" cy="1270000"/></a:xfrm>"#,
            ))
            .unwrap();
        let inside = stretch(&dom, group)(Frame {
            at: [40.0, 20.0],
            size: [100.0, 50.0],
            ..Frame::default()
        });
        assert_eq!((inside.at, inside.size), ([10.0, 10.0], [50.0, 25.0]));
    }
}
