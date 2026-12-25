//! Where the parts of a plan stand.

use super::{Gantt, Row, Task, short};
use crate::{
    Picture,
    canvas::{Canvas, INK, LINE},
    days,
    lines::{Label, SMALL, STEP},
    palette::SERIES,
    text::Font,
};

const WIDE: f32 = 640.0;
const MARGIN: f32 = 14.0;
const BOLD: Font = Font::new(12.0, true);
/// Of each of the two lines above the work.
const HEAD: f32 = 18.0;
const BAR: f32 = 12.0;
const INDENT: f32 = 12.0;
const GRID: &str = "#e4e7ec";
const BASE: &str = "#98a2b3";
/// What is still to be done.
const REST: &str = "#b6d5f8";
const LATE: &str = "#ec4647";
const LATE_REST: &str = "#f8cfcb";

/// How finely time is marked.
#[derive(Clone, Copy, PartialEq)]
enum Step {
    Day,
    Week,
    Month,
    Quarter,
    Year,
}

impl Step {
    /// The finest one whose marks have room.
    fn of(count: i32, width: f32) -> Self {
        let room = |days: f32| width / (count as f32 / days);
        match () {
            () if room(1.0) >= 17.0 => Self::Day,
            () if room(7.0) >= 19.0 => Self::Week,
            () if room(30.4) >= 17.0 => Self::Month,
            () if room(91.3) >= 20.0 => Self::Quarter,
            () => Self::Year,
        }
    }

    /// Where the part starts that a day belongs to.
    fn start(self, day: i32) -> i32 {
        let (year, month, _) = days::date(day);
        match self {
            Self::Day => day,
            Self::Week => day - days::weekday(day),
            Self::Month => days::first(year, month),
            Self::Quarter => days::first(year, (month - 1) / 3 * 3 + 1),
            Self::Year => days::first(year, 1),
        }
    }

    fn next(self, start: i32) -> i32 {
        match self {
            Self::Day => start + 1,
            Self::Week => start + 7,
            Self::Month => self.start(start + 31),
            Self::Quarter => self.start(start + 92),
            Self::Year => self.start(start + 366),
        }
    }

    fn name(self, start: i32) -> String {
        let (year, month, day) = days::date(start);
        match self {
            Self::Day | Self::Week => format!("{day:02}"),
            Self::Month => month.to_string(),
            Self::Quarter => format!("Q{}", (month - 1) / 3 + 1),
            Self::Year => year.to_string(),
        }
    }

    /// What stands above a part, long and short.
    fn above(self, start: i32) -> [String; 2] {
        let (year, month, _) = days::date(start);
        match self {
            Self::Day | Self::Week => [format!("Tháng {month}/{year}"), format!("T{month}")],
            Self::Month | Self::Quarter => [format!("Năm {year}"), year.to_string()],
            Self::Year => [String::new(), String::new()],
        }
    }
}

/// A stretch of time with its name, and the name of what it belongs to.
struct Part {
    from: i32,
    to: i32,
    name: String,
    above: [String; 2],
}

/// Where work is drawn, and where the day of the report goes through it.
struct Place {
    left: f32,
    right: f32,
    crossed: Option<f32>,
}

impl Gantt {
    /// How time is marked from the first to the last part of the plan.
    fn parts(&self, width: f32) -> Vec<Part> {
        let first = self.tasks().map(|task| task.from).min().unwrap_or_default();
        let last = self.tasks().map(|task| task.to).max().unwrap_or(first + 1);
        if let Some(unit) = &self.unit {
            let mut name = unit.clone();
            if let Some(letter) = unit.chars().next() {
                name = letter.to_uppercase().to_string() + &unit[letter.len_utf8()..];
            }
            return (0..last)
                .map(|at| Part {
                    from: at,
                    to: at + 1,
                    name: (at + 1).to_string(),
                    above: [name.clone(), name.clone()],
                })
                .collect();
        }
        let today = self.today.unwrap_or(first);
        // A report long before or after the work would leave no room for it.
        let near = (first - 31..last + 31).contains(&today);
        let (first, last) = if near {
            (first.min(today), last.max(today + 1))
        } else {
            (first, last)
        };
        let step = Step::of(last - first, width);
        let mut parts = Vec::new();
        let mut start = step.start(first);
        while start < last {
            let next = step.next(start);
            parts.push(Part {
                from: start,
                to: next,
                name: step.name(start),
                above: step.above(start),
            });
            start = next;
        }
        parts
    }

    pub(super) fn picture(&self) -> Picture {
        let phased = self.rows.iter().any(|row| matches!(row, Row::Phase(_)));
        let indent = if phased { INDENT } else { 0.0 };
        let people = self.tasks().map(|task| SMALL.width(&task.who));
        let people = people.fold(0.0, f32::max).min(92.0);
        let people = if people > 0.0 { people + 12.0 } else { 0.0 };
        let names: Vec<Label> = self
            .rows
            .iter()
            .map(|row| match row {
                Row::Phase(name) => Label::new(BOLD, name, 196.0),
                Row::Task(task) => Label::new(SMALL, &task.name, 196.0 - indent),
            })
            .collect();
        let long = names.iter().zip(&self.rows).map(|(name, row)| {
            name.size.0
                + if matches!(row, Row::Task(_)) {
                    indent
                } else {
                    0.0
                }
        });
        let left = MARGIN + 6.0 + long.fold(0.0, f32::max) + 12.0 + people;
        let right = MARGIN + WIDE;
        let width = right - left;
        let parts = self.parts(width);
        let (first, last) = (parts[0].from, parts[parts.len() - 1].to);
        let x = |at: f32| left + width * (at - first as f32) / (last - first) as f32;
        let top = MARGIN + 2.0 * HEAD;
        let heights: Vec<f32> = names
            .iter()
            .map(|name| (name.size.1 + 8.0).max(23.0))
            .collect();
        let bottom = top + heights.iter().sum::<f32>();

        let mut canvas = Canvas::default();
        let mut y = top;
        for (row, height) in self.rows.iter().zip(&heights) {
            if matches!(row, Row::Phase(_)) {
                canvas.bar((MARGIN, y), (WIDE, *height), [0.0; 4], "#f2f4f7");
            }
            y += height;
        }
        self.time(&mut canvas, &parts, (left, right), (top, bottom), &x);

        let progress = self.tasks().any(|task| task.done.is_some());
        let today = self.today.filter(|day| (first..last).contains(day));
        let today = today.map(|day| (day, x(day as f32 + 0.5)));
        if let Some((_, at)) = today {
            canvas.limit((at, top - 3.0), (at, bottom + 3.0));
        }
        let place = Place {
            left,
            right,
            crossed: today.map(|today| today.1),
        };
        let mut y = top;
        for (index, row) in self.rows.iter().enumerate() {
            let middle = y + heights[index] / 2.0;
            y += heights[index];
            let (font, start) = match row {
                Row::Phase(_) => (BOLD, MARGIN + 6.0),
                Row::Task(_) => (SMALL, MARGIN + 6.0 + indent),
            };
            let above = middle - (names[index].lines.len() as f32 - 1.0) * STEP / 2.0;
            for (line, text) in names[index].lines.iter().enumerate() {
                canvas.write(font, text, (start, above + line as f32 * STEP), INK);
            }
            match row {
                Row::Phase(_) => {
                    let inside = self.rows[index + 1..].iter().map_while(|row| match row {
                        Row::Task(task) => Some(task),
                        Row::Phase(_) => None,
                    });
                    let span = inside.fold(None, |span: Option<(i32, i32)>, task| {
                        let (from, to) = span.unwrap_or((task.from, task.to));
                        Some((from.min(task.from), to.max(task.to)))
                    });
                    if let Some((from, to)) = span.filter(|(from, to)| to > from) {
                        let (from, to) = (x(from as f32), x(to as f32));
                        canvas.bar((from, middle - 1.5), (to - from, 3.0), [1.5; 4], BASE);
                    }
                }
                Row::Task(task) => {
                    canvas.write(SMALL, &task.who, (left - people, middle), LINE);
                    self.work(&mut canvas, task, middle, &place, &x, progress);
                }
            }
        }
        canvas.trace(&[(MARGIN, bottom), (right, bottom)], BASE, 1.0);

        let mut end = bottom;
        if let Some((today, at)) = today {
            let text = format!("Ngày báo cáo {}", short(today));
            let half = SMALL.width(&text) / 2.0;
            let place = (at.clamp(left + half, right - half), bottom + 11.0);
            canvas.text(SMALL, &text, place, LINE);
            end += 18.0;
        }
        if progress {
            let late = self.tasks().any(|task| self.late(task));
            let mut at = MARGIN;
            let kinds = [("Đã làm", SERIES[0]), ("Còn lại", REST), ("Trễ", LATE)];
            for (name, color) in kinds.into_iter().take(if late { 3 } else { 2 }) {
                canvas.bar((at, end + 9.0), (10.0, 10.0), [2.0; 4], color);
                canvas.write(SMALL, name, (at + 16.0, end + 14.0), INK);
                at += 34.0 + SMALL.width(name);
            }
            end += 22.0;
        }
        canvas.finish(WIDE + 2.0 * MARGIN, end + MARGIN)
    }

    /// The names of the days, weeks or months, and the lines between them.
    fn time(
        &self,
        canvas: &mut Canvas,
        parts: &[Part],
        (left, right): (f32, f32),
        (top, bottom): (f32, f32),
        x: &impl Fn(f32) -> f32,
    ) {
        let room = (right - left) / parts.len() as f32;
        let long = parts
            .iter()
            .map(|part| SMALL.width(&part.name))
            .fold(0.0, f32::max);
        let every = (((long + 4.0) / room).ceil() as usize).max(1);
        let mut start = 0;
        for (index, part) in parts.iter().enumerate() {
            let (from, to) = (x(part.from as f32), x(part.to as f32));
            // Nobody works at the end of a week.
            if self.unit.is_none() && part.to - part.from == 1 && days::weekday(part.from) > 4 {
                canvas.bar((from, top), (to - from, bottom - top), [0.0; 4], "#f7f8fa");
            }
            let whole = index == 0 || parts[index - 1].above != part.above;
            let high = if whole { MARGIN } else { top - HEAD };
            canvas.trace(&[(from, high), (from, bottom)], GRID, 1.0);
            if index % every == 0 {
                let place = ((from + to) / 2.0, top - HEAD / 2.0);
                canvas.text(SMALL, &part.name, place, LINE);
            }
            if parts
                .get(index + 1)
                .is_none_or(|next| next.above != part.above)
            {
                let from = x(parts[start].from as f32);
                let name = part
                    .above
                    .iter()
                    .find(|name| SMALL.width(name) + 6.0 <= to - from);
                if let Some(name) = name {
                    let place = ((from + to) / 2.0, MARGIN + HEAD / 2.0);
                    canvas.text(SMALL, name, place, INK);
                }
                start = index + 1;
            }
        }
        canvas.trace(&[(right, MARGIN), (right, bottom)], GRID, 1.0);
        canvas.trace(&[(MARGIN, top), (right, top)], BASE, 1.0);
    }

    fn work(
        &self,
        canvas: &mut Canvas,
        task: &Task,
        middle: f32,
        place: &Place,
        x: &impl Fn(f32) -> f32,
        progress: bool,
    ) {
        let Place { left, right, .. } = *place;
        let late = self.late(task);
        let (begin, end, text) = if task.moment {
            // Something is reached on a day, or when all weeks before are over.
            let half = if self.unit.is_none() { 0.5 } else { 0.0 };
            let at = x(task.from as f32 + half).clamp(left + 7.0, right - 7.0);
            let color = if late { LATE } else { INK };
            canvas.fill(
                &format!("M{:.1} {middle:.1}l7 -7l7 7l-7 7Z", at - 7.0),
                color,
            );
            (at - 7.0, at + 7.0, self.told(task))
        } else {
            let (begin, end) = (x(task.from as f32), x(task.to as f32));
            let size = (end - begin - 1.0).max(3.0);
            let corner = (begin + 0.5, middle - BAR / 2.0);
            let done = if progress {
                task.done.unwrap_or(0)
            } else {
                100
            };
            let (full, rest) = if late {
                (LATE, LATE_REST)
            } else {
                (SERIES[0], REST)
            };
            if done < 100 {
                canvas.bar(corner, (size, BAR), [3.0; 4], rest);
            }
            let part = size * done as f32 / 100.0;
            if part >= 2.0 {
                let round = if done < 100 { 0.0 } else { 3.0 };
                canvas.bar(corner, (part, BAR), [0.0, round, 0.0, 3.0], full);
            }
            let text = match task.done {
                Some(100) | None => String::new(),
                Some(done) => format!("{done}%"),
            };
            (begin, end, text)
        };
        let text = match (late, text.is_empty()) {
            (true, false) => format!("{text}, trễ"),
            _ => text,
        };
        let wide = SMALL.width(&text);
        let start = if end + 6.0 + wide <= right {
            end + 6.0
        } else if begin - 6.0 - wide >= left {
            begin - 6.0 - wide
        } else {
            return;
        };
        // The line of the day of the report would go through it.
        let crossed = |at: f32| (start - 2.0..start + wide + 2.0).contains(&at);
        if !text.is_empty() && place.crossed.is_some_and(crossed) {
            canvas.blank((start + wide / 2.0, middle), wide + 4.0, 13.0);
        }
        canvas.write(SMALL, &text, (start, middle), LINE);
    }
}
