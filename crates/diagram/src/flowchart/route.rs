//! Finds ways for the arrows of a flowchart, along and between the rows and columns that its steps stand in.
//!
//! A spot counts in halves: cells have odd numbers, and the gaps between them even ones. Lines that share a gap get
//! their own track there later, but the middle of a cell has room for one line only.

use std::{cmp::Reverse, collections::BinaryHeap};

/// Row and column of a spot.
pub type Spot = (usize, usize);

pub struct Link {
    pub from: usize,
    pub to: usize,
    /// Leaves its step together with others. The branches of a decision do not.
    pub fork: bool,
    /// May lie beside another line where there is usually room for one only.
    pub share: bool,
    /// Goes back to an earlier step.
    pub back: bool,
}

pub struct Grid<'a> {
    pub rows: usize,
    pub columns: usize,
    /// The spot of every step.
    pub spots: &'a [Spot],
}

pub struct Routes {
    pub ways: Vec<Vec<Spot>>,
    pub cost: u32,
}

const UP: usize = 0;
const RIGHT: usize = 1;
const DOWN: usize = 2;
const LEFT: usize = 3;

const STEP: u32 = 2;
const BEND: u32 = 5;
const CROSSING: u32 = 14;
/// A line that ends or bends where another one passes may have to cross it.
const TOUCH: u32 = 5;
/// One line leaves the middle of a row or column where another one enters it. If they do so twice, no order of their
/// tracks keeps them apart.
const TURN: u32 = 14;
/// Two lines in one place cannot be told apart.
const SHARED: u32 = 150;
/// Two lines beside each other at the same side of a state.
const BESIDE: u32 = 16;
/// Time goes down the page.
const RISE: u32 = 6;
/// Lines enter at the top and leave at the bottom, and otherwise at a side.
const SIDE: u32 = 2;
const WRONG_END: u32 = 14;

/// Whether two lines may become one.
pub fn friends(one: &Link, other: &Link) -> bool {
    one.to == other.to || one.from == other.from && one.fork && other.fork
}

struct Router<'a> {
    links: &'a [Link],
    grid: &'a Grid<'a>,
    width: usize,
    height: usize,
    taken: Vec<bool>,
    /// Links from a spot to the right and down, with the direction in which they go.
    used: [Vec<Vec<(usize, usize)>>; 2],
    /// A state is a spot and the direction in which it was reached.
    best: Vec<u32>,
    before: Vec<usize>,
    effort: &'a mut usize,
}

/// Ways for all links, or nothing if they cost more than `most`. Adds to `effort` how much work it was.
pub fn route(links: &[Link], grid: &Grid, most: u32, effort: &mut usize) -> Option<Routes> {
    let (height, width) = (2 * grid.rows + 1, 2 * grid.columns + 1);
    let mut taken = vec![false; width * height];
    for (y, x) in grid.spots {
        taken[y * width + x] = true;
    }
    let mut router = Router {
        links,
        grid,
        width,
        height,
        taken,
        used: [
            vec![Vec::new(); width * height],
            vec![Vec::new(); width * height],
        ],
        best: Vec::new(),
        before: Vec::new(),
        effort,
    };
    let distance = |link: &Link| {
        let (from, to) = (grid.spots[link.from], grid.spots[link.to]);
        from.0.abs_diff(to.0) + 2 * from.1.abs_diff(to.1)
    };
    let mut order: Vec<usize> = (0..links.len()).collect();
    order.sort_by_key(|link| (links[*link].back, distance(&links[*link])));
    let mut ways = vec![Vec::new(); links.len()];
    let mut costs = vec![0; links.len()];
    for link in &order {
        (ways[*link], costs[*link]) = router.way(*link);
        router.mark(*link, &ways[*link], true);
        // The second round makes it a little better at most.
        if costs.iter().sum::<u32>() > most.saturating_add(CROSSING * 2) {
            return None;
        }
    }
    // The first ones did not know of the others.
    for link in &order {
        router.mark(*link, &ways[*link], false);
        (ways[*link], costs[*link]) = router.way(*link);
        router.mark(*link, &ways[*link], true);
    }
    let cost = costs.iter().sum();
    (cost <= most).then_some(Routes { ways, cost })
}

impl Router<'_> {
    fn spot(&self, (y, x): Spot) -> usize {
        y * self.width + x
    }

    fn next(&self, spot: usize, direction: usize) -> Option<usize> {
        let (y, x) = (spot / self.width, spot % self.width);
        match direction {
            UP => (y > 0).then(|| spot - self.width),
            RIGHT => (x + 1 < self.width).then(|| spot + 1),
            DOWN => (y + 1 < self.height).then(|| spot + self.width),
            _ => (x > 0).then(|| spot - 1),
        }
    }

    /// The lines between a spot and the next one.
    fn between(&self, spot: usize, direction: usize) -> &[(usize, usize)] {
        match (direction, self.next(spot, direction)) {
            (_, None) => &[],
            (UP | LEFT, Some(next)) => &self.used[usize::from(direction == UP)][next],
            (_, Some(_)) => &self.used[usize::from(direction == DOWN)][spot],
        }
    }

    fn mark(&mut self, link: usize, way: &[Spot], add: bool) {
        for pair in way.windows(2) {
            let (from, to) = (self.spot(pair[0]), self.spot(pair[1]));
            let level = pair[0].0 == pair[1].0;
            let direction = match (level, from < to) {
                (true, true) => RIGHT,
                (true, false) => LEFT,
                (false, true) => DOWN,
                (false, false) => UP,
            };
            let used = &mut self.used[usize::from(!level)][from.min(to)];
            if add {
                used.push((link, direction));
            } else {
                used.retain(|(other, _)| *other != link);
            }
        }
    }

    /// Whether a way in this direction lies in the middle of a row or column, where there is room for one line only.
    fn middle(&self, spot: usize, direction: usize) -> bool {
        let upright = direction == UP || direction == DOWN;
        let on = if upright {
            spot % self.width
        } else {
            spot / self.width
        };
        on % 2 == 1
    }

    /// What it costs to go on from a spot.
    fn step(&self, link: usize, spot: usize, direction: usize) -> u32 {
        let own = &self.links[link];
        let middle = self.middle(spot, direction);
        let mut cost = STEP;
        let mut foreign: Vec<(usize, usize)> = Vec::new();
        for (other, way) in self.between(spot, direction) {
            if !friends(own, &self.links[*other]) || *way != direction {
                // Lines that lie on each other need room only once.
                let known = |(one, its): &(usize, usize)| {
                    own.share && its == way && friends(&self.links[*one], &self.links[*other])
                };
                if foreign.iter().any(known) {
                    continue;
                }
                cost += match (middle, own.share && foreign.is_empty()) {
                    (false, _) => 1,
                    (true, true) => BESIDE,
                    (true, false) => SHARED,
                };
                foreign.push((*other, *way));
            }
        }
        if direction == UP && !own.back {
            cost += RISE;
        }
        cost
    }

    /// What it costs to pass a spot on the way.
    fn pass(&self, link: usize, spot: usize, came: usize, goes: usize) -> u32 {
        let own = &self.links[link];
        let straight = came == goes;
        let foreign = |direction: usize| {
            let lines = self.between(spot, direction).iter();
            lines.filter(|(other, _)| !friends(own, &self.links[*other]))
        };
        if !straight {
            let count = |direction: usize| {
                let lines = foreign(direction).count() as u32;
                lines
                    * if self.middle(spot, direction) {
                        TURN
                    } else {
                        TOUCH
                    }
            };
            return BEND + count(came) + count((goes + 2) % 4);
        }
        let (side, other_side) = ((came + 1) % 4, (came + 3) % 4);
        let crossing = |(other, _): &(usize, usize)| {
            let through = foreign(other_side).any(|(one, _)| one == other);
            if through { CROSSING } else { TOUCH }
        };
        foreign(side).map(crossing).sum()
    }

    fn way(&mut self, link: usize) -> (Vec<Spot>, u32) {
        let own = &self.links[link];
        let start = self.spot(self.grid.spots[own.from]);
        let end = self.spot(self.grid.spots[own.to]);
        let states = self.width * self.height * 4;
        self.best.clear();
        self.best.resize(states, u32::MAX);
        self.before.clear();
        self.before.resize(states, usize::MAX);
        let port = |direction: usize| match direction {
            DOWN => 0,
            UP => WRONG_END,
            _ => SIDE,
        };
        let mut queue = BinaryHeap::new();
        for direction in 0..4 {
            if let Some(next) = self.next(start, direction) {
                let cost = port(direction) + self.step(link, start, direction);
                self.best[next * 4 + direction] = cost;
                queue.push(Reverse((cost, next * 4 + direction)));
            }
        }
        while let Some(Reverse((cost, state))) = queue.pop() {
            if cost > self.best[state] {
                continue;
            }
            *self.effort += 1;
            let (spot, came) = (state / 4, state % 4);
            if spot == end {
                let mut way = vec![end];
                let mut state = state;
                while self.before[state] != usize::MAX {
                    state = self.before[state];
                    way.push(state / 4);
                }
                way.push(start);
                way.reverse();
                let spots = way
                    .iter()
                    .map(|spot| (spot / self.width, spot % self.width));
                return (spots.collect(), cost);
            }
            if self.taken[spot] {
                continue;
            }
            for goes in (0..4).filter(|goes| *goes != (came + 2) % 4) {
                let Some(next) = self.next(spot, goes) else {
                    continue;
                };
                let mut cost =
                    cost + self.pass(link, spot, came, goes) + self.step(link, spot, goes);
                if next == end {
                    cost += port(goes);
                }
                let state = next * 4 + goes;
                if cost < self.best[state] {
                    self.best[state] = cost;
                    self.before[state] = spot * 4 + came;
                    queue.push(Reverse((cost, state)));
                }
            }
        }
        unreachable!("the gaps lead everywhere")
    }
}
