//! Finds places for boxes and the lines between them. Boxes stand in rows. A label has a place of its own in a row
//! between them, and lines only turn between two rows, so nothing is ever drawn across a box or a label.

use crate::canvas::Point;

/// Between two boxes, and between anything else in a row.
const BOXES: f32 = 30.0;
const GAP: f32 = 14.0;
/// Between two lines that run next to each other.
const TRACK: f32 = 11.0;
/// Two lines closer than this look like one.
const NEAR: f32 = 7.0;
/// Room for what stands at the end of a line.
const END: f32 = 24.0;
const PORT: f32 = 18.0;
const CORNER: f32 = 14.0;
/// What fits on a page, in the units of a drawing.
const PAGE: (f32, f32) = (660.0, 860.0);

pub struct Edge {
    pub from: usize,
    pub to: usize,
    /// Width and height of its label.
    pub label: (f32, f32),
    /// Widths of what is written at both ends.
    pub tags: (f32, f32),
    /// Whether its end belongs below its start.
    pub down: bool,
}

pub struct Route {
    pub points: Vec<Point>,
    /// The middle of the label.
    pub label: Point,
}

pub struct Places {
    /// The middles of the boxes, which may have become wider.
    pub boxes: Vec<(Point, (f32, f32))>,
    /// As many as there are edges, each from its start to its end.
    pub routes: Vec<Route>,
    pub size: (f32, f32),
    crossings: usize,
}

impl Places {
    /// Leaves room on all sides.
    pub fn shift(&mut self, margin: f32) {
        let boxes = self.boxes.iter_mut().map(|(middle, _)| middle);
        let routes = self.routes.iter_mut();
        let routes = routes.flat_map(|route| route.points.iter_mut().chain([&mut route.label]));
        for (x, y) in boxes.chain(routes) {
            *x += margin;
            *y += margin;
        }
    }
}

pub fn place(sizes: &[(f32, f32)], edges: &[Edge]) -> Places {
    let mut sizes = sizes.to_vec();
    let mut loops = vec![0.0; sizes.len()];
    for edge in edges.iter().filter(|edge| edge.from == edge.to) {
        loops[edge.from] = 26.0 + edge.label.0;
        sizes[edge.from].1 = sizes[edge.from].1.max(edge.label.1 + 20.0);
    }
    let widest = sizes.iter().map(|size| size.0).fold(0.0, f32::max);
    let mut best: Option<(f32, Places)> = None;
    let mut seen: Vec<Vec<usize>> = Vec::new();
    for cap in [420.0, 560.0, 700.0, 860.0, 1050.0] {
        if cap < widest && cap < 1000.0 {
            continue;
        }
        let rows = rows(&sizes, edges, cap);
        if seen.contains(&rows) {
            continue;
        }
        let found = Layout::new(&sizes, &loops, edges, &rows).finish(edges, &loops);
        seen.push(rows);
        let shrink = (found.size.0 / PAGE.0).max(found.size.1 / PAGE.1).max(1.0);
        let area = found.size.0 * found.size.1 / (PAGE.0 * PAGE.1);
        let cost = shrink * (1.0 + 0.03 * found.crossings as f32) + 0.1 * area;
        if best.as_ref().is_none_or(|(known, _)| cost < *known) {
            best = Some((cost, found));
        }
    }
    best.expect("the last width is always tried").1
}

/// The row of every box: short lines, and no row wider than `cap` if that can be.
fn rows(sizes: &[(f32, f32)], edges: &[Edge], cap: f32) -> Vec<usize> {
    let count = sizes.len();
    let edges: Vec<(usize, usize, bool)> = edges
        .iter()
        .filter(|edge| edge.from != edge.to)
        .map(|edge| (edge.from, edge.to, edge.down))
        .collect();
    // As written, every box below those that lead to it.
    let mut rows = vec![0; count];
    let mut order = Vec::new();
    let mut state = vec![0_u8; count];
    for start in 0..count {
        visit(start, &edges, &mut state, &mut order);
    }
    order.reverse();
    let mut at = vec![0; count];
    for (index, node) in order.iter().enumerate() {
        at[*node] = index;
    }
    for node in &order {
        for (from, to, _) in &edges {
            if from == node && at[*from] < at[*to] {
                rows[*to] = rows[*to].max(rows[*from] + 1);
            }
        }
    }
    let cost = |rows: &[usize]| {
        let mut cost = 0.0;
        for (from, to, down) in &edges {
            cost += match rows[*from].abs_diff(rows[*to]) {
                0 => 1000.0,
                span => (span - 1) as f32 * 4.0,
            };
            if *down && rows[*from] > rows[*to] {
                cost += 5.0;
            }
        }
        for row in 0..=count {
            let own = || (0..count).filter(|index| rows[*index] == row);
            let width: f32 = own().map(|index| sizes[index].0 + BOXES).sum();
            if width > 0.0 {
                cost += 0.5;
            }
            if width > cap && own().count() > 1 {
                cost += (width - cap) / 12.0;
            }
        }
        cost
    };
    let mut now = cost(&rows);
    for _ in 0..12 {
        let before = now;
        for index in 0..count {
            for row in 0..=count.min(12) {
                let old = std::mem::replace(&mut rows[index], row);
                let next = cost(&rows);
                if next < now - 0.01 {
                    now = next;
                } else {
                    rows[index] = old;
                }
            }
            for other in 0..index {
                rows.swap(index, other);
                let next = cost(&rows);
                if next < now - 0.01 {
                    now = next;
                } else {
                    rows.swap(index, other);
                }
            }
        }
        if now >= before {
            break;
        }
    }
    let mut used = rows.clone();
    used.sort_unstable();
    used.dedup();
    let place = |row: &usize| used.binary_search(row).unwrap_or_default();
    rows.iter().map(place).collect()
}

fn visit(node: usize, edges: &[(usize, usize, bool)], state: &mut [u8], order: &mut Vec<usize>) {
    if state[node] != 0 {
        return;
    }
    state[node] = 1;
    for (_, to, _) in edges.iter().rev().filter(|edge| edge.0 == node) {
        visit(*to, edges, state, order);
    }
    order.push(node);
}

/// Something with a place in a row: a box, a label or a line that passes.
struct Item {
    row: usize,
    width: f32,
    height: f32,
    boxed: bool,
    x: f32,
}

/// A piece of a line, from one row to the next.
struct Link {
    edge: usize,
    /// Upper and lower end.
    ends: [usize; 2],
    x: [f32; 2],
    /// Of the texts at its ends.
    tags: [f32; 2],
}

struct Layout {
    items: Vec<Item>,
    links: Vec<Link>,
    /// Items from left to right. Boxes stand in the even rows.
    rows: Vec<Vec<usize>>,
    /// Links above and below each item.
    around: Vec<[Vec<usize>; 2]>,
    /// Item of the label of each edge.
    labels: Vec<usize>,
    crossings: usize,
}

impl Layout {
    fn new(sizes: &[(f32, f32)], loops: &[f32], edges: &[Edge], rows: &[usize]) -> Self {
        let count = rows.iter().max().map_or(1, |last| last * 2 + 1);
        let mut layout = Self {
            items: Vec::new(),
            links: Vec::new(),
            rows: vec![Vec::new(); count],
            around: Vec::new(),
            labels: vec![usize::MAX; edges.len()],
            crossings: 0,
        };
        for (index, size) in sizes.iter().enumerate() {
            layout.add(rows[index] * 2, size.0 + loops[index], size.1, true);
        }
        let mut widths = vec![0.0; count];
        for (index, edge) in edges.iter().enumerate() {
            if edge.from == edge.to {
                continue;
            }
            let down = rows[edge.from] < rows[edge.to];
            let (top, bottom, tags) = if down {
                (edge.from, edge.to, [edge.tags.0, edge.tags.1])
            } else {
                (edge.to, edge.from, [edge.tags.1, edge.tags.0])
            };
            let (first, last) = (rows[top] * 2, rows[bottom] * 2);
            // The label goes where there is most room.
            let between = (first + 1..last).step_by(2);
            let row = between.min_by(|a, b| f32::total_cmp(&widths[*a], &widths[*b]));
            let row = row.unwrap_or(first + 1);
            widths[row] += edge.label.0 + GAP;
            let mut upper = top;
            for at in first + 1..=last {
                let lower = if at == last {
                    bottom
                } else if at == row {
                    layout.labels[index] = layout.items.len();
                    layout.add(at, edge.label.0.max(2.0), edge.label.1, false)
                } else {
                    layout.add(at, 2.0, 0.0, false)
                };
                let link = layout.links.len();
                layout.links.push(Link {
                    edge: index,
                    ends: [upper, lower],
                    x: [0.0; 2],
                    tags: [
                        if at == first + 1 { tags[0] } else { 0.0 },
                        if at == last { tags[1] } else { 0.0 },
                    ],
                });
                layout.around[upper][1].push(link);
                layout.around[lower][0].push(link);
                upper = lower;
            }
        }
        for (index, item) in layout.items.iter_mut().enumerate().take(sizes.len()) {
            for side in &layout.around[index] {
                let room: f32 = side.iter().map(|link| layout.links[*link].room()).sum();
                item.width = item.width.max(room + CORNER * 2.0 + loops[index]);
            }
        }
        layout.order();
        layout.settle(loops);
        layout
    }

    fn add(&mut self, row: usize, width: f32, height: f32, boxed: bool) -> usize {
        self.items.push(Item {
            row,
            width,
            height,
            boxed,
            x: 0.0,
        });
        self.around.push([Vec::new(), Vec::new()]);
        self.rows[row].push(self.items.len() - 1);
        self.items.len() - 1
    }

    /// Finds an order with few crossings.
    fn order(&mut self) {
        let mut best = (usize::MAX, self.rows.clone());
        let mut seed = 7_u32;
        for round in 0..10 {
            if round > 0 {
                for row in &mut self.rows {
                    for index in (1..row.len()).rev() {
                        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                        row.swap(index, (seed >> 16) as usize % (index + 1));
                    }
                }
            }
            for sweep in 0..12 {
                let down = sweep % 2 == 0;
                self.sort(down);
                self.swap();
                let crossings = self.count();
                if crossings < best.0 {
                    best = (crossings, self.rows.clone());
                }
                if best.0 == 0 {
                    break;
                }
            }
            if best.0 == 0 {
                break;
            }
        }
        (self.crossings, self.rows) = best;
    }

    fn places(&self) -> Vec<f32> {
        let mut places = vec![0.0; self.items.len()];
        for row in &self.rows {
            for (index, item) in row.iter().enumerate() {
                places[*item] = (index as f32 + 0.5) / row.len() as f32;
            }
        }
        places
    }

    /// Puts everything near what it is connected to in the row before.
    fn sort(&mut self, down: bool) {
        let mut places = self.places();
        let side = usize::from(!down);
        let count = self.rows.len();
        for step in 1..count {
            let row = if down { step } else { count - 1 - step };
            let wish = |item: &usize| {
                let own = &self.around[*item][side];
                let sum: f32 = own
                    .iter()
                    .map(|link| places[self.links[*link].ends[side]])
                    .sum();
                if own.is_empty() {
                    places[*item]
                } else {
                    sum / own.len() as f32
                }
            };
            let mut sorted: Vec<(f32, usize)> = self.rows[row]
                .iter()
                .map(|item| (wish(item), *item))
                .collect();
            sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
            let length = sorted.len() as f32;
            for (index, (_, item)) in sorted.iter().enumerate() {
                places[*item] = (index as f32 + 0.5) / length;
            }
            self.rows[row] = sorted.into_iter().map(|(_, item)| item).collect();
        }
    }

    /// Swaps neighbours as long as that helps.
    fn swap(&mut self) {
        for _ in 0..6 {
            let mut better = false;
            let places = self.places();
            for row in 0..self.rows.len() {
                for index in 1..self.rows[row].len() {
                    let (left, right) = (self.rows[row][index - 1], self.rows[row][index]);
                    let crossed = |a: usize, b: usize| {
                        let mut count = 0;
                        for side in 0..2 {
                            for one in &self.around[a][side] {
                                for two in &self.around[b][side] {
                                    let far = |link: &usize| places[self.links[*link].ends[side]];
                                    count += usize::from(far(one) > far(two));
                                }
                            }
                        }
                        count
                    };
                    if crossed(right, left) < crossed(left, right) {
                        self.rows[row].swap(index - 1, index);
                        better = true;
                    }
                }
            }
            if !better {
                break;
            }
        }
    }

    fn count(&self) -> usize {
        let places = self.places();
        let mut rows = vec![Vec::new(); self.rows.len()];
        for link in &self.links {
            let [upper, lower] = link.ends;
            rows[self.items[upper].row].push((places[upper], places[lower]));
        }
        let mut count = 0;
        for links in rows {
            for (index, one) in links.iter().enumerate() {
                let crossing = |two: &&(f32, f32)| (one.0 - two.0) * (one.1 - two.1) < 0.0;
                count += links[..index].iter().filter(crossing).count();
            }
        }
        count
    }

    /// Moves everything to where its lines are short and straight.
    fn settle(&mut self, loops: &[f32]) {
        for row in self.rows.clone() {
            let mut x = 0.0;
            let widths: f32 = row.iter().map(|item| self.items[*item].width + GAP).sum();
            for item in row {
                self.items[item].x = x - widths / 2.0 + self.items[item].width / 2.0;
                x += self.items[item].width + GAP;
            }
        }
        self.connect(loops);
        const SWEEPS: usize = 60;
        for sweep in 0..SWEEPS {
            let count = self.rows.len();
            for step in 0..count {
                let row = if sweep % 2 == 0 {
                    step
                } else {
                    count - 1 - step
                };
                let mut wishes = Vec::new();
                for item in &self.rows[row] {
                    let (mut sum, mut weight) = (self.items[*item].x * 0.02, 0.02);
                    for side in 0..2 {
                        // At first only one side pulls, which untangles more.
                        if sweep < SWEEPS / 2
                            && side != sweep % 2
                            && !self.around[*item][1 - side].is_empty()
                        {
                            continue;
                        }
                        for link in &self.around[*item][side] {
                            let link = &self.links[*link];
                            let far = &self.items[link.ends[side]];
                            let own = if far.boxed { 1.0 } else { 4.0 };
                            // Where the line leaves this item, measured from its middle.
                            let off = link.x[1 - side] - self.items[*item].x;
                            sum += (link.x[side] - off) * own;
                            weight += own;
                        }
                    }
                    wishes.push((sum / weight, weight));
                }
                let gaps: Vec<f32> = self.rows[row]
                    .windows(2)
                    .map(|pair| {
                        let [a, b] = [&self.items[pair[0]], &self.items[pair[1]]];
                        let gap = if a.boxed && b.boxed { BOXES } else { GAP };
                        (a.width + b.width) / 2.0 + gap
                    })
                    .collect();
                let places = spread(&wishes, &gaps, f32::MIN, f32::MAX);
                for (item, x) in self.rows[row].clone().into_iter().zip(places) {
                    self.items[item].x = x;
                }
                self.connect(loops);
            }
        }
        self.straighten(loops);
    }

    /// Moves the ends of lines at boxes a little where that makes them straight.
    fn straighten(&mut self, loops: &[f32]) {
        for link in 0..self.links.len() {
            for end in 0..2 {
                let [x, wish] = [self.links[link].x[end], self.links[link].x[1 - end]];
                let item = self.links[link].ends[end];
                let own = &self.items[item];
                if !own.boxed || x == wish || (x - wish).abs() > PORT {
                    continue;
                }
                let own_loop = loops.get(item).copied().unwrap_or_default();
                let tag = self.links[link].tags[end];
                let left = own.x - own.width / 2.0 + CORNER / 2.0;
                let right = own.x + own.width / 2.0 - own_loop - (CORNER / 2.0).max(tag);
                let free = self.around[item][1 - end].iter().all(|other| {
                    let far = &self.links[*other];
                    let room = if far.x[end] < wish {
                        far.tags[end]
                    } else {
                        tag
                    };
                    // Nobody changes places, and nobody comes too close.
                    *other == link
                        || ((far.x[end] - wish).abs() >= 14.0 + room
                            && (far.x[end] < wish) == (far.x[end] < x))
                });
                if free && (left..=right).contains(&wish) {
                    self.links[link].x[end] = wish;
                }
            }
        }
    }

    /// Finds where the lines leave the boxes. They pass through the middle of everything else.
    fn connect(&mut self, loops: &[f32]) {
        for item in 0..self.items.len() {
            for side in 0..2 {
                let end = 1 - side;
                let (x, width) = (self.items[item].x, self.items[item].width);
                if !self.items[item].boxed {
                    for link in self.around[item][side].clone() {
                        self.links[link].x[end] = x;
                    }
                    continue;
                }
                let far = |link: &usize| self.items[self.links[*link].ends[side]].x;
                let mut own = self.around[item][side].clone();
                own.sort_by(|a, b| far(a).total_cmp(&far(b)));
                let wishes: Vec<_> = own.iter().map(|link| (far(link), 1.0)).collect();
                let rooms: Vec<_> = own.iter().map(|link| self.links[*link].room()).collect();
                let gaps = &rooms[..rooms.len().saturating_sub(1)];
                let left = x - width / 2.0 + CORNER;
                let right = x + width / 2.0
                    - CORNER.max(rooms.last().map_or(0.0, |room| room - 6.0))
                    - loops.get(item).copied().unwrap_or_default();
                let places = spread(&wishes, gaps, left, right);
                for (link, x) in own.into_iter().zip(places) {
                    self.links[link].x[end] = x;
                }
            }
        }
    }

    fn finish(self, edges: &[Edge], loops: &[f32]) -> Places {
        let mut paths: Vec<Vec<Vec<Point>>> = edges.iter().map(|_| Vec::new()).collect();
        let mut middles = vec![0.0; self.items.len()];
        let mut y = 0.0;
        let boxed = |row: usize| self.rows[row].iter().any(|item| self.items[*item].boxed);
        for row in 0..self.rows.len() {
            let own = self.rows[row].iter();
            let height = own.map(|item| self.items[*item].height).fold(0.0, f32::max);
            for item in &self.rows[row] {
                middles[*item] = y + height / 2.0;
            }
            let (top, bottom) = (y, y + height);
            if row + 1 == self.rows.len() {
                y = bottom;
                break;
            }
            let links = self.links.iter();
            let links: Vec<&Link> = links
                .filter(|link| self.items[link.ends[0]].row == row)
                .collect();
            let turns = tracks(&links);
            let deepest = turns.iter().flatten().map(|turn| turn.1).max();
            let start = bottom + if boxed(row) { END } else { 5.0 };
            let tracks = deepest.map_or(0.0, |last| last as f32 * TRACK);
            y = start + tracks + if boxed(row + 1) { END } else { 5.0 };
            for (link, turns) in links.iter().zip(&turns) {
                // Boxes in a row may be lower than the row.
                let item = &self.items[link.ends[0]];
                let from = if item.boxed {
                    middles[link.ends[0]] + item.height / 2.0
                } else {
                    top
                };
                let mut path = vec![(link.x[0], from)];
                let mut x = link.x[0];
                for (next, track) in turns {
                    let at = start + *track as f32 * TRACK;
                    path.extend([(x, at), (*next, at)]);
                    x = *next;
                }
                path.push((x, y));
                paths[link.edge].push(path);
            }
        }
        // The last piece of a line ends at its box, which may be lower than its row.
        for link in &self.links {
            let item = &self.items[link.ends[1]];
            if item.boxed {
                let end = paths[link.edge].last_mut().and_then(|path| path.last_mut());
                if let Some(end) = end {
                    end.1 = middles[link.ends[1]] - item.height / 2.0;
                }
            }
        }
        let mut routes: Vec<Route> = Vec::new();
        for (index, edge) in edges.iter().enumerate() {
            if edge.from == edge.to {
                let item = &self.items[edge.from];
                let right = item.x + item.width / 2.0 - loops[edge.from];
                let (y, high) = (middles[edge.from], (edge.label.1 / 2.0 + 8.0).max(14.0));
                let far = right + 18.0;
                routes.push(Route {
                    points: vec![
                        (right, y - high),
                        (far, y - high),
                        (far, y + high),
                        (right, y + high),
                    ],
                    label: (far + 6.0 + edge.label.0 / 2.0, y),
                });
                continue;
            }
            let mut points: Vec<Point> = Vec::new();
            for point in paths[index].iter().flatten() {
                if let [.., before, last] = &points[..]
                    && (before.0 - last.0).abs() < 0.05
                    && (last.0 - point.0).abs() < 0.05
                {
                    points.pop();
                }
                points.push(*point);
            }
            if points.first().map(|first| first.1) > points.last().map(|last| last.1) {
                points.reverse();
            }
            let item = self.labels[index];
            let down = middles[edge.from] < middles[edge.to];
            if !down {
                points.reverse();
            }
            routes.push(Route {
                points,
                label: (self.items[item].x, middles[item]),
            });
        }
        let boxes = loops.iter().enumerate().map(|(index, own)| {
            let item = &self.items[index];
            let size = (item.width - own, item.height);
            ((item.x - own / 2.0, middles[index]), size)
        });
        let mut places = Places {
            boxes: boxes.collect(),
            routes,
            size: (0.0, y),
            crossings: self.crossings,
        };
        let items = self.items.iter();
        let sides = items.flat_map(|item| [item.x - item.width / 2.0, item.x + item.width / 2.0]);
        let points = places.routes.iter().flat_map(|route| &route.points);
        let xs: Vec<f32> = sides.chain(points.map(|point| point.0)).collect();
        let left = xs.iter().copied().fold(f32::MAX, f32::min);
        places.size.0 = xs.iter().copied().fold(f32::MIN, f32::max) - left;
        for (middle, _) in &mut places.boxes {
            middle.0 -= left;
        }
        for route in &mut places.routes {
            route.label.0 -= left;
            for point in &mut route.points {
                point.0 -= left;
            }
        }
        places
    }
}

impl Link {
    fn room(&self) -> f32 {
        let tag = self.tags[0].max(self.tags[1]);
        if tag > 0.0 { tag + 12.0 } else { PORT }
    }
}

/// The places closest to the wished ones that keep their order and their distances.
fn spread(wishes: &[(f32, f32)], gaps: &[f32], least: f32, most: f32) -> Vec<f32> {
    let mut before = vec![0.0; wishes.len()];
    for index in 1..wishes.len() {
        before[index] = before[index - 1] + gaps[index - 1];
    }
    // Groups that stand as close as they may: their place, weight and length.
    let mut groups: Vec<(f32, f32, usize)> = Vec::new();
    for ((wish, weight), before) in wishes.iter().zip(&before) {
        let mut group = (wish - before, *weight, 1);
        while let Some(last) = groups.last().filter(|last| last.0 > group.0) {
            let weight = last.1 + group.1;
            let place = (last.0 * last.1 + group.0 * group.1) / weight;
            group = (place, weight, last.2 + group.2);
            groups.pop();
        }
        groups.push(group);
    }
    let last = most - before.last().copied().unwrap_or_default();
    let places = groups
        .into_iter()
        .flat_map(|(place, _, count)| std::iter::repeat_n(place.min(last).max(least), count));
    places
        .zip(before)
        .map(|(place, before)| place + before)
        .collect()
}

/// Where each link turns between two rows: to which place, and on which track, counted from above.
fn tracks(links: &[&Link]) -> Vec<Vec<(f32, usize)>> {
    /// From one place to another, on one track.
    struct Piece {
        link: usize,
        from: f32,
        to: f32,
    }
    let mut pieces: Vec<Piece> = Vec::new();
    for (index, link) in links.iter().enumerate() {
        if (link.x[0] - link.x[1]).abs() > 0.05 {
            pieces.push(Piece {
                link: index,
                from: link.x[0],
                to: link.x[1],
            });
        }
    }
    loop {
        // Whoever comes down where another one goes on has to turn first.
        let first = |a: usize, b: usize| {
            let (one, two) = (&pieces[a], &pieces[b]);
            if one.link == two.link {
                a < b
            } else {
                (one.from - two.to).abs() < NEAR
            }
        };
        let mut track: Vec<Option<usize>> = vec![None; pieces.len()];
        loop {
            let mut moved = false;
            for index in 0..pieces.len() {
                if track[index].is_some() {
                    continue;
                }
                let above: Vec<usize> = (0..pieces.len())
                    .filter(|other| *other != index && first(*other, index))
                    .collect();
                if above.iter().any(|other| track[*other].is_none()) {
                    continue;
                }
                let least = above.iter().filter_map(|other| track[*other]);
                let mut at = least.max().map_or(0, |last| last + 1);
                let sides = |piece: &Piece| (piece.from.min(piece.to), piece.from.max(piece.to));
                let (left, right) = sides(&pieces[index]);
                while (0..pieces.len()).any(|other| {
                    let (start, end) = sides(&pieces[other]);
                    track[other] == Some(at) && start < right + NEAR && left < end + NEAR
                }) {
                    at += 1;
                }
                track[index] = Some(at);
                moved = true;
            }
            if !moved {
                break;
            }
        }
        // Two that wait for each other: one of them makes a turn more, at a place that nobody uses.
        if let Some(mut index) = track.iter().position(Option::is_none) {
            // It may only wait for the two, so go on to what it waits for.
            for _ in 0..pieces.len() {
                let above = (0..pieces.len()).find(|other| {
                    *other != index && track[*other].is_none() && first(*other, index)
                });
                index = above.unwrap_or(index);
            }
            let used: Vec<f32> = links
                .iter()
                .flat_map(|link| link.x)
                .chain(pieces.iter().flat_map(|piece| [piece.from, piece.to]))
                .collect();
            let middle = (pieces[index].from + pieces[index].to) / 2.0;
            let free = |x: &f32| used.iter().all(|used| (used - x).abs() >= NEAR + 1.0);
            let place = (0..2000)
                .flat_map(|step| [middle + step as f32, middle - step as f32])
                .find(free)
                .unwrap_or(middle);
            let to = std::mem::replace(&mut pieces[index].to, place);
            let link = pieces[index].link;
            pieces.insert(
                index + 1,
                Piece {
                    link,
                    from: place,
                    to,
                },
            );
            continue;
        }
        let mut turns = vec![Vec::new(); links.len()];
        for (piece, track) in pieces.iter().zip(track) {
            turns[piece.link].push((piece.to, track.unwrap_or_default()));
        }
        return turns;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn segments(route: &Route) -> impl Iterator<Item = (Point, Point)> {
        let pairs = route.points.windows(2);
        pairs.map(|pair| {
            let (a, b) = (pair[0], pair[1]);
            ((a.0.min(b.0), a.1.min(b.1)), (a.0.max(b.0), a.1.max(b.1)))
        })
    }

    /// Any diagram has to be readable, not only those that were looked at.
    #[test]
    fn nothing_is_covered_in_any_diagram() {
        let mut seed = 11_u32;
        let mut random = |below: usize| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) as usize % below
        };
        for round in 0..1000 {
            let count = 2 + random(9);
            let mut sizes = Vec::new();
            for _ in 0..count {
                sizes.push((60.0 + random(160) as f32, 30.0 + random(150) as f32));
            }
            let mut edges = Vec::new();
            for _ in 0..1 + random(count * 3 / 2) {
                let label = if random(3) == 0 {
                    (0.0, 0.0)
                } else {
                    (20.0 + random(110) as f32, 15.0 + random(20) as f32)
                };
                let tag = random(2) as f32 * 22.0;
                let (from, to) = (random(count), random(count));
                let again = |edge: &Edge| from == to && edge.from == from && edge.to == to;
                if !edges.iter().any(again) {
                    edges.push(Edge {
                        from,
                        to,
                        label,
                        tags: (tag, tag),
                        down: round % 2 == 1,
                    });
                }
            }
            let found = place(&sizes, &edges);
            let within = |middle: Point, size: (f32, f32), less: f32| {
                let (x, y) = (size.0 / 2.0 - less, size.1 / 2.0 - less);
                ((middle.0 - x, middle.1 - y), (middle.0 + x, middle.1 + y))
            };
            let mut taken: Vec<(usize, (Point, Point))> = Vec::new();
            for (middle, size) in &found.boxes {
                taken.push((usize::MAX, within(*middle, *size, 1.0)));
            }
            for (index, (edge, route)) in edges.iter().zip(&found.routes).enumerate() {
                if edge.label.0 > 0.0 {
                    taken.push((index, within(route.label, edge.label, 1.0)));
                }
            }
            let meet = |a: &(Point, Point), b: &(Point, Point)| {
                a.0.0 < b.1.0 && b.0.0 < a.1.0 && a.0.1 < b.1.1 && b.0.1 < a.1.1
            };
            for (index, one) in taken.iter().enumerate() {
                for two in &taken[..index] {
                    assert!(!meet(&one.1, &two.1), "{round}: {one:?} {two:?}");
                }
            }
            for (index, route) in found.routes.iter().enumerate() {
                for part in segments(route) {
                    for (own, area) in &taken {
                        assert!(
                            *own == index || !meet(&part, area),
                            "{round}: {index} {area:?}"
                        );
                    }
                    assert!(part.0.0 > -0.1 && part.1.0 < found.size.0 + 0.1);
                    // Two lines may cross, but not run on top of each other.
                    for other in &found.routes[..index] {
                        for far in segments(other) {
                            let along = |a: f32, b: f32, c: f32, d: f32| b.min(d) - a.max(c) > 1.0;
                            let flat = part.0.1 == part.1.1 && far.0.1 == far.1.1;
                            let tall = part.0.0 == part.1.0 && far.0.0 == far.1.0;
                            let same = (flat
                                && (part.0.1 - far.0.1).abs() < 4.0
                                && along(part.0.0, part.1.0, far.0.0, far.1.0))
                                || (tall
                                    && (part.0.0 - far.0.0).abs() < 4.0
                                    && along(part.0.1, part.1.1, far.0.1, far.1.1));
                            assert!(!same, "{round}: {index} {part:?} {far:?}");
                        }
                    }
                }
            }
        }
    }
}
