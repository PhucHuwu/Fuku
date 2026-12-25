//! Collects shapes as SVG.

use std::fmt::Write as _;

use crate::{Picture, text::Font};

pub const INK: &str = "#1d2433";
pub const LINE: &str = "#475467";

pub type Point = (f32, f32);

/// Of the corners of an arrow.
const ROUND: f32 = 5.0;

/// What the end of a line tells.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum End {
    Plain,
    Arrow,
    Open,
    Triangle,
    /// Filled when the parts cannot live on their own.
    Diamond(bool),
    /// How many there are: whether there has to be one, and whether there may be more.
    Count {
        least: Option<bool>,
        most: bool,
    },
}

/// A point so far on the way from one to another.
fn towards(from: Point, to: Point, length: f32) -> Point {
    let whole = (to.0 - from.0).hypot(to.1 - from.1).max(0.01);
    let share = (length / whole).min(1.0);
    (
        from.0 + (to.0 - from.0) * share,
        from.1 + (to.1 - from.1) * share,
    )
}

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

    /// A line with round corners that ends in an arrowhead.
    pub fn arrow(&mut self, points: &[Point]) {
        self.route(points, false);
        if let [.., before, tip] = points {
            self.end(*tip, *before, End::Arrow);
        }
    }

    /// A line with round corners.
    pub fn route(&mut self, points: &[Point], dashed: bool) {
        let (Some(first), [.., before, tip]) = (points.first(), points) else {
            return;
        };
        let mut path = format!("M{:.1} {:.1}", first.0, first.1);
        for corner in points.windows(3) {
            let length = |a: Point, b: Point| (a.0 - b.0).hypot(a.1 - b.1);
            let round =
                (length(corner[0], corner[1]).min(length(corner[1], corner[2])) / 2.0).min(ROUND);
            let (from, to) = (
                towards(corner[1], corner[0], round),
                towards(corner[1], corner[2], round),
            );
            let _ = write!(
                path,
                "L{:.1} {:.1}Q{:.1} {:.1} {:.1} {:.1}",
                from.0, from.1, corner[1].0, corner[1].1, to.0, to.1
            );
        }
        // Heads are sharper than the line, which ends inside of them.
        let end = towards(*tip, *before, 2.0);
        let _ = write!(path, "L{:.1} {:.1}", end.0, end.1);
        self.stroke(&path, dashed);
    }

    /// What stands at the end of a line that comes from `from`.
    pub fn end(&mut self, tip: Point, from: Point, end: End) {
        let length = (from.0 - tip.0).hypot(from.1 - tip.1).max(0.01);
        let (dx, dy) = ((from.0 - tip.0) / length, (from.1 - tip.1) / length);
        // So far back along the line, and so far to its side.
        let at =
            |back: f32, side: f32| (tip.0 + dx * back - dy * side, tip.1 + dy * back + dx * side);
        let mut shape = |points: &[Point], fill: &str| {
            let points = points.iter().map(|(x, y)| format!("{x:.1},{y:.1}"));
            let points = points.collect::<Vec<_>>().join(" ");
            let _ = write!(
                self.body,
                r#"<polygon points="{points}" fill="{fill}" stroke="{LINE}" stroke-width="1.2" stroke-linejoin="round"/>"#
            );
        };
        match end {
            End::Plain => {}
            End::Arrow => shape(&[at(0.6, 0.0), at(8.0, 3.2), at(8.0, -3.2)], LINE),
            End::Triangle => shape(&[at(0.6, 0.0), at(13.0, 7.0), at(13.0, -7.0)], "#ffffff"),
            End::Diamond(full) => shape(
                &[at(0.6, 0.0), at(8.0, 4.5), at(16.0, 0.0), at(8.0, -4.5)],
                if full { LINE } else { "#ffffff" },
            ),
            End::Open => {
                self.line(&[at(9.0, 4.5), tip, at(9.0, -4.5)], false);
            }
            End::Count { least, most } => {
                let bar = |back| [at(back, 5.5), at(back, -5.5)];
                if most {
                    self.line(&[at(0.0, 6.0), at(11.0, 0.0), at(0.0, -6.0)], false);
                } else {
                    self.line(&bar(7.0), false);
                }
                match least {
                    Some(true) => self.line(&bar(if most { 14.0 } else { 11.0 }), false),
                    Some(false) => {
                        let (x, y) = at(if most { 15.0 } else { 12.0 }, 0.0);
                        let _ = write!(
                            self.body,
                            r##"<circle cx="{x:.1}" cy="{y:.1}" r="4" fill="#ffffff" stroke="{LINE}" stroke-width="1.2"/>"##
                        );
                    }
                    None => {}
                }
            }
        }
    }

    /// One line of text that starts at a point.
    pub fn write(&mut self, font: Font, text: &str, (x, y): Point, color: &str) {
        let path = font.outline(text, x, y + font.size * 0.35);
        let _ = write!(self.body, r#"<path fill="{color}" d="{path}"/>"#);
    }

    /// A rectangle by its middle, filled with a colour.
    pub fn area(&mut self, middle: Point, size: (f32, f32), round: f32, fill: &str, dashed: bool) {
        let dashes = if dashed {
            r#" stroke-dasharray="5 4""#
        } else {
            ""
        };
        let look = format!(r#"fill="{fill}" stroke="{LINE}" stroke-width="1.2"{dashes}"#);
        self.rectangle(middle, size, round, &look);
    }

    /// A place where data is kept: open on its right side.
    pub fn store(&mut self, (x, y): Point, (width, height): (f32, f32), bar: f32) {
        let (left, top) = (x - width / 2.0, y - height / 2.0);
        let _ = write!(
            self.body,
            r##"<rect x="{left:.1}" y="{top:.1}" width="{width:.1}" height="{height:.1}" fill="#f7f8fa"/>"##
        );
        let (right, bottom) = (left + width, top + height);
        self.line(
            &[(right, top), (left, top), (left, bottom), (right, bottom)],
            false,
        );
        self.line(&[(left + bar, top), (left + bar, bottom)], false);
    }

    /// The side and the top of a machine whose front is a rectangle.
    pub fn depth(&mut self, (x, y): Point, (width, height): (f32, f32), deep: f32) {
        let (left, right) = (x - width / 2.0, x + width / 2.0);
        let (top, bottom) = (y - height / 2.0, y + height / 2.0);
        let _ = write!(
            self.body,
            r##"<path fill="#d5dce8" stroke="{LINE}" stroke-width="1.2" stroke-linejoin="round" d="M{left:.1} {top:.1}l{deep:.1} -{deep:.1}H{:.1}V{:.1}l-{deep:.1} {deep:.1}V{top:.1}ZM{right:.1} {top:.1}l{deep:.1} -{deep:.1}"/>"##,
            right + deep,
            bottom - deep,
        );
    }

    fn rectangle(&mut self, (x, y): Point, (width, height): (f32, f32), round: f32, look: &str) {
        let _ = write!(
            self.body,
            r##"<rect x="{:.1}" y="{:.1}" width="{width:.1}" height="{height:.1}" rx="{round:.1}" {look}/>"##,
            x - width / 2.0,
            y - height / 2.0
        );
    }

    /// A step around its middle.
    pub fn block(&mut self, middle: Point, size: (f32, f32)) {
        let look = format!(r##"fill="#eef2f8" stroke="{LINE}" stroke-width="1.2""##);
        self.rectangle(middle, size, 4.0, &look);
    }

    /// A state around its middle, with a line under its name when more follows.
    pub fn state(&mut self, middle: Point, size: (f32, f32), line: Option<f32>) {
        let look = format!(r##"fill="#eef2f8" stroke="{LINE}" stroke-width="1.2""##);
        self.rectangle(middle, size, 12.0, &look);
        if let Some(y) = line {
            let half = size.0 / 2.0;
            self.line(&[(middle.0 - half, y), (middle.0 + half, y)], false);
        }
    }

    /// Where a life starts, or with a ring around it, where it ends.
    pub fn dot(&mut self, (x, y): Point, size: f32, ring: bool) {
        let half = size / 2.0;
        let inner = if ring { half - 5.0 } else { half };
        if ring {
            let _ = write!(
                self.body,
                r##"<circle cx="{x:.1}" cy="{y:.1}" r="{half:.1}" fill="#ffffff" stroke="{INK}" stroke-width="1.6"/>"##
            );
        }
        let _ = write!(
            self.body,
            r##"<circle cx="{x:.1}" cy="{y:.1}" r="{inner:.1}" fill="{INK}"/>"##
        );
    }

    /// Where a process starts or ends.
    pub fn pill(&mut self, middle: Point, size: (f32, f32)) {
        let look = format!(r##"fill="#ffffff" stroke="{INK}" stroke-width="1.6""##);
        self.rectangle(middle, size, size.1.min(34.0) / 2.0, &look);
    }

    /// A decision around its middle.
    pub fn diamond(&mut self, (x, y): Point, (width, height): (f32, f32)) {
        let (half, tall) = (width / 2.0, height / 2.0);
        let _ = write!(
            self.body,
            r##"<path fill="#fff7e6" stroke="{LINE}" stroke-width="1.2" stroke-linejoin="round" d="M{:.1} {y:.1}L{x:.1} {:.1}L{:.1} {y:.1}L{x:.1} {:.1}Z"/>"##,
            x - half,
            y - tall,
            x + half,
            y + tall
        );
    }

    /// A frame with a title at its top.
    pub fn lane(&mut self, (x, y): Point, (width, height): (f32, f32), title: f32) {
        for (height, fill) in [(height, "#ffffff"), (title, "#e4e9f1")] {
            let _ = write!(
                self.body,
                r##"<rect x="{x:.1}" y="{y:.1}" width="{width:.1}" height="{height:.1}" fill="{fill}" stroke="#98a2b3" stroke-width="1"/>"##
            );
        }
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

    /// Puts another drawing on top.
    pub fn append(&mut self, other: Self) {
        self.body.push_str(&other.body);
    }

    /// Puts another drawing on top, moved by so much.
    pub fn place(&mut self, other: Self, (x, y): Point) {
        let _ = write!(
            self.body,
            r#"<g transform="translate({x:.1} {y:.1})">{}</g>"#,
            other.body
        );
    }

    /// A shape in one colour, without a line around it.
    pub fn fill(&mut self, path: &str, color: &str) {
        let _ = write!(self.body, r#"<path fill="{color}" d="{path}"/>"#);
    }

    /// A rectangle by its corner, in one colour. The corners are round at one side at a time: above, right, below, left.
    pub fn bar(&mut self, corner: Point, size: (f32, f32), round: [f32; 4], color: &str) {
        let ((x, y), (width, height)) = (corner, size);
        let [above, right, below, left] = round;
        let most = width.min(height).max(0.0) / 2.0;
        // Each corner touches two sides.
        let [a, b, c, d] = [
            above.max(left).min(most),
            above.max(right).min(most),
            below.max(right).min(most),
            below.max(left).min(most),
        ];
        let path = format!(
            "M{:.2} {y:.2}h{:.2}a{b:.2} {b:.2} 0 0 1 {b:.2} {b:.2}v{:.2}a{c:.2} {c:.2} 0 0 1 -{c:.2} {c:.2}h{:.2}a{d:.2} {d:.2} 0 0 1 -{d:.2} -{d:.2}v{:.2}a{a:.2} {a:.2} 0 0 1 {a:.2} -{a:.2}Z",
            x + a,
            width - a - b,
            height - b - c,
            -(width - c - d),
            -(height - d - a),
        );
        self.fill(&path, color);
    }

    /// A line in a colour.
    pub fn trace(&mut self, points: &[Point], color: &str, width: f32) {
        let mut path = String::new();
        for (index, (x, y)) in points.iter().enumerate() {
            let command = if index == 0 { 'M' } else { 'L' };
            let _ = write!(path, "{command}{x:.2} {y:.2}");
        }
        self.pull(&path, color, width);
    }

    /// Any path as a line in a colour.
    pub fn pull(&mut self, path: &str, color: &str, width: f32) {
        let _ = write!(
            self.body,
            r#"<path fill="none" stroke="{color}" stroke-width="{width}" stroke-linejoin="round" stroke-linecap="round" d="{path}"/>"#
        );
    }

    /// A limit or a day that other things are compared with.
    pub fn limit(&mut self, from: Point, to: Point) {
        let _ = write!(
            self.body,
            r#"<path fill="none" stroke="{LINE}" stroke-width="1.5" stroke-dasharray="6 4" d="M{:.1} {:.1}L{:.1} {:.1}"/>"#,
            from.0, from.1, to.0, to.1
        );
    }

    /// One line of text around a point, read from below.
    pub fn upright(&mut self, font: Font, text: &str, (x, y): Point, color: &str) {
        let path = font.outline(text, -font.width(text) / 2.0, font.size * 0.35);
        let _ = write!(
            self.body,
            r#"<path fill="{color}" transform="translate({x:.1} {y:.1}) rotate(-90)" d="{path}"/>"#
        );
    }

    /// One line of text that ends at a point.
    pub fn write_to(&mut self, font: Font, text: &str, (x, y): Point, color: &str) {
        self.write(font, text, (x - font.width(text), y), color);
    }

    /// Behind a number.
    pub fn badge(&mut self, (x, y): Point, size: f32, fill: &str) {
        let _ = write!(
            self.body,
            r#"<circle cx="{x:.1}" cy="{y:.1}" r="{size:.1}" fill="{fill}"/>"#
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
