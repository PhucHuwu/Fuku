//! The outlines of shapes, as the web writes paths.

use std::{collections::HashMap, f32::consts::PI, fmt::Write as _};

use crate::ooxml::dom::{Dom, Node};

/// Draws a path. Lengths are in points.
#[derive(Default)]
struct Pen(String);

impl Pen {
    fn to(mut self, x: f32, y: f32) -> Self {
        let _ = write!(self.0, "M{x:.1} {y:.1}");
        self
    }

    fn line(mut self, x: f32, y: f32) -> Self {
        let _ = write!(self.0, "L{x:.1} {y:.1}");
        self
    }

    fn curve(mut self, [a, b, c, d]: [f32; 4], x: f32, y: f32) -> Self {
        let _ = write!(self.0, "C{a:.1} {b:.1} {c:.1} {d:.1} {x:.1} {y:.1}");
        self
    }

    /// Part of an ellipse to a point, clockwise, and no more than half of it.
    fn arc(mut self, [wide, high]: [f32; 2], x: f32, y: f32) -> Self {
        let _ = write!(self.0, "A{wide:.1} {high:.1} 0 0 1 {x:.1} {y:.1}");
        self
    }

    /// The same the other way round.
    fn back(mut self, [wide, high]: [f32; 2], x: f32, y: f32) -> Self {
        let _ = write!(self.0, "A{wide:.1} {high:.1} 0 0 0 {x:.1} {y:.1}");
        self
    }

    fn close(mut self) -> Self {
        self.0.push('Z');
        self
    }

    fn many(self, points: &[[f32; 2]]) -> Self {
        let mut points = points.iter();
        let first = points.next().map_or([0.0; 2], |first| *first);
        let start = self.to(first[0], first[1]);
        points.fold(start, |pen, [x, y]| pen.line(*x, *y))
    }

    fn ellipse(self, x: f32, y: f32, wide: f32, high: f32) -> Self {
        let round = [wide / 2.0, high / 2.0];
        self.to(x, y + round[1])
            .arc(round, x + wide, y + round[1])
            .arc(round, x, y + round[1])
            .close()
    }
}

/// How a shape looks: its path, and how far its text is from the edges, as parts of its size.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outline {
    /// Nothing for a rectangle.
    pub path: Option<String>,
    /// Lines inside of it, which have no area.
    pub inner: Option<String>,
    /// Top, right, bottom and left.
    pub room: [f32; 4],
    /// Whether it has no area, such as a line that connects two shapes.
    pub open: bool,
}

impl Outline {
    fn new(path: Pen) -> Self {
        Self {
            path: Some(path.0),
            ..Self::default()
        }
    }

    fn with(mut self, room: [f32; 4]) -> Self {
        self.room = room;
        self
    }

    fn lined(mut self, inner: Pen) -> Self {
        self.inner = Some(inner.0);
        self
    }

    fn line(path: Pen) -> Self {
        Self {
            open: true,
            ..Self::new(path)
        }
    }
}

/// Of a shape, by what stands in its format.
pub fn outline(dom: &Dom, format: Node, size: [f32; 2]) -> Outline {
    if let Some(own) = dom.child(format, "custGeom") {
        return Outline {
            path: custom(dom, own, size),
            ..Outline::default()
        };
    }
    let Some(known) = dom.child(format, "prstGeom") else {
        return Outline::default();
    };
    let guides = dom.child(known, "avLst");
    let guides = guides.map_or(Vec::new(), |list| dom.children_named(list, "gd"));
    let values: HashMap<&str, f32> = guides
        .into_iter()
        .filter_map(|guide| {
            let value = dom.attr(guide, "fmla")?.strip_prefix("val ")?;
            Some((dom.attr(guide, "name")?, value.trim().parse().ok()?))
        })
        .collect();
    let share = |name: &str, usual: f32| values.get(name).copied().unwrap_or(usual) / 100_000.0;
    preset(dom.attr(known, "prst").unwrap_or("rect"), &share, size)
}

/// `share` gives a value that people can change by its name, as a part of 1.
fn preset(name: &str, share: &dyn Fn(&str, f32) -> f32, [w, h]: [f32; 2]) -> Outline {
    let short = w.min(h);
    let pen = Pen::default;
    let many = |points: &[[f32; 2]]| Outline::new(pen().many(points).close());
    let rounded = |corners: [f32; 4]| {
        let [a, b, c, d] = corners.map(|corner| corner.clamp(0.0, short / 2.0));
        let path = pen()
            .to(a, 0.0)
            .line(w - b, 0.0)
            .arc([b, b], w, b)
            .line(w, h - c)
            .arc([c, c], w - c, h)
            .line(d, h)
            .arc([d, d], 0.0, h - d)
            .line(0.0, a)
            .arc([a, a], a, 0.0);
        Outline::new(path.close())
    };
    let cut = |corners: [f32; 4]| {
        let [a, b, c, d] = corners.map(|corner| corner.clamp(0.0, short / 2.0));
        let points = [
            [a, 0.0],
            [w - b, 0.0],
            [w, b],
            [w, h - c],
            [w - c, h],
            [d, h],
            [0.0, h - d],
            [0.0, a],
        ];
        many(&points)
    };
    // Text stands in the largest rectangle inside of a round shape.
    let round = 0.146;
    match name {
        "roundRect" | "flowChartAlternateProcess" | "wedgeRoundRectCallout" => {
            let name = if name == "wedgeRoundRectCallout" {
                "adj3"
            } else {
                "adj"
            };
            let corner = short * share(name, 16_667.0);
            let space = corner * 0.29;
            let room = [space / h, space / w, space / h, space / w];
            rounded([corner; 4]).with(room)
        }
        "round1Rect" => rounded([0.0, short * share("adj", 16_667.0), 0.0, 0.0]),
        "round2SameRect" => {
            let [top, bottom] = [share("adj1", 16_667.0), share("adj2", 0.0)];
            rounded([top * short, top * short, bottom * short, bottom * short])
        }
        "round2DiagRect" => {
            let [one, other] = [share("adj1", 16_667.0), share("adj2", 0.0)];
            rounded([one * short, other * short, one * short, other * short])
        }
        "snip1Rect" => cut([0.0, short * share("adj", 16_667.0), 0.0, 0.0]),
        "flowChartPunchedCard" => {
            many(&[[w * 0.2, 0.0], [w, 0.0], [w, h], [0.0, h], [0.0, h * 0.2]])
        }
        "snip2SameRect" => {
            let [top, bottom] = [share("adj1", 16_667.0), share("adj2", 0.0)];
            cut([top * short, top * short, bottom * short, bottom * short])
        }
        "snip2DiagRect" => {
            let [one, other] = [share("adj1", 0.0), share("adj2", 16_667.0)];
            cut([one * short, other * short, one * short, other * short])
        }
        "octagon" => cut([short * share("adj", 29_289.0); 4]),
        "flowChartTerminator" => rounded([short / 2.0; 4]).with([0.15, 0.05, 0.15, 0.05]),
        "ellipse" | "flowChartConnector" | "wedgeEllipseCallout" | "smileyFace" | "sun" => {
            Outline::new(pen().ellipse(0.0, 0.0, w, h)).with([round; 4])
        }
        "flowChartOr" | "flowChartSummingJunction" => {
            let circle = Outline::new(pen().ellipse(0.0, 0.0, w, h));
            circle.lined(if name == "flowChartOr" {
                pen()
                    .to(0.0, h / 2.0)
                    .line(w, h / 2.0)
                    .to(w / 2.0, 0.0)
                    .line(w / 2.0, h)
            } else {
                let [x, y] = [w * round, h * round];
                pen()
                    .to(x, y)
                    .line(w - x, h - y)
                    .to(w - x, y)
                    .line(x, h - y)
            })
        }
        "triangle" | "flowChartExtract" => {
            let top = w * share("adj", 50_000.0);
            many(&[[top, 0.0], [w, h], [0.0, h]]).with([0.5, 0.25, 0.0, 0.25])
        }
        "flowChartMerge" => {
            many(&[[0.0, 0.0], [w, 0.0], [w / 2.0, h]]).with([0.0, 0.25, 0.5, 0.25])
        }
        "rtTriangle" => many(&[[0.0, 0.0], [w, h], [0.0, h]]).with([0.58, 0.42, 0.08, 0.08]),
        "diamond" | "flowChartDecision" => {
            let points = [[w / 2.0, 0.0], [w, h / 2.0], [w / 2.0, h], [0.0, h / 2.0]];
            many(&points).with([0.25; 4])
        }
        "parallelogram" => {
            let lean = (short * share("adj", 25_000.0)).min(w);
            let points = [[lean, 0.0], [w, 0.0], [w - lean, h], [0.0, h]];
            many(&points).with([0.0, lean / w * 0.6, 0.0, lean / w * 0.6])
        }
        "flowChartInputOutput" => {
            let points = [[w * 0.2, 0.0], [w, 0.0], [w * 0.8, h], [0.0, h]];
            many(&points).with([0.0, 0.2, 0.0, 0.2])
        }
        "trapezoid" => {
            let lean = (short * share("adj", 25_000.0)).min(w / 2.0);
            many(&[[lean, 0.0], [w - lean, 0.0], [w, h], [0.0, h]])
        }
        "flowChartManualOperation" => {
            let points = [[0.0, 0.0], [w, 0.0], [w * 0.8, h], [w * 0.2, h]];
            many(&points).with([0.0, 0.2, 0.0, 0.2])
        }
        "flowChartManualInput" => {
            many(&[[0.0, h * 0.2], [w, 0.0], [w, h], [0.0, h]]).with([0.2, 0.0, 0.0, 0.0])
        }
        "pentagon" => regular(5, [w, h]).with([0.2, 0.18, 0.0, 0.18]),
        "hexagon" | "flowChartPreparation" => {
            let lean = if name == "hexagon" {
                (short * share("adj", 25_000.0)).min(w / 2.0)
            } else {
                w * 0.2
            };
            let points = [
                [lean, 0.0],
                [w - lean, 0.0],
                [w, h / 2.0],
                [w - lean, h],
                [lean, h],
                [0.0, h / 2.0],
            ];
            many(&points).with([0.0, lean / w * 0.7, 0.0, lean / w * 0.7])
        }
        "homePlate" => {
            let tip = (short * share("adj", 50_000.0)).min(w);
            let points = [
                [0.0, 0.0],
                [w - tip, 0.0],
                [w, h / 2.0],
                [w - tip, h],
                [0.0, h],
            ];
            many(&points).with([0.0, tip / w * 0.5, 0.0, 0.0])
        }
        "chevron" => {
            let tip = (short * share("adj", 50_000.0)).min(w);
            let points = [
                [0.0, 0.0],
                [w - tip, 0.0],
                [w, h / 2.0],
                [w - tip, h],
                [0.0, h],
                [tip, h / 2.0],
            ];
            many(&points).with([0.0, tip / w, 0.0, tip / w])
        }
        "flowChartOffpageConnector" => {
            let points = [
                [0.0, 0.0],
                [w, 0.0],
                [w, h * 0.8],
                [w / 2.0, h],
                [0.0, h * 0.8],
            ];
            many(&points).with([0.0, 0.0, 0.2, 0.0])
        }
        "rightArrow" | "notchedRightArrow" | "stripedRightArrow" | "leftArrow"
        | "leftRightArrow" => {
            let tip = short * share("adj2", 50_000.0);
            let tip = tip.min(if name == "leftRightArrow" { w / 2.0 } else { w });
            let edge = h * (1.0 - share("adj1", 50_000.0).min(1.0)) / 2.0;
            let mut points = match name {
                "leftRightArrow" => vec![
                    [0.0, h / 2.0],
                    [tip, 0.0],
                    [tip, edge],
                    [w - tip, edge],
                    [w - tip, 0.0],
                    [w, h / 2.0],
                    [w - tip, h],
                    [w - tip, h - edge],
                    [tip, h - edge],
                    [tip, h],
                ],
                _ => vec![
                    [0.0, edge],
                    [w - tip, edge],
                    [w - tip, 0.0],
                    [w, h / 2.0],
                    [w - tip, h],
                    [w - tip, h - edge],
                    [0.0, h - edge],
                ],
            };
            if name == "notchedRightArrow" {
                points.push([tip * (1.0 - 2.0 * edge / h), h / 2.0]);
            }
            if name == "leftArrow" {
                points.iter_mut().for_each(|[x, _]| *x = w - *x);
            }
            many(&points).with([edge / h, 0.0, edge / h, 0.0])
        }
        "upArrow" | "downArrow" | "upDownArrow" => {
            let tip = short * share("adj2", 50_000.0);
            let tip = tip.min(if name == "upDownArrow" { h / 2.0 } else { h });
            let edge = w * (1.0 - share("adj1", 50_000.0).min(1.0)) / 2.0;
            let mut points = if name == "upDownArrow" {
                vec![
                    [w / 2.0, 0.0],
                    [w, tip],
                    [w - edge, tip],
                    [w - edge, h - tip],
                    [w, h - tip],
                    [w / 2.0, h],
                    [0.0, h - tip],
                    [edge, h - tip],
                    [edge, tip],
                    [0.0, tip],
                ]
            } else {
                vec![
                    [edge, 0.0],
                    [edge, h - tip],
                    [0.0, h - tip],
                    [w / 2.0, h],
                    [w, h - tip],
                    [w - edge, h - tip],
                    [w - edge, 0.0],
                ]
            };
            if name == "upArrow" {
                points.iter_mut().for_each(|[_, y]| *y = h - *y);
            }
            many(&points).with([0.0, edge / w, 0.0, edge / w])
        }
        "bentArrow" => {
            let [thick, tip] = [
                short * share("adj1", 25_000.0),
                short * share("adj2", 25_000.0),
            ];
            let head = short * share("adj3", 25_000.0);
            let top = tip - thick / 2.0;
            let points = [
                [0.0, h],
                [0.0, top],
                [w - head, top],
                [w - head, 0.0],
                [w, tip],
                [w - head, tip * 2.0],
                [w - head, top + thick],
                [thick, top + thick],
                [thick, h],
            ];
            many(&points)
        }
        "flowChartDocument" => {
            let wave = pen().to(0.0, 0.0).line(w, 0.0).line(w, h * 0.802).curve(
                [w / 2.0, h * 0.802, w / 2.0, h * 1.108],
                0.0,
                h * 0.934,
            );
            Outline::new(wave.close()).with([0.0, 0.0, 0.2, 0.0])
        }
        "flowChartMultidocument" => {
            let [x, y] = [w * 0.07, h * 0.08];
            let wave = pen()
                .to(0.0, y * 2.0)
                .line(w - x * 2.0, y * 2.0)
                .line(w - x * 2.0, h * 0.84)
                .curve([w * 0.43, h * 0.84, w * 0.43, h * 1.1], 0.0, h * 0.95)
                .close();
            let behind = pen()
                .many(&[
                    [x, y * 2.0],
                    [x, y],
                    [w - x, y],
                    [w - x, h * 0.78],
                    [w - x * 2.0, h * 0.78],
                ])
                .many(&[
                    [x * 2.0, y],
                    [x * 2.0, 0.0],
                    [w, 0.0],
                    [w, h * 0.7],
                    [w - x, h * 0.7],
                ]);
            Outline::new(wave)
                .lined(behind)
                .with([0.17, 0.14, 0.18, 0.0])
        }
        "flowChartPredefinedProcess" => {
            let side = w / 8.0;
            let lines = pen()
                .to(side, 0.0)
                .line(side, h)
                .to(w - side, 0.0)
                .line(w - side, h);
            Outline::default()
                .lined(lines)
                .with([0.0, 0.125, 0.0, 0.125])
        }
        "flowChartInternalStorage" => {
            let [x, y] = [w / 8.0, h / 8.0];
            let lines = pen().to(x, 0.0).line(x, h).to(0.0, y).line(w, y);
            Outline::default()
                .lined(lines)
                .with([0.125, 0.0, 0.0, 0.125])
        }
        "can" | "flowChartMagneticDisk" => {
            let round = if name == "can" {
                short * share("adj", 25_000.0) / 2.0
            } else {
                h / 6.0
            };
            let half = [w / 2.0, round];
            let body = pen()
                .to(0.0, round)
                .arc(half, w, round)
                .line(w, h - round)
                .arc(half, 0.0, h - round);
            let lid = pen().to(w, round).arc(half, 0.0, round);
            let room = round * 2.0 / h;
            Outline::new(body.close())
                .lined(lid)
                .with([room, 0.0, room / 2.0, 0.0])
        }
        "flowChartMagneticDrum" => {
            let round = w / 6.0;
            let half = [round, h / 2.0];
            let body = pen()
                .to(round, h)
                .arc(half, round, 0.0)
                .line(w - round, 0.0)
                .arc(half, w - round, h);
            let lid = pen().to(w - round, h).arc(half, w - round, 0.0);
            Outline::new(body.close())
                .lined(lid)
                .with([0.0, 0.33, 0.0, 0.16])
        }
        "flowChartOnlineStorage" => {
            let round = [w / 6.0, h / 2.0];
            let body = pen()
                .to(w / 6.0, 0.0)
                .line(w, 0.0)
                .back(round, w, h)
                .line(w / 6.0, h)
                .arc(round, w / 6.0, 0.0);
            Outline::new(body.close()).with([0.0, 0.16, 0.0, 0.16])
        }
        "flowChartDelay" => {
            let body = pen()
                .to(0.0, 0.0)
                .line(w / 2.0, 0.0)
                .arc([w / 2.0, h / 2.0], w / 2.0, h)
                .line(0.0, h);
            Outline::new(body.close()).with([0.0, round, 0.0, 0.0])
        }
        "flowChartDisplay" => {
            let body = pen()
                .to(0.0, h / 2.0)
                .line(w / 6.0, 0.0)
                .line(w * 5.0 / 6.0, 0.0)
                .arc([w / 6.0, h / 2.0], w * 5.0 / 6.0, h)
                .line(w / 6.0, h);
            Outline::new(body.close()).with([0.0, 0.16, 0.0, 0.16])
        }
        "flowChartCollate" => many(&[[0.0, 0.0], [w, 0.0], [0.0, h], [w, h]]),
        "flowChartSort" => {
            let points = [[w / 2.0, 0.0], [w, h / 2.0], [w / 2.0, h], [0.0, h / 2.0]];
            many(&points).lined(pen().to(0.0, h / 2.0).line(w, h / 2.0))
        }
        "wedgeRectCallout" => {
            let [x, y] = [
                w * (0.5 + share("adj1", -20_833.0)),
                h * (0.5 + share("adj2", 62_500.0)),
            ];
            let across = (x - w / 2.0).abs() / w > (y - h / 2.0).abs() / h;
            let [near, far] = [7.0 / 12.0, 10.0 / 12.0];
            let foot = |size: f32, behind: bool| {
                let foot = [size * near, size * far];
                if behind {
                    foot
                } else {
                    foot.map(|at| size - at)
                }
            };
            let mut points = vec![[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]];
            let [one, other] = if across {
                foot(h, y > h / 2.0)
            } else {
                foot(w, x > w / 2.0)
            };
            let (low, high) = (one.min(other), one.max(other));
            match (across, x > w / 2.0, y > h / 2.0) {
                (true, true, _) => points.splice(2..2, [[w, low], [x, y], [w, high]]),
                (true, false, _) => points.splice(4..4, [[0.0, high], [x, y], [0.0, low]]),
                (false, _, false) => points.splice(1..1, [[low, 0.0], [x, y], [high, 0.0]]),
                (false, _, true) => points.splice(3..3, [[high, h], [x, y], [low, h]]),
            };
            many(&points)
        }
        "plus" | "mathPlus" => {
            let [x, y] = if name == "plus" {
                [short * share("adj", 25_000.0); 2]
            } else {
                [w * 0.38, h * 0.38]
            };
            let edge = if name == "plus" { 0.0 } else { short * 0.13 };
            let points = [
                [x, edge],
                [w - x, edge],
                [w - x, y],
                [w - edge, y],
                [w - edge, h - y],
                [w - x, h - y],
                [w - x, h - edge],
                [x, h - edge],
                [x, h - y],
                [edge, h - y],
                [edge, y],
                [x, y],
            ];
            many(&points)
        }
        "mathMinus" => many(&[
            [w * 0.13, h * 0.38],
            [w * 0.87, h * 0.38],
            [w * 0.87, h * 0.62],
            [w * 0.13, h * 0.62],
        ]),
        "donut" => {
            let hole = short * share("adj", 25_000.0);
            let ring = pen().ellipse(0.0, 0.0, w, h);
            let ring = ring
                .to(hole, h / 2.0)
                .back([w / 2.0 - hole, h / 2.0 - hole], w - hole, h / 2.0)
                .back([w / 2.0 - hole, h / 2.0 - hole], hole, h / 2.0)
                .close();
            Outline::new(ring)
        }
        "frame" => {
            let edge = short * share("adj1", 12_500.0);
            let path = pen()
                .many(&[[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]])
                .close()
                .many(&[
                    [edge, edge],
                    [edge, h - edge],
                    [w - edge, h - edge],
                    [w - edge, edge],
                ])
                .close();
            Outline::new(path)
        }
        "cube" => {
            let deep = short * share("adj", 25_000.0);
            let body = [
                [0.0, deep],
                [deep, 0.0],
                [w, 0.0],
                [w, h - deep],
                [w - deep, h],
                [0.0, h],
            ];
            let lines = pen()
                .many(&[[0.0, deep], [w - deep, deep], [w, 0.0]])
                .many(&[[w - deep, deep], [w - deep, h]]);
            many(&body)
                .lined(lines)
                .with([deep / h, deep / w, 0.0, 0.0])
        }
        "foldedCorner" => {
            let fold = short * share("adj", 16_667.0);
            let body = [[0.0, 0.0], [w, 0.0], [w, h - fold], [w - fold, h], [0.0, h]];
            let line = [
                [w - fold, h],
                [w - fold * 0.8, h - fold * 0.8],
                [w, h - fold],
            ];
            many(&body)
                .lined(pen().many(&line))
                .with([0.0, 0.0, fold / h, 0.0])
        }
        "star4" => star(4, share("adj", 12_500.0), [w, h]),
        "star5" => star(5, share("adj", 19_098.0), [w, h]),
        "star6" => star(6, share("adj", 28_868.0), [w, h]),
        "star8" => star(8, share("adj", 37_500.0), [w, h]),
        "star10" => star(10, share("adj", 42_533.0), [w, h]),
        "star12" => star(12, share("adj", 37_500.0), [w, h]),
        "star16" | "irregularSeal1" => star(16, share("adj", 37_500.0), [w, h]),
        "star24" | "irregularSeal2" => star(24, share("adj", 37_500.0), [w, h]),
        "star32" => star(32, share("adj", 37_500.0), [w, h]),
        "cloud" | "cloudCallout" => cloud([w, h]).with([0.15, 0.15, 0.2, 0.1]),
        "leftBracket" | "rightBracket" => {
            let round = (short * share("adj", 8_333.0)).min(h / 2.0);
            let left = name == "leftBracket";
            let at = |x: f32| if left { x } else { w - x };
            let path = pen().to(at(w), 0.0);
            let path = if left {
                path.back([w, round], 0.0, round)
                    .line(0.0, h - round)
                    .back([w, round], w, h)
            } else {
                path.arc([w, round], w, round)
                    .line(w, h - round)
                    .arc([w, round], 0.0, h)
            };
            Outline::line(path)
        }
        "leftBrace" | "rightBrace" => {
            let round = (short * share("adj1", 8_333.0)).min(h / 4.0);
            let middle = h * share("adj2", 50_000.0);
            let half = [w / 2.0, round];
            Outline::line(if name == "leftBrace" {
                pen()
                    .to(w, 0.0)
                    .back(half, w / 2.0, round)
                    .line(w / 2.0, middle - round)
                    .arc(half, 0.0, middle)
                    .arc(half, w / 2.0, middle + round)
                    .line(w / 2.0, h - round)
                    .back(half, w, h)
            } else {
                pen()
                    .to(0.0, 0.0)
                    .arc(half, w / 2.0, round)
                    .line(w / 2.0, middle - round)
                    .back(half, w, middle)
                    .back(half, w / 2.0, middle + round)
                    .line(w / 2.0, h - round)
                    .arc(half, 0.0, h)
            })
        }
        "arc" => {
            let angle = |name: &str, usual: f32| share(name, usual) * 100_000.0 / 60_000.0;
            let [from, to] = [angle("adj1", 16_200_000.0), angle("adj2", 0.0)];
            let turn = (to - from).rem_euclid(360.0);
            let middle = [w / 2.0, h / 2.0];
            let at = |angle: f32| around(middle, middle, angle);
            let steps = (turn / 90.0).ceil().max(1.0) as usize;
            let start = at(from);
            let path = (1..=steps).fold(pen().to(start[0], start[1]), |path, step| {
                let [x, y] = at(from + turn * step as f32 / steps as f32);
                path.arc(middle, x, y)
            });
            Outline::line(path)
        }
        "line" | "straightConnector1" => Outline::line(pen().to(0.0, 0.0).line(w, h)),
        "bentConnector2" => Outline::line(pen().many(&[[0.0, 0.0], [w, 0.0], [w, h]])),
        "bentConnector3" => {
            let turn = w * share("adj1", 50_000.0);
            Outline::line(pen().many(&[[0.0, 0.0], [turn, 0.0], [turn, h], [w, h]]))
        }
        "bentConnector4" => {
            let [x, y] = [w * share("adj1", 50_000.0), h * share("adj2", 50_000.0)];
            Outline::line(pen().many(&[[0.0, 0.0], [x, 0.0], [x, y], [w, y], [w, h]]))
        }
        "bentConnector5" => {
            let y = h * share("adj2", 50_000.0);
            let [one, other] = [w * share("adj1", 50_000.0), w * share("adj3", 50_000.0)];
            Outline::line(pen().many(&[
                [0.0, 0.0],
                [one, 0.0],
                [one, y],
                [other, y],
                [other, h],
                [w, h],
            ]))
        }
        "curvedConnector2" => {
            Outline::line(pen().to(0.0, 0.0).curve([w / 2.0, 0.0, w, h / 2.0], w, h))
        }
        "curvedConnector3" | "curvedConnector4" | "curvedConnector5" => {
            let turn = w * share("adj1", 50_000.0);
            let path = pen()
                .to(0.0, 0.0)
                .curve([turn / 2.0, 0.0, turn, h / 4.0], turn, h / 2.0)
                .curve([turn, h * 0.75, (turn + w) / 2.0, h], w, h);
            Outline::line(path)
        }
        _ => Outline::default(),
    }
}

/// A point on an ellipse. Angles are in degrees, clockwise from the right.
fn around(middle: [f32; 2], size: [f32; 2], angle: f32) -> [f32; 2] {
    let angle = angle * PI / 180.0;
    [
        middle[0] + size[0] * angle.cos(),
        middle[1] + size[1] * angle.sin(),
    ]
}

fn regular(corners: usize, [w, h]: [f32; 2]) -> Outline {
    let turn = 360.0 / corners as f32;
    let points = (0..corners).map(|corner| around([0.0; 2], [1.0; 2], corner as f32 * turn - 90.0));
    stretched(points.collect(), [w, h])
}

fn star(corners: usize, inner: f32, [w, h]: [f32; 2]) -> Outline {
    let turn = 180.0 / corners as f32;
    let points = (0..corners * 2).map(|corner| {
        let size = if corner % 2 == 0 { 0.5 } else { inner };
        around([0.0; 2], [size; 2], corner as f32 * turn - 90.0)
    });
    stretched(points.collect(), [w, h]).with([0.25; 4])
}

/// Fills all of the room with a shape.
fn stretched(mut points: Vec<[f32; 2]>, size: [f32; 2]) -> Outline {
    for side in [0, 1] {
        let all = points.iter().map(|point| point[side]);
        let (low, high) = all.fold((f32::MAX, f32::MIN), |(low, high), at| {
            (low.min(at), high.max(at))
        });
        let scale = size[side] / (high - low).max(f32::EPSILON);
        points
            .iter_mut()
            .for_each(|point| point[side] = (point[side] - low) * scale);
    }
    Outline::new(Pen::default().many(&points).close())
}

fn cloud([w, h]: [f32; 2]) -> Outline {
    // Where the arcs end, and how large each of them is, in parts of a hundred.
    const ARCS: [[f32; 4]; 11] = [
        [15.0, 20.0, 39.0, 12.0],
        [12.0, 17.0, 52.0, 8.0],
        [10.0, 14.0, 68.0, 5.0],
        [11.0, 15.0, 87.0, 11.0],
        [12.0, 17.0, 97.0, 36.0],
        [16.0, 21.0, 86.0, 70.0],
        [13.0, 18.0, 66.0, 87.0],
        [16.0, 21.0, 38.0, 92.0],
        [18.0, 24.0, 14.0, 82.0],
        [10.0, 14.0, 5.0, 58.0],
        [10.0, 14.0, 9.0, 33.0],
    ];
    let start = Pen::default().to(w * 0.09, h * 0.33);
    let path = ARCS.iter().fold(start, |path, [wide, high, x, y]| {
        path.arc(
            [wide / 100.0 * w, high / 100.0 * h],
            x / 100.0 * w,
            y / 100.0 * h,
        )
    });
    Outline::new(path.close())
}

/// The path of a shape that somebody drew.
fn custom(dom: &Dom, own: Node, [w, h]: [f32; 2]) -> Option<String> {
    let paths = dom.children_named(dom.child(own, "pathLst")?, "path");
    let mut drawn = Pen::default();
    for path in paths {
        let side = |name: &str| dom.attr(path, name)?.parse::<f32>().ok();
        let sides = [side("w"), side("h")].map(|side| side.filter(|side| *side > 0.0));
        // Lengths without a frame of their own are those of the shape.
        let frame = [
            sides[0].unwrap_or(w * 12_700.0),
            sides[1].unwrap_or(h * 12_700.0),
        ];
        let guides = Guides::read(dom, own, frame);
        let scale = [w / frame[0], h / frame[1]];
        let point = |node: Node| {
            let at = |name: &str| guides.value(dom.attr(node, name).unwrap_or("0"));
            [at("x") * scale[0], at("y") * scale[1]]
        };
        let mut last = [0.0, 0.0];
        for step in dom.children(path) {
            let points: Vec<[f32; 2]> = dom
                .children_named(step, "pt")
                .into_iter()
                .map(point)
                .collect();
            drawn = match (dom.name(step), &points[..]) {
                ("moveTo", [to]) => {
                    last = *to;
                    drawn.to(to[0], to[1])
                }
                ("lnTo", [to]) => {
                    last = *to;
                    drawn.line(to[0], to[1])
                }
                ("cubicBezTo", [one, other, to]) => {
                    last = *to;
                    drawn.curve([one[0], one[1], other[0], other[1]], to[0], to[1])
                }
                ("quadBezTo", [turn, to]) => {
                    let near = |end: [f32; 2]| {
                        [0, 1].map(|side| end[side] + (turn[side] - end[side]) * 2.0 / 3.0)
                    };
                    let ([a, b], [c, d]) = (near(last), near(*to));
                    last = *to;
                    drawn.curve([a, b, c, d], to[0], to[1])
                }
                ("arcTo", _) => {
                    let value = |name: &str| guides.value(dom.attr(step, name).unwrap_or("0"));
                    let size = [value("wR") * scale[0], value("hR") * scale[1]];
                    let [from, turn] = [value("stAng") / 60_000.0, value("swAng") / 60_000.0];
                    let start = around([0.0; 2], size, from);
                    let middle = [last[0] - start[0], last[1] - start[1]];
                    let steps = (turn.abs() / 90.0).ceil().max(1.0) as usize;
                    (1..=steps).fold(drawn, |drawn, step| {
                        last = around(middle, size, from + turn * step as f32 / steps as f32);
                        if turn < 0.0 {
                            drawn.back(size, last[0], last[1])
                        } else {
                            drawn.arc(size, last[0], last[1])
                        }
                    })
                }
                ("close", _) => drawn.close(),
                _ => drawn,
            };
        }
    }
    (!drawn.0.is_empty()).then_some(drawn.0)
}

/// Lengths of a shape that depend on each other.
struct Guides(HashMap<String, f32>);

impl Guides {
    fn read(dom: &Dom, own: Node, [w, h]: [f32; 2]) -> Self {
        let short = w.min(h);
        let mut guides = Self(HashMap::from(
            [
                ("w", w),
                ("h", h),
                ("l", 0.0),
                ("t", 0.0),
                ("r", w),
                ("b", h),
                ("hc", w / 2.0),
                ("vc", h / 2.0),
                ("ss", short),
                ("ls", w.max(h)),
                ("cd2", 10_800_000.0),
                ("cd4", 5_400_000.0),
                ("cd8", 2_700_000.0),
                ("3cd4", 16_200_000.0),
            ]
            .map(|(name, value)| (name.to_string(), value)),
        ));
        for part in [2, 3, 4, 5, 6, 8, 10, 16, 32] {
            for (name, whole) in [("wd", w), ("hd", h), ("ssd", short)] {
                guides
                    .0
                    .insert(format!("{name}{part}"), whole / part as f32);
            }
        }
        for list in ["avLst", "gdLst"] {
            let list = dom.child(own, list);
            for guide in list.map_or(Vec::new(), |list| dom.children_named(list, "gd")) {
                let formula = dom.attr(guide, "fmla").unwrap_or_default();
                let value = guides.solve(formula);
                let name = dom.attr(guide, "name").unwrap_or_default();
                guides.0.insert(name.into(), value);
            }
        }
        guides
    }

    fn value(&self, text: &str) -> f32 {
        let known = self.0.get(text).copied();
        known.or_else(|| text.parse().ok()).unwrap_or(0.0)
    }

    fn solve(&self, formula: &str) -> f32 {
        let mut words = formula.split_whitespace();
        let kind = words.next().unwrap_or_default();
        let mut next = || self.value(words.next().unwrap_or("0"));
        let [x, y, z] = [next(), next(), next()];
        let angle = |value: f32| value / 60_000.0 * PI / 180.0;
        let turn = |value: f32| value * 180.0 / PI * 60_000.0;
        let value = match kind {
            "val" => x,
            "*/" => x * y / z,
            "+-" => x + y - z,
            "+/" => (x + y) / z,
            "?:" if x > 0.0 => y,
            "?:" => z,
            "abs" => x.abs(),
            "at2" => turn(y.atan2(x)),
            "cat2" => x * z.atan2(y).cos(),
            "sat2" => x * z.atan2(y).sin(),
            "cos" => x * angle(y).cos(),
            "sin" => x * angle(y).sin(),
            "tan" => x * angle(y).tan(),
            "max" => x.max(y),
            "min" => x.min(y),
            "mod" => (x * x + y * y + z * z).sqrt(),
            "pin" => y.max(x).min(z),
            "sqrt" => x.max(0.0).sqrt(),
            _ => 0.0,
        };
        if value.is_finite() { value } else { 0.0 }
    }
}

/// The heads of the arrows at the ends of a line, as one path. `kinds` are those of the start and of the end.
pub fn tips(path: &str, kinds: [Option<&str>; 2], thick: f32) -> Option<String> {
    let points = corners(path);
    let size = 3.0 * thick.max(1.0) + 1.0;
    let mut drawn = Pen::default();
    let ends = [
        (kinds[0], points.first(), points.get(1)),
        (
            kinds[1],
            points.last(),
            points.len().checked_sub(2).and_then(|at| points.get(at)),
        ),
    ];
    for (kind, tip, before) in ends {
        let (Some(kind), Some(tip), Some(before)) = (kind, tip, before) else {
            continue;
        };
        let [x, y] = [tip[0] - before[0], tip[1] - before[1]];
        let long = x.hypot(y).max(0.01);
        let [x, y] = [x / long, y / long];
        let at =
            |back: f32, aside: f32| [tip[0] - x * back - y * aside, tip[1] - y * back + x * aside];
        drawn = match kind {
            "none" => drawn,
            "oval" => drawn.ellipse(tip[0] - size / 2.0, tip[1] - size / 2.0, size, size),
            "diamond" => {
                let half = size / 2.0;
                let points = [at(half, 0.0), at(0.0, half), at(-half, 0.0), at(0.0, -half)];
                drawn.many(&points).close()
            }
            _ => {
                let points = [*tip, at(size, size / 2.0), at(size, -size / 2.0)];
                drawn.many(&points).close()
            }
        };
    }
    (!drawn.0.is_empty()).then_some(drawn.0)
}

/// The points that a path goes through, and those that its curves turn around.
fn corners(path: &str) -> Vec<[f32; 2]> {
    let mut points = Vec::new();
    for step in path.split_inclusive(|char: char| char.is_ascii_alphabetic()) {
        // Letters stand before the numbers that belong to them, so each part ends with the next letter.
        let numbers: Vec<f32> = step
            .trim_end_matches(|char: char| char.is_ascii_alphabetic())
            .split_whitespace()
            .filter_map(|number| number.parse().ok())
            .collect();
        // Of an arc only its end is a point.
        let numbers = if numbers.len() == 7 {
            &numbers[5..]
        } else {
            &numbers[..]
        };
        points.extend(numbers.chunks_exact(2).map(|pair| [pair[0], pair[1]]));
    }
    points
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shape(geometry: &str) -> Outline {
        let mut dom = Dom::default();
        let format = dom.parse(&format!("<p:spPr>{geometry}</p:spPr>")).unwrap();
        outline(&dom, format, [100.0, 40.0])
    }

    fn known(name: &str, guides: &str) -> Outline {
        let guides = format!("<a:avLst>{guides}</a:avLst>");
        shape(&format!(
            r#"<a:prstGeom prst="{name}">{guides}</a:prstGeom>"#
        ))
    }

    #[test]
    fn known_shapes_have_their_outlines() {
        assert_eq!(known("rect", ""), Outline::default());
        let decision = known("flowChartDecision", "");
        let path = "M50.0 0.0L100.0 20.0L50.0 40.0L0.0 20.0Z";
        assert_eq!(decision.path.as_deref(), Some(path));
        assert_eq!(decision.room, [0.25; 4]);
        let half = r#"<a:gd name="adj1" fmla="val 25000"/>"#;
        let connector = known("bentConnector3", half);
        assert!(connector.open);
        let path = "M0.0 0.0L25.0 0.0L25.0 40.0L100.0 40.0";
        assert_eq!(connector.path.as_deref(), Some(path));
        // Nothing is lost of a shape that is not known here.
        assert_eq!(known("teardrop", ""), Outline::default());
    }

    #[test]
    fn drawn_shapes_keep_their_size() {
        let path = concat!(
            r#"<a:custGeom><a:gdLst><a:gd name="half" fmla="*/ w 1 2"/></a:gdLst><a:pathLst><a:path w="200" h="80">"#,
            r#"<a:moveTo><a:pt x="0" y="80"/></a:moveTo><a:lnTo><a:pt x="half" y="0"/></a:lnTo>"#,
            r#"<a:cubicBezTo><a:pt x="150" y="0"/><a:pt x="200" y="40"/><a:pt x="r" y="b"/></a:cubicBezTo>"#,
            r#"<a:close/></a:path></a:pathLst></a:custGeom>"#,
        );
        let drawn = "M0.0 40.0L50.0 0.0C75.0 0.0 100.0 20.0 100.0 40.0Z";
        assert_eq!(shape(path).path.as_deref(), Some(drawn));
        let arc = concat!(
            r#"<a:custGeom><a:pathLst><a:path w="100" h="40"><a:moveTo><a:pt x="100" y="20"/></a:moveTo>"#,
            r#"<a:arcTo wR="50" hR="20" stAng="0" swAng="5400000"/></a:path></a:pathLst></a:custGeom>"#,
        );
        let drawn = "M100.0 20.0A50.0 20.0 0 0 1 50.0 40.0";
        assert_eq!(shape(arc).path.as_deref(), Some(drawn));
    }

    #[test]
    fn arrows_point_to_where_the_line_goes() {
        let head = tips("M0.0 0.0L50.0 0.0L50.0 30.0", [None, Some("triangle")], 1.0);
        assert_eq!(head.as_deref(), Some("M50.0 30.0L48.0 26.0L52.0 26.0Z"));
        assert_eq!(tips("M0.0 0.0L50.0 0.0", [None, Some("none")], 1.0), None);
    }
}
