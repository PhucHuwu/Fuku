//! Colours of Office files, as the web writes them.

use std::{collections::HashMap, fmt};

use crate::ooxml::dom::{Dom, Node};

/// Red, green, blue and how much covers what is behind. All between 0 and 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    rgb: [f32; 3],
    alpha: f32,
}

impl Color {
    pub const BLACK: Self = Self::plain([0.0; 3]);
    pub const WHITE: Self = Self::plain([1.0; 3]);

    const fn plain(rgb: [f32; 3]) -> Self {
        Self { rgb, alpha: 1.0 }
    }

    pub fn parts(self) -> [f32; 3] {
        self.rgb
    }

    /// From six hexadecimal digits. Files can have two more in front of them, for the opacity.
    pub fn read(hex: &str) -> Option<Self> {
        let digits = hex.trim().trim_start_matches('#');
        let digits = digits.get(digits.len().checked_sub(6)?..)?;
        let value = u32::from_str_radix(digits, 16).ok()?;
        let part = |shift: u32| (value >> shift & 0xff) as f32 / 255.0;
        Some(Self::plain([part(16), part(8), part(0)]))
    }

    /// Excel makes colours lighter or darker by a number between -1 and 1.
    pub fn tinted(self, tint: f32) -> Self {
        self.lit(|light| {
            if tint < 0.0 {
                light * (1.0 + tint)
            } else {
                light * (1.0 - tint) + tint
            }
        })
    }

    /// Between this colour and another one.
    pub fn mixed(self, other: Self, share: f32) -> Self {
        let mix = |at: usize| self.rgb[at] * (1.0 - share) + other.rgb[at] * share;
        Self {
            rgb: [0, 1, 2].map(mix),
            alpha: self.alpha,
        }
    }

    fn lit(self, change: impl Fn(f32) -> f32) -> Self {
        let [hue, strength, light] = hsl(self.rgb);
        Self {
            rgb: rgb([hue, strength, change(light).clamp(0.0, 1.0)]),
            ..self
        }
    }

    /// The part of the light, not of the number that stands for it.
    fn shone(self, change: impl Fn(f32) -> f32) -> Self {
        let part = |value: f32| {
            let light = if value <= 0.040_45 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            };
            let light = change(light).clamp(0.0, 1.0);
            if light <= 0.003_130_8 {
                light * 12.92
            } else {
                1.055 * light.powf(1.0 / 2.4) - 0.055
            }
        };
        Self {
            rgb: self.rgb.map(part),
            ..self
        }
    }
}

impl fmt::Display for Color {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        let [red, green, blue] = self.rgb.map(|part| (part * 255.0).round() as u8);
        if self.alpha < 0.995 {
            write!(out, "rgba({red}, {green}, {blue}, {:.2})", self.alpha)
        } else {
            write!(out, "#{red:02X}{green:02X}{blue:02X}")
        }
    }
}

/// Hue, saturation and lightness, all between 0 and 1.
fn hsl([red, green, blue]: [f32; 3]) -> [f32; 3] {
    let most = red.max(green).max(blue);
    let least = red.min(green).min(blue);
    let (light, range) = ((most + least) / 2.0, most - least);
    if range == 0.0 {
        return [0.0, 0.0, light];
    }
    let strength = range / (1.0 - (2.0 * light - 1.0).abs());
    let sixth = if most == red {
        ((green - blue) / range).rem_euclid(6.0)
    } else if most == green {
        (blue - red) / range + 2.0
    } else {
        (red - green) / range + 4.0
    };
    [sixth / 6.0, strength, light]
}

fn rgb([hue, strength, light]: [f32; 3]) -> [f32; 3] {
    let range = (1.0 - (2.0 * light - 1.0).abs()) * strength;
    let part = |offset: f32| {
        let place = (hue * 6.0 + offset).rem_euclid(6.0);
        let share = (2.0 - (place - 3.0).abs()).clamp(0.0, 1.0);
        light + range * (0.5 - share)
    };
    [0.0, 4.0, 2.0].map(|offset| part(offset).clamp(0.0, 1.0))
}

/// Of the names for colours that files use. The others are the same as on the web, but nobody uses them.
const NAMED: [(&str, &str); 20] = [
    ("black", "000000"),
    ("white", "FFFFFF"),
    ("red", "FF0000"),
    ("green", "008000"),
    ("blue", "0000FF"),
    ("yellow", "FFFF00"),
    ("orange", "FFA500"),
    ("purple", "800080"),
    ("gray", "808080"),
    ("grey", "808080"),
    ("ltGray", "D3D3D3"),
    ("dkGray", "A9A9A9"),
    ("navy", "000080"),
    ("teal", "008080"),
    ("cyan", "00FFFF"),
    ("magenta", "FF00FF"),
    ("brown", "A52A2A"),
    ("pink", "FFC0CB"),
    ("lime", "00FF00"),
    ("silver", "C0C0C0"),
];

/// The colours of a theme, by their names in the file.
#[derive(Clone, Debug)]
pub struct Palette {
    colors: HashMap<String, Color>,
    /// What the names in the text of a file stand for, such as `bg1` for `lt1`.
    names: HashMap<String, String>,
}

/// Those of Office, for files without a theme.
impl Default for Palette {
    fn default() -> Self {
        const COLORS: [(&str, &str); 12] = [
            ("dk1", "000000"),
            ("lt1", "FFFFFF"),
            ("dk2", "44546A"),
            ("lt2", "E7E6E6"),
            ("accent1", "4472C4"),
            ("accent2", "ED7D31"),
            ("accent3", "A5A5A5"),
            ("accent4", "FFC000"),
            ("accent5", "5B9BD5"),
            ("accent6", "70AD47"),
            ("hlink", "0563C1"),
            ("folHlink", "954F72"),
        ];
        const NAMES: [(&str, &str); 4] = [
            ("tx1", "dk1"),
            ("tx2", "dk2"),
            ("bg1", "lt1"),
            ("bg2", "lt2"),
        ];
        let colors = COLORS.into_iter();
        let colors = colors.filter_map(|(name, color)| Some((name.into(), Color::read(color)?)));
        Self {
            colors: colors.collect(),
            names: NAMES.map(|(name, of)| (name.into(), of.into())).into(),
        }
    }
}

impl Palette {
    /// From the root of a theme.
    pub fn read(dom: &Dom, theme: Node) -> Self {
        let scheme = dom.find(theme, &["clrScheme"]).first().copied();
        let all = scheme.map_or(Vec::new(), |scheme| dom.children(scheme));
        let own = |entry: Node| {
            let color = *dom.children(entry).first()?;
            let value = dom.attr(color, "lastClr").or(dom.attr(color, "val"))?;
            Some((dom.name(entry).to_string(), Color::read(value)?))
        };
        let mut palette = Self::default();
        palette.colors.extend(all.into_iter().filter_map(own));
        palette
    }

    /// Slides can use the theme in another way, for example with light text.
    pub fn rename(&mut self, dom: &Dom, map: Node) {
        for (name, of) in dom.attributes(map) {
            self.names.insert(name.to_string(), of.clone());
        }
    }

    pub fn named(&self, name: &str) -> Option<Color> {
        let name = self.names.get(name).map_or(name, String::as_str);
        self.colors.get(name).copied()
    }

    /// By the order in which Excel counts them.
    pub fn numbered(&self, index: usize) -> Option<Color> {
        const ORDER: [&str; 12] = [
            "lt1", "dk1", "lt2", "dk2", "accent1", "accent2", "accent3", "accent4", "accent5",
            "accent6", "hlink", "folHlink",
        ];
        self.colors.get(*ORDER.get(index)?).copied()
    }

    /// The colour that stands in an element. `own` takes the place of the one that a theme leaves open.
    pub fn color(&self, dom: &Dom, holder: Node, own: Option<Color>) -> Option<Color> {
        let mut inside = dom.children(holder).into_iter();
        let node = inside.find(|&node| dom.name(node).ends_with("Clr"))?;
        let value = || dom.attr(node, "val");
        let share = |name: &str| {
            dom.attr(node, name)?
                .trim_end_matches('%')
                .parse::<f32>()
                .ok()
        };
        let color = match dom.name(node) {
            "srgbClr" => Color::read(value()?),
            "sysClr" => Color::read(dom.attr(node, "lastClr").or(match value()? {
                "window" => Some("FFFFFF"),
                _ => Some("000000"),
            })?),
            "schemeClr" if value()? == "phClr" => own,
            "schemeClr" => self.named(value()?),
            "prstClr" => {
                let name = value()?;
                let found = NAMED.iter().find(|(known, _)| *known == name);
                Color::read(found.map_or("808080", |(_, hex)| hex))
            }
            "scrgbClr" => {
                let parts = ["r", "g", "b"].map(|name| share(name).unwrap_or(0.0) / 100_000.0);
                let color = Color::plain([1.0; 3]);
                Some(Color {
                    rgb: [0, 1, 2].map(|at| color.shone(|_| parts[at]).rgb[at]),
                    alpha: 1.0,
                })
            }
            "hslClr" => {
                let hue = share("hue").unwrap_or(0.0) / 21_600_000.0;
                let parts = ["sat", "lum"].map(|name| share(name).unwrap_or(0.0) / 100_000.0);
                Some(Color::plain(rgb([hue, parts[0], parts[1]])))
            }
            _ => None,
        }?;
        let changes = dom.children(node).into_iter();
        Some(changes.fold(color, |color, change| changed(dom, color, change)))
    }
}

fn changed(dom: &Dom, color: Color, change: Node) -> Color {
    let value = dom
        .attr(change, "val")
        .and_then(|value| value.trim_end_matches('%').parse::<f32>().ok());
    let part = value.unwrap_or(100_000.0) / 100_000.0;
    let strong = |change: &dyn Fn(f32) -> f32| {
        let [hue, strength, light] = hsl(color.rgb);
        Color {
            rgb: rgb([hue, change(strength).clamp(0.0, 1.0), light]),
            ..color
        }
    };
    match dom.name(change) {
        "lumMod" => color.lit(|light| light * part),
        "lumOff" => color.lit(|light| light + part),
        "satMod" => strong(&|strength| strength * part),
        "satOff" => strong(&|strength| strength + part),
        "shade" => color.shone(|light| light * part),
        "tint" => color.shone(|light| light * part + 1.0 - part),
        "alpha" => Color {
            alpha: part,
            ..color
        },
        "alphaMod" => Color {
            alpha: color.alpha * part,
            ..color
        },
        "inv" => Color {
            rgb: color.rgb.map(|part| 1.0 - part),
            ..color
        },
        "gray" => strong(&|_| 0.0),
        _ => color,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(xml: &str) -> String {
        let mut dom = Dom::default();
        let theme = concat!(
            r#"<a:theme><a:themeElements><a:clrScheme name="Office">"#,
            r#"<a:dk1><a:sysClr val="windowText" lastClr="000000"/></a:dk1>"#,
            r#"<a:lt1><a:sysClr val="window" lastClr="FFFFFF"/></a:lt1>"#,
            r#"<a:accent1><a:srgbClr val="4472C4"/></a:accent1>"#,
            r#"</a:clrScheme></a:themeElements></a:theme>"#,
        );
        let theme = dom.parse(theme).unwrap();
        let palette = Palette::read(&dom, theme);
        let holder = dom.parse(&format!("<a:solidFill>{xml}</a:solidFill>"));
        let color = palette.color(&dom, holder.unwrap(), Color::read("FF0000"));
        color.map_or("none".into(), |color| color.to_string())
    }

    #[test]
    fn colors_are_the_ones_that_office_shows() {
        assert_eq!(shown(r#"<a:srgbClr val="1a2B3c"/>"#), "#1A2B3C");
        assert_eq!(shown(r#"<a:schemeClr val="tx1"/>"#), "#000000");
        // "Accent 1, lighter 80%" and "darker 25%".
        let lighter = r#"<a:lumMod val="20000"/><a:lumOff val="80000"/>"#;
        let lighter = format!(r#"<a:schemeClr val="accent1">{lighter}</a:schemeClr>"#);
        assert_eq!(shown(&lighter), "#DAE3F3");
        let darker = r#"<a:schemeClr val="accent1"><a:lumMod val="75000"/></a:schemeClr>"#;
        assert_eq!(shown(darker), "#2F5597");
        let clear = r#"<a:prstClr val="black"><a:alpha val="40000"/></a:prstClr>"#;
        assert_eq!(shown(clear), "rgba(0, 0, 0, 0.40)");
        assert_eq!(shown(r#"<a:schemeClr val="phClr"/>"#), "#FF0000");
        assert_eq!(shown(r#"<a:schemeClr val="accent9"/>"#), "none");
    }

    #[test]
    fn excel_makes_colors_lighter_and_darker() {
        let blue = Color::read("FF4472C4").unwrap();
        assert_eq!(blue.tinted(0.799_98).to_string(), "#DAE3F3");
        assert_eq!(blue.tinted(-0.249_98).to_string(), "#2F5597");
        assert_eq!(Color::BLACK.mixed(Color::WHITE, 0.5).to_string(), "#808080");
        assert_eq!(Color::read("12"), None);
    }
}
