//! Matches a file against the pattern and extracts its content.

use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::Rc,
};

use crate::{
    compile::{Compiled, Content, Pattern, RepeatInfo},
    labels::Issue,
    model::{
        Cell, Fixed, Item, Kind, ListKind, Outline, Paragraph, Row, clean, loose, paragraphs,
        shorten,
    },
    segments::{Segment, Segments, same_ignoring_case},
    template::{BlockKind, ContentBlock, Data, Value},
};

pub struct Matched {
    pub data: Data,
    /// How many instances of each repeat were found, in the order of `Compiled::repeats`.
    pub counts: Vec<usize>,
    /// Excel cells in which a value takes the place of a formula.
    pub replaced: HashSet<String>,
    pub issues: Vec<Issue>,
}

/// On failure, points at the first mismatch.
pub fn match_outline(outline: &Outline, compiled: &Compiled) -> Matched {
    let matcher = Matcher {
        compiled,
        programs: RefCell::default(),
    };
    let mut issues = Vec::new();
    let mut events = Vec::new();
    for (part, patterns) in outline.parts.iter().zip(&compiled.parts) {
        let mut failures = Vec::new();
        if outline.kind == Kind::Xlsx {
            matcher.sheets(patterns, &mut events, &mut failures);
        } else {
            match matcher.sequence(patterns, &part.items, Context::default()) {
                Ok(found) => events.extend(found),
                Err(failure) => failures.push(failure),
            }
        }
        issues.extend(failures.iter().map(|failure| {
            let message = matcher.explain(failure, &part.title);
            Issue::error(failure.id.as_deref(), message)
        }));
    }
    let (data, counts) = collect(&events, compiled, &mut issues);
    if issues.is_empty() {
        check_examples(&events, compiled, &mut issues);
        matcher.find_strays(outline, &mut issues);
    }
    let formulas: HashSet<&str> = outline
        .parts
        .iter()
        .flat_map(|part| paragraphs(&part.items))
        .filter(|paragraph| paragraph.formula.is_some())
        .map(|paragraph| paragraph.id.as_str())
        .collect();
    let replaced = events.iter().filter_map(|event| match event {
        Event::Value { id, .. } if formulas.contains(id.as_str()) => Some(id.clone()),
        _ => None,
    });
    Matched {
        data,
        counts,
        replaced: replaced.collect(),
        issues,
    }
}

enum Event<'p> {
    Value {
        field: &'p str,
        value: Value,
        upper: bool,
        id: String,
    },
    Enter {
        repeat: usize,
        id: String,
    },
    Leave {
        repeat: usize,
        id: String,
    },
}

struct Failure {
    /// How far the match got, outermost level first. The furthest failure is closest to the real mistake.
    progress: Vec<usize>,
    id: Option<String>,
    found: String,
    expected: Vec<String>,
    /// Innermost repeat being matched at that point.
    repeat: Option<usize>,
}

type Outcome<'p> = Result<Vec<Event<'p>>, Failure>;

#[derive(Clone, Copy, Default)]
struct Context {
    in_cell: bool,
    /// Only the beginning has to match.
    prefix: bool,
    look: Look,
}

/// How much rows of an Excel sheet have to look like the example. A heading above some rows often differs from them
/// in nothing but its look. On the other hand, people highlight single rows as they like.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
enum Look {
    #[default]
    Any,
    /// Merged over the same number of columns.
    Width,
    /// Also bold or not.
    Weight,
    /// Also the same background.
    Same,
}

enum Step<'p, 'a> {
    One(&'p Pattern<'a>),
    Any(&'p Content<'a>),
    /// Tries the first target before the second.
    Split(usize, usize),
    Jump(usize),
    Enter(usize),
    Leave(usize),
    Done,
}

struct Program<'p, 'a> {
    code: Vec<Step<'p, 'a>>,
    /// Innermost repeat of each step.
    owners: Vec<Option<usize>>,
    /// Fixed text that stands alone in a paragraph. Free-form content must not swallow these.
    landmarks: HashSet<String>,
}

struct Matcher<'p, 'a> {
    compiled: &'p Compiled<'a>,
    /// Compiled patterns, by the address of the pattern list.
    programs: RefCell<HashMap<*const Pattern<'a>, Rc<Program<'p, 'a>>>>,
}

impl<'p, 'a> Matcher<'p, 'a> {
    fn program(&self, patterns: &'p [Pattern<'a>]) -> Rc<Program<'p, 'a>> {
        if let Some(program) = self.programs.borrow().get(&patterns.as_ptr()) {
            return program.clone();
        }
        let mut program = Program {
            code: Vec::new(),
            owners: Vec::new(),
            landmarks: HashSet::new(),
        };
        self.emit(&mut program, patterns, None);
        program.push(Step::Done, None);
        let program = Rc::new(program);
        self.programs
            .borrow_mut()
            .insert(patterns.as_ptr(), program.clone());
        program
    }

    fn emit(
        &self,
        program: &mut Program<'p, 'a>,
        patterns: &'p [Pattern<'a>],
        owner: Option<usize>,
    ) {
        for pattern in patterns {
            let start = program.code.len();
            match pattern {
                Pattern::Content(content) => {
                    // Take as few paragraphs as possible, but prefer at least one.
                    program.push(Step::Split(start + 1, start + 3), owner);
                    program.push(Step::Any(content), owner);
                    program.push(Step::Split(start + 3, start + 1), owner);
                }
                Pattern::Repeat(repeat, body) => {
                    program.push(Step::Done, owner);
                    program.push(Step::Enter(*repeat), owner);
                    self.emit(program, body, Some(*repeat));
                    program.push(Step::Leave(*repeat), owner);
                    program.push(Step::Jump(start), owner);
                    program.code[start] = Step::Split(start + 1, program.code.len());
                }
                _ => {
                    if let Pattern::Paragraph(paragraph) = pattern
                        && let Some(segments) = self.compiled.segments.get(paragraph.id.as_str())
                        && !segments.has_field()
                    {
                        program.landmarks.insert(loose(&segments.show()));
                    }
                    // An empty line to fill in: other instances may not have one.
                    if is_blank(pattern) {
                        program.push(Step::Split(start + 1, start + 2), owner);
                    }
                    program.push(Step::One(pattern), owner);
                }
            }
        }
    }

    /// Matches every sheet on its own, because the labels already tell which sheets belong to a repeat.
    fn sheets(
        &self,
        patterns: &'p [Pattern<'a>],
        events: &mut Vec<Event<'p>>,
        failures: &mut Vec<Failure>,
    ) {
        let mut add = |outcome: Outcome<'p>| match outcome {
            Ok(found) => found,
            Err(failure) => {
                failures.push(failure);
                Vec::new()
            }
        };
        for pattern in patterns {
            match pattern {
                Pattern::Table(table, rows) => events.extend(add(self.sheet(rows, &table.rows))),
                Pattern::Repeat(repeat, body) => {
                    let sheets: Vec<&Item> =
                        self.items(self.compiled.repeats[*repeat].region.items());
                    for sheets in sheets.chunks(body.len()) {
                        let ends = [sheets.first(), sheets.last()];
                        let [from, to] = ends.map(|sheet| sheet.map_or("", |sheet| sheet.id()));
                        events.push(Event::Enter {
                            repeat: *repeat,
                            id: from.into(),
                        });
                        for (index, pattern) in body.iter().enumerate() {
                            events.extend(add(match (pattern, sheets.get(index)) {
                                // A sheet that is removed from the example.
                                (Pattern::Content(_), _) => Ok(Vec::new()),
                                (Pattern::Table(_, rows), Some(Item::Table(table))) => {
                                    self.sheet(rows, &table.rows).map_err(|mut failure| {
                                        failure.repeat = failure.repeat.or(Some(*repeat));
                                        failure
                                    })
                                }
                                _ => Err(Failure {
                                    repeat: Some(*repeat),
                                    ..mismatch(to, to.into(), self.describe(pattern))
                                }),
                            }));
                        }
                        events.push(Event::Leave {
                            repeat: *repeat,
                            id: to.into(),
                        });
                    }
                }
                _ => {}
            }
        }
    }

    /// Matches a sheet, first as strictly as possible.
    fn sheet(&self, patterns: &'p [Pattern<'a>], rows: &[Item]) -> Outcome<'p> {
        let attempt = |look| {
            let context = Context {
                look,
                ..Context::default()
            };
            self.sequence(patterns, rows, context)
        };
        [Look::Same, Look::Weight, Look::Width]
            .into_iter()
            .find_map(|look| attempt(look).ok())
            .map_or_else(|| attempt(Look::Any), Ok)
    }

    /// Items that take part in matching.
    fn items<'i>(&self, items: &'i [Item]) -> Vec<&'i Item> {
        let labelled = |item: &Item| {
            let labelled = |id: &str| self.compiled.segments.contains_key(id);
            labelled(item.id())
                || matches!(item, Item::Row(row) if row.cells.iter().any(|cell| labelled(&cell.id)))
        };
        items
            .iter()
            .filter(|item| !self.compiled.ignored.contains(item.id()))
            .filter(|item| !item.is_blank() || labelled(item))
            .collect()
    }

    /// Matches a list of items against a list of patterns, like a regular expression over paragraphs.
    /// Every state (step, position) is tried only once, so long documents stay fast.
    fn sequence(
        &self,
        patterns: &'p [Pattern<'a>],
        items: &[Item],
        context: Context,
    ) -> Outcome<'p> {
        let program = self.program(patterns);
        let items = self.items(items);
        let mut parents: HashMap<(usize, usize), (usize, usize)> = HashMap::new();
        let mut inner: HashMap<(usize, usize), Vec<Event<'p>>> = HashMap::new();
        let mut stack = vec![((0, 0), (0, 0))];
        let mut furthest: Option<Failure> = None;
        while let Some((state, from)) = stack.pop() {
            if parents.contains_key(&state) {
                continue;
            }
            parents.insert(state, from);
            let (step, at) = state;
            let item = items.get(at).copied();
            match &program.code[step] {
                &Step::Split(first, second) => {
                    stack.extend([((second, at), state), ((first, at), state)])
                }
                &Step::Jump(to) => stack.push(((to, at), state)),
                Step::Enter(_) | Step::Leave(_) => stack.push(((step + 1, at), state)),
                Step::Any(content) => {
                    if item.is_some_and(|item| accepts(content, item, &program.landmarks)) {
                        stack.push(((step + 1, at + 1), state));
                    }
                }
                Step::One(pattern) => {
                    let result = match item {
                        Some(item) => self.one(pattern, item, context),
                        None => Err(Failure {
                            progress: Vec::new(),
                            id: None,
                            found: "hết nội dung".into(),
                            expected: vec![self.describe(pattern)],
                            repeat: None,
                        }),
                    };
                    match result {
                        Ok(events) => {
                            inner.insert(state, events);
                            stack.push(((step + 1, at + 1), state));
                        }
                        Err(mut failure) => {
                            failure.progress.insert(0, at);
                            failure.repeat = failure.repeat.or(program.owners[step]);
                            furthest = Some(further(furthest, failure));
                        }
                    }
                }
                Step::Done => match item {
                    Some(item) if !context.prefix => {
                        let failure = Failure {
                            progress: vec![at],
                            id: Some(item.id().into()),
                            found: item.plain(),
                            expected: Vec::new(),
                            repeat: None,
                        };
                        furthest = Some(further(furthest, failure));
                    }
                    _ => return Ok(trace(&program, &items, &parents, inner, state)),
                },
            }
        }
        Err(furthest.expect("a match that does not succeed has failed somewhere"))
    }

    fn one(&self, pattern: &'p Pattern<'a>, item: &Item, context: Context) -> Outcome<'p> {
        match (pattern, item) {
            (Pattern::Paragraph(example), Item::Paragraph(paragraph)) => {
                self.paragraph(pattern, example, paragraph, context)
            }
            (Pattern::Table(_, rows), Item::Table(table)) => {
                self.sequence(rows, &table.rows, context)
            }
            (Pattern::Row(example, cells), Item::Row(row)) => {
                self.row(example, cells, row, context)
            }
            _ => Err(mismatch(item.id(), item.plain(), self.describe(pattern))),
        }
    }

    fn row(
        &self,
        example: &Row,
        cells: &'p [Vec<Pattern<'a>>],
        row: &Row,
        context: Context,
    ) -> Outcome<'p> {
        let extra = row
            .cells
            .iter()
            .skip(cells.len())
            .any(|cell| !cell.is_blank());
        let missing = cells
            .iter()
            .skip(row.cells.len())
            .any(|cell| !cell.is_empty());
        if extra || missing {
            return Err(mismatch(
                &row.id,
                Item::Row(row.clone()).plain(),
                format!("dòng có {} ô như {}", cells.len(), example.id),
            ));
        }
        if !looks_like(row, example, context.look) {
            let found = Item::Row(row.clone()).plain();
            let expected = format!("dòng được trình bày như {}", example.id);
            return Err(mismatch(&row.id, found, expected));
        }
        let mut events = Vec::new();
        for (index, (patterns, cell)) in cells.iter().zip(&row.cells).enumerate() {
            let found = self
                .cell(patterns, cell, example.cells.get(index), context)
                .map_err(|mut failure| {
                    failure.progress.insert(0, index);
                    failure
                });
            events.extend(found?);
        }
        Ok(events)
    }

    fn cell(
        &self,
        patterns: &'p [Pattern<'a>],
        cell: &Cell,
        example: Option<&Cell>,
        context: Context,
    ) -> Outcome<'p> {
        let filled: Vec<&Item> = cell.items.iter().filter(|item| !item.is_blank()).collect();
        if patterns.is_empty() {
            if filled.is_empty() {
                return Ok(Vec::new());
            }
            let id = example.map_or("bản mẫu", |cell| cell.id.as_str());
            return Err(mismatch(
                &cell.id,
                cell.plain(),
                format!("ô trống như {id} (nếu ô này cần điền, hãy gán nhãn cho {id})"),
            ));
        }
        if let [Pattern::Paragraph(paragraph)] = patterns
            && let Some(segments) = self.compiled.segments.get(paragraph.id.as_str())
            && let Some(field) = segments.only_field()
            && filled.iter().all(|item| {
                item.paragraph().is_some_and(|paragraph| {
                    !matches!(paragraph.fixed, Some(Fixed::Image | Fixed::Other))
                })
            })
        {
            // The whole cell is one field: other cells may be empty or have more paragraphs than the example.
            let text = filled
                .iter()
                .filter_map(|item| item.paragraph())
                .map(|paragraph| clean(&paragraph.text))
                .collect::<Vec<_>>()
                .join("\n");
            return Ok(vec![Event::Value {
                field,
                value: Value::Text(text),
                upper: is_upper_field(segments, 0),
                id: cell.id.clone(),
            }]);
        }
        let context = Context {
            in_cell: true,
            ..context
        };
        self.sequence(patterns, &cell.items, context)
            .map_err(|mut failure| {
                if failure.id.is_none() {
                    failure.id = Some(cell.id.clone());
                    if filled.is_empty() {
                        failure.found = "(ô trống)".into();
                    }
                }
                failure
            })
    }

    fn paragraph(
        &self,
        pattern: &'p Pattern<'a>,
        example: &Paragraph,
        item: &Paragraph,
        context: Context,
    ) -> Outcome<'p> {
        let failed = |expected: String| Err(mismatch(&item.id, item.plain(), expected));
        let segments = self.compiled.segments.get(example.id.as_str());
        let value = example.fixed == Some(Fixed::Formula) && segments.is_some();
        if example.fixed.is_some() && !value {
            if item.fixed != example.fixed {
                return failed(self.describe(pattern));
            }
            let field = segments.and_then(|segments| segments.only_field());
            return Ok(field
                .map(|field| Event::Value {
                    field,
                    value: "".into(),
                    upper: false,
                    id: item.id.clone(),
                })
                .into_iter()
                .collect());
        }
        let Some(segments) = segments else {
            return failed(self.describe(pattern));
        };
        if item.fixed.is_some_and(|fixed| fixed != Fixed::Formula) {
            return failed(self.describe(pattern));
        }
        // The pattern is almost only fields, so text alone cannot identify the paragraph. Compare its look too.
        if !context.in_cell && item.look != example.look && segments.letters() < 2 {
            return failed(format!(
                "{} với kiểu \"{}\", nhưng đoạn này có kiểu \"{}\"",
                self.describe(pattern),
                example.look,
                item.look
            ));
        }
        let Some(values) = segments.read(&item.text) else {
            return failed(self.describe(pattern));
        };
        let names: Vec<&str> = segments.names().collect();
        let events = values
            .into_iter()
            .zip(names)
            .map(|(found, field)| Event::Value {
                field,
                value: Value::Text(found.value),
                upper: is_upper_field(segments, found.segment),
                id: item.id.clone(),
            });
        Ok(events.collect())
    }

    fn describe(&self, pattern: &Pattern) -> String {
        match pattern {
            Pattern::Paragraph(paragraph) if paragraph.fixed.is_some() => {
                let id = &paragraph.id;
                let advice = if paragraph.fixed == Some(Fixed::Formula) {
                    format!(
                        " (nếu có lần lặp gõ sẵn giá trị thay cho công thức, hãy gán cả ô {id} là một trường)"
                    )
                } else {
                    String::new()
                };
                format!("{} như ở {id}{advice}", paragraph.plain())
            }
            Pattern::Paragraph(paragraph) => {
                let text = self
                    .compiled
                    .segments
                    .get(paragraph.id.as_str())
                    .map(|segments| segments.show())
                    .unwrap_or_default();
                format!("\"{}\" ({})", shorten(&text, 60), paragraph.id)
            }
            Pattern::Table(table, _) => format!("một bảng như {}", table.id),
            Pattern::Row(row, _) => format!("một dòng như {}", row.id),
            Pattern::Content(_) | Pattern::Repeat(..) => "nội dung khác".into(),
        }
    }

    fn explain(&self, failure: &Failure, part: &str) -> String {
        let expected = match failure.expected.as_slice() {
            [] => " Theo nhãn thì tới đây đã hết.".to_string(),
            list => format!(
                " Theo nhãn thì chỗ này phải là {}.",
                list[..list.len().min(3)].join(" hoặc ")
            ),
        };
        let context = failure.repeat.map_or(String::new(), |repeat| {
            let RepeatInfo { name, example, .. } = &self.compiled.repeats[repeat];
            format!(
                " Đang đối chiếu phần lặp \"{name}\", bản mẫu {}–{}.",
                example.first().id(),
                example.last().id()
            )
        });
        let place = failure.id.as_deref().unwrap_or("cuối phần");
        format!(
            "{part}: không khớp ở {place} \"{}\".{expected}{context}",
            shorten(&failure.found, 90)
        )
    }

    /// An instance outside its region would stay in every new document as fixed text. Refilling the sample
    /// cannot reveal that, so look for kept content that has the structure of a repeat.
    fn find_strays(&self, outline: &Outline, issues: &mut Vec<Issue>) {
        let mut bodies = Vec::new();
        self.compiled
            .parts
            .iter()
            .for_each(|patterns| repeats_in(patterns, &mut bodies));
        // With hardly any fixed text, a repeat looks like anything.
        bodies.retain(|(_, body)| self.fixed_letters(body) >= 4);
        for (part, patterns) in outline.parts.iter().zip(&self.compiled.parts) {
            self.find_strays_in(&part.items, patterns, &bodies, issues);
            if issues.is_empty() {
                self.check_neighbours(&part.items, patterns, issues);
            }
        }
    }

    /// Rows without fixed text cannot be recognized elsewhere, but one that directly follows a repeat and looks the
    /// same was probably forgotten.
    fn check_neighbours(
        &self,
        siblings: &[Item],
        patterns: &'p [Pattern<'a>],
        issues: &mut Vec<Issue>,
    ) {
        for (index, pattern) in patterns.iter().enumerate() {
            match pattern {
                Pattern::Table(table, rows) => self.check_neighbours(&table.rows, rows, issues),
                Pattern::Row(row, cells) => {
                    for (cell, patterns) in row.cells.iter().zip(cells) {
                        self.check_neighbours(&cell.items, patterns, issues);
                    }
                }
                Pattern::Repeat(repeat, body) => {
                    let repeat = &self.compiled.repeats[*repeat];
                    self.check_neighbours(repeat.example.siblings, body, issues);
                    let before = repeat.region.from.checked_sub(1);
                    let before = before.filter(|_| body.len() == 1 && index > 0);
                    for at in [before, Some(repeat.region.to + 1)].into_iter().flatten() {
                        let kept = |pattern| {
                            let item = siblings.get(at).map(Item::id);
                            item.is_some() && pattern_id(pattern) == item
                        };
                        if patterns.iter().any(kept) && self.continues(repeat, body, siblings, at) {
                            let item = &siblings[at];
                            let message = format!(
                                "Dòng {} \"{}\" nằm sát vùng lặp \"{}\" ({}–{}) và giống hệt bản mẫu. Nếu dòng này thuộc danh sách, hãy mở rộng vùng lặp, nếu không nó sẽ nằm lại trong mọi tài liệu mới.",
                                item.id(),
                                shorten(&item.plain(), 60),
                                repeat.name,
                                repeat.region.first().id(),
                                repeat.region.last().id()
                            );
                            issues.push(Issue::warning(Some(item.id()), message));
                        }
                    }
                }
                Pattern::Paragraph(_) | Pattern::Content(_) => {}
            }
        }
    }

    /// Whether a row looks like the next instance of a repeat, with most of the cells filled.
    fn continues(
        &self,
        repeat: &RepeatInfo,
        body: &'p [Pattern<'a>],
        siblings: &[Item],
        at: usize,
    ) -> bool {
        let (Item::Row(row), Item::Row(example)) = (&siblings[at], repeat.example.first()) else {
            return false;
        };
        let filled = |row: &Row| row.cells.iter().filter(|cell| !cell.is_blank()).count();
        let context = Context {
            prefix: true,
            look: Look::Same,
            ..Context::default()
        };
        let alike = filled(row) * 3 >= filled(example) * 2
            && self.sequence(body, &siblings[at..], context).is_ok();
        // The last group can go on, too.
        let inner = match body.last() {
            Some(Pattern::Repeat(inner, body)) => Some((&self.compiled.repeats[*inner], body)),
            _ => None,
        };
        alike || inner.is_some_and(|(inner, body)| self.continues(inner, body, siblings, at))
    }

    fn find_strays_in(
        &self,
        siblings: &[Item],
        patterns: &'p [Pattern<'a>],
        bodies: &[(usize, &'p [Pattern<'a>])],
        issues: &mut Vec<Issue>,
    ) {
        let kept: HashSet<&str> = patterns.iter().filter_map(pattern_id).collect();
        for (index, item) in siblings
            .iter()
            .enumerate()
            .filter(|(_, item)| kept.contains(item.id()))
        {
            let stray = bodies
                .iter()
                .map(|&(repeat, body)| (&self.compiled.repeats[repeat], body))
                .find(|(repeat, body)| {
                    let context = Context {
                        prefix: true,
                        ..Context::default()
                    };
                    !repeat.region.contains(siblings, index)
                        && self.sequence(body, &siblings[index..], context).is_ok()
                });
            let Some((RepeatInfo { name, region, .. }, _)) = stray else {
                continue;
            };
            let id = item.id();
            let message = format!(
                "Nội dung từ {id} \"{}\" có cấu trúc của phần lặp \"{name}\" nhưng nằm ngoài vùng {}–{}, nên sẽ nằm lại trong mọi tài liệu mới. Hãy mở rộng vùng lặp, hoặc dùng remove nếu không cần nữa.",
                shorten(&item.plain(), 60),
                region.first().id(),
                region.last().id()
            );
            issues.push(Issue::error(Some(id), message));
            break;
        }
        for pattern in patterns {
            match pattern {
                Pattern::Table(table, rows) => {
                    self.find_strays_in(&table.rows, rows, bodies, issues)
                }
                Pattern::Row(row, cells) => {
                    row.cells.iter().zip(cells).for_each(|(cell, patterns)| {
                        self.find_strays_in(&cell.items, patterns, bodies, issues)
                    })
                }
                Pattern::Repeat(repeat, body) => self.find_strays_in(
                    self.compiled.repeats[*repeat].example.siblings,
                    body,
                    bodies,
                    issues,
                ),
                Pattern::Paragraph(_) | Pattern::Content(_) => {}
            }
        }
    }

    fn fixed_letters(&self, patterns: &[Pattern]) -> usize {
        let count = |pattern: &Pattern| match pattern {
            Pattern::Paragraph(paragraph) => self
                .compiled
                .segments
                .get(paragraph.id.as_str())
                .map_or(0, |segments| segments.letters()),
            Pattern::Table(_, rows) => self.fixed_letters(rows),
            Pattern::Row(_, cells) => cells.iter().map(|cell| self.fixed_letters(cell)).sum(),
            Pattern::Content(_) | Pattern::Repeat(..) => 0,
        };
        patterns.iter().map(count).sum()
    }
}

impl<'p, 'a> Program<'p, 'a> {
    fn push(&mut self, step: Step<'p, 'a>, owner: Option<usize>) {
        self.code.push(step);
        self.owners.push(owner);
    }
}

/// Walks back from the final state and lists what was found on the way.
fn trace<'p>(
    program: &Program<'p, '_>,
    items: &[&Item],
    parents: &HashMap<(usize, usize), (usize, usize)>,
    mut inner: HashMap<(usize, usize), Vec<Event<'p>>>,
    last: (usize, usize),
) -> Vec<Event<'p>> {
    let mut path = vec![last];
    while let Some(&from) = parents.get(&path[path.len() - 1])
        && from != path[path.len() - 1]
    {
        path.push(from);
    }
    let id = |at: Option<usize>| {
        at.and_then(|at| items.get(at))
            .map_or(String::new(), |item| item.id().into())
    };
    let mut events: Vec<Event> = Vec::new();
    let mut list = None;
    for state in path.into_iter().rev() {
        let (step, at) = state;
        match &program.code[step] {
            Step::One(_) => events.extend(inner.remove(&state).unwrap_or_default()),
            &Step::Enter(repeat) => events.push(Event::Enter {
                repeat,
                id: id(Some(at)),
            }),
            &Step::Leave(repeat) => events.push(Event::Leave {
                repeat,
                id: id(at.checked_sub(1)),
            }),
            Step::Any(Content {
                id,
                field: Some(field),
                ..
            }) => {
                let Some(paragraph) = items[at].paragraph() else {
                    continue;
                };
                let started = matches!(events.last(), Some(Event::Value { field: last, value: Value::Content(_), id: area, .. }) if last == field && area == id);
                if !started {
                    list = None;
                    events.push(Event::Value {
                        field,
                        value: Value::Content(Vec::new()),
                        upper: false,
                        id: (*id).into(),
                    });
                }
                let Some(Event::Value {
                    value: Value::Content(blocks),
                    ..
                }) = events.last_mut()
                else {
                    continue;
                };
                let Some(mut block) = to_content(paragraph) else {
                    continue;
                };
                if block.kind == BlockKind::Number {
                    let current = paragraph.list.as_ref().map(|list| &list.id);
                    block.restart = list.is_some() && list != current;
                    list = current;
                }
                blocks.push(block);
            }
            _ => {}
        }
    }
    events
}

fn is_blank(pattern: &Pattern) -> bool {
    match pattern {
        Pattern::Paragraph(paragraph) => paragraph.is_blank(),
        Pattern::Row(row, _) => row.cells.iter().all(Cell::is_blank),
        _ => false,
    }
}

/// Compares the first cells that have content in both rows.
fn looks_like(row: &Row, example: &Row, look: Look) -> bool {
    let mut pairs = row.cells.iter().zip(&example.cells);
    let Some((a, b)) = pairs.find(|(a, b)| !a.is_blank() && !b.is_blank()) else {
        return look == Look::Any;
    };
    let text = |cell: &Cell| {
        let paragraph = cell.items.first().and_then(Item::paragraph);
        paragraph.map(|paragraph| (paragraph.bold, paragraph.look.clone()))
    };
    let ((a_bold, a_look), (b_bold, b_look)) =
        (text(a).unwrap_or_default(), text(b).unwrap_or_default());
    (look < Look::Width || a.columns == b.columns)
        && (look < Look::Weight || a_bold == b_bold)
        && (look < Look::Same || a_look == b_look)
}

fn is_upper_field(segments: &Segments, index: usize) -> bool {
    matches!(segments.list[index], Segment::Field { upper: true, .. })
}

fn accepts(content: &Content, item: &Item, landmarks: &HashSet<String>) -> bool {
    let Some(paragraph) = item.paragraph() else {
        return content.field.is_none() && content.kinds.contains(&std::mem::discriminant(item));
    };
    if !content.kinds.contains(&std::mem::discriminant(item)) {
        return false;
    }
    if paragraph
        .heading
        .is_some_and(|heading| !content.headings.contains(&heading))
    {
        return false;
    }
    !landmarks.contains(&loose(&paragraph.text)) || content.texts.contains(&clean(&paragraph.text))
}

fn to_content(paragraph: &Paragraph) -> Option<ContentBlock> {
    if paragraph.fixed.is_some() {
        return None;
    }
    let (kind, level) = match &paragraph.list {
        Some(list) => (
            if list.kind == ListKind::Bullet {
                BlockKind::Bullet
            } else {
                BlockKind::Number
            },
            list.level,
        ),
        None if paragraph.bold || paragraph.heading.is_some() => (BlockKind::Title, 0),
        None => (BlockKind::Text, 0),
    };
    Some(ContentBlock::new(kind, level, clean(&paragraph.text)))
}

fn mismatch(id: &str, found: String, expected: String) -> Failure {
    Failure {
        progress: Vec::new(),
        id: Some(id.into()),
        found,
        expected: vec![expected],
        repeat: None,
    }
}

fn further(best: Option<Failure>, other: Failure) -> Failure {
    let Some(mut best) = best else { return other };
    match best.progress.cmp(&other.progress) {
        std::cmp::Ordering::Less => other,
        std::cmp::Ordering::Greater => best,
        std::cmp::Ordering::Equal => {
            for expected in other.expected {
                if !best.expected.contains(&expected) {
                    best.expected.push(expected);
                }
            }
            best
        }
    }
}

fn pattern_id<'a>(pattern: &Pattern<'a>) -> Option<&'a str> {
    match pattern {
        Pattern::Paragraph(paragraph) => Some(&paragraph.id),
        Pattern::Table(table, _) => Some(&table.id),
        Pattern::Row(row, _) => Some(&row.id),
        Pattern::Content(_) | Pattern::Repeat(..) => None,
    }
}

fn repeats_in<'p, 'a>(patterns: &'p [Pattern<'a>], out: &mut Vec<(usize, &'p [Pattern<'a>])>) {
    for pattern in patterns {
        match pattern {
            Pattern::Repeat(repeat, body) => {
                out.push((*repeat, body));
                repeats_in(body, out);
            }
            Pattern::Table(_, rows) => repeats_in(rows, out),
            Pattern::Row(_, cells) => cells.iter().for_each(|cell| repeats_in(cell, out)),
            Pattern::Paragraph(_) | Pattern::Content(_) => {}
        }
    }
}

/// One instance of a repeat while its values are being collected. The first one is the whole document.
#[derive(Default)]
struct Instance<'e> {
    data: Data,
    /// Name of a repeat → indexes of its instances.
    lists: Vec<(&'e str, Vec<usize>)>,
    /// How many instances were found in each place of a repeat, by index in `Compiled::repeats`.
    found: HashMap<usize, usize>,
    /// Where each value came from and whether it was in ALL CAPS.
    origins: HashMap<&'e str, (&'e str, bool)>,
}

/// Puts each value into the repeat instance it belongs to.
fn collect(events: &[Event], compiled: &Compiled, issues: &mut Vec<Issue>) -> (Data, Vec<usize>) {
    let mut counts = vec![0; compiled.repeats.len()];
    let mut instances = vec![Instance::default()];
    let mut scopes = vec![0];
    for event in events {
        match event {
            &Event::Enter { repeat, .. } => {
                let name = compiled.repeats[repeat].name.as_str();
                let new = instances.len();
                let parent = &mut instances[scopes[scopes.len() - 1]];
                let at = parent.found.entry(repeat).or_default();
                let list = match parent.lists.iter().position(|(other, _)| *other == name) {
                    Some(list) => list,
                    None => {
                        parent.lists.push((name, Vec::new()));
                        parent.lists.len() - 1
                    }
                };
                let list = &mut parent.lists[list].1;
                // The same list in another place: its third row belongs to the third instance.
                if *at == list.len() {
                    list.push(new);
                }
                let child = list[*at];
                *at += 1;
                if child == new {
                    instances.push(Instance::default());
                }
                scopes.push(child);
                counts[repeat] += 1;
            }
            Event::Leave { .. } => drop(scopes.pop()),
            Event::Value {
                field,
                value,
                upper,
                id,
            } => {
                let info = compiled
                    .field(field)
                    .expect("only declared fields are matched");
                let target = &mut instances[scopes[info.scope.len()]];
                add_value(target, field, value, *upper, id, issues);
            }
        }
    }
    if issues.is_empty() {
        for instance in &instances {
            issues.extend(compare_places(instance, compiled));
        }
    }
    let mut data = assemble(&mut instances, 0);
    for field in &compiled.fields {
        if let (Some(text), Some(value)) = (&field.everywhere, data.get_mut(&field.name)) {
            *value = text.as_str().into();
        }
    }
    (data, counts)
}

/// A list that occurs in several places has the same length everywhere.
fn compare_places(instance: &Instance, compiled: &Compiled) -> Vec<Issue> {
    let mut issues = Vec::new();
    for (name, list) in &instance.lists {
        let places = compiled.repeats.iter().enumerate();
        let mut places = places
            .filter(|(_, repeat)| repeat.name == *name)
            .map(|(index, repeat)| (instance.found.get(&index).copied().unwrap_or(0), repeat));
        let full = places.clone().find(|(count, _)| *count == list.len());
        let short = places.find(|(count, _)| *count < list.len());
        if let (Some((most, full)), Some((count, short))) = (full, short) {
            let place = |repeat: &RepeatInfo| {
                let [from, to] = [repeat.region.first(), repeat.region.last()].map(Item::id);
                format!("{from}–{to}")
            };
            let message = format!(
                "Phần lặp \"{name}\" có {most} lần ở {} nhưng {count} lần ở {}. Nếu là cùng một danh sách thì hãy kiểm tra lại các vùng, nếu không thì đặt tên khác nhau.",
                place(full),
                place(short)
            );
            issues.push(Issue::error(Some(short.region.first().id()), message));
        }
    }
    issues
}

fn add_value<'e>(
    target: &mut Instance<'e>,
    field: &'e str,
    value: &Value,
    upper: bool,
    id: &'e str,
    issues: &mut Vec<Issue>,
) {
    let before = target.data.get(field);
    let origin = target.origins.get(field).copied();
    let (Some(before), Some((from, from_upper))) = (before, origin) else {
        target.data.insert(field.into(), value.clone());
        target.origins.insert(field, (id, upper));
        return;
    };
    let empty = |value: &Value| matches!(value, Value::Text(text) if text.is_empty());
    if empty(value) || before == value {
        return;
    }
    let replace = match (before, value) {
        _ if empty(before) => true,
        (Value::Text(a), Value::Text(b)) if same_ignoring_case(a, b) => from_upper && !upper,
        (Value::Text(a), Value::Text(b)) => {
            let message = format!(
                "Trường \"{field}\" có hai giá trị khác nhau: \"{}\" ở {from} và \"{}\" ở {id}. Nếu là hai thông tin khác nhau thì tách thành hai trường; nếu trường thuộc về từng lần lặp thì không dùng nó ngoài phần lặp.",
                shorten(a, 50),
                shorten(b, 50)
            );
            issues.push(Issue::error(Some(id), message));
            false
        }
        _ => {
            let message = format!(
                "Trường \"{field}\" được dùng cho hai vùng nội dung khác nhau ({from} và {id}). Hãy tách thành hai trường."
            );
            issues.push(Issue::error(Some(id), message));
            false
        }
    };
    if replace {
        target.data.insert(field.into(), value.clone());
        target.origins.insert(field, (id, upper));
    }
}

fn assemble(instances: &mut [Instance], index: usize) -> Data {
    let mut data = std::mem::take(&mut instances[index].data);
    for (name, list) in std::mem::take(&mut instances[index].lists) {
        let entries = list.into_iter().map(|child| assemble(instances, child));
        data.insert(name.into(), Value::List(entries.collect()));
    }
    data
}

/// The example must be recognised as exactly one instance. Shifted boundaries mean the pattern is ambiguous.
fn check_examples(events: &[Event], compiled: &Compiled, issues: &mut Vec<Issue>) {
    for (index, repeat) in compiled.repeats.iter().enumerate() {
        let mut items = repeat
            .example
            .items()
            .iter()
            .filter(|item| !item.is_blank())
            .map(Item::id);
        let first = items.next().unwrap_or_default();
        let last = items.next_back().unwrap_or(first);
        let mut found = Vec::new();
        let mut start = "";
        for event in events {
            match event {
                Event::Enter { repeat, id } if *repeat == index => start = id,
                Event::Leave { repeat, id }
                    if *repeat == index && (start == first || id == last) =>
                {
                    found.push((start, id.as_str()))
                }
                _ => {}
            }
        }
        if !found.contains(&(first, last)) {
            let found: Vec<String> = found
                .iter()
                .map(|(start, end)| format!("{start}–{end}"))
                .collect();
            let found = if found.is_empty() {
                "chỗ khác".into()
            } else {
                found.join(", ")
            };
            let message = format!(
                "Phần lặp \"{}\": bản mẫu là {first}–{last} nhưng khi đối chiếu lại nhận ra {found}. Ranh giới giữa các lần lặp chưa rõ, hãy kiểm tra lại vùng và bản mẫu.",
                repeat.name
            );
            issues.push(Issue::error(Some(first), message));
        }
    }
}
