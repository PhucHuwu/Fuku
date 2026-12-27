//! Draws the charts of Office files from the values that are kept in them.

use std::{f32::consts::PI, fmt::Write as _};

use super::{color::Color, shape::Theme};
use crate::{
    ooxml::dom::{Dom, Node},
    xlsx::number::Format,
};

const INK: &str = "#595959";
const GRID: &str = "#D9D9D9";
/// Of the letters when the file does not say how large they are, in points.
const LETTERS: f32 = 9.0;
/// More cannot be told from each other, and only make the picture slow.
const MOST_POINTS: usize = 2000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Form {
    Bars,
    Lines,
    Areas,
    Parts,
    /// Points that have a place on both axes.
    Points,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Heap {
    #[default]
    Beside,
    Stacked,
    /// Each stack is as high as the others.
    Whole,
}

struct Series {
    form: Form,
    heap: Heap,
    /// Which of the two value axes it belongs to.
    second: bool,
    name: String,
    color: String,
    /// Colours of single points.
    points: Vec<(usize, String)>,
    /// Places on the first axis, for points that have some.
    across: Vec<Option<f64>>,
    values: Vec<Option<f64>>,
    format: Format,
    /// Whether values, shares and names stand beside the points.
    shown: [bool; 3],
    marked: bool,
    lined: bool,
}

struct Chart {
    title: String,
    /// How large the letters of the title are, and all others.
    large: f32,
    letters: f32,
    /// Bars go from left to right.
    lying: bool,
    /// The first name stands at the top.
    turned: bool,
    /// The hole in the middle of a ring, as a part of its size.
    hole: f32,
    /// The room between groups of bars, as a part of the width of a bar.
    gap: f32,
    names: Vec<String>,
    series: Vec<Series>,
    legend: Option<String>,
    /// Names of the axis with the names and of that with the values.
    axes: [String; 2],
    /// Where the values begin and end, if the file says so.
    ends: [[Option<f64>; 2]; 2],
    grid: bool,
}

fn number(value: Option<&str>) -> Option<f64> {
    value?.trim().parse().ok()
}

fn is_on(dom: &Dom, node: Node, name: &str) -> bool {
    let switch = dom.child(node, name);
    switch.is_some_and(|switch| dom.attr(switch, "val") != Some("0"))
}

/// The texts that are kept of some cells, by their places.
fn kept(dom: &Dom, holder: Option<Node>) -> Vec<Option<String>> {
    let Some(holder) = holder else {
        return Vec::new();
    };
    let count = dom.find(holder, &["ptCount"]).first().copied();
    let count = count.and_then(|count| dom.attr(count, "val")?.parse::<usize>().ok());
    let mut texts = vec![None; count.unwrap_or(0).min(MOST_POINTS)];
    // Names with several levels have the closest one first.
    let level = dom.find(holder, &["lvl"]).first().copied();
    for point in dom.find(level.unwrap_or(holder), &["pt"]) {
        let Some(at) = dom
            .attr(point, "idx")
            .and_then(|at| at.parse::<usize>().ok())
        else {
            continue;
        };
        if at < MOST_POINTS {
            if texts.len() <= at {
                texts.resize(at + 1, None);
            }
            texts[at] = dom.child(point, "v").map(|text| dom.text(text));
        }
    }
    texts
}

fn said(dom: &Dom, holder: Option<Node>) -> String {
    let Some(holder) = holder else {
        return String::new();
    };
    let lines = dom.find(holder, &["p"]).into_iter().map(|line| {
        let texts = dom.find(line, &["t"]).into_iter();
        texts.map(|text| dom.text(text)).collect::<String>()
    });
    let typed: Vec<String> = lines.filter(|line| !line.is_empty()).collect();
    if typed.is_empty() {
        let kept = kept(dom, dom.child(holder, "tx")).into_iter();
        return kept.flatten().collect::<Vec<_>>().join(" ");
    }
    typed.join(" ")
}

/// How large the letters are in a part of the file.
fn letters(dom: &Dom, holder: Node) -> Option<f32> {
    let sized = dom.find(holder, &["defRPr", "rPr"]).into_iter();
    let mut sizes = sized.filter_map(|node| dom.attr(node, "sz")?.parse::<f32>().ok());
    sizes.next().map(|size| (size / 100.0).clamp(5.0, 32.0))
}

impl Chart {
    fn read(dom: &Dom, theme: &Theme, root: Node) -> Option<Self> {
        let chart = dom.child(root, "chart")?;
        let plot = dom.child(chart, "plotArea")?;
        let title = dom.child(chart, "title");
        // Those of the axes, of the legend and of the whole chart can be different, but hardly are.
        let named = ["catAx", "valAx"].map(|name| dom.child(plot, name));
        let named = named
            .into_iter()
            .chain([dom.child(chart, "legend"), Some(root)]);
        let mut sizes = named
            .flatten()
            .filter_map(|part| letters(dom, dom.child(part, "txPr")?));
        let usual = sizes.next().unwrap_or(LETTERS);
        let mut read = Self {
            title: said(dom, title),
            large: title
                .and_then(|title| letters(dom, title))
                .unwrap_or(usual * 1.4),
            letters: usual,
            lying: false,
            turned: false,
            hole: 0.0,
            gap: 1.5,
            names: Vec::new(),
            series: Vec::new(),
            legend: dom.child(chart, "legend").map(|legend| {
                let place = dom.value(legend, &["legendPos"]);
                place.unwrap_or("r").to_string()
            }),
            axes: Default::default(),
            ends: Default::default(),
            grid: false,
        };
        let axes = dom.children(plot).into_iter();
        let axes: Vec<Node> = axes
            .filter(|&axis| dom.name(axis).ends_with("Ax"))
            .collect();
        let values: Vec<&str> = axes
            .iter()
            .filter(|&&axis| dom.is(axis, "valAx"))
            .filter_map(|&axis| dom.value(axis, &["axId"]))
            .collect();
        for group in dom.children(plot) {
            let form = match dom.name(group) {
                "barChart" | "bar3DChart" => Form::Bars,
                "lineChart" | "line3DChart" | "radarChart" => Form::Lines,
                "areaChart" | "area3DChart" => Form::Areas,
                "pieChart" | "pie3DChart" | "doughnutChart" | "ofPieChart" => Form::Parts,
                "scatterChart" | "bubbleChart" => Form::Points,
                name if name.ends_with("Chart") => return None,
                _ => continue,
            };
            read.lying |= dom.value(group, &["barDir"]) == Some("bar");
            if let Some(gap) = number(dom.value(group, &["gapWidth"])) {
                read.gap = (gap as f32 / 100.0).clamp(0.0, 5.0);
            }
            if dom.is(group, "doughnutChart") {
                let hole = number(dom.value(group, &["holeSize"])).unwrap_or(50.0);
                read.hole = hole as f32 / 100.0;
            }
            let heap = match dom.value(group, &["grouping"]) {
                Some("stacked") => Heap::Stacked,
                Some("percentStacked") => Heap::Whole,
                _ => Heap::Beside,
            };
            let own = dom.children_named(group, "axId").into_iter();
            let own: Vec<&str> = own.filter_map(|axis| dom.attr(axis, "val")).collect();
            let second = values.iter().skip(1).any(|axis| own.contains(axis));
            // The points of a scatter chart have two axes with values, of which the last one stands upright.
            let second = second && form != Form::Points;
            for one in dom.children_named(group, "ser") {
                let position = read.series.len();
                let mut series = read.series(dom, theme, group, one, form, position);
                (series.heap, series.second) = (heap, second);
                read.series.push(series);
            }
        }
        for &axis in &axes {
            let upright = dom.is(axis, "valAx");
            let id = dom.value(axis, &["axId"]).unwrap_or_default();
            let title = said(dom, dom.child(axis, "title"));
            let scaling = dom.child(axis, "scaling");
            let side = |name: &str| number(dom.value(scaling?, &[name]));
            if !upright {
                read.axes[0] = title;
                let way = scaling.and_then(|scaling| dom.value(scaling, &["orientation"]));
                read.turned |= way == Some("maxMin");
                continue;
            }
            let second = usize::from(values.get(1) == Some(&id));
            read.ends[second] = [side("min"), side("max")];
            read.grid |= dom.child(axis, "majorGridlines").is_some();
            if second == 0 {
                read.axes[1] = title;
            }
        }
        let filled = |series: &Series| series.values.iter().any(Option::is_some);
        read.series.iter().any(filled).then_some(read)
    }

    fn series(
        &mut self,
        dom: &Dom,
        theme: &Theme,
        group: Node,
        one: Node,
        form: Form,
        position: usize,
    ) -> Series {
        let paint = |holder: Option<Node>| {
            let format = dom.child(holder?, "spPr")?;
            let line = dom.child(format, "ln");
            let flat = |holder: Node| theme.fill(dom, holder)?.css();
            let lines = matches!(form, Form::Lines | Form::Points);
            let found = if lines {
                line.and_then(flat).or_else(|| flat(format))
            } else {
                flat(format)
            };
            found.filter(|css| !css.contains("gradient"))
        };
        let usual = |at: usize| {
            let color = theme.palette.named(&format!("accent{}", at % 6 + 1));
            let color = color.unwrap_or(Color::BLACK);
            // A second round through the colours is darker.
            color.tinted(-0.35 * (at / 6) as f32).to_string()
        };
        let names = kept(dom, dom.child(one, "cat"));
        if names.len() > self.names.len() {
            let names = names.into_iter();
            self.names = names.map(Option::unwrap_or_default).collect();
        }
        let numbers = |name: &str| {
            let kept = kept(dom, dom.child(one, name)).into_iter();
            kept.map(|text| number(text.as_deref())).collect::<Vec<_>>()
        };
        let mut values = numbers("val");
        if form == Form::Points {
            values = numbers("yVal");
        }
        let code = dom.find(one, &["formatCode"]).last().copied();
        let code = code.map_or("General".into(), |code| dom.text(code));
        let labels = dom.child(one, "dLbls").or(dom.child(group, "dLbls"));
        let shown = ["showVal", "showPercent", "showCatName"];
        let shown = shown.map(|name| labels.is_some_and(|labels| is_on(dom, labels, name)));
        let marker = dom.path(one, &["marker", "symbol"]);
        let marker = marker.and_then(|marker| dom.attr(marker, "val"));
        let bare = dom.path(one, &["spPr", "ln", "noFill"]).is_some();
        let points: Vec<(usize, String)> = if form == Form::Parts {
            let own = |at: usize| {
                let mut own = dom.children_named(one, "dPt").into_iter();
                own.find(|&point| dom.value(point, &["idx"]) == Some(&at.to_string()[..]))
            };
            let color = |at: usize| paint(own(at)).unwrap_or_else(|| usual(at));
            (0..values.len()).map(|at| (at, color(at))).collect()
        } else {
            let own = dom.children_named(one, "dPt").into_iter();
            own.filter_map(|point| {
                let at = dom.value(point, &["idx"])?.parse().ok()?;
                Some((at, paint(Some(point))?))
            })
            .collect()
        };
        Series {
            form,
            heap: Heap::Beside,
            second: false,
            name: kept(dom, dom.child(one, "tx"))
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" "),
            color: paint(Some(one)).unwrap_or_else(|| usual(position)),
            points,
            across: numbers("xVal"),
            values,
            format: Format::new(&code, false),
            shown,
            marked: marker.map_or(is_on(dom, group, "marker"), |marker| marker != "none"),
            lined: !bare,
        }
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// About how wide a text is.
fn width(text: &str, size: f32) -> f32 {
    text.chars().count() as f32 * size * 0.52
}

fn short(text: &str, room: f32, size: f32) -> String {
    let most = (room / (size * 0.52)).max(1.0) as usize;
    if text.chars().count() <= most {
        return text.into();
    }
    let start: String = text.chars().take(most.saturating_sub(1)).collect();
    format!("{}…", start.trim_end())
}

/// A picture that is drawn step by step.
struct Canvas {
    svg: String,
    font: String,
}

impl Canvas {
    fn text(&mut self, [x, y]: [f32; 2], anchor: &str, size: f32, text: &str) {
        let _ = write!(
            self.svg,
            r#"<text x="{x:.1}" y="{y:.1}" text-anchor="{anchor}" font-size="{size:.1}">{}</text>"#,
            escape(text)
        );
    }

    fn turned(&mut self, [x, y]: [f32; 2], angle: i32, anchor: &str, size: f32, text: &str) {
        let _ = write!(
            self.svg,
            r#"<text transform="translate({x:.1} {y:.1}) rotate({angle})" text-anchor="{anchor}" font-size="{size:.1}">{}</text>"#,
            escape(text)
        );
    }

    fn line(&mut self, [x1, y1]: [f32; 2], [x2, y2]: [f32; 2], color: &str) {
        let _ = write!(
            self.svg,
            r#"<path d="M{x1:.1} {y1:.1}L{x2:.1} {y2:.1}" stroke="{color}" stroke-width="0.75"/>"#
        );
    }

    fn area(&mut self, [x, y]: [f32; 2], [w, h]: [f32; 2], color: &str) {
        let _ = write!(
            self.svg,
            r#"<rect x="{x:.1}" y="{y:.1}" width="{w:.1}" height="{h:.1}" fill="{color}"/>"#
        );
    }
}

/// A picture of a chart. Nothing if this kind is not known here.
pub fn draw(dom: &Dom, theme: &Theme, root: Node, [w, h]: [f32; 2]) -> Option<String> {
    let chart = Chart::read(dom, theme, root)?;
    let font = theme.fonts[1].as_deref().unwrap_or("Calibri");
    let font = escape(&font.replace('"', ""));
    let mut canvas = Canvas {
        svg: String::new(),
        font: format!("{font}, Carlito, Arial, sans-serif"),
    };
    let mut room = [6.0, 6.0, w - 6.0, h - 6.0];
    if !chart.title.is_empty() {
        let title = short(&chart.title, w - 12.0, chart.large);
        let place = [w / 2.0, room[1] + chart.large];
        canvas.text(place, "middle", chart.large, &title);
        room[1] += chart.large * 1.7;
    }
    legend(&mut canvas, &chart, &mut room);
    if chart.series.iter().any(|series| series.form == Form::Parts) {
        parts(&mut canvas, &chart, room);
    } else {
        plot(&mut canvas, &chart, room);
    }
    let Canvas { svg, font } = canvas;
    Some(format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w:.1} {h:.1}" width="{w:.1}pt" height="{h:.1}pt" font-family="{font}" fill="{INK}">{svg}</svg>"#
    ))
}

/// The names of the colours. They take their room from that of the chart.
fn legend(canvas: &mut Canvas, chart: &Chart, room: &mut [f32; 4]) {
    let Some(place) = &chart.legend else { return };
    let letters = chart.letters;
    let parts = chart
        .series
        .iter()
        .find(|series| series.form == Form::Parts);
    let entries: Vec<(&str, &str)> = match parts {
        Some(series) => {
            let points = series.points.iter();
            points
                .filter_map(|(at, color)| Some((&chart.names.get(*at)?[..], &color[..])))
                .collect()
        }
        None => {
            let series = chart.series.iter();
            series
                .map(|series| (&series.name[..], &series.color[..]))
                .collect()
        }
    };
    let entries: Vec<_> = entries
        .into_iter()
        .filter(|(name, _)| !name.is_empty())
        .collect();
    if entries.is_empty() {
        return;
    }
    let [left, top, right, bottom] = *room;
    let step = letters * 1.6;
    let mut entry = |x: f32, y: f32, name: &str, color: &str| {
        canvas.area([x, y - letters * 0.65], [letters * 0.65; 2], color);
        canvas.text([x + letters, y], "start", letters, name);
    };
    if matches!(&place[..], "r" | "l" | "tr") {
        let most = (right - left) * 0.35;
        let wide = entries.iter().map(|(name, _)| width(name, letters));
        let wide = (wide.fold(0.0, f32::max) + letters * 1.6).min(most);
        let x = if place == "l" {
            left
        } else {
            right - wide + 4.0
        };
        let shown = ((bottom - top) / step) as usize;
        let high = entries.len().min(shown) as f32 * step;
        let mut y = (top + bottom - high) / 2.0 + letters;
        for (name, color) in entries.iter().take(shown) {
            entry(x, y, &short(name, wide - letters * 1.3, letters), color);
            y += step;
        }
        room[if place == "l" { 0 } else { 2 }] += if place == "l" { wide } else { -wide };
        return;
    }
    /// How wide it is, and its names with their colours and places.
    type Row<'c> = (f32, Vec<(String, &'c str, f32)>);
    let mut rows: Vec<Row> = vec![(0.0, Vec::new())];
    for (name, color) in entries {
        let name = short(name, (right - left) * 0.6, letters);
        let wide = width(&name, letters) + letters * 2.2;
        if rows
            .last()
            .is_some_and(|(used, _)| used + wide > right - left && *used > 0.0)
        {
            rows.push((0.0, Vec::new()));
        }
        let (used, row) = rows.last_mut().expect("there is always one");
        row.push((name, color, *used));
        *used += wide;
    }
    let high = rows.len() as f32 * step;
    let start = if place == "t" { top } else { bottom - high };
    for (index, (used, row)) in rows.iter().enumerate() {
        let x = (left + right - used) / 2.0;
        let y = start + index as f32 * step + letters;
        for (name, color, at) in row {
            entry(x + at, y, name, color);
        }
    }
    if place == "t" {
        room[1] += high + 4.0;
    } else {
        room[3] -= high + 4.0;
    }
}

/// Pies and rings.
fn parts(canvas: &mut Canvas, chart: &Chart, [left, top, right, bottom]: [f32; 4]) {
    let letters = chart.letters;
    let rings: Vec<&Series> = chart
        .series
        .iter()
        .filter(|series| series.form == Form::Parts)
        .collect();
    // Only a ring can stand around another one.
    let rings = if chart.hole > 0.0 {
        &rings[..]
    } else {
        &rings[..1]
    };
    let [x, y] = [(left + right) / 2.0, (top + bottom) / 2.0];
    let whole = ((right - left).min(bottom - top) / 2.0 - 4.0).max(4.0);
    let deep = whole * (1.0 - chart.hole) / rings.len() as f32;
    for (index, series) in rings.iter().enumerate() {
        let inner = whole * chart.hole + deep * index as f32;
        let outer = inner + deep;
        let sum: f64 = series
            .values
            .iter()
            .flatten()
            .map(|value| value.abs())
            .sum();
        if sum == 0.0 {
            continue;
        }
        let mut from = -PI / 2.0;
        for (at, color) in &series.points {
            let Some(value) = series.values[*at].filter(|value| *value != 0.0) else {
                continue;
            };
            let share = (value.abs() / sum) as f32;
            // A whole circle has no beginning and no end.
            let to = from + (share * 2.0 * PI).min(2.0 * PI - 0.001);
            let point = |angle: f32, far: f32| [x + far * angle.cos(), y + far * angle.sin()];
            let large = u8::from(share > 0.5);
            let [a, b, c, d] = [
                point(from, outer),
                point(to, outer),
                point(to, inner),
                point(from, inner),
            ];
            let _ = write!(
                canvas.svg,
                r##"<path d="M{:.1} {:.1}A{outer:.1} {outer:.1} 0 {large} 1 {:.1} {:.1}L{:.1} {:.1}A{inner:.1} {inner:.1} 0 {large} 0 {:.1} {:.1}Z" fill="{color}" stroke="#FFFFFF" stroke-width="1"/>"##,
                a[0], a[1], b[0], b[1], c[0], c[1], d[0], d[1]
            );
            let [values, shares, names] = series.shown;
            let mut label = Vec::new();
            label.extend(names.then(|| chart.names.get(*at).cloned().unwrap_or_default()));
            label.extend(values.then(|| series.format.show(value)));
            label.extend(shares.then(|| format!("{:.0}%", share * 100.0)));
            if share > 0.03 && !label.is_empty() {
                let far = if chart.hole > 0.0 {
                    (inner + outer) / 2.0
                } else {
                    outer * 0.7
                };
                let [x, y] = point((from + to) / 2.0, far);
                canvas.text(
                    [x, y + letters * 0.35],
                    "middle",
                    letters,
                    &label.join("; "),
                );
            }
            from += share * 2.0 * PI;
        }
    }
}

/// The values at an axis: the first one, the last one, and how far they are from each other.
fn scale([low, high]: [f64; 2], ends: [Option<f64>; 2], most: usize) -> [f64; 3] {
    let low = ends[0].unwrap_or(low.min(0.0));
    let high = ends[1].unwrap_or(high.max(0.0));
    let high = if high > low { high } else { low + 1.0 };
    let rough = (high - low) / most.max(1) as f64;
    let ten = 10_f64.powf(rough.log10().floor());
    let steps = [1.0, 2.0, 5.0, 10.0].map(|step| step * ten);
    let step = steps.into_iter().find(|step| *step >= rough * 0.999);
    let step = step.unwrap_or(ten * 10.0);
    [
        ends[0].unwrap_or((low / step).floor() * step),
        ends[1].unwrap_or((high / step).ceil() * step),
        step,
    ]
}

/// The room between two axes, and what stands where in it.
struct Plot<'c> {
    chart: &'c Chart,
    /// Left, top, right and bottom.
    room: [f32; 4],
    scales: [[f64; 3]; 2],
    /// How many names there are, and how much room each of them has.
    count: usize,
    slot: f32,
}

impl Plot<'_> {
    /// The place of a value on an axis.
    fn across(&self, axis: usize, value: f64) -> f32 {
        let [left, top, right, bottom] = self.room;
        let [low, high, _] = self.scales[axis];
        let share = ((value - low) / (high - low)).clamp(0.0, 1.0) as f32;
        if self.chart.lying {
            left + share * (right - left)
        } else {
            bottom - share * (bottom - top)
        }
    }

    /// Where the room of a name begins.
    fn start(&self, at: usize) -> f32 {
        // Horizontal bars begin at the bottom.
        let back = self.chart.lying != self.chart.turned;
        let at = if back { self.count - 1 - at } else { at };
        at as f32 * self.slot + self.room[usize::from(self.chart.lying)]
    }

    fn marks(&self, axis: usize) -> Vec<f64> {
        let [low, high, step] = self.scales[axis];
        let count = ((high - low) / step + 0.001) as usize;
        (0..=count.min(20))
            .map(|at| low + step * at as f64)
            .collect()
    }

    fn written(&self, axis: usize, value: f64) -> String {
        let mut series = self.chart.series.iter();
        if series.clone().any(|series| series.heap == Heap::Whole) {
            return format!("{:.0}%", value * 100.0);
        }
        let own = series.find(|series| usize::from(series.second) == axis);
        own.map_or(String::new(), |series| series.format.show(value))
    }

    /// The width of the largest text at an axis.
    fn widest(&self, axis: usize) -> f32 {
        let texts = self.marks(axis).into_iter();
        let texts = texts.map(|value| width(&self.written(axis, value), self.chart.letters));
        texts.fold(0.0, f32::max)
    }

    fn name(&self, at: usize) -> &str {
        self.chart.names.get(at).map_or("", String::as_str)
    }

    /// Both axes with what is written at them.
    fn axes(&mut self, canvas: &mut Canvas, free: bool) {
        let chart = self.chart;
        let wide = self.room[2] - self.room[0];
        let names = (0..self.count).map(|at| width(self.name(at), self.chart.letters));
        let longest = names.fold(0.0, f32::max);
        let has_second = chart.series.iter().any(|series| series.second) && !chart.lying;
        let mut slanted = false;
        if chart.lying {
            self.room[0] += longest.min(wide * 0.35) + 6.0;
            self.room[2] -= 8.0;
            self.room[3] -= self.chart.letters * 1.6;
        } else {
            self.room[0] += self.widest(0) + 6.0;
            if has_second {
                self.room[2] -= self.widest(1) + 6.0;
            }
            slanted = !free && longest > (self.room[2] - self.room[0]) / self.count as f32;
            let high = self.room[3] - self.room[1];
            self.room[1] += self.chart.letters * 0.5;
            self.room[3] -= if slanted {
                (longest * 0.72).min(high * 0.35) + self.chart.letters
            } else {
                self.chart.letters * 1.8
            };
        }
        let [left, top, right, bottom] = self.room;
        let long = if chart.lying {
            bottom - top
        } else {
            right - left
        };
        self.slot = long / self.count as f32;
        for value in self.marks(0) {
            let at = self.across(0, value);
            let text = self.written(0, value);
            if chart.lying {
                if chart.grid {
                    canvas.line([at, top], [at, bottom], GRID);
                }
                canvas.text(
                    [at, bottom + self.chart.letters * 1.3],
                    "middle",
                    self.chart.letters,
                    &text,
                );
            } else {
                if chart.grid {
                    canvas.line([left, at], [right, at], GRID);
                }
                canvas.text(
                    [left - 4.0, at + self.chart.letters * 0.35],
                    "end",
                    self.chart.letters,
                    &text,
                );
            }
        }
        if has_second {
            for value in self.marks(1) {
                let place = [
                    right + 4.0,
                    self.across(1, value) + self.chart.letters * 0.35,
                ];
                canvas.text(place, "start", self.chart.letters, &self.written(1, value));
            }
        }
        let base = self.across(0, 0.0);
        let [from, to] = if chart.lying {
            [[base, top], [base, bottom]]
        } else {
            [[left, base], [right, base]]
        };
        canvas.line(from, to, "#BFBFBF");
        if free {
            return;
        }
        // Not every name is written when they would stand on top of each other.
        let every = if chart.lying || slanted {
            (self.chart.letters * 1.2 / self.slot).ceil().max(1.0) as usize
        } else {
            1
        };
        for at in (0..self.count).step_by(every) {
            let middle = self.start(at) + self.slot / 2.0;
            let name = self.name(at);
            if chart.lying {
                let name = short(name, wide * 0.35, self.chart.letters);
                canvas.text(
                    [left - 4.0, middle + self.chart.letters * 0.35],
                    "end",
                    self.chart.letters,
                    &name,
                );
            } else if slanted {
                let name = short(name, (bottom - top) * 0.5, self.chart.letters);
                canvas.turned(
                    [middle + 2.0, bottom + self.chart.letters],
                    -45,
                    "end",
                    self.chart.letters,
                    &name,
                );
            } else {
                canvas.text(
                    [middle, bottom + self.chart.letters * 1.4],
                    "middle",
                    self.chart.letters,
                    name,
                );
            }
        }
    }

    /// The bars, the line or the area of a series. `places` are where its values begin and end, `lane` is which of
    /// the bars that stand beside each other it is, and how many there are.
    fn series(
        &self,
        canvas: &mut Canvas,
        series: &Series,
        places: &[[f64; 2]],
        lane: [usize; 2],
        labels: &mut Vec<([f32; 2], &'static str, String)>,
    ) {
        let lying = self.chart.lying;
        let axis = usize::from(series.second);
        let thick = self.slot / (lane[1] as f32 + self.chart.gap);
        let back = lying != self.chart.turned;
        let lane = if lying && back {
            lane[1] - 1 - lane[0]
        } else {
            lane[0]
        };
        let mut drawn: Vec<[f32; 3]> = Vec::new();
        for (at, value) in series.values.iter().enumerate() {
            let Some(value) = value else { continue };
            let [from, to] = places[at].map(|value| self.across(axis, value));
            let mut middle = self.start(at) + self.slot / 2.0;
            if series.form == Form::Bars {
                let side = self.start(at) + thick * (self.chart.gap / 2.0 + lane as f32);
                middle = side + thick / 2.0;
                let own = series.points.iter().find(|(point, _)| *point == at);
                let color = own.map_or(&series.color, |(_, color)| color);
                let (low, long) = (from.min(to), (to - from).abs());
                if lying {
                    canvas.area([low, side], [long, thick * 0.94], color);
                } else {
                    canvas.area([side, low], [thick * 0.94, long], color);
                }
            }
            drawn.push([middle, from, to]);
            if series.shown[0] {
                let inside = series.heap != Heap::Beside;
                let center = (from + to) / 2.0;
                let down = self.chart.letters * 0.35;
                let (place, anchor) = match (lying, inside) {
                    (true, true) => ([center, middle + down], "middle"),
                    (true, false) => ([to + 3.0, middle + down], "start"),
                    (false, true) => ([middle, center + down], "middle"),
                    (false, false) => ([middle, to - 3.0], "middle"),
                };
                labels.push((place, anchor, series.format.show(*value)));
            }
        }
        if series.form == Form::Bars || drawn.is_empty() {
            return;
        }
        let mut points: Vec<[f32; 2]> = drawn.iter().map(|[at, _, to]| [*at, *to]).collect();
        if series.form == Form::Areas {
            points.extend(drawn.iter().rev().map(|[at, from, _]| [*at, *from]));
            let _ = write!(
                canvas.svg,
                r#"<path d="{}Z" fill="{}"/>"#,
                path(&points),
                series.color
            );
            return;
        }
        canvas.curve(series, &points);
    }

    /// Points with places on both axes.
    fn points(&self, canvas: &mut Canvas, series: &Series, across: [f64; 3]) {
        let [left, _, right, _] = self.room;
        let [low, high, _] = across;
        let places = series.values.iter().enumerate().filter_map(|(at, value)| {
            let x = series
                .across
                .get(at)
                .copied()
                .flatten()
                .unwrap_or((at + 1) as f64);
            let share = ((x - low) / (high - low)).clamp(0.0, 1.0) as f32;
            Some([left + share * (right - left), self.across(0, (*value)?)])
        });
        canvas.curve(series, &places.collect::<Vec<_>>());
    }
}

fn path(points: &[[f32; 2]]) -> String {
    let steps = points.iter().enumerate().map(|(index, [x, y])| {
        let step = if index == 0 { 'M' } else { 'L' };
        format!("{step}{x:.1} {y:.1}")
    });
    steps.collect()
}

impl Canvas {
    /// A line with its points.
    fn curve(&mut self, series: &Series, points: &[[f32; 2]]) {
        if series.lined {
            let _ = write!(
                self.svg,
                r#"<path d="{}" fill="none" stroke="{}" stroke-width="2" stroke-linejoin="round"/>"#,
                path(points),
                series.color
            );
        }
        if series.marked || !series.lined {
            for [x, y] in points {
                let _ = write!(
                    self.svg,
                    r#"<circle cx="{x:.1}" cy="{y:.1}" r="2.6" fill="{}"/>"#,
                    series.color
                );
            }
        }
    }
}

/// Where the values of each series begin and end, and how far each of the two axes has to reach.
fn stacked(chart: &Chart, count: usize) -> (Vec<Vec<[f64; 2]>>, [[f64; 2]; 2]) {
    let mut reach = [[0.0_f64; 2]; 2];
    // What stands above and below the middle so far.
    let mut heaps = [vec![[0.0; 2]; count], vec![[0.0; 2]; count]];
    let places = chart.series.iter().map(|series| {
        let axis = usize::from(series.second);
        let total = |at: usize| {
            let mut all = 0.0;
            for other in chart
                .series
                .iter()
                .filter(|other| other.second == series.second)
            {
                all += other.values.get(at).copied().flatten().unwrap_or(0.0).abs();
            }
            f64::max(all, f64::MIN_POSITIVE)
        };
        let place = |(at, value): (usize, &Option<f64>)| {
            let value = value.unwrap_or(0.0);
            let place = if series.heap == Heap::Beside {
                [0.0, value]
            } else {
                let whole = series.heap == Heap::Whole;
                let heap = &mut heaps[axis][at][usize::from(value < 0.0)];
                let from = *heap;
                *heap += if whole { value / total(at) } else { value };
                [from, *heap]
            };
            reach[axis][0] = reach[axis][0].min(place[1]);
            reach[axis][1] = reach[axis][1].max(place[1]);
            place
        };
        series.values.iter().enumerate().map(place).collect()
    });
    (places.collect(), reach)
}

/// Bars, lines, areas and points between two axes.
fn plot(canvas: &mut Canvas, chart: &Chart, mut room: [f32; 4]) {
    let letters = chart.letters;
    let free = chart
        .series
        .iter()
        .any(|series| series.form == Form::Points);
    let count = chart.series.iter().map(|series| series.values.len()).max();
    let count = count.unwrap_or(0).max(chart.names.len()).max(1);
    let [below, beside] = if chart.lying { [1, 0] } else { [0, 1] };
    if !chart.axes[below].is_empty() {
        let place = [(room[0] + room[2]) / 2.0, room[3] - 2.0];
        canvas.text(place, "middle", letters, &chart.axes[below]);
        room[3] -= letters * 1.5;
    }
    if !chart.axes[beside].is_empty() {
        let place = [room[0] + letters, (room[1] + room[3]) / 2.0];
        canvas.turned(place, -90, "middle", letters, &chart.axes[beside]);
        room[0] += letters * 1.5;
    }
    let (places, reach) = stacked(chart, count);
    let most = if chart.lying {
        (room[2] - room[0]) / (letters * 5.0)
    } else {
        (room[3] - room[1]) / (letters * 2.9)
    };
    let most = most.clamp(2.0, 10.0) as usize;
    let mut plot = Plot {
        chart,
        room,
        scales: [0, 1].map(|axis| scale(reach[axis], chart.ends[axis], most)),
        count,
        slot: 0.0,
    };
    plot.axes(canvas, free);
    if free {
        let all = chart
            .series
            .iter()
            .flat_map(|series| series.across.iter().flatten());
        let all = all.fold([0.0_f64; 2], |[low, high], x| [low.min(*x), high.max(*x)]);
        let across = scale(all, [None; 2], 8);
        let [left, _, right, bottom] = plot.room;
        let [low, high, step] = across;
        for at in 0..=(((high - low) / step + 0.001) as usize).min(20) {
            let value = low + step * at as f64;
            let share = ((value - low) / (high - low)) as f32;
            let place = [left + share * (right - left), bottom + letters * 1.4];
            canvas.text(place, "middle", letters, &Format::General.show(value));
        }
        for series in &chart.series {
            plot.points(canvas, series, across);
        }
        return;
    }
    let bars: Vec<usize> = (0..chart.series.len())
        .filter(|&index| chart.series[index].form == Form::Bars)
        .collect();
    let beside = bars
        .iter()
        .any(|&index| chart.series[index].heap == Heap::Beside);
    let lanes = if beside { bars.len() } else { 1 };
    let mut order: Vec<usize> = (0..chart.series.len()).collect();
    // Lines stand on top of bars, and bars on top of areas.
    order.sort_by_key(|&index| match chart.series[index].form {
        Form::Areas => 0,
        Form::Bars => 1,
        _ => 2,
    });
    let mut labels = Vec::new();
    for index in order {
        let lane = bars.iter().position(|&bar| bar == index && beside);
        let lane = [lane.unwrap_or(0), lanes.max(1)];
        plot.series(
            canvas,
            &chart.series[index],
            &places[index],
            lane,
            &mut labels,
        );
    }
    for (place, anchor, text) in labels {
        canvas.text(place, anchor, letters, &text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(name: &str, values: &[&str]) -> String {
        let points = values.iter().enumerate();
        let points =
            points.map(|(at, value)| format!(r#"<c:pt idx="{at}"><c:v>{value}</c:v></c:pt>"#));
        let count = values.len();
        format!(
            r#"<c:{name}><c:numRef><c:numCache><c:formatCode>General</c:formatCode><c:ptCount val="{count}"/>{}</c:numCache></c:numRef></c:{name}>"#,
            points.collect::<String>()
        )
    }

    fn drawn(plot: &str) -> Option<String> {
        let mut dom = Dom::default();
        let xml = format!(
            r#"<c:chartSpace><c:chart><c:title><c:tx><c:rich><a:p><a:r><a:t>Lỗi &amp; mức độ</a:t></a:r></a:p></c:rich></c:tx></c:title><c:plotArea>{plot}<c:catAx><c:axId val="1"/></c:catAx><c:valAx><c:axId val="2"/><c:majorGridlines/></c:valAx></c:plotArea><c:legend><c:legendPos val="b"/></c:legend></c:chart></c:chartSpace>"#
        );
        let root = dom.parse(&xml).unwrap();
        draw(&dom, &Theme::default(), root, [320.0, 200.0])
    }

    #[test]
    fn bars_are_drawn_from_the_values_in_the_file() {
        let series = |name: &str, numbers: &[&str]| {
            format!(
                "<c:ser>{}{}{}</c:ser>",
                values("tx", &[name]),
                values("cat", &["Nặng", "Nhẹ"]),
                values("val", numbers)
            )
        };
        let bars = format!(
            r#"<c:barChart><c:barDir val="col"/><c:grouping val="clustered"/>{}{}<c:dLbls><c:showVal val="1"/></c:dLbls><c:axId val="1"/><c:axId val="2"/></c:barChart>"#,
            series("Mới", &["4", "12"]),
            series("Đã sửa", &["3", "9"])
        );
        let svg = drawn(&bars).unwrap();
        for text in ["Lỗi &amp; mức độ", ">Nặng<", ">Đã sửa<", ">12<", ">15<"] {
            assert!(svg.contains(text), "{text}: {svg}");
        }
        // The letters have the usual size, and those of the title are larger.
        assert!(svg.contains(r#"font-size="9.0""#) && svg.contains(r#"font-size="12.6""#));
        let large = bars.replace(
            "<c:axId val=\"1\"/>",
            "<c:gapWidth val=\"50\"/><c:axId val=\"1\"/>",
        );
        assert_ne!(drawn(&large).unwrap(), svg);
        // Four bars, and the two colours of the legend.
        assert_eq!(svg.matches("<rect").count(), 6);
        assert!(svg.contains("#4472C4") && svg.contains("#ED7D31"));
    }

    #[test]
    fn parts_of_a_whole_make_a_circle() {
        let pie = format!(
            r#"<c:pieChart><c:ser>{}{}<c:dPt><c:idx val="1"/><c:spPr><a:solidFill><a:srgbClr val="FF0000"/></a:solidFill></c:spPr></c:dPt><c:dLbls><c:showPercent val="1"/></c:dLbls></c:ser></c:pieChart>"#,
            values("cat", &["Đạt", "Không đạt"]),
            values("val", &["75", "25"])
        );
        let svg = drawn(&pie).unwrap();
        assert!(svg.contains(">75%<") && svg.contains(">25%<"));
        assert!(svg.contains(r##"fill="#FF0000""##));
        assert_eq!(svg.matches("<path").count(), 2);
    }

    #[test]
    fn nothing_is_drawn_without_values_or_for_unknown_kinds() {
        assert_eq!(drawn("<c:barChart><c:ser/></c:barChart>"), None);
        assert_eq!(drawn("<c:stockChart/>"), None);
    }

    #[test]
    fn axes_have_round_steps() {
        assert_eq!(scale([0.0, 12.0], [None; 2], 5), [0.0, 15.0, 5.0]);
        assert_eq!(scale([-3.0, 87.0], [None; 2], 5), [-20.0, 100.0, 20.0]);
        assert_eq!(scale([0.0, 0.0], [None, Some(4.0)], 4), [0.0, 4.0, 1.0]);
    }
}
