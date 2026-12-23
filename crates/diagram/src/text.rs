//! Measures text and turns it into outlines, in Times New Roman as the rest of a document.

use std::{
    env,
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
    sync::LazyLock,
};

use ttf_parser::{Face, OutlineBuilder};
use unicode_normalization::UnicodeNormalization as _;

/// Regular and bold. Times New Roman comes with Windows and macOS but may not be passed on with Fuku.
/// Elsewhere Tinos takes its place, whose letters are just as wide.
static FACES: LazyLock<[Face; 2]> = LazyLock::new(|| {
    installed().unwrap_or_else(|| {
        [
            &include_bytes!("../fonts/Tinos-Regular.ttf")[..],
            &include_bytes!("../fonts/Tinos-Bold.ttf")[..],
        ]
        .map(|data| Face::parse(data, 0).expect("a font that comes with Fuku is sound"))
    })
});

fn installed() -> Option<[Face<'static>; 2]> {
    let windows = env::var_os("WINDIR").map(|folder| PathBuf::from(folder).join("Fonts"));
    let mac = Path::new("/System/Library/Fonts/Supplemental");
    let pair = |folder: &Path, regular: &str, bold: &str| {
        Some([load(&folder.join(regular))?, load(&folder.join(bold))?])
    };
    windows
        .and_then(|folder| pair(&folder, "times.ttf", "timesbd.ttf"))
        .or_else(|| pair(mac, "Times New Roman.ttf", "Times New Roman Bold.ttf"))
}

/// The file stays in memory until the app ends.
fn load(file: &Path) -> Option<Face<'static>> {
    let face = Face::parse(fs::read(file).ok()?.leak(), 0).ok()?;
    let vietnamese = "ẶỄỘỮỲặễộữỳđ«".chars();
    let complete = vietnamese
        .into_iter()
        .all(|char| face.glyph_index(char).is_some());
    complete.then_some(face)
}

#[derive(Clone, Copy, Debug)]
pub struct Font {
    pub size: f32,
    pub bold: bool,
}

impl Font {
    pub const fn new(size: f32, bold: bool) -> Self {
        Self { size, bold }
    }

    fn face(self) -> &'static Face<'static> {
        &FACES[usize::from(self.bold)]
    }

    fn scale(self) -> f32 {
        self.size / f32::from(self.face().units_per_em())
    }

    fn advance(self, char: char) -> f32 {
        let face = self.face();
        let glyph = face.glyph_index(char).unwrap_or_default();
        f32::from(face.glyph_hor_advance(glyph).unwrap_or_default()) * self.scale()
    }

    pub fn width(self, text: &str) -> f32 {
        text.nfc().map(|char| self.advance(char)).sum()
    }

    /// Path data of one line that starts at `x` with its baseline at `y`.
    pub fn outline(self, text: &str, x: f32, y: f32) -> String {
        let mut pen = Pen {
            path: String::new(),
            scale: self.scale(),
            x,
            y,
        };
        for char in text.nfc() {
            let glyph = self.face().glyph_index(char).unwrap_or_default();
            self.face().outline_glyph(glyph, &mut pen);
            pen.x += self.advance(char);
        }
        pen.path
    }

    /// Breaks text into lines of about the same length, none longer than `widest` unless a single word is.
    pub fn wrap(self, text: &str, widest: f32) -> Vec<String> {
        let fewest = self.fill(text, widest);
        let (mut low, mut high) = (0.0, widest);
        // The narrowest width with as many lines leaves no lone word at the end.
        while fewest.len() > 1 && high - low > 1.0 {
            let middle = (low + high) / 2.0;
            let lines = self.fill(text, middle);
            let fits = lines.iter().all(|line| self.width(line) <= middle);
            if fits && lines.len() == fewest.len() {
                high = middle;
            } else {
                low = middle;
            }
        }
        self.fill(text, high)
    }

    fn fill(self, text: &str, widest: f32) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        for word in text.split_whitespace() {
            match lines.last_mut() {
                Some(line) if self.width(&format!("{line} {word}")) <= widest => {
                    line.push(' ');
                    line.push_str(word);
                }
                _ => lines.push(word.into()),
            }
        }
        lines
    }
}

struct Pen {
    path: String,
    scale: f32,
    x: f32,
    y: f32,
}

impl Pen {
    fn add(&mut self, command: char, points: &[(f32, f32)]) {
        self.path.push(command);
        for (x, y) in points {
            // Fonts count upwards.
            let (x, y) = (self.x + x * self.scale, self.y - y * self.scale);
            let _ = write!(self.path, "{x:.2} {y:.2} ");
        }
    }
}

impl OutlineBuilder for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.add('M', &[(x, y)]);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.add('L', &[(x, y)]);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.add('Q', &[(x1, y1), (x, y)]);
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.add('C', &[(x1, y1), (x2, y2), (x, y)]);
    }

    fn close(&mut self) {
        self.path.push('Z');
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_balanced_and_vietnamese_is_drawn() {
        let font = Font::new(13.0, false);
        let lines = font.wrap("Xem báo cáo cuối tháng", 125.0);
        assert_eq!(lines, ["Xem báo cáo", "cuối tháng"]);
        assert!(font.wrap("", 100.0).is_empty());
        // Letters may come as a base and its marks.
        let (whole, parts) = ("Thủ thư", "Thu\u{309} thu\u{31b}");
        assert_eq!(font.outline(whole, 0.0, 0.0), font.outline(parts, 0.0, 0.0));
        for char in "ẶỄỘỮỲđĐ«»–".chars() {
            assert!(font.face().glyph_index(char).is_some(), "{char}");
        }
    }
}
