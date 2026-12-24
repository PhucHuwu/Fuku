//! Finds places for the steps of a flowchart.
//!
//! Every lane is a column of the page, or a few when steps stand side by side in it, and time goes down the rows. The
//! steps start in the order of their arrows. Then one after the other is moved as long as the lines get shorter,
//! straighter or cross less.

use super::{
    Flowchart, Kind, Step,
    route::{Grid, Link, Routes, Spot, friends, route},
};
use crate::{
    Picture,
    canvas::{Canvas, INK, Point},
    text::Font,
};

const TEXT: Font = Font::new(14.0, false);
const STRONG: Font = Font::new(14.0, true);
const LANE: Font = Font::new(15.0, true);
const LABEL: Font = Font::new(13.0, false);
const LEADING: f32 = 17.0;
const LABEL_LEADING: f32 = 15.0;

/// About the width of the text on a page, so that letters are not made much smaller there.
const PAGE: f32 = 740.0;
const MARGIN: f32 = 6.0;
/// Between lines next to each other.
const TRACK: f32 = 11.0;
/// Between a step and a line that passes it, and the same for a line that ends there with its arrowhead.
const ROOM: f32 = 13.0;
const ROOM_FOR_HEAD: f32 = 19.0;
const LABEL_WIDTH: f32 = 66.0;
const NARROW_LABEL: f32 = 44.0;
/// What changes a state takes more words than the answer to a question.
const EVENT_BELOW: f32 = 78.0;
const EVENT_BESIDE: f32 = 104.0;
/// Between two lines at the same side of a step.
const APART: f32 = 22.0;
const APART_LEVEL: f32 = 13.0;
/// Around the text of a label.
const LABEL_ROOM: f32 = 14.0;
const DOT: f32 = 20.0;
const RING: f32 = 24.0;
/// Decisions are a little wider than their column.
const TIP: f32 = 7.0;

/// As bad as so many crossings.
const OVERLAP: usize = 50;
/// Of a text with a line through it.
const HIDDEN: usize = 4;

/// What a chart costs apart from its lines, in the units of `route`.
const ROW: u32 = 11;
const COLUMN: u32 = 16;
/// More columns make the letters small.
const FITTING: usize = 5;
const TOO_MANY: u32 = 40;
/// Keeps large charts from taking long. Small ones are done long before.
const MOST_EFFORT: usize = 3_000_000;

/// Row and column of every step. The columns count from the start of the lane.
#[derive(Clone, PartialEq)]
struct Plan {
    rows: Vec<usize>,
    columns: Vec<usize>,
}

struct Chart<'a> {
    chart: &'a Flowchart,
    links: Vec<Link>,
    lanes: usize,
}

pub fn draw(flowchart: &Flowchart) -> Picture {
    arrange(flowchart).0
}

#[cfg(test)]
thread_local! {
    /// Labels with a line through them.
    static CROSSED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The picture, and how much its lines are in the way of each other.
fn arrange(flowchart: &Flowchart) -> (Picture, usize) {
    let back = back(flowchart);
    let links = flowchart
        .arrows
        .iter()
        .zip(&back)
        .map(|(arrow, back)| Link {
            from: arrow.from,
            to: arrow.to,
            fork: !matches!(
                flowchart.steps[arrow.from].kind,
                Kind::Decision | Kind::State
            ),
            share: flowchart.steps[arrow.from].kind == Kind::State
                || flowchart.steps[arrow.to].kind == Kind::State,
            back: *back,
        });
    let chart = Chart {
        chart: flowchart,
        links: links.collect(),
        lanes: flowchart.lanes.len().max(1),
    };
    let (plan, routes) = chart.improve(chart.start());
    chart.place(&plan, &routes)
}

/// The arrows that lead back to a step on the way from the start.
fn back(chart: &Flowchart) -> Vec<bool> {
    fn visit(chart: &Flowchart, step: usize, state: &mut [u8], back: &mut [bool]) {
        state[step] = 1;
        for (index, arrow) in chart.arrows.iter().enumerate() {
            if arrow.from == step {
                match state[arrow.to] {
                    0 => visit(chart, arrow.to, state, back),
                    1 => back[index] = true,
                    _ => {}
                }
            }
        }
        state[step] = 2;
    }
    let mut state = vec![0; chart.steps.len()];
    let mut back = vec![false; chart.arrows.len()];
    let (starts, others): (Vec<usize>, Vec<usize>) = (0..chart.steps.len())
        .partition(|step| matches!(chart.steps[*step].kind, Kind::Start | Kind::First));
    for step in starts.into_iter().chain(others) {
        if state[step] == 0 {
            visit(chart, step, &mut state, &mut back);
        }
    }
    back
}

impl Chart<'_> {
    fn steps(&self) -> usize {
        self.chart.steps.len()
    }

    fn lane(&self, step: usize) -> usize {
        self.chart.steps[step].lane
    }

    /// The steps right before one, without those that come later and lead back.
    fn before(&self, step: usize) -> impl Iterator<Item = usize> {
        let links = self.links.iter();
        links
            .filter(move |link| link.to == step && !link.back)
            .map(|link| link.from)
    }

    fn after(&self, step: usize) -> impl Iterator<Item = usize> {
        let links = self.links.iter();
        links
            .filter(move |link| link.from == step && !link.back)
            .map(|link| link.to)
    }

    /// Every step after those that lead to it.
    fn order(&self) -> Vec<usize> {
        let mut order: Vec<usize> = Vec::new();
        while order.len() < self.steps() {
            let ready = |step: &usize| {
                !order.contains(step) && self.before(*step).all(|before| order.contains(&before))
            };
            // What follows the last step goes on in the same place.
            let last = order.last().copied();
            let next = last.and_then(|last| self.after(last).find(ready));
            let next = next.or_else(|| (0..self.steps()).find(ready));
            order.push(next.expect("without the arrows that lead back there is no circle"));
        }
        order
    }

    fn start(&self) -> Plan {
        let mut plan = Plan {
            rows: vec![usize::MAX; self.steps()],
            columns: vec![0; self.steps()],
        };
        for step in self.order() {
            let lane = self.lane(step);
            let taken = |row: usize, column: usize| {
                (0..self.steps()).any(|other| {
                    (plan.rows[other], plan.columns[other]) == (row, column)
                        && self.lane(other) == lane
                })
            };
            let first = self.before(step).map(|before| {
                // Handing over to another lane is a step to the side.
                plan.rows[before] + usize::from(self.lane(before) == lane)
            });
            let first = first.max().unwrap_or(0);
            let own = self
                .before(step)
                .filter(|before| self.lane(*before) == lane);
            let own = own.map(|before| plan.columns[before]).min().unwrap_or(0);
            let places = (first..first + 2).flat_map(|row| (0..3).map(move |column| (row, column)));
            let cost = |(row, column): &(usize, usize)| {
                (row - first) * 2 + column.abs_diff(own) * 3 + column
            };
            let free = places.filter(|(row, column)| !taken(*row, *column));
            let place = free.min_by_key(cost);
            let (row, column) = place.unwrap_or_else(|| {
                let rows = plan.rows.iter().filter(|row| **row != usize::MAX);
                (rows.max().map_or(0, |row| row + 1), 0)
            });
            (plan.rows[step], plan.columns[step]) = (row, column);
        }
        self.tidy(&mut plan);
        plan
    }

    /// Takes out rows and columns in which nothing stands.
    fn tidy(&self, plan: &mut Plan) {
        fn close(places: &mut [&mut usize]) {
            let mut used: Vec<usize> = places.iter().map(|place| **place).collect();
            used.sort_unstable();
            used.dedup();
            for place in places {
                **place = used.partition_point(|one| *one < **place);
            }
        }
        close(&mut plan.rows.iter_mut().collect::<Vec<_>>());
        for lane in 0..self.lanes {
            let columns = plan.columns.iter_mut().enumerate();
            let own = columns.filter(|(step, _)| self.lane(*step) == lane);
            close(&mut own.map(|(_, column)| column).collect::<Vec<_>>());
        }
    }

    /// How many columns every lane has.
    fn widths(&self, plan: &Plan) -> Vec<usize> {
        let mut widths = vec![1; self.lanes];
        for (step, column) in plan.columns.iter().enumerate() {
            let width = &mut widths[self.lane(step)];
            *width = (*width).max(column + 1);
        }
        widths
    }

    fn spots(&self, plan: &Plan) -> (Vec<Spot>, usize, usize) {
        let widths = self.widths(plan);
        let spot = |step: usize| {
            let column = widths[..self.lane(step)].iter().sum::<usize>() + plan.columns[step];
            (2 * plan.rows[step] + 1, 2 * column + 1)
        };
        let rows = plan.rows.iter().max().map_or(0, |row| row + 1);
        (
            (0..self.steps()).map(spot).collect(),
            rows,
            widths.iter().sum(),
        )
    }

    /// The lines and the cost of a plan, or nothing if it is no better than `most`.
    fn rate(&self, plan: &Plan, most: u32, effort: &mut usize) -> Option<Routes> {
        let (spots, rows, columns) = self.spots(plan);
        for (index, spot) in spots.iter().enumerate() {
            if spots[..index].contains(spot) {
                return None;
            }
        }
        // A chart starts at the top, and what happens most often goes straight down.
        let beside = self.links.iter().filter(|link| {
            matches!(self.chart.steps[link.from].kind, Kind::Start | Kind::First)
                && self.lane(link.from) == self.lane(link.to)
                && plan.rows[link.from] >= plan.rows[link.to]
        });
        let own = rows as u32 * ROW
            + beside.count() as u32 * ROW * 2
            + plan.columns.iter().sum::<usize>() as u32
            + (columns - self.lanes) as u32 * COLUMN
            + columns.saturating_sub(FITTING.max(self.lanes)) as u32 * TOO_MANY;
        let grid = Grid {
            rows,
            columns,
            spots: &spots,
        };
        let mut routes = route(&self.links, &grid, most.checked_sub(own)?, effort)?;
        routes.cost += own;
        Some(routes)
    }

    fn improve(&self, start: Plan) -> (Plan, Routes) {
        let mut effort = 0;
        let mut best = start;
        let mut routes = self
            .rate(&best, u32::MAX, &mut effort)
            .expect("steps start in places of their own");
        loop {
            let before = routes.cost;
            for step in 0..self.steps() {
                for mut plan in self.moves(&best, step) {
                    self.tidy(&mut plan);
                    if effort < MOST_EFFORT
                        && let Some(better) = self.rate(&plan, routes.cost - 1, &mut effort)
                    {
                        (best, routes) = (plan, better);
                        // The other moves were made for the old plan.
                        break;
                    }
                }
            }
            if routes.cost == before {
                return (best, routes);
            }
        }
    }

    /// Plans in which one step, or one with those that follow it, stands somewhere else.
    fn moves(&self, plan: &Plan, step: usize) -> Vec<Plan> {
        let mut plans = Vec::new();
        let (row, column) = (plan.rows[step], plan.columns[step]);
        let lane = self.lane(step);
        let count = self.widths(plan)[lane];
        let last = plan.rows.iter().max().copied().unwrap_or(0);
        let lowest = self.after(step).map(|after| plan.rows[after]).min();
        let highest = self.before(step).map(|before| plan.rows[before]).max();
        let from = highest.unwrap_or(0).max(row.saturating_sub(3));
        let to = lowest.unwrap_or(last).min(row + 3).max(from);
        for new_row in from..=to {
            for new_column in 0..=count {
                if (new_row, new_column) != (row, column) {
                    let mut plan = plan.clone();
                    (plan.rows[step], plan.columns[step]) = (new_row, new_column);
                    plans.push(plan);
                }
            }
        }
        let own = |other: &usize| self.lane(*other) == lane;
        // A new column on the left of the lane.
        let mut left = plan.clone();
        for other in (0..self.steps()).filter(own) {
            left.columns[other] += usize::from(other != step);
        }
        left.columns[step] = 0;
        plans.push(left);
        // A row of its own.
        for new_row in from..=to + 1 {
            for new_column in 0..count {
                let mut plan = plan.clone();
                for other in &mut plan.rows {
                    *other += usize::from(*other >= new_row);
                }
                (plan.rows[step], plan.columns[step]) = (new_row, new_column);
                plans.push(plan);
            }
        }
        // The steps below it in the same column come with it.
        let mut chain = vec![step];
        while let Some(next) = self
            .after(chain[chain.len() - 1])
            .find(|next| own(next) && plan.columns[*next] == column && !chain.contains(next))
        {
            chain.push(next);
        }
        if chain.len() > 1 {
            for new_column in (0..=count).filter(|other| *other != column) {
                let mut plan = plan.clone();
                for step in &chain {
                    plan.columns[*step] = new_column;
                }
                plans.push(plan);
            }
        }
        // Two steps change places.
        for other in (step + 1..self.steps()).filter(own) {
            if plan.rows[other].abs_diff(row) <= 1 {
                let mut plan = plan.clone();
                plan.rows.swap(step, other);
                plan.columns.swap(step, other);
                plans.push(plan);
            }
        }
        plans
    }

    fn place(&self, plan: &Plan, routes: &Routes) -> (Picture, usize) {
        let (spots, rows, columns) = self.spots(plan);
        let mut lines = Lines::new(&self.links, &routes.ways, rows, columns);
        let mut boundaries = Vec::new();
        for width in &self.widths(plan)[..self.lanes - 1] {
            boundaries.push(boundaries.last().unwrap_or(&0) + width);
        }
        let crowded = columns >= FITTING;
        let states = self.chart.steps.iter().any(|step| step.kind == Kind::State);
        let labels = self.labels(
            &routes.ways,
            match (states, crowded) {
                (true, false) => (EVENT_BELOW, EVENT_BESIDE),
                (true, true) => (LABEL_WIDTH, EVENT_BELOW),
                (false, false) => (LABEL_WIDTH, LABEL_WIDTH),
                (false, true) => (NARROW_LABEL, NARROW_LABEL),
            },
        );
        for label in &labels {
            lines.labels[label.link] = (label.width, label.lines.len() as f32 * LABEL_LEADING);
        }

        // From left to right. Labels at the side of a step need room there.
        let mut before = vec![ROOM; columns + 1];
        let mut behind = vec![ROOM_FOR_HEAD; columns + 1];
        for label in &labels {
            let (_, x) = label.spot;
            match label.side {
                Side::Right => {
                    let own = &mut before[x / 2 + 1];
                    *own = own.max(label.width + 12.0);
                }
                Side::Left => {
                    let own = &mut behind[x / 2];
                    *own = own.max(label.width + 12.0);
                }
                Side::Above | Side::Below => {}
            }
        }
        let gap = |index: usize, before: &[f32], behind: &[f32], tracks: usize| {
            let inside = before[index] + behind[index];
            if tracks > 0 {
                inside + (tracks - 1) as f32 * TRACK
            } else {
                inside
            }
        };
        let outside = |index: usize| index == 0 || index == columns;
        let mut wide = Vec::new();
        for index in 0..=columns {
            let tracks = lines.count(true, index);
            wide.push(if outside(index) && tracks == 0 {
                TIP + 8.0
            } else {
                let edge = if boundaries.contains(&index) {
                    TIP
                } else {
                    0.0
                };
                gap(index, &before, &behind, tracks) + TIP + edge
            });
        }
        let rest = PAGE - 2.0 * MARGIN - wide.iter().sum::<f32>();
        let widest = if columns == 1 { 230.0 } else { 178.0 };
        let narrowest = if crowded { 84.0_f32 } else { 98.0 };
        // Labels that stand side by side need a wider step.
        let narrowest = narrowest.max(lines.breadth());
        let width = (rest / columns as f32).clamp(narrowest, f32::max(narrowest, widest));
        let mut middles = Vec::new();
        let mut starts = Vec::new();
        let mut x = MARGIN;
        for (index, wide) in wide.iter().enumerate() {
            let first = index == 0;
            starts.push(
                x + if first {
                    ROOM
                } else {
                    TIP / 2.0 + before[index]
                },
            );
            x += wide;
            if index < columns {
                middles.push(x + width / 2.0);
                x += width;
            }
        }
        let right = x;
        let mut borders = vec![MARGIN];
        for index in &boundaries {
            let tracks = lines.count(true, *index).saturating_sub(1);
            borders.push(starts[*index] + tracks as f32 * TRACK + TIP);
        }
        borders.push(right);

        // From top to bottom.
        let mut shapes: Vec<Shape> = self
            .chart
            .steps
            .iter()
            .map(|step| Shape::new(step, width))
            .collect();
        // Lines beside each other need a side that is long enough, and labels lie on their lines.
        let mut lowest = vec![0.0_f32; rows];
        for (row, low) in lowest.iter_mut().enumerate() {
            let side = lines.side(row);
            for step in (0..self.steps()).filter(|step| plan.rows[*step] == row) {
                let shape = &mut shapes[step];
                if side > 0.0 && matches!(shape.kind, Kind::Step | Kind::State) {
                    shape.height = shape.height.max(side + 18.0);
                }
            }
            if states {
                let beside = labels.iter().filter(|label| {
                    label.spot.0 / 2 == row && matches!(label.side, Side::Left | Side::Right)
                });
                let highest = beside.map(|label| label.lines.len() as f32 * LABEL_LEADING);
                *low = side + 2.0 * highest.fold(0.0, f32::max);
            }
        }
        let mut above = vec![ROOM; rows + 1];
        let mut below = vec![ROOM_FOR_HEAD - 1.0; rows + 1];
        for label in &labels {
            let height = label.lines.len() as f32 * LABEL_LEADING + 5.0;
            match label.side {
                Side::Below => {
                    let own = &mut above[label.spot.0 / 2 + 1];
                    *own = own.max(height);
                }
                Side::Above => {
                    let own = &mut below[label.spot.0 / 2];
                    *own = own.max(height);
                }
                Side::Left | Side::Right => {}
            }
        }
        let titles: Vec<Vec<String>> = (self.chart.lanes.iter().zip(borders.windows(2)))
            .map(|(lane, pair)| LANE.wrap(lane, pair[1] - pair[0] - 12.0))
            .collect();
        // All lanes have titles of the same height.
        let head = titles.iter().map(Vec::len).max();
        let head = head.map_or(0.0, |lines| lines as f32 * LEADING + 14.0);
        let mut y = MARGIN + head;
        let mut levels = Vec::new();
        let mut tops = Vec::new();
        for index in 0..=rows {
            let tracks = lines.count(false, index);
            let edge = index == 0 || index == rows;
            tops.push(y + above[index]);
            y += match (edge, titles.is_empty()) {
                (true, true) if tracks == 0 => 0.0,
                (true, false) if tracks == 0 => ROOM,
                _ => gap(index, &above, &below, tracks),
            };
            if index < rows {
                let own = (0..self.steps()).filter(|step| plan.rows[*step] == index);
                let height = own
                    .map(|step| shapes[step].height)
                    .fold(lowest[index], f32::max);
                levels.push(y + height / 2.0);
                y += height;
            }
        }
        let bottom = y;

        let frame = Frame {
            middles,
            starts,
            levels,
            tops,
            width,
            spots: &spots,
            shapes: &shapes,
        };
        let tangle = lines.untangle(&frame, &labels);
        let mut canvas = Canvas::default();
        for (title, pair) in titles.iter().zip(borders.windows(2)) {
            let size = (pair[1] - pair[0], bottom - MARGIN);
            canvas.lane((pair[0], MARGIN), size, head);
            let first = MARGIN + (head - (title.len() - 1) as f32 * LEADING) / 2.0;
            for (index, line) in title.iter().enumerate() {
                let at = ((pair[0] + pair[1]) / 2.0, first + index as f32 * LEADING);
                canvas.text(LANE, line, at, INK);
            }
        }
        let paths: Vec<Vec<Point>> = (0..self.links.len())
            .map(|link| lines.path(link, &frame))
            .collect();
        for path in &paths {
            canvas.arrow(path);
        }
        for (step, shape) in shapes.iter().enumerate() {
            shape.draw(&mut canvas, lines.middle(step, &frame));
        }
        for label in &labels {
            #[cfg(test)]
            for (link, path) in paths.iter().enumerate() {
                for line in path.windows(2) {
                    if label.is_crossed(paths[label.link][0], line) {
                        CROSSED.with_borrow_mut(|crossed| {
                            crossed.push(format!("{:?} by {link}", label.lines));
                        });
                    }
                }
            }
            #[cfg(test)]
            {
                let area = |label: &Label| {
                    let (x, top, height) = label.place(paths[label.link][0]);
                    let half = label.width / 2.0;
                    [(x - half, top + 2.0), (x + half, top + height - 2.0)]
                };
                let others = labels
                    .iter()
                    .filter(|other| other.link != label.link)
                    .map(area);
                let steps = shapes.iter().enumerate().map(|(step, shape)| {
                    let (x, y) = lines.middle(step, &frame);
                    let (half, tall) = (shape.width / 2.0, shape.height / 2.0);
                    [(x - half, y - tall), (x + half, y + tall)]
                });
                for other in others.chain(steps) {
                    if label.is_crossed(paths[label.link][0], &other) {
                        CROSSED.with_borrow_mut(|crossed| {
                            crossed.push(format!("{:?} covered", label.lines));
                        });
                    }
                }
            }
            label.draw(&mut canvas, paths[label.link][0]);
        }
        (canvas.finish(right + MARGIN, bottom + MARGIN), tangle)
    }

    /// `widest` is for those below or above a step, and for those beside it.
    fn labels(&self, ways: &[Vec<Spot>], widest: (f32, f32)) -> Vec<Label> {
        let mut labels = Vec::new();
        for (link, (arrow, way)) in self.chart.arrows.iter().zip(ways).enumerate() {
            if arrow.label.is_empty() {
                continue;
            }
            let side = match (way[1].0.cmp(&way[0].0), way[1].1 > way[0].1) {
                (std::cmp::Ordering::Greater, _) => Side::Below,
                (std::cmp::Ordering::Less, _) => Side::Above,
                (_, true) => Side::Right,
                (_, false) => Side::Left,
            };
            let widest = match side {
                Side::Above | Side::Below => widest.0,
                Side::Left | Side::Right => widest.1,
            };
            let lines = LABEL.wrap(&arrow.label, widest);
            let widths = lines.iter().map(|line| LABEL.width(line));
            labels.push(Label {
                link,
                spot: way[0],
                side,
                width: widths.fold(0.0, f32::max),
                lines,
            });
        }
        labels
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Above,
    Right,
    Below,
    Left,
}

/// What is written on an arrow, next to the step that it comes from.
struct Label {
    link: usize,
    spot: Spot,
    side: Side,
    lines: Vec<String>,
    width: f32,
}

impl Label {
    /// The middle, the top and the height of the text. `at` is where the arrow leaves its step.
    fn place(&self, at: Point) -> (f32, f32, f32) {
        let height = self.lines.len() as f32 * LABEL_LEADING;
        let half = self.width / 2.0;
        let (x, top) = match self.side {
            Side::Below => (at.0 + 6.0 + half, at.1 + 2.0),
            Side::Above => (at.0 + 6.0 + half, at.1 - 2.0 - height),
            Side::Right => (at.0 + 5.0 + half, at.1 - 3.0 - height),
            Side::Left => (at.0 - 5.0 - half, at.1 - 3.0 - height),
        };
        (x, top, height)
    }

    /// Whether a line runs through the text.
    fn is_crossed(&self, at: Point, line: &[Point]) -> bool {
        let (x, top, height) = self.place(at);
        let (left, right) = (x - self.width / 2.0 + 1.0, x + self.width / 2.0 - 1.0);
        let (top, bottom) = (top + 2.0, top + height - 2.0);
        line[0].0.min(line[1].0) < right
            && line[0].0.max(line[1].0) > left
            && line[0].1.min(line[1].1) < bottom
            && line[0].1.max(line[1].1) > top
    }

    fn draw(&self, canvas: &mut Canvas, at: Point) {
        let (x, top, _) = self.place(at);
        for (index, line) in self.lines.iter().enumerate() {
            let y = top + (index as f32 + 0.5) * LABEL_LEADING;
            canvas.text(LABEL, line, (x, y), INK);
        }
    }
}

/// The size of a step and its text.
struct Shape {
    kind: Kind,
    width: f32,
    height: f32,
    /// How many letters of the first line are the id.
    id: usize,
    lines: Vec<String>,
    /// What stands below the name of a state.
    inside: Vec<String>,
}

impl Shape {
    fn new(step: &Step, width: f32) -> Self {
        let (id, text) = if step.id.is_empty() {
            (0, step.text.clone())
        } else {
            (step.id.len() + 1, format!("{}. {}", step.id, step.text))
        };
        let (width, height, lines) = match step.kind {
            Kind::Start | Kind::End => {
                let lines = STRONG.wrap(&text, width - 26.0);
                let widest = lines.iter().map(|line| STRONG.width(line));
                let widest = widest.fold(0.0, f32::max);
                let height = lines.len() as f32 * LEADING + 14.0;
                ((widest + 30.0).max(92.0).min(width), height, lines)
            }
            Kind::Step => {
                // Ids in bold are a little wider.
                let lines = TEXT.wrap(&text, width - 18.0);
                let height = lines.len() as f32 * LEADING + 16.0;
                (width, height.max(42.0), lines)
            }
            Kind::Decision => {
                let width = width + 2.0 * TIP;
                let (height, lines) = in_diamond(&text, width);
                (width, height, lines)
            }
            Kind::State => {
                let lines = STRONG.wrap(&text, width - 20.0);
                let height = lines.len() as f32 * LEADING + 18.0;
                (width, height.max(44.0), lines)
            }
            Kind::First => (DOT, DOT, Vec::new()),
            Kind::Last => (RING, RING, Vec::new()),
        };
        let inside = step.inside.iter();
        let inside: Vec<String> = inside
            .flat_map(|text| LABEL.wrap(text, width - 20.0))
            .collect();
        let more = if inside.is_empty() {
            0.0
        } else {
            inside.len() as f32 * LABEL_LEADING + 8.0
        };
        let height = height + more;
        Self {
            kind: step.kind,
            width,
            height,
            id,
            lines,
            inside,
        }
    }

    /// How far its edge is from its middle, for a line that is this far off the middle.
    fn edge(&self, upright: bool, off: f32) -> f32 {
        let (long, across) = if upright {
            (self.height / 2.0, self.width / 2.0)
        } else {
            (self.width / 2.0, self.height / 2.0)
        };
        let share = (off.abs() / across).min(1.0);
        match self.kind {
            Kind::Decision => long * (1.0 - share),
            Kind::First | Kind::Last => long * (1.0 - share * share).sqrt(),
            _ => long,
        }
    }

    fn draw(&self, canvas: &mut Canvas, (x, y): Point) {
        let size = (self.width, self.height);
        let more = self.inside.len() as f32 * LABEL_LEADING + 8.0;
        let more = if self.inside.is_empty() { 0.0 } else { more };
        let line = y + self.height / 2.0 - more;
        match self.kind {
            Kind::Start | Kind::End => canvas.pill((x, y), size),
            Kind::Step => canvas.block((x, y), size),
            Kind::Decision => canvas.diamond((x, y), size),
            Kind::State => canvas.state((x, y), size, (more > 0.0).then_some(line)),
            Kind::First | Kind::Last => {
                canvas.dot((x, y), self.width, self.kind == Kind::Last);
            }
        }
        for (index, text) in self.inside.iter().enumerate() {
            let y = line + 4.0 + (index as f32 + 0.5) * LABEL_LEADING;
            canvas.text(LABEL, text, (x, y), INK);
        }
        let y = y - more / 2.0;
        let first = y - self.lines.len().saturating_sub(1) as f32 * LEADING / 2.0;
        for (index, line) in self.lines.iter().enumerate() {
            let y = first + index as f32 * LEADING;
            if self.id == 0 {
                canvas.text(STRONG, line, (x, y), INK);
            } else if index == 0 && line.len() >= self.id {
                let (id, rest) = line.split_at(self.id);
                let (wide, all) = (STRONG.width(id), STRONG.width(id) + TEXT.width(rest));
                canvas.text(STRONG, id, (x - all / 2.0 + wide / 2.0, y), INK);
                canvas.text(TEXT, rest, (x + wide / 2.0, y), INK);
            } else {
                canvas.text(TEXT, line, (x, y), INK);
            }
        }
    }
}

/// The lowest diamond in which a text fits, with longer lines in its middle.
fn in_diamond(text: &str, width: f32) -> (f32, Vec<String>) {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut height = 52.0;
    loop {
        for count in 1..=(height / LEADING) as usize {
            let room = |line: usize| {
                let top = (line as f32 - count as f32 / 2.0) * LEADING;
                let edge = top.abs().max((top + LEADING).abs());
                width * (1.0 - edge / (height / 2.0)) + 6.0
            };
            let mut lines: Vec<String> = vec![String::new()];
            let mut fits = true;
            for word in &words {
                let last = lines.len() - 1;
                let longer = format!("{} {word}", lines[last]).trim_start().to_string();
                if TEXT.width(&longer) <= room(last) {
                    lines[last] = longer;
                } else if lines[last].is_empty() || lines.len() == count {
                    fits = false;
                    break;
                } else {
                    lines.push((*word).into());
                    fits = TEXT.width(word) <= room(lines.len() - 1);
                    if !fits {
                        break;
                    }
                }
            }
            if fits && lines.len() == count {
                return (height, lines);
            }
        }
        height += 4.0;
        // A single long word cannot be helped.
        if height > 400.0 {
            return (120.0, TEXT.wrap(text, width * 0.6));
        }
    }
}

/// Where the rows, the columns and the first track in every gap are.
struct Frame<'a> {
    middles: Vec<f32>,
    starts: Vec<f32>,
    levels: Vec<f32>,
    tops: Vec<f32>,
    /// Of the columns.
    width: f32,
    spots: &'a [Spot],
    shapes: &'a [Shape],
}

impl Frame<'_> {
    fn middle(&self, step: usize) -> Point {
        let (y, x) = self.spots[step];
        (self.middles[x / 2], self.levels[y / 2])
    }
}

/// A straight part of a line.
#[derive(Clone, Copy)]
struct Run {
    upright: bool,
    /// The row or column of spots that it lies on.
    on: usize,
    from: usize,
    to: usize,
}

/// Runs that are drawn as one.
struct Bundle {
    members: Vec<(usize, usize)>,
    from: usize,
    to: usize,
    track: usize,
}

struct Lines<'a> {
    links: &'a [Link],
    runs: Vec<Vec<Run>>,
    /// Upright ones first, then level ones, with bundles in the order of their tracks. Gaps have even places and
    /// the middles of columns and rows odd ones, just as spots.
    gaps: Vec<Gap>,
    columns: usize,
    /// The size of what is written on every link.
    labels: Vec<(f32, f32)>,
}

struct Gap {
    middle: bool,
    bundles: Vec<Bundle>,
}

impl Gap {
    /// Every bundle gets the first track behind those before it that lie next to it.
    fn settle(&mut self) {
        let middle = self.middle;
        for index in 0..self.bundles.len() {
            let (done, rest) = self.bundles.split_at_mut(index);
            let own = &mut rest[0];
            let next = done
                .iter()
                .filter(|other| beside(middle, other, own))
                .map(|other| other.track + 1);
            own.track = next.max().unwrap_or(0);
        }
    }

    fn tracks(&self) -> usize {
        let tracks = self.bundles.iter().map(|bundle| bundle.track + 1);
        tracks.max().unwrap_or(0)
    }

    /// All bundles that lie next to one, or next to those.
    fn group(&self, first: usize) -> Vec<usize> {
        let mut group = vec![first];
        let mut next = 0;
        while let Some(one) = group.get(next).copied() {
            next += 1;
            for other in 0..self.bundles.len() {
                if !group.contains(&other)
                    && beside(self.middle, &self.bundles[one], &self.bundles[other])
                {
                    group.push(other);
                }
            }
        }
        group
    }
}

/// Lines that meet at a step are not in each other's way, as they end there.
fn beside(middle: bool, one: &Bundle, other: &Bundle) -> bool {
    if middle {
        one.from < other.to && other.from < one.to
    } else {
        one.from <= other.to && other.from <= one.to
    }
}

impl<'a> Lines<'a> {
    fn new(links: &'a [Link], ways: &[Vec<Spot>], rows: usize, columns: usize) -> Self {
        let runs: Vec<Vec<Run>> = ways.iter().map(|way| runs(way)).collect();
        let places = (0..=2 * columns).chain(0..=2 * rows);
        let gaps = places.map(|on| Gap {
            middle: on % 2 == 1,
            bundles: Vec::new(),
        });
        let mut gaps: Vec<Gap> = gaps.collect();
        for (link, own) in runs.iter().enumerate() {
            for (index, run) in own.iter().enumerate() {
                let gap = &mut gaps[place(run.upright, run.on, columns)].bundles;
                let (from, to) = (run.from.min(run.to), run.from.max(run.to));
                let fits = |bundle: &&mut Bundle| {
                    let mut members = bundle.members.iter();
                    let others = members.clone().map(|(link, run)| &runs[*link][*run]);
                    let meets = others.clone().any(|other| {
                        other.from.min(other.to) < to && other.from.max(other.to) > from
                    });
                    let along = others
                        .clone()
                        .all(|other| (other.from < other.to) == (run.from < run.to));
                    meets
                        && along
                        && members.all(|(other, _)| friends(&links[link], &links[*other]))
                };
                if let Some(bundle) = gap.iter_mut().find(fits) {
                    bundle.members.push((link, index));
                    bundle.from = bundle.from.min(from);
                    bundle.to = bundle.to.max(to);
                } else {
                    gap.push(Bundle {
                        members: vec![(link, index)],
                        from,
                        to,
                        track: 0,
                    });
                }
            }
        }
        for gap in &mut gaps {
            gap.settle();
        }
        Self {
            labels: vec![(0.0, 0.0); links.len()],
            links,
            runs,
            gaps,
            columns,
        }
    }

    /// How many tracks a gap has at most, whatever their order.
    fn count(&self, upright: bool, index: usize) -> usize {
        self.gaps[place(upright, 2 * index, self.columns)].tracks()
    }

    /// The largest label on the lines of a group where they leave their steps.
    fn written(&self, gap: &Gap, group: &[usize]) -> (f32, f32) {
        let members = group
            .iter()
            .flat_map(|bundle| &gap.bundles[*bundle].members);
        let first = members.filter(|(_, run)| *run == 0);
        first.fold((0.0, 0.0), |(width, height), (link, _)| {
            let (own, tall) = self.labels[*link];
            (own.max(width), tall.max(height))
        })
    }

    /// How far a line is from the middle of its row or column, with others beside it.
    fn off(&self, gap: &Gap, bundle: usize, upright: bool, width: f32) -> f32 {
        let group = gap.group(bundle);
        let tracks = group.iter().map(|one| gap.bundles[*one].track).max();
        let tracks = tracks.unwrap_or(0) as f32;
        if tracks == 0.0 {
            return 0.0;
        }
        let (wide, tall) = self.written(gap, &group);
        let own = gap.bundles[bundle].track as f32;
        if upright {
            // Labels stand to the right of their lines.
            let wide = if wide > 0.0 { wide + LABEL_ROOM } else { 0.0 };
            let most = (width - 24.0 - wide).max(APART) / tracks;
            let apart = wide.max(APART).min(most);
            own * apart - (tracks * apart + wide) / 2.0
        } else {
            let apart = (tall + 6.0).max(APART_LEVEL);
            (own - tracks / 2.0) * apart
        }
    }

    /// How wide a step has to be for the labels below it.
    fn breadth(&self) -> f32 {
        let columns = (0..self.columns).map(|column| &self.gaps[place(true, 2 * column + 1, 0)]);
        let widths = columns.flat_map(|gap| {
            (0..gap.bundles.len()).map(|bundle| {
                let group = gap.group(bundle);
                let tracks = group.iter().map(|one| gap.bundles[*one].track).max();
                match (tracks.unwrap_or(0), self.written(gap, &group).0) {
                    (_, 0.0) => 0.0,
                    // It begins in the middle, and may end where the lines beside the step begin.
                    (0, wide) => 2.0 * (wide + 6.0 - ROOM),
                    (tracks, wide) => (tracks + 1) as f32 * (wide + LABEL_ROOM) + 24.0,
                }
            })
        });
        widths.fold(0.0, f32::max)
    }

    /// The distance from the first to the last of the lines at a side in this row.
    fn side(&self, row: usize) -> f32 {
        let gap = &self.gaps[place(false, 2 * row + 1, self.columns)];
        let offs = (0..gap.bundles.len()).map(|bundle| self.off(gap, bundle, false, 0.0));
        2.0 * offs.map(f32::abs).fold(0.0, f32::max)
    }

    /// Small steps stand where their line is.
    fn middle(&self, step: usize, frame: &Frame) -> Point {
        let (mut x, mut y) = frame.middle(step);
        if matches!(frame.shapes[step].kind, Kind::First | Kind::Last) {
            for (link, own) in self.links.iter().enumerate().rev() {
                let run = if link_is(own, step, true) {
                    0
                } else if link_is(own, step, false) {
                    self.runs[link].len() - 1
                } else {
                    continue;
                };
                if self.runs[link][run].upright {
                    x = self.at(link, run, frame);
                } else {
                    y = self.at(link, run, frame);
                }
            }
        }
        (x, y)
    }

    /// Where a run lies: across for an upright one, and down for a level one.
    fn at(&self, link: usize, index: usize, frame: &Frame) -> f32 {
        let run = self.runs[link][index];
        let half = run.on / 2;
        let gap = &self.gaps[place(run.upright, run.on, self.columns)];
        let mut own = gap.bundles.iter();
        let own = own.position(|bundle| bundle.members.contains(&(link, index)));
        let own = own.expect("every run is in a bundle");
        if gap.middle {
            let off = self.off(gap, own, run.upright, frame.width);
            return off
                + if run.upright {
                    frame.middles[half]
                } else {
                    frame.levels[half]
                };
        }
        let track = gap.bundles[own].track as f32 * TRACK;
        if run.upright {
            frame.starts[half] + track
        } else {
            frame.tops[half] + track
        }
    }

    fn path(&self, link: usize, frame: &Frame) -> Vec<Point> {
        let runs = &self.runs[link];
        let port = |step: usize, index: usize, forward: bool| {
            let (x, y) = self.middle(step, frame);
            let sign = if forward { 1.0 } else { -1.0 };
            let (upright, at) = (runs[index].upright, self.at(link, index, frame));
            let edge = |off: f32| sign * frame.shapes[step].edge(upright, off);
            if upright {
                (at, y + edge(at - x))
            } else {
                (x + edge(at - y), at)
            }
        };
        let (first, last) = (runs[0], runs[runs.len() - 1]);
        let own = &self.links[link];
        let mut path = vec![port(own.from, 0, first.to > first.from)];
        let places: Vec<f32> = (0..runs.len())
            .map(|run| self.at(link, run, frame))
            .collect();
        for (pair, run) in places.windows(2).zip(&runs[1..]) {
            path.push(if run.upright {
                (pair[1], pair[0])
            } else {
                (pair[0], pair[1])
            });
        }
        path.push(port(own.to, runs.len() - 1, last.to < last.from));
        path
    }

    /// Orders the tracks in every gap so that lines cross as little as possible.
    fn untangle(&mut self, frame: &Frame, labels: &[Label]) -> usize {
        let mut best = self.tangle(frame, labels);
        for _ in 0..3 {
            let before = best;
            for gap in 0..self.gaps.len() {
                let count = self.gaps[gap].bundles.len();
                let tracks = self.gaps[gap].tracks();
                for (one, other) in
                    (0..count).flat_map(|one| (0..one).map(move |other| (other, one)))
                {
                    if best == 0 {
                        return best;
                    }
                    self.gaps[gap].bundles.swap(one, other);
                    self.gaps[gap].settle();
                    let now = self.gaps[gap].tracks();
                    let cost = if now > tracks {
                        usize::MAX
                    } else {
                        self.tangle(frame, labels)
                    };
                    if cost < best {
                        best = cost;
                    } else {
                        self.gaps[gap].bundles.swap(one, other);
                        self.gaps[gap].settle();
                    }
                }
            }
            if best == before {
                break;
            }
        }
        best
    }

    /// How many lines cross, some more for those that run through a text, and many more for those that lie on each other.
    fn tangle(&self, frame: &Frame, labels: &[Label]) -> usize {
        let paths: Vec<Vec<Point>> = (0..self.links.len())
            .map(|link| self.path(link, frame))
            .collect();
        let mut cost = 0;
        for (index, one) in paths.iter().enumerate() {
            for (other_index, other) in paths[..index].iter().enumerate() {
                let friends = friends(&self.links[index], &self.links[other_index]);
                for a in one.windows(2) {
                    for b in other.windows(2) {
                        cost += match meet(a, b) {
                            Meeting::Cross => 1,
                            Meeting::Overlap if !friends => OVERLAP,
                            _ => 0,
                        };
                    }
                }
            }
        }
        for label in labels {
            let lines = paths.iter().flat_map(|path| path.windows(2));
            let crossed = lines.filter(|line| label.is_crossed(paths[label.link][0], line));
            cost += crossed.count() * HIDDEN;
        }
        cost
    }
}

enum Meeting {
    None,
    Cross,
    Overlap,
}

fn meet(a: &[Point], b: &[Point]) -> Meeting {
    let upright = |line: &[Point]| (line[0].0 - line[1].0).abs() < 0.1;
    let within = |value: f32, one: f32, other: f32| {
        value > one.min(other) + 0.5 && value < one.max(other) - 0.5
    };
    let along = |a: (f32, f32), b: (f32, f32)| {
        a.0.min(a.1) < b.0.max(b.1) - 0.5 && b.0.min(b.1) < a.0.max(a.1) - 0.5
    };
    match (upright(a), upright(b)) {
        (true, true) => {
            if (a[0].0 - b[0].0).abs() < 2.0 && along((a[0].1, a[1].1), (b[0].1, b[1].1)) {
                Meeting::Overlap
            } else {
                Meeting::None
            }
        }
        (false, false) => {
            if (a[0].1 - b[0].1).abs() < 2.0 && along((a[0].0, a[1].0), (b[0].0, b[1].0)) {
                Meeting::Overlap
            } else {
                Meeting::None
            }
        }
        (true, false) => {
            if within(a[0].0, b[0].0, b[1].0) && within(b[0].1, a[0].1, a[1].1) {
                Meeting::Cross
            } else {
                Meeting::None
            }
        }
        (false, true) => meet(b, a),
    }
}

/// Where a gap or a middle is in the list of all of them.
fn place(upright: bool, on: usize, columns: usize) -> usize {
    if upright { on } else { on + 2 * columns + 1 }
}

fn link_is(link: &Link, step: usize, from: bool) -> bool {
    step == if from { link.from } else { link.to }
}

fn runs(way: &[Spot]) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    for pair in way.windows(2) {
        let upright = pair[0].1 == pair[1].1;
        match runs.last_mut() {
            Some(run) if run.upright == upright => {
                run.to = if upright { pair[1].0 } else { pair[1].1 };
            }
            _ => runs.push(if upright {
                Run {
                    upright,
                    on: pair[0].1,
                    from: pair[0].0,
                    to: pair[1].0,
                }
            } else {
                Run {
                    upright,
                    on: pair[0].0,
                    from: pair[0].1,
                    to: pair[1].1,
                }
            }),
        }
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_process_goes_straight_down() {
        let text = "Bắt đầu -> 1 -> 2 -> 3 -> Kết thúc\n1: A\n2: B\n3: C";
        let chart = Flowchart::parse(text).unwrap();
        let (picture, tangle) = arrange(&chart);
        assert_eq!(tangle, 0);
        assert!(picture.height > picture.width, "{picture:?}");
    }

    /// Any chart can be drawn, and its lines never lie on each other or on a step.
    #[test]
    fn lines_can_be_told_apart() {
        let mut seed = 7_u64;
        let mut random = move |below: usize| {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as usize % below
        };
        for _ in 0..60 {
            let (count, lanes) = (3 + random(12), 1 + random(5));
            let mut text = String::new();
            for step in 0..count {
                let question = if step % 3 == 2 { "?" } else { "" };
                let lane = random(lanes);
                text.push_str(&format!(
                    "[L{lane}]\nB{step}: Kiểm tra hồ sơ {step}{question}\n"
                ));
            }
            text.push_str("Bắt đầu -> B0\n");
            for step in 0..count - 1 {
                text.push_str(&format!("B{step} -> B{}\n", step + 1));
                // Every decision has two or three branches, some of which lead back.
                for _ in 0..usize::from(step % 3 == 2) * (1 + random(2)) {
                    let other = random(count);
                    if other != step && other != step + 1 {
                        text.push_str(&format!("B{step} -> B{other}: Không\n"));
                    }
                }
            }
            text.push_str(&format!("B{} -> Kết thúc\n", count - 1));
            let chart = Flowchart::parse(&text).unwrap();
            CROSSED.take();
            let (picture, tangle) = arrange(&chart);
            assert_eq!(CROSSED.take(), [""; 0], "{text}");
            assert!(tangle < OVERLAP, "{tangle}:\n{text}");
            assert!(picture.width < 1400.0, "{}:\n{text}", picture.width);
        }
    }

    /// States have many more lines than steps.
    #[test]
    fn changes_can_be_told_apart() {
        let mut seed = 11_u64;
        let mut random = move |below: usize| {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as usize % below
        };
        let events = [
            "Hủy",
            "Ghi nhận mất",
            "Trả sách [có người đặt]",
            "Giao không thành công 3 lần",
        ];
        let mut hidden = 0;
        for _ in 0..200 {
            let count = 3 + random(8);
            let mut text = String::from("Bắt đầu -> S0\n");
            for state in 0..count {
                let next = (state + 1) % count;
                text.push_str(&format!("S{state} -> S{next}: Nhân viên duyệt\n"));
            }
            for _ in 0..random(count) {
                let (from, to) = (random(count), random(count));
                let event = events[random(events.len())];
                text.push_str(&format!("S{from} -> S{to}: {event}\n"));
            }
            text.push_str(&format!("S{} -> Kết thúc\n", count - 1));
            let states = crate::States::parse(&text).unwrap();
            let (picture, tangle) = arrange(&states.chart());
            let crossed = CROSSED.take();
            if !crossed.is_empty() {
                println!("{crossed:?}\n{text}");
                hidden += 1;
            }
            assert!(tangle < OVERLAP, "{tangle}:\n{text}");
            assert!(picture.width < 1700.0, "{}:\n{text}", picture.width);
        }
        assert_eq!(hidden, 0);
    }
}
