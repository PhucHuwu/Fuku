//! Finds places for the parts of a use case diagram.
//!
//! Actors stand on the left and the right, and use cases in one or two columns between them. All sensible ways to
//! share out the actors are tried, and the one whose lines cross least is drawn.

use super::{Relation, UseCases};
use crate::{
    Picture,
    canvas::{Canvas, INK, LINE, Point},
    text::Font,
};

const NAME: Font = Font::new(15.0, false);
const ID: Font = Font::new(13.0, false);
const ACTOR: Font = Font::new(15.0, true);
const TITLE: Font = Font::new(16.0, true);
const LABEL: Font = Font::new(13.0, false);
const LEADING: f32 = 17.0;

/// About the width of the text on a page, so that letters are not made much smaller there.
const PAGE: f32 = 740.0;
const MARGIN: f32 = 6.0;
const ACTOR_WIDTH: f32 = 96.0;
/// Half the width and height of the figure of an actor, with some room around it.
const FIGURE: (f32, f32) = (18.0, 23.0);
const PADDING: f32 = 20.0;
const BETWEEN_ROWS: f32 = 20.0;

const LEFT: usize = 0;
const RIGHT: usize = 1;

/// Who stands where, from top to bottom.
#[derive(Clone)]
struct Order {
    actors: [Vec<usize>; 2],
    columns: [Vec<usize>; 2],
}

/// Size of all use cases, which look calmer when they are the same.
struct Oval {
    rx: f32,
    ry: f32,
    names: Vec<Vec<String>>,
}

pub fn draw(diagram: &UseCases) -> Picture {
    let order = best(diagram);
    let columns = order.columns.iter().filter(|column| !column.is_empty());
    let oval = oval(diagram, columns.count());
    place(diagram, &order, &oval)
}

/// The place of every item among the others, from 0 to 1.
fn shares(order: &[Vec<usize>; 2], count: usize) -> Vec<f32> {
    let mut shares = vec![0.5; count];
    for items in order {
        for (index, item) in items.iter().enumerate() {
            shares[*item] = (index as f32 + 0.5) / items.len() as f32;
        }
    }
    shares
}

fn mean(values: impl Iterator<Item = f32>) -> Option<f32> {
    let (sum, count) = values.fold((0.0, 0), |(sum, count), value| (sum + value, count + 1));
    (count > 0).then(|| sum / count as f32)
}

fn root(diagram: &UseCases, mut actor: usize) -> usize {
    while let Some(parent) = diagram.actors[actor].parent {
        actor = parent;
    }
    actor
}

fn best(diagram: &UseCases) -> Order {
    let roots: Vec<usize> = (0..diagram.actors.len())
        .filter(|actor| diagram.actors[*actor].parent.is_none())
        .collect();
    let called = |family: &usize| {
        let mut members = diagram.actors.iter().enumerate();
        members.all(|(actor, details)| {
            let linked = diagram.links.iter().any(|(from, _)| *from == actor);
            root(diagram, actor) != *family || details.secondary || !linked && actor != *family
        })
    };
    let (fixed, free): (Vec<usize>, Vec<usize>) = roots.into_iter().partition(called);
    let mut best: Option<(f32, Order)> = None;
    // The first actor always starts on the left.
    for choice in 0..1_usize << free.len().saturating_sub(1) {
        let right = |actor: usize| {
            let family = root(diagram, actor);
            fixed.contains(&family)
                || free
                    .iter()
                    .position(|one| *one == family)
                    .is_some_and(|index| index > 0 && choice >> (index - 1) & 1 == 1)
        };
        let sides: Vec<usize> = (0..diagram.actors.len())
            .map(|actor| usize::from(right(actor)))
            .collect();
        let (cost, order) = arrange(diagram, &sides);
        // People expect those who start something on the left.
        let cost = cost + 0.8 * choice.count_ones() as f32;
        if best.as_ref().is_none_or(|(least, _)| cost < *least) {
            best = Some((cost, order));
        }
    }
    best.expect("there is at least one choice").1
}

/// The order with the fewest crossings for actors on the given sides, and how bad it is.
fn arrange(diagram: &UseCases, sides: &[usize]) -> (f32, Order) {
    let column = columns(diagram, sides);
    let split = |places: &[usize]| {
        [LEFT, RIGHT].map(|side| {
            let items = places.iter().enumerate();
            items
                .filter(|(_, place)| **place == side)
                .map(|(item, _)| item)
                .collect::<Vec<_>>()
        })
    };
    let mut order = Order {
        actors: split(sides),
        columns: split(&column),
    };
    let mut best: Option<(f32, Order)> = None;
    for _ in 0..12 {
        let cases = shares(&order.columns, diagram.cases.len());
        sort_actors(diagram, &mut order, &cases);
        let cost = cost(diagram, &order, sides, &column);
        if best.as_ref().is_none_or(|(least, _)| cost < *least) {
            best = Some((cost, order.clone()));
        }
        let actors = shares(&order.actors, diagram.actors.len());
        let wish = |case: usize| {
            let linked = diagram.links.iter().filter(|(_, to)| *to == case);
            let linked = linked.map(|(actor, _)| actors[*actor]);
            let related = diagram.relations.iter().filter_map(|(from, _, to)| {
                let other = if *from == case { to } else { from };
                ((*from == case || *to == case) && column[*other] != column[case])
                    .then_some(cases[*other])
            });
            mean(linked.chain(related)).unwrap_or(cases[case])
        };
        for items in &mut order.columns {
            items.sort_by(|a, b| wish(*a).total_cmp(&wish(*b)));
        }
    }
    best.expect("orders were tried")
}

/// Use cases stand next to their actors. Those without one stand across from what they belong to.
fn columns(diagram: &UseCases, sides: &[usize]) -> Vec<usize> {
    let mut columns: Vec<Option<usize>> = (0..diagram.cases.len())
        .map(|case| {
            let links = diagram.links.iter().filter(|(_, to)| *to == case);
            let sides: Vec<usize> = links.map(|(actor, _)| sides[*actor]).collect();
            let right = sides.iter().sum::<usize>();
            (!sides.is_empty()).then(|| usize::from(right * 2 > sides.len()))
        })
        .collect();
    for _ in 0..diagram.cases.len() {
        let known = columns.clone();
        for (case, column) in columns.iter_mut().enumerate() {
            if column.is_none() {
                let others = diagram.relations.iter().filter_map(|(from, _, to)| {
                    let other = if *from == case { *to } else { *from };
                    (*from == case || *to == case).then(|| known[other])?
                });
                let others: Vec<usize> = others.collect();
                let right = others.iter().sum::<usize>();
                *column = (!others.is_empty()).then(|| usize::from(right * 2 <= others.len()));
            }
        }
    }
    columns
        .into_iter()
        .map(|column| column.unwrap_or(LEFT))
        .collect()
}

/// By the places of their use cases. Families stay together, with the parent first.
fn sort_actors(diagram: &UseCases, order: &mut Order, cases: &[f32]) {
    let own = |actor: usize| {
        let links = diagram.links.iter().filter(|(from, _)| *from == actor);
        mean(links.map(|(_, case)| cases[*case]))
    };
    let family = |actor: usize| {
        let members =
            (0..diagram.actors.len()).filter(|other| root(diagram, *other) == root(diagram, actor));
        mean(members.filter_map(own)).unwrap_or(1.0)
    };
    for actors in &mut order.actors {
        let mut roots: Vec<usize> = actors
            .iter()
            .copied()
            .filter(|actor| diagram.actors[*actor].parent.is_none())
            .collect();
        roots.sort_by(|a, b| family(*a).total_cmp(&family(*b)));
        let mut waiting: Vec<usize> = roots.into_iter().rev().collect();
        let mut sorted = Vec::new();
        while let Some(actor) = waiting.pop() {
            sorted.push(actor);
            let mut children: Vec<usize> = actors
                .iter()
                .copied()
                .filter(|child| diagram.actors[*child].parent == Some(actor))
                .collect();
            children.sort_by(|a, b| {
                let place = |child: usize| own(child).unwrap_or(1.0);
                place(*b).total_cmp(&place(*a))
            });
            waiting.extend(children);
        }
        *actors = sorted;
    }
}

fn cost(diagram: &UseCases, order: &Order, sides: &[usize], column: &[usize]) -> f32 {
    let actors = shares(&order.actors, diagram.actors.len());
    let cases = shares(&order.columns, diagram.cases.len());
    // Lines on the left, between the columns and on the right.
    let mut zones: [Vec<(f32, f32)>; 3] = Default::default();
    let (mut through, mut bows) = (0, 0.0);
    for (actor, case) in &diagram.links {
        let side = sides[*actor];
        if column[*case] == side || order.columns[side].is_empty() {
            zones[side * 2].push((actors[*actor], cases[*case]));
        } else {
            through += 1;
        }
    }
    for (from, _, to) in &diagram.relations {
        match (column[*from], column[*to]) {
            (LEFT, RIGHT) => zones[1].push((cases[*from], cases[*to])),
            (RIGHT, LEFT) => zones[1].push((cases[*to], cases[*from])),
            (one, _) => {
                bows += 1.5 + (cases[*from] - cases[*to]).abs() * order.columns[one].len() as f32
            }
        }
    }
    let crossings: usize = zones
        .iter()
        .map(|lines| {
            let pairs = lines
                .iter()
                .enumerate()
                .flat_map(|(index, one)| lines[..index].iter().map(move |other| (one, other)));
            pairs
                .filter(|(one, other)| (one.0 - other.0) * (one.1 - other.1) < 0.0)
                .count()
        })
        .sum();
    let rows = order.columns.iter().map(Vec::len).max().unwrap_or(0);
    // Readers look for use cases in the order of their ids.
    let shuffled = order.columns.iter().map(|items| {
        let after = |(index, item): (usize, &usize)| {
            items[index..].iter().filter(|other| *other < item).count()
        };
        items.iter().enumerate().map(after).sum::<usize>()
    });
    crossings as f32 * 3.0
        + through as f32 * 8.0
        + bows
        + rows.saturating_sub(7) as f32 * 1.5
        + shuffled.sum::<usize>() as f32 * 0.02
}

/// The size in which every name fits and the whole takes least room.
fn oval(diagram: &UseCases, columns: usize) -> Oval {
    let fit = |rx: f32| {
        let names: Vec<Vec<String>> = diagram
            .cases
            .iter()
            .map(|case| NAME.wrap(&case.name, rx * 1.55))
            .collect();
        let mut ry: f32 = 24.0;
        for (case, lines) in diagram.cases.iter().zip(&names) {
            let half = (lines.len() + 1) as f32 * LEADING / 2.0;
            let widths = std::iter::once(ID.width(&case.id));
            let widths = widths.chain(lines.iter().map(|line| NAME.width(line)));
            for (index, width) in widths.enumerate() {
                let top = index as f32 * LEADING - half;
                let edge = top.abs().max((top + LEADING).abs());
                let share = ((width / 2.0 + 3.0) / rx).min(0.97);
                ry = ry.max(edge / (1.0 - share * share).sqrt());
            }
        }
        Oval { rx, ry, names }
    };
    let size = |oval: &Oval| columns as f32 * oval.rx + 2.2 * oval.ry;
    let ovals = [80.0, 86.0, 92.0, 98.0, 106.0].map(fit).into_iter();
    ovals
        .min_by(|a, b| size(a).total_cmp(&size(b)))
        .expect("there are sizes")
}

/// Moves items as little as possible so that neighbours keep their distance.
fn spread(wishes: &[f32], distances: &[f32]) -> Vec<f32> {
    // Without the distances it is enough that no item comes before the one above it.
    let mut offsets = vec![0.0];
    for distance in distances {
        offsets.push(offsets[offsets.len() - 1] + distance);
    }
    let mut groups: Vec<(f32, usize)> = Vec::new();
    for (wish, offset) in wishes.iter().zip(&offsets) {
        groups.push((wish - offset, 1));
        while let [.., (above, some), (below, more)] = groups[..]
            && above > below
        {
            groups.truncate(groups.len() - 2);
            let count = some + more;
            let middle = (above * some as f32 + below * more as f32) / count as f32;
            groups.push((middle, count));
        }
    }
    let places = groups
        .into_iter()
        .flat_map(|(place, count)| std::iter::repeat_n(place, count));
    places
        .zip(offsets)
        .map(|(place, offset)| place + offset)
        .collect()
}

fn place(diagram: &UseCases, order: &Order, oval: &Oval) -> Picture {
    let Oval { rx, ry, .. } = *oval;
    let labels: Vec<Vec<String>> = diagram
        .actors
        .iter()
        .map(|actor| ACTOR.wrap(&actor.name, ACTOR_WIDTH))
        .collect();
    let mut column = vec![LEFT; diagram.cases.len()];
    for case in &order.columns[RIGHT] {
        column[*case] = RIGHT;
    }

    // From top to bottom. The longer column is even, and the rest is put level with it.
    let pitch = 2.0 * ry + BETWEEN_ROWS;
    let mut case_y = vec![0.0; diagram.cases.len()];
    let long = usize::from(order.columns[RIGHT].len() > order.columns[LEFT].len());
    let total = order.columns[long].len() as f32 * pitch;
    for (row, case) in order.columns[long].iter().enumerate() {
        case_y[*case] = (row as f32 + 0.5) * pitch;
    }
    let short = &order.columns[1 - long];
    if !short.is_empty() {
        let wish = |(row, case): (usize, &usize)| {
            let related = diagram.relations.iter().filter_map(|(from, _, to)| {
                let other = if from == case { to } else { from };
                ((from == case || to == case) && column[*other] == long).then(|| case_y[*other])
            });
            mean(related).unwrap_or((row as f32 + 0.5) * total / short.len() as f32)
        };
        let wishes: Vec<f32> = short.iter().enumerate().map(wish).collect();
        for (case, y) in short
            .iter()
            .zip(spread(&wishes, &vec![pitch; short.len() - 1]))
        {
            case_y[*case] = y;
        }
    }
    let below = |actor: usize| FIGURE.1 + labels[actor].len() as f32 * LEADING;
    let next_to = |side: usize, child: usize| {
        let actors = &order.actors[side];
        let index = actors.iter().position(|actor| *actor == child);
        index.is_some_and(|index| {
            index > 0 && diagram.actors[child].parent == Some(actors[index - 1])
        })
    };
    let mut actor_y = vec![0.0; diagram.actors.len()];
    for (side, actors) in order.actors.iter().enumerate() {
        let wish = |actor: &usize| {
            let family = |other: usize| root(diagram, other) == root(diagram, *actor);
            let own = diagram.links.iter().filter(|(from, _)| from == actor);
            let all = diagram.links.iter().filter(|(from, _)| family(*from));
            mean(own.map(|(_, case)| case_y[*case]))
                .or_else(|| mean(all.map(|(_, case)| case_y[*case])))
                .unwrap_or(total / 2.0)
        };
        let wishes: Vec<f32> = actors.iter().map(wish).collect();
        let distance = |pair: &[usize]| {
            let arrow = if next_to(side, pair[1]) { 26.0 } else { 0.0 };
            below(pair[0]) + arrow + 12.0 + FIGURE.1
        };
        let distances: Vec<f32> = actors.windows(2).map(distance).collect();
        for (actor, y) in actors.iter().zip(spread(&wishes, &distances)) {
            actor_y[*actor] = y;
        }
    }
    let least = |values: &mut dyn Iterator<Item = f32>| values.fold(f32::INFINITY, f32::min);
    let most = |values: &mut dyn Iterator<Item = f32>| values.fold(f32::NEG_INFINITY, f32::max);
    let title = if diagram.system.is_empty() {
        0.0
    } else {
        LEADING + 10.0
    };
    let mut frame_top = least(&mut case_y.iter().map(|y| y - ry)) - PADDING - title;
    let top = least(&mut actor_y.iter().map(|y| y - FIGURE.1)).min(frame_top);
    let down = MARGIN - top;
    frame_top += down;
    case_y.iter_mut().for_each(|y| *y += down);
    actor_y.iter_mut().for_each(|y| *y += down);
    let frame_bottom = most(&mut case_y.iter().map(|y| y + ry)) + PADDING;
    let height = most(
        &mut actor_y
            .iter()
            .enumerate()
            .map(|(actor, y)| y + below(actor)),
    )
    .max(frame_bottom)
        + MARGIN;

    // From left to right.
    let both = order.columns.iter().all(|column| !column.is_empty());
    let gap = match (diagram.relations.is_empty(), both) {
        (false, _) => 96.0,
        (true, true) => 44.0,
        (true, false) => 0.0,
    };
    // Room beside the actors for arrows that go around others.
    let around = [LEFT, RIGHT].map(|side| {
        let far = |actor: &usize| diagram.actors[*actor].parent.is_some() && !next_to(side, *actor);
        if order.actors[side].iter().any(far) {
            16.0
        } else {
            0.0
        }
    });
    let actor_width = [LEFT, RIGHT].map(|side| {
        let lines = order.actors[side].iter().flat_map(|actor| &labels[*actor]);
        most(&mut lines.map(|line| ACTOR.width(line))).max(2.0 * FIGURE.0)
    });
    let filled = order.columns.iter().filter(|column| !column.is_empty());
    let frame_width = filled.count() as f32 * 2.0 * rx + gap + 2.0 * PADDING;
    let present = [LEFT, RIGHT].map(|side| !order.actors[side].is_empty());
    let count = present.iter().filter(|side| **side).count().max(1) as f32;
    let fixed: f32 = [LEFT, RIGHT]
        .iter()
        .filter(|side| present[**side])
        .map(|side| actor_width[*side] + around[*side])
        .sum();
    let free = (PAGE - 2.0 * MARGIN - fixed - frame_width) / count;
    // Steep lines need more room to be told apart.
    let lead = [LEFT, RIGHT].map(|side| {
        let links = diagram.links.iter();
        let links = links.filter(|(actor, _)| order.actors[side].contains(actor));
        let steepest = links.map(|(actor, case)| (actor_y[*actor] - case_y[*case]).abs());
        (steepest.fold(0.0, f32::max) * 0.35).clamp(48.0, free.clamp(48.0, 130.0))
    });
    let mut x = MARGIN;
    let mut actor_x = [0.0; 2];
    if present[LEFT] {
        x += around[LEFT];
        actor_x[LEFT] = x + actor_width[LEFT] / 2.0;
        x += actor_width[LEFT] + lead[LEFT];
    }
    let frame_left = x;
    x += PADDING;
    let mut column_x = [0.0; 2];
    if !order.columns[LEFT].is_empty() {
        column_x[LEFT] = x + rx;
        x += 2.0 * rx;
    }
    x += gap;
    if !order.columns[RIGHT].is_empty() {
        column_x[RIGHT] = x + rx;
        x += 2.0 * rx;
    }
    // A title may be wider than what is in the frame.
    let frame_right =
        (x + PADDING).max(frame_left + (TITLE.width(&diagram.system) + 24.0).min(PAGE));
    x = frame_right;
    if present[RIGHT] {
        x += lead[RIGHT];
        actor_x[RIGHT] = x + actor_width[RIGHT] / 2.0;
        x += actor_width[RIGHT] + around[RIGHT];
    }
    let width = x + MARGIN;

    let mut canvas = Canvas::default();
    canvas.frame(
        (frame_left, frame_top),
        frame_right - frame_left,
        frame_bottom - frame_top,
    );
    let middle = (frame_left + frame_right) / 2.0;
    canvas.text(TITLE, &diagram.system, (middle, frame_top + 18.0), INK);

    let outward = |side: usize| if side == LEFT { -1.0 } else { 1.0 };
    let mut taken: Vec<f32> = Vec::new();
    // Steep lines would run over the name of their actor, so these start beside it.
    let mut start = vec![FIGURE.0; diagram.actors.len()];
    for (actor, case) in &diagram.links {
        let side = usize::from(order.actors[RIGHT].contains(actor));
        let half = labels[*actor]
            .iter()
            .map(|line| ACTOR.width(line))
            .fold(0.0, f32::max)
            / 2.0
            + 4.0;
        let width = (column_x[column[*case]] - actor_x[side]).abs() - rx - FIGURE.0;
        let slope = (case_y[*case] - actor_y[*actor]) / width;
        if half > FIGURE.0 && slope * (half - FIGURE.0) > FIGURE.1 {
            start[*actor] = half;
        }
    }
    for (actor, half) in start
        .iter()
        .enumerate()
        .filter(|(_, half)| **half > FIGURE.0)
    {
        let side = usize::from(order.actors[RIGHT].contains(&actor));
        let from = |half: f32| (actor_x[side] - outward(side) * half, actor_y[actor]);
        canvas.line(&[from(FIGURE.0), from(*half)], false);
    }
    for (actor, case) in &diagram.links {
        let side = usize::from(order.actors[RIGHT].contains(actor));
        let out = outward(side);
        let from = (actor_x[side] - out * start[*actor], actor_y[*actor]);
        let to = (column_x[column[*case]] + out * rx, case_y[*case]);
        let mut points = vec![from, to];
        let near: Vec<Point> = order.columns[side]
            .iter()
            .map(|other| (column_x[side], case_y[*other]))
            .collect();
        if column[*case] != side && near.iter().any(|center| meets(from, to, *center, (rx, ry))) {
            let y = passage(&near, ry, from.1, to.1, &mut taken);
            let (first, last) = (near[0].0 + out * (rx + 8.0), near[0].0 - out * (rx + 8.0));
            points = vec![from, (first, y), (last, y), to];
        }
        canvas.line(&points, false);
    }

    // Lines first, so that no line crosses a label.
    let mut paths: Vec<(Relation, [Point; 4])> = Vec::new();
    for (from, relation, to) in &diagram.relations {
        let (one, other) = (column[*from], column[*to]);
        let inner = |side: usize, y: f32| (column_x[side] - outward(side) * rx, y);
        let (start, end) = (inner(one, case_y[*from]), inner(other, case_y[*to]));
        let path = if one == other {
            let rows = (start.1 - end.1).abs() / pitch;
            let bow = -outward(one) * (30.0 + 14.0 * rows).min(gap - 10.0);
            [start, (start.0 + bow, start.1), (end.0 + bow, end.1), end]
        } else {
            [
                start,
                between(start, end, 1.0 / 3.0),
                between(start, end, 2.0 / 3.0),
                end,
            ]
        };
        canvas.curve(path, true);
        canvas.head(path[2], end, false);
        paths.push((*relation, path));
    }
    let mut placed: Vec<Point> = Vec::new();
    for (relation, path) in paths {
        let text = relation.label();
        let (width, height) = (LABEL.width(text) + 6.0, 15.0);
        let free = |at: &Point| {
            placed
                .iter()
                .all(|other| (at.0 - other.0).abs() > width || (at.1 - other.1).abs() > height)
        };
        // Lines that meet at one end are apart at the other.
        let spots = [0.5, 0.4, 0.6, 0.32, 0.68, 0.26, 0.74].map(|share| along(path, share));
        let at = spots.into_iter().find(free).unwrap_or(spots[0]);
        placed.push(at);
        canvas.blank(at, width, height - 1.0);
        canvas.text(LABEL, text, at, LINE);
    }

    for (index, case) in diagram.cases.iter().enumerate() {
        let (x, y) = (column_x[column[index]], case_y[index]);
        canvas.ellipse((x, y), rx, ry);
        let lines = &oval.names[index];
        let first = y - lines.len() as f32 * LEADING / 2.0;
        canvas.text(ID, &case.id, (x, first), LINE);
        for (row, line) in lines.iter().enumerate() {
            let y = first + (row + 1) as f32 * LEADING;
            canvas.text(NAME, line, (x, y), INK);
        }
    }
    for (side, actors) in order.actors.iter().enumerate() {
        for actor in actors {
            let (x, y) = (actor_x[side], actor_y[*actor]);
            canvas.person((x, y));
            for (row, line) in labels[*actor].iter().enumerate() {
                let y = y + FIGURE.1 + (row as f32 + 0.6) * LEADING;
                canvas.text(ACTOR, line, (x, y), INK);
            }
            let Some(parent) = diagram.actors[*actor].parent else {
                continue;
            };
            let goal = actor_y[parent];
            if next_to(side, *actor) {
                let (start, end) = (y - FIGURE.1 - 1.0, goal + below(parent) + 5.0);
                canvas.line(&[(x, start), (x, end)], false);
                canvas.head((x, start), (x, end), true);
            } else {
                let out = outward(side);
                let near = x + out * (FIGURE.0 - 2.0);
                let far = x + out * (actor_width[side] / 2.0 + 12.0);
                canvas.line(&[(near, y), (far, y), (far, goal), (near, goal)], false);
                canvas.head((far, goal), (near, goal), true);
            }
        }
    }
    canvas.finish(width, height)
}

fn between(from: Point, to: Point, share: f32) -> Point {
    (
        from.0 + (to.0 - from.0) * share,
        from.1 + (to.1 - from.1) * share,
    )
}

/// A point on a curve.
fn along([a, b, c, d]: [Point; 4], share: f32) -> Point {
    let (ab, bc, cd) = (
        between(a, b, share),
        between(b, c, share),
        between(c, d, share),
    );
    between(between(ab, bc, share), between(bc, cd, share), share)
}

/// Whether a line goes through an oval or right past it.
fn meets(from: Point, to: Point, center: Point, (rx, ry): (f32, f32)) -> bool {
    (0..=60).any(|step| {
        let share = step as f32 / 60.0;
        let x = from.0 + (to.0 - from.0) * share - center.0;
        let y = from.1 + (to.1 - from.1) * share - center.1;
        (x / (rx + 5.0)).powi(2) + (y / (ry + 5.0)).powi(2) < 1.0
    })
}

/// Height at which a line can pass between the use cases of a column.
fn passage(column: &[Point], ry: f32, from: f32, to: f32, taken: &mut Vec<f32>) -> f32 {
    let half = ry + BETWEEN_ROWS / 2.0;
    let gaps = column.iter().flat_map(|(_, y)| [y - half, y + half]);
    let gaps = gaps.filter(|gap| column.iter().all(|(_, y)| (gap - y).abs() > ry + 5.0));
    let detour = |gap: f32| (gap - from).abs() + (gap - to).abs();
    let gap = gaps
        .min_by(|a, b| detour(*a).total_cmp(&detour(*b)))
        .unwrap_or(from);
    // Lines of different actors must not run into one.
    let used = taken
        .iter()
        .filter(|other| (**other - gap).abs() < 1.0)
        .count();
    taken.push(gap);
    gap + [0.0, 5.0, -5.0][used % 3]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbours_keep_their_distance() {
        assert_eq!(spread(&[0.0, 50.0], &[20.0]), [0.0, 50.0]);
        assert_eq!(
            spread(&[10.0, 10.0, 90.0], &[20.0, 20.0]),
            [0.0, 20.0, 90.0]
        );
        assert_eq!(spread(&[], &[]), [0.0; 0]);
    }

    #[test]
    fn actors_who_share_nothing_get_a_side_each() {
        let cases: String = (1..=12).map(|n| format!("UC{n:02}: Tên\n")).collect();
        let text = format!(
            "A -> UC01, UC02, UC03, UC04, UC05, UC06\nB -> UC07, UC08, UC09, UC10, UC11, UC12\n{cases}"
        );
        let order = best(&UseCases::parse(&text).unwrap());
        assert_eq!(order.actors, [vec![0], vec![1]]);
        assert_eq!(
            order.columns,
            [vec![0, 1, 2, 3, 4, 5], vec![6, 7, 8, 9, 10, 11]]
        );
    }

    #[test]
    fn crossings_are_untangled() {
        let text = "A -> UC01, UC03\nB -> UC02, UC04\nUC01: a\nUC02: b\nUC03: c\nUC04: d";
        let diagram = UseCases::parse(text).unwrap();
        let (_, order) = arrange(&diagram, &[LEFT, LEFT]);
        assert_eq!(order.columns[LEFT], [0, 2, 1, 3]);
    }
}
