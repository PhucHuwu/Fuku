//! Collects shapes as SVG.

use std::fmt::Write as _;

use crate::{Picture, text::Font};

pub const INK: &str = "#1d2433";
pub const LINE: &str = "#475467";

pub type Point = (f32, f32);

#[derive(Default)]
pub struct Canvas {
    body: String,
}

impl Canvas {
    /// One line of text with its middle at a point.
    pub fn text(&mut self, font: Font, text: &str, (x, y): Point, color: &str) {
        let path = font.outline(text, x - font.width(text) / 2.0, y + font.size * 0.35);
        let _ = write!(self.body, r#"<path fill="{color}" d="{path}"/>"#);
    }

    pub fn line(&mut self, points: &[Point], dashed: bool) {
        let mut path = String::new();
        for (index, (x, y)) in points.iter().enumerate() {
            let command = if index == 0 { 'M' } else { 'L' };
            let _ = write!(path, "{command}{x:.1} {y:.1}");
        }
        self.stroke(&path, dashed);
    }

    pub fn curve(&mut self, [from, first, second, to]: [Point; 4], dashed: bool) {
        let path = format!(
            "M{:.1} {:.1}C{:.1} {:.1} {:.1} {:.1} {:.1} {:.1}",
            from.0, from.1, first.0, first.1, second.0, second.1, to.0, to.1
        );
        self.stroke(&path, dashed);
    }

    fn stroke(&mut self, path: &str, dashed: bool) {
        let dashes = if dashed {
            r#" stroke-dasharray="5 4""#
        } else {
            ""
        };
        let _ = write!(
            self.body,
            r#"<path fill="none" stroke="{LINE}" stroke-width="1.2" stroke-linejoin="round"{dashes} d="{path}"/>"#
        );
    }

    /// An arrowhead at `tip`, for a line that comes from `from`. A closed one is hollow.
    pub fn head(&mut self, from: Point, tip: Point, closed: bool) {
        let (dx, dy) = (tip.0 - from.0, tip.1 - from.1);
        let length = dx.hypot(dy).max(0.01);
        let (dx, dy) = (dx / length, dy / length);
        let (long, wide) = if closed { (11.0, 6.5) } else { (8.0, 4.0) };
        let side = |sign: f32| {
            (
                tip.0 - dx * long - dy * wide * sign,
                tip.1 - dy * long + dx * wide * sign,
            )
        };
        let (left, right) = (side(1.0), side(-1.0));
        let (fill, end) = if closed {
            ("#ffffff", "Z")
        } else {
            ("none", "")
        };
        let _ = write!(
            self.body,
            r#"<path fill="{fill}" stroke="{LINE}" stroke-width="1.2" stroke-linejoin="round" d="M{:.1} {:.1}L{:.1} {:.1}L{:.1} {:.1}{end}"/>"#,
            left.0, left.1, tip.0, tip.1, right.0, right.1
        );
    }

    pub fn ellipse(&mut self, (x, y): Point, rx: f32, ry: f32) {
        let _ = write!(
            self.body,
            r##"<ellipse cx="{x:.1}" cy="{y:.1}" rx="{rx:.1}" ry="{ry:.1}" fill="#eef2f8" stroke="{LINE}" stroke-width="1.2"/>"##
        );
    }

    pub fn frame(&mut self, (x, y): Point, width: f32, height: f32) {
        let _ = write!(
            self.body,
            r##"<rect x="{x:.1}" y="{y:.1}" width="{width:.1}" height="{height:.1}" rx="8" fill="#ffffff" stroke="#98a2b3" stroke-width="1.2"/>"##
        );
    }

    /// Hides the line behind a label.
    pub fn blank(&mut self, (x, y): Point, width: f32, height: f32) {
        let _ = write!(
            self.body,
            r##"<rect x="{:.1}" y="{:.1}" width="{width:.1}" height="{height:.1}" fill="#ffffff"/>"##,
            x - width / 2.0,
            y - height / 2.0
        );
    }

    /// A person around the middle of the body.
    pub fn person(&mut self, (x, y): Point) {
        let _ = write!(
            self.body,
            r##"<g fill="none" stroke="{INK}" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><circle cx="{x:.1}" cy="{:.1}" r="7" fill="#ffffff"/><path d="M{x:.1} {:.1}v15m-13 -9h26M{:.1} {:.1}l10 -13l10 13"/></g>"##,
            y - 15.0,
            y - 8.0,
            x - 10.0,
            y + 20.0
        );
    }

    pub fn finish(self, width: f32, height: f32) -> Picture {
        Picture {
            svg: format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width:.0}" height="{height:.0}" viewBox="0 0 {width:.0} {height:.0}"><rect width="100%" height="100%" fill="#ffffff"/>{}</svg>"##,
                self.body
            ),
            width: width.round(),
            height: height.round(),
        }
    }
}
