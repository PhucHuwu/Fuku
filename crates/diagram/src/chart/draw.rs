//! Where the parts of a chart stand.

use std::f32::consts::{FRAC_PI_2, TAU};

use super::{Chart, Form, show};
use crate::{
    Picture,
    canvas::{Canvas, INK, LINE, Point},
    lines::{Label, SMALL, STEP, same},
    palette::{self, QUIET, SERIES, ink_on},
    text::Font,
};

/// As wide as the text of a page.
const WIDE: f32 = 600.0;
const HIGH: f32 = 200.0;
const MARGIN: f32 = 14.0;
/// Between marks that would touch.
const GAP: f32 = 2.0;
/// Of the end of a bar.
const ROUND: f32 = 4.0;
const GRID: &str = "#e4e7ec";
const BASE: &str = "#98a2b3";
const BOLD: Font = Font::new(12.0, true);
const SWATCH: f32 = 10.0;

/// What is drawn below the names of the series.
struct Plot {
    canvas: Canvas,
    width: f32,
    height: f32,
    /// Whether it says itself which series is which.
    named: bool,
}

/// From where to where figures go.
struct Axis {
    low: f64,
    high: f64,
    step: f64,
}

impl Axis {
    /// Without marks, for figures that are all written down.
    fn exact(low: f64, high: f64) -> Self {
        let high = if high > low { high } else { low + 1.0 };
        let step = high - low;
        Self { low, high, step }
    }

    /// With round marks, five spaces between them at most.
    fn round(low: f64, high: f64, whole: bool) -> Self {
        let Self { low, high, .. } = Self::exact(low, high);
        let least = (high - low) / 5.0;
        let size = 10_f64.powf(least.log10().floor());
        let steps = [1.0, 2.0, 2.5, 5.0, 10.0, 20.0, 50.0, 100.0].map(|step| step * size);
        let fits = |step: &f64| *step >= least * 0.999 && !(whole && step.fract() > 1e-9);
        let step = steps.into_iter().find(fits).unwrap_or(least);
        Self {
            low: (low / step).floor() * step,
            high: (high / step - 1e-9).ceil() * step,
            step,
        }
    }

    fn share(&self, value: f64) -> f32 {
        ((value - self.low) / (self.high - self.low)) as f32
    }

    fn marks(&self) -> Vec<f64> {
        let count = ((self.high - self.low) / self.step).round() as usize;
        (0..=count)
            .map(|index| self.low + index as f64 * self.step)
            .collect()
    }
}

/// Shares of a hundred that add up to a hundred.
fn percents(values: &[f64]) -> Vec<u32> {
    let sum: f64 = values.iter().sum();
    let exact: Vec<f64> = values.iter().map(|value| value / sum * 100.0).collect();
    let mut shares: Vec<u32> = exact.iter().map(|share| share.floor() as u32).collect();
    let mut order: Vec<usize> = (0..values.len()).collect();
    order.sort_by(|one, other| exact[*other].fract().total_cmp(&exact[*one].fract()));
    let missing = 100_u32.saturating_sub(shares.iter().sum());
    for index in order.into_iter().take(missing as usize) {
        shares[index] += 1;
    }
    shares
}

fn widest(labels: impl IntoIterator<Item = f32>) -> f32 {
    labels.into_iter().fold(0.0, f32::max)
}

/// Every how many names one can be written, so that they do not touch.
fn every(names: &[Label], band: f32) -> usize {
    let wide = widest(names.iter().map(|name| name.size.0)) + 8.0;
    ((wide / band).ceil() as usize).max(1)
}

impl Chart {
    fn series(&self) -> usize {
        self.groups.len().max(1)
    }

    /// The smallest and the largest figure that has to have a place, always with zero.
    fn reach(&self) -> (f64, f64) {
        let sums = |row: &super::Row| row.values.iter().flatten().sum::<f64>();
        let values: Vec<f64> = if self.stacked {
            self.rows.iter().map(sums).collect()
        } else {
            self.values().collect()
        };
        let all = values
            .into_iter()
            .chain(self.limits.iter().map(|one| one.0));
        all.fold((0.0, 0.0), |(low, high), value| {
            (f64::min(low, value), f64::max(high, value))
        })
    }

    fn whole(&self) -> bool {
        self.values().all(|value| value.fract() == 0.0)
    }

    /// Of the series, or of the rows when they are one series.
    fn colours(&self) -> Vec<&'static str> {
        let bright = self.bright.as_ref().map(|name| same(name));
        let names: Vec<&String> = if self.groups.is_empty() {
            self.rows.iter().map(|row| &row.name).collect()
        } else {
            self.groups.iter().collect()
        };
        let is = |name: &&String| bright.as_ref() == Some(&same(name));
        if names.iter().any(is) {
            let mut quiet = [QUIET, "#8f99aa", "#dce0e7"].into_iter().cycle();
            let single = self.groups.is_empty();
            let color = |name: &&String| match is(name) {
                true => SERIES[0],
                false if single => QUIET,
                false => quiet.next().unwrap_or(QUIET),
            };
            return names.iter().map(color).collect();
        }
        if self.groups.is_empty() {
            return vec![SERIES[0]; names.len()];
        }
        palette::colours(&self.groups)
    }

    fn color(&self, colours: &[&'static str], row: usize, series: usize) -> &'static str {
        colours[if self.groups.is_empty() { row } else { series }]
    }

    fn names(&self, room: f32) -> Vec<Label> {
        let names = self.rows.iter();
        names
            .map(|row| Label::new(SMALL, &row.name, room))
            .collect()
    }

    /// Whether the names can stand below columns.
    pub(super) fn columns_fit(&self) -> bool {
        let band = (WIDE - 40.0) / self.rows.len() as f32;
        let names = self.names((band - 8.0).clamp(20.0, 104.0));
        self.periods()
            || names
                .iter()
                .all(|name| name.size.0 <= band - 6.0 && name.lines.len() <= 3)
    }

    pub(super) fn picture(&self) -> Picture {
        let plot = match self.form {
            Form::Columns if self.columns_fit() => self.columns(),
            Form::Columns | Form::Bars => self.bars(),
            Form::Lines => self.curves(),
            Form::Share => self.share(),
            Form::Ring => self.ring(),
        };
        let mut canvas = Canvas::default();
        let (width, top) = self.head(&mut canvas, plot.width.max(240.0), plot.named);
        let left = MARGIN + (width - plot.width) / 2.0;
        canvas.place(plot.canvas, (left, MARGIN + top));
        canvas.finish(width + 2.0 * MARGIN, top + plot.height + 2.0 * MARGIN)
    }

    /// Which series is which, and what the figures count. Returns the room that this takes.
    fn head(&self, canvas: &mut Canvas, width: f32, named: bool) -> (f32, f32) {
        // In the middle of a ring there is room for it.
        let unit = if self.unit.is_empty() || self.percent() || self.form == Form::Ring {
            String::new()
        } else {
            format!("Đơn vị: {}", self.unit)
        };
        let counted = SMALL.width(&unit);
        let names: &[String] = if named { &[] } else { &self.groups };
        let colours = self.colours();
        let one = |name: &String| SWATCH + 6.0 + SMALL.width(name) + 18.0;
        let width = width.max(widest(names.iter().map(one)));
        let (mut x, mut y) = (0.0, 0.0);
        for (index, name) in names.iter().enumerate() {
            if x > 0.0 && x + one(name) - 18.0 > width {
                (x, y) = (0.0, y + STEP + 2.0);
            }
            let middle = MARGIN + y + STEP / 2.0;
            let at = MARGIN + x;
            if self.form == Form::Lines {
                let line = [(at - 1.0, middle), (at + SWATCH + 1.0, middle)];
                canvas.trace(&line, colours[index], 2.5);
            } else {
                let corner = (at, middle - SWATCH / 2.0);
                canvas.bar(corner, (SWATCH, SWATCH), [2.0; 4], colours[index]);
            }
            canvas.write(SMALL, name, (at + SWATCH + 6.0, middle), INK);
            x += one(name);
        }
        if !unit.is_empty() {
            if x > 0.0 && x + counted > width {
                y += STEP + 2.0;
            }
            // At the left when nothing else stands there.
            let at = if x > 0.0 { width - counted } else { 0.0 };
            let place = (MARGIN + at.max(0.0), MARGIN + y + STEP / 2.0);
            canvas.write(SMALL, &unit, place, LINE);
        }
        let used = x > 0.0 || !unit.is_empty();
        let top = if used { y + STEP + 10.0 } else { 0.0 };
        (width.max(counted), top)
    }

    fn columns(&self) -> Plot {
        let count = self.rows.len();
        let series = self.series();
        let side = if self.stacked { 1 } else { series };
        let thick = [24.0, 20.0, 16.0, 14.0, 11.0][side.min(5) - 1];
        let group = side as f32 * (thick + GAP) - GAP;
        let beside = self.limits.iter().map(|(value, name)| {
            let name = Label::new(SMALL, name, 90.0);
            name.size.0.max(SMALL.width(&self.told(*value))) + 10.0
        });
        let beside = widest(beside);
        let (low, high) = self.reach();
        let exact = Axis::exact(low, high);
        let long = widest(self.values().map(|value| SMALL.width(&self.told(value))));
        // The most that a row can take, and what it needs.
        let most = (WIDE - 40.0 - beside) / count as f32;
        let names = self.names((most - 8.0).clamp(20.0, 104.0));
        let needed = widest(names.iter().map(|name| name.size.0)) + 14.0;
        let needed = needed.max(group + 20.0);
        let needed = needed.max(if side == 1 { long + 8.0 } else { 0.0 });
        let band = needed.min(most).max((300.0 / count as f32).min(96.0));
        let told = if self.stacked {
            let mut parts = self.values().filter(|value| *value > 0.0);
            parts.all(|value| {
                let size = exact.share(value) * HIGH;
                size >= 14.0 && BOLD.width(&self.told(value)) + 2.0 <= thick
            })
        } else if side == 1 {
            long + 4.0 <= band
        } else {
            long <= thick + GAP
        };
        let axis = if told {
            exact
        } else {
            let axis = Axis::round(low, high, self.whole());
            // Nothing is more than everything.
            let full = self.percent() && high <= 100.0 && axis.high > 100.0;
            Axis {
                high: if full { 100.0 } else { axis.high },
                ..axis
            }
        };
        let left = if told {
            0.0
        } else {
            let marks = axis.marks().into_iter();
            widest(marks.map(|mark| SMALL.width(&self.told(mark)))) + 8.0
        };
        let width = band * count as f32;
        let above = 16.0;
        let y = |value: f64| above + HIGH * (1.0 - axis.share(value));
        let mut canvas = Canvas::default();
        if !told {
            for mark in axis.marks() {
                canvas.trace(&[(left, y(mark)), (left + width, y(mark))], GRID, 1.0);
                canvas.write_to(SMALL, &self.told(mark), (left - 8.0, y(mark)), LINE);
            }
        }
        let colours = self.colours();
        let mut figures: Vec<(String, Point)> = Vec::new();
        for (at, row) in self.rows.iter().enumerate() {
            let middle = left + band * (at as f32 + 0.5);
            let mut from = middle - group / 2.0;
            let mut sum = 0.0;
            let last = row
                .values
                .iter()
                .rposition(|value| value.unwrap_or(0.0) > 0.0);
            for (index, value) in row.values.iter().enumerate() {
                let color = self.color(&colours, at, index);
                let Some(value) = *value else {
                    from += if self.stacked { 0.0 } else { thick + GAP };
                    continue;
                };
                let text = self.told(value);
                if self.stacked {
                    if value > 0.0 {
                        let (bottom, top) = (y(sum), y(sum + value));
                        let gap = if sum > 0.0 { GAP } else { 0.0 };
                        let size = (bottom - top - gap).max(1.0);
                        let round = if last == Some(index) { ROUND } else { 0.0 };
                        canvas.bar((from, top), (thick, size), [round, 0.0, 0.0, 0.0], color);
                        if size >= 13.0 && BOLD.width(&text) + 2.0 <= thick {
                            let place = (middle, top + size / 2.0);
                            canvas.text(BOLD, &text, place, ink_on(color));
                        }
                        sum += value;
                    }
                    continue;
                }
                let (top, bottom) = (y(value.max(0.0)), y(value.min(0.0)));
                let size = (bottom - top).max(if value == 0.0 { 0.0 } else { 1.0 });
                let round = if value < 0.0 {
                    [0.0, 0.0, ROUND, 0.0]
                } else {
                    [ROUND, 0.0, 0.0, 0.0]
                };
                canvas.bar((from, top), (thick, size), round, color);
                if told {
                    let place = if value < 0.0 { bottom + 9.0 } else { top - 9.0 };
                    figures.push((text, (from + thick / 2.0, place)));
                }
                from += thick + GAP;
            }
            if self.stacked
                && row
                    .values
                    .iter()
                    .flatten()
                    .filter(|value| **value > 0.0)
                    .count()
                    > 1
            {
                figures.push((self.told(sum), (middle, y(sum) - 9.0)));
            }
        }
        let zero = y(0.0);
        canvas.trace(&[(left, zero), (left + width, zero)], BASE, 1.0);
        for (value, name) in &self.limits {
            canvas.limit((left, y(*value)), (left + width, y(*value)));
            let lines = Label::new(SMALL, name, 90.0).lines;
            let count = lines.len() as f32 + 1.0;
            let first = y(*value) - (count - 1.0) * STEP / 2.0;
            let told = self.told(*value);
            for (index, line) in lines.iter().chain([&told]).enumerate() {
                let place = (left + width + 10.0, first + index as f32 * STEP);
                canvas.write(SMALL, line, place, LINE);
            }
        }
        for (text, place) in figures {
            // A line would go right through it.
            let marks = if told { Vec::new() } else { axis.marks() };
            let mut lines = marks.into_iter().chain(self.limits.iter().map(|one| one.0));
            if lines.any(|line| (y(line) - place.1).abs() < 8.0) {
                canvas.blank(place, SMALL.width(&text) + 4.0, 12.0);
            }
            canvas.text(SMALL, &text, place, INK);
        }
        let bottom = above + HIGH + if low < 0.0 { 16.0 } else { 0.0 };
        let every = every(&names, band);
        for (index, name) in names.iter().enumerate().step_by(every) {
            let middle = left + band * (index as f32 + 0.5);
            name.draw(
                &mut canvas,
                SMALL,
                (middle, bottom + 6.0 + name.size.1 / 2.0),
            );
        }
        Plot {
            canvas,
            width: left + width + beside,
            height: bottom + 6.0 + widest(names.iter().map(|name| name.size.1)),
            named: false,
        }
    }

    fn bars(&self) -> Plot {
        let series = self.series();
        let side = if self.stacked { 1 } else { series };
        let thick = [16.0, 13.0, 12.0, 11.0][side.min(4) - 1];
        let group = side as f32 * (thick + GAP) - GAP;
        let names = self.names(190.0);
        let left = widest(names.iter().map(|name| name.size.0)) + 10.0;
        let sums: Vec<f64> = self
            .rows
            .iter()
            .map(|row| row.values.iter().flatten().sum())
            .collect();
        // The same sum everywhere says nothing.
        let summed = self.stacked && sums.iter().any(|sum| (sum - sums[0]).abs() > 0.01);
        let beside = if self.stacked {
            if summed {
                widest(sums.iter().map(|sum| BOLD.width(&self.told(*sum)))) + 8.0
            } else {
                0.0
            }
        } else {
            widest(self.values().map(|value| SMALL.width(&self.told(value)))) + 8.0
        };
        let (low, high) = self.reach();
        let before = if low < 0.0 { beside } else { 0.0 };
        let width = WIDE - left - beside - before;
        let exact = Axis::exact(low, high);
        let fits = |value: f64, axis: &Axis| {
            let size = axis.share(value) * width - GAP;
            BOLD.width(&self.told(value)) + 4.0 <= size
        };
        let mut parts = self.values().filter(|value| *value > 0.0);
        let told = !self.stacked || parts.all(|value| fits(value, &exact));
        let axis = if told {
            exact
        } else {
            let axis = Axis::round(low, high, self.whole());
            let full = self.percent() && high <= 100.0 && axis.high > 100.0;
            Axis {
                high: if full { 100.0 } else { axis.high },
                ..axis
            }
        };
        let start = left + before;
        let x = |value: f64| start + width * axis.share(value);
        let above = if self.limits.is_empty() {
            0.0
        } else {
            STEP + 4.0
        };
        let heights: Vec<f32> = names
            .iter()
            .map(|name| name.size.1.max(group) + 11.0)
            .collect();
        let bottom = above + heights.iter().sum::<f32>();
        let mut canvas = Canvas::default();
        if !told {
            for mark in axis.marks() {
                canvas.trace(&[(x(mark), above), (x(mark), bottom)], GRID, 1.0);
                canvas.text(SMALL, &self.told(mark), (x(mark), bottom + 10.0), LINE);
            }
        }
        let colours = self.colours();
        let mut top = above;
        for (at, row) in self.rows.iter().enumerate() {
            let middle = top + heights[at] / 2.0;
            top += heights[at];
            let first = middle - (names[at].lines.len() as f32 - 1.0) * STEP / 2.0;
            for (index, line) in names[at].lines.iter().enumerate() {
                let place = (left - 10.0, first + index as f32 * STEP);
                canvas.write_to(SMALL, line, place, INK);
            }
            let mut from = middle - group / 2.0;
            let mut sum = 0.0;
            let last = row
                .values
                .iter()
                .rposition(|value| value.unwrap_or(0.0) > 0.0);
            for (index, value) in row.values.iter().enumerate() {
                let color = self.color(&colours, at, index);
                let Some(value) = *value else {
                    from += if self.stacked { 0.0 } else { thick + GAP };
                    continue;
                };
                let text = self.told(value);
                if self.stacked {
                    if value > 0.0 {
                        let gap = if sum > 0.0 { GAP } else { 0.0 };
                        let (begin, end) = (x(sum) + gap, x(sum + value));
                        let size = (end - begin).max(1.0);
                        let round = if last == Some(index) { ROUND } else { 0.0 };
                        canvas.bar((begin, from), (size, thick), [0.0, round, 0.0, 0.0], color);
                        if fits(value, &axis) {
                            let place = (begin + size / 2.0, middle);
                            canvas.text(BOLD, &text, place, ink_on(color));
                        }
                        sum += value;
                    }
                    continue;
                }
                let (begin, end) = (x(value.min(0.0)), x(value.max(0.0)));
                let size = (end - begin).max(if value == 0.0 { 0.0 } else { 1.0 });
                let line = from + thick / 2.0;
                if value < 0.0 {
                    canvas.bar((begin, from), (size, thick), [0.0, 0.0, 0.0, ROUND], color);
                    canvas.write_to(SMALL, &text, (begin - 6.0, line), INK);
                } else {
                    canvas.bar((begin, from), (size, thick), [0.0, ROUND, 0.0, 0.0], color);
                    canvas.write(SMALL, &text, (end + 6.0, line), INK);
                }
                from += thick + GAP;
            }
            if summed {
                canvas.write(BOLD, &self.told(sum), (x(sum) + 6.0, middle), INK);
            }
        }
        canvas.trace(&[(x(0.0), above), (x(0.0), bottom)], BASE, 1.0);
        for (value, name) in &self.limits {
            let text = format!("{name} {}", self.told(*value));
            canvas.limit((x(*value), above - 2.0), (x(*value), bottom));
            let half = SMALL.width(text.trim()) / 2.0;
            let middle = x(*value).clamp(half, (left + before + width + beside - half).max(half));
            canvas.text(SMALL, text.trim(), (middle, STEP / 2.0), LINE);
        }
        Plot {
            canvas,
            width: left + before + width + beside,
            height: bottom + if told { 0.0 } else { STEP + 4.0 },
            named: false,
        }
    }

    fn curves(&self) -> Plot {
        let count = self.rows.len();
        let series = self.series();
        let (low, high) = self.reach();
        // Lines tell how something changes. When it hardly does, they do not have to start at nothing.
        let least = self.values().chain(self.limits.iter().map(|one| one.0));
        let least = least.fold(f64::INFINITY, f64::min);
        let low = if least > 0.6 * high { least } else { low };
        let axis = Axis::round(low, high, self.whole());
        let full = self.percent() && high <= 100.0 && axis.high > 100.0;
        let axis = Axis {
            high: if full { 100.0 } else { axis.high },
            ..axis
        };
        let above = 12.0;
        let y = |value: f64| above + HIGH * (1.0 - axis.share(value));
        let marks = axis.marks().into_iter();
        let left = widest(marks.map(|mark| SMALL.width(&self.told(mark)))) + 8.0;
        // Where each line ends. The names stand there when they do not get into each other's way.
        let end = |at: usize| {
            let found = (0..count)
                .rev()
                .find_map(|row| Some((row, self.rows[row].values[at]?)));
            found.map(|(row, value)| (row, value, y(value)))
        };
        let ends: Vec<_> = (0..series).map(end).collect();
        let mut heights: Vec<f32> = ends.iter().flatten().map(|end| end.2).collect();
        heights.sort_by(f32::total_cmp);
        let apart = heights
            .windows(2)
            .all(|pair| pair[1] - pair[0] >= STEP - 1.0)
            && ends.iter().flatten().all(|end| end.0 == count - 1);
        let named = series > 1 && apart;
        let labels: Vec<(String, String)> = (0..series)
            .map(|at| {
                let told = ends[at].map(|end| self.told(end.1)).unwrap_or_default();
                let name = if named {
                    self.groups[at].clone()
                } else {
                    String::new()
                };
                (told, name)
            })
            .collect();
        let long = |(told, name): &(String, String)| {
            BOLD.width(told)
                + if name.is_empty() {
                    0.0
                } else {
                    SMALL.width(name) + 5.0
                }
        };
        let beside = if apart {
            widest(labels.iter().map(long)) + 12.0
        } else {
            4.0
        };
        let width = (WIDE - left - beside).min((count as f32 * 74.0).max(320.0));
        let step = (width - 20.0) / (count - 1) as f32;
        let x = |row: usize| left + 10.0 + step * row as f32;
        let mut canvas = Canvas::default();
        let points = |at: usize| -> Vec<Vec<Point>> {
            // A line breaks where a figure is missing.
            let mut parts = vec![Vec::new()];
            for (index, row) in self.rows.iter().enumerate() {
                match row.values[at] {
                    Some(value) => parts
                        .last_mut()
                        .expect("never empty")
                        .push((x(index), y(value))),
                    None => parts.push(Vec::new()),
                }
            }
            parts.retain(|part| !part.is_empty());
            parts
        };
        let lines: Vec<Vec<Vec<Point>>> = (0..series).map(points).collect();
        let colours = if self.groups.is_empty() {
            vec![SERIES[0]]
        } else {
            self.colours()
        };
        let floor = above + HIGH;
        // An area says how much there is, so it has to start at nothing.
        if series == 1 && axis.low == 0.0 {
            for part in &lines[0] {
                let mut path = format!("M{:.1} {floor:.1}", part[0].0);
                for (x, y) in part {
                    path.push_str(&format!("L{x:.1} {y:.1}"));
                }
                path.push_str(&format!("L{:.1} {floor:.1}Z", part[part.len() - 1].0));
                canvas.fill(&path, "#e9f2fc");
            }
        }
        for mark in axis.marks() {
            let color = if mark == axis.low { BASE } else { GRID };
            canvas.trace(&[(left, y(mark)), (left + width, y(mark))], color, 1.0);
            canvas.write_to(SMALL, &self.told(mark), (left - 8.0, y(mark)), LINE);
        }
        for (value, name) in &self.limits {
            canvas.limit((left, y(*value)), (left + width, y(*value)));
            let text = format!("{name} {}", self.told(*value));
            let text = text.trim();
            let half = SMALL.width(text) / 2.0;
            let place = quiet_place(&lines, (left, left + width), y(*value), half);
            canvas.text(SMALL, text, place, LINE);
        }
        // What matters lies on top.
        let mut order: Vec<usize> = (0..series).collect();
        order.sort_by_key(|at| colours[*at] == SERIES[0]);
        for at in order {
            for part in &lines[at] {
                canvas.trace(part, colours[at], 2.0);
                if part.len() == 1 {
                    canvas.badge(part[0], 3.0, colours[at]);
                }
            }
            if let Some((row, _, y)) = ends[at] {
                canvas.badge((x(row), y), 5.5, "#ffffff");
                canvas.badge((x(row), y), 4.0, colours[at]);
            }
        }
        if apart {
            for (at, (told, name)) in labels.iter().enumerate() {
                let Some((row, _, y)) = ends[at] else {
                    continue;
                };
                canvas.write(BOLD, told, (x(row) + 12.0, y), INK);
                let after = x(row) + 12.0 + BOLD.width(told) + 5.0;
                canvas.write(SMALL, name, (after, y), INK);
            }
        }
        if series == 1 {
            let values = self.rows.iter().enumerate();
            let values = values.filter_map(|(row, one)| Some((row, one.values[0]?)));
            let peak =
                values.max_by(|one, other| one.1.total_cmp(&other.1).then(other.0.cmp(&one.0)));
            if let Some((row, value)) = peak
                && row + 1 < count
                && (y(value) > above + 4.0 || self.limits.is_empty())
            {
                canvas.badge((x(row), y(value)), 3.0, SERIES[0]);
                canvas.text(SMALL, &self.told(value), (x(row), y(value) - 10.0), INK);
            }
        }
        let names = self.names((step - 8.0).clamp(20.0, 104.0));
        let every = every(&names, step);
        for (index, name) in names.iter().enumerate().step_by(every) {
            name.draw(
                &mut canvas,
                SMALL,
                (x(index), floor + 6.0 + name.size.1 / 2.0),
            );
        }
        Plot {
            canvas,
            width: left + width + beside,
            height: floor + 6.0 + widest(names.iter().map(|name| name.size.1)),
            named,
        }
    }

    /// The parts of a whole: their names, figures, shares and colours.
    fn parts(&self) -> Vec<(&str, f64, u32, &'static str)> {
        let names: Vec<String> = self.rows.iter().map(|row| row.name.clone()).collect();
        let values: Vec<f64> = self
            .rows
            .iter()
            .map(|row| row.values[0].unwrap_or(0.0))
            .collect();
        let shares = percents(&values);
        let colours = match &self.bright {
            Some(_) => self.colours(),
            None => palette::colours(&names),
        };
        let rows = self.rows.iter().enumerate();
        rows.map(|(at, row)| (&row.name[..], values[at], shares[at], colours[at]))
            .collect()
    }

    fn share(&self) -> Plot {
        const LONG: f32 = 540.0;
        const TALL: f32 = 28.0;
        let parts = self.parts();
        let sum: f64 = self.values().sum();
        let shown = parts.iter().filter(|part| part.1 > 0.0).count();
        let room = LONG - GAP * (shown as f32 - 1.0);
        let mut canvas = Canvas::default();
        let mut x = 0.0;
        let mut told = Vec::new();
        for (_, value, share, color) in &parts {
            let size = (value / sum) as f32 * room;
            let text = if self.percent() {
                self.told(*value)
            } else {
                format!("{share}%")
            };
            let fits = *value > 0.0 && BOLD.width(&text) + 12.0 <= size;
            if *value > 0.0 {
                canvas.bar((x, 0.0), (size.max(1.5), TALL), [ROUND; 4], color);
                if fits {
                    canvas.write(BOLD, &text, (x + 7.0, TALL / 2.0), ink_on(color));
                }
                x += size + GAP;
            }
            told.push((fits, text));
        }
        // Names below, in the order of the parts, with what the bar does not say.
        let (mut x, mut y) = (0.0, TALL + 12.0 + STEP / 2.0);
        for ((name, value, _, color), (fits, text)) in parts.iter().zip(told) {
            let amount = if self.percent() {
                String::new()
            } else {
                show(*value)
            };
            let amount = if fits || amount.is_empty() && *value == 0.0 {
                amount
            } else if amount.is_empty() {
                text
            } else {
                format!("{amount} ({text})")
            };
            let size = SWATCH + 6.0 + SMALL.width(name) + 5.0 + BOLD.width(&amount) + 20.0;
            if x > 0.0 && x + size - 20.0 > LONG {
                (x, y) = (0.0, y + STEP + 4.0);
            }
            canvas.bar((x, y - SWATCH / 2.0), (SWATCH, SWATCH), [2.0; 4], color);
            canvas.write(SMALL, name, (x + SWATCH + 6.0, y), INK);
            let after = x + SWATCH + 11.0 + SMALL.width(name);
            canvas.write(BOLD, &amount, (after, y), INK);
            x += size;
        }
        Plot {
            canvas,
            width: LONG,
            height: y + STEP / 2.0,
            named: true,
        }
    }

    fn ring(&self) -> Plot {
        const OUTER: f32 = 78.0;
        const INNER: f32 = 48.0;
        const ROW: f32 = 21.0;
        let parts = self.parts();
        let sum: f64 = self.values().sum();
        let list = parts.len() as f32 * ROW;
        let height = (2.0 * OUTER).max(list);
        let (x, y) = (OUTER, height / 2.0);
        let at = |turn: f32, far: f32| {
            let angle = turn * TAU - FRAC_PI_2;
            (x + angle.cos() * far, y + angle.sin() * far)
        };
        let mut canvas = Canvas::default();
        let mut turn = 0.0;
        let mut cuts = Vec::new();
        for (_, value, _, color) in &parts {
            let whole = (value / sum) as f32;
            if *value > 0.0 {
                cuts.push(turn);
            }
            // An arc cannot go around the whole ring at once.
            let steps = if whole > 0.999 { 2 } else { 1 };
            for step in 0..steps {
                let part = whole / steps as f32;
                let from = turn + part * step as f32;
                let to = from + part;
                let (a, b, c, d) = (
                    at(from, OUTER),
                    at(to, OUTER),
                    at(to, INNER),
                    at(from, INNER),
                );
                let large = u8::from(to - from > 0.5);
                canvas.fill(
                    &format!(
                        "M{:.2} {:.2}A{OUTER} {OUTER} 0 {large} 1 {:.2} {:.2}L{:.2} {:.2}A{INNER} {INNER} 0 {large} 0 {:.2} {:.2}Z",
                        a.0, a.1, b.0, b.1, c.0, c.1, d.0, d.1
                    ),
                    color,
                );
            }
            turn += whole;
        }
        if cuts.len() > 1 {
            for cut in cuts {
                canvas.trace(
                    &[at(cut, INNER - 1.0), at(cut, OUTER + 1.0)],
                    "#ffffff",
                    GAP,
                );
            }
        }
        if !self.percent() {
            let large = Font::new(20.0, true);
            let named = Label::new(SMALL, &self.unit, 2.0 * INNER - 24.0);
            let lines = if self.unit.is_empty() {
                0.0
            } else {
                named.size.1
            };
            canvas.text(large, &show(sum), (x, y - lines / 2.0), INK);
            named.draw(
                &mut canvas,
                SMALL,
                (x, y + 8.0 + lines / 2.0 - STEP / 2.0 + 4.0),
            );
        }
        let left = 2.0 * OUTER + 30.0;
        let names = widest(parts.iter().map(|part| SMALL.width(part.0)));
        let amount = |value: f64| {
            if self.percent() {
                self.told(value)
            } else {
                show(value)
            }
        };
        let amounts = widest(parts.iter().map(|part| BOLD.width(&amount(part.1))));
        let shares = if self.percent() {
            0.0
        } else {
            14.0 + SMALL.width("100%")
        };
        let end = left + SWATCH + 7.0 + names + 18.0 + amounts;
        for (index, (name, value, share, color)) in parts.iter().enumerate() {
            let line = y - list / 2.0 + ROW * (index as f32 + 0.5);
            let corner = (left, line - SWATCH / 2.0);
            canvas.bar(corner, (SWATCH, SWATCH), [2.0; 4], color);
            canvas.write(SMALL, name, (left + SWATCH + 7.0, line), INK);
            canvas.write_to(BOLD, &amount(*value), (end, line), INK);
            if !self.percent() {
                canvas.write_to(SMALL, &format!("{share}%"), (end + shares, line), LINE);
            }
        }
        Plot {
            canvas,
            width: end + shares,
            height,
            named: true,
        }
    }
}

/// Beside a limit, where the lines are furthest away from its name.
fn quiet_place(lines: &[Vec<Vec<Point>>], (left, right): (f32, f32), y: f32, half: f32) -> Point {
    let near = |(x, line): Point| {
        let (from, to) = (x - half - 4.0, x + half + 4.0);
        let mut least = f32::MAX;
        for pair in lines.iter().flatten().flat_map(|part| part.windows(2)) {
            let ((x1, y1), (x2, y2)) = (pair[0], pair[1]);
            for step in 0..=8 {
                let share = step as f32 / 8.0;
                let (at, height) = (x1 + (x2 - x1) * share, y1 + (y2 - y1) * share);
                if (from..=to).contains(&at) {
                    least = least.min((height - line).abs());
                }
            }
        }
        least
    };
    let (first, last) = (left + half + 6.0, right - half - 6.0);
    // From the ends to the middle, above the limit rather than below.
    let ways = (0..=10).flat_map(|step| {
        let far = (last - first).max(0.0) * step as f32 / 20.0;
        [y - 9.0, y + 10.0].map(|line| [(first + far, line), (last - far, line)])
    });
    let mut best = (first, y - 9.0);
    for place in ways.flatten() {
        if near(best) >= 14.0 {
            break;
        }
        if near(place) > near(best) {
            best = place;
        }
    }
    best
}
