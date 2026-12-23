//! Checks labels and combines them with the sample into a pattern.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::{
    labels::{Issue, Labels, RepeatLabel},
    model::{Cell, Fixed, Item, Kind, Outline, Paragraph, Row, Table, clean, paragraphs, shorten},
    segments::{Everywhere, Segment, Segments, is_upper, same_ignoring_case},
    xlsx::{
        formula::{Reference, Token, tokens},
        layout::same_name,
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FieldType {
    /// A short string inside a sentence or cell.
    Text,
    /// One or more paragraphs.
    Content,
    /// A placeholder for a picture.
    Image,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FieldInfo {
    pub name: String,
    pub label: String,
    pub guide: String,
    #[serde(rename = "type")]
    pub kind: FieldType,
    /// Repeats that contain this field, outermost first.
    pub scope: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub everywhere: Option<String>,
}

/// Consecutive items on the same level.
#[derive(Clone, Copy, Debug)]
pub struct Range<'a> {
    pub siblings: &'a [Item],
    pub from: usize,
    /// Inclusive.
    pub to: usize,
}

impl<'a> Range<'a> {
    pub fn items(&self) -> &'a [Item] {
        &self.siblings[self.from..=self.to]
    }

    pub fn first(&self) -> &'a Item {
        &self.siblings[self.from]
    }

    pub fn last(&self) -> &'a Item {
        &self.siblings[self.to]
    }

    pub fn is_among(&self, siblings: &[Item]) -> bool {
        std::ptr::eq(self.siblings, siblings)
    }

    pub fn contains(&self, siblings: &[Item], index: usize) -> bool {
        self.is_among(siblings) && (self.from..=self.to).contains(&index)
    }
}

/// Pattern used to match a file.
#[derive(Debug)]
pub enum Pattern<'a> {
    /// The text pattern is in `Compiled::segments`.
    Paragraph(&'a Paragraph),
    Table(&'a Table, Vec<Pattern<'a>>),
    /// Patterns of every cell.
    Row(&'a Row, Vec<Vec<Pattern<'a>>>),
    Content(Content<'a>),
    /// Index in `Compiled::repeats`.
    Repeat(usize, Vec<Pattern<'a>>),
}

/// Free-form area. Without `field`, the content is dropped.
#[derive(Debug)]
pub struct Content<'a> {
    pub id: &'a str,
    pub field: Option<&'a str>,
    /// Paragraphs, tables or rows.
    pub kinds: HashSet<std::mem::Discriminant<Item>>,
    /// Things the area contains in the sample, so they may appear in this area of other files as well.
    pub headings: HashSet<u8>,
    pub texts: HashSet<String>,
}

#[derive(Debug)]
pub struct RepeatInfo<'a> {
    pub name: String,
    pub label: String,
    /// Enclosing repeats.
    pub scope: Vec<String>,
    pub region: Range<'a>,
    pub example: Range<'a>,
}

#[derive(Default)]
pub struct Compiled<'a> {
    /// Pattern of each part, in the order of the outline.
    pub parts: Vec<Vec<Pattern<'a>>>,
    pub fields: Vec<FieldInfo>,
    pub repeats: Vec<RepeatInfo<'a>>,
    pub contents: Vec<(&'a str, Range<'a>)>,
    /// Content left out of the template.
    pub removed: Vec<Range<'a>>,
    /// Irregular items inside a repeated region, skipped when matching.
    pub ignored: HashSet<&'a str>,
    /// Text pattern of every paragraph that stays in the template, by paragraph id.
    pub segments: HashMap<&'a str, Segments>,
    pub issues: Vec<Issue>,
    /// The labels are too broken to be matched against the sample.
    pub broken: bool,
}

impl Compiled<'_> {
    pub fn field(&self, name: &str) -> Option<&FieldInfo> {
        self.fields.iter().find(|field| field.name == name)
    }
}

#[derive(Clone, Copy)]
enum Entry<'a> {
    Item(&'a [Item], usize),
    Cell(&'a Cell),
}

#[derive(Clone, Copy)]
struct Span<'a> {
    range: Range<'a>,
    kind: SpanKind<'a>,
    opened: bool,
}

#[derive(Clone, Copy)]
enum SpanKind<'a> {
    Repeat(Range<'a>, &'a RepeatLabel),
    Content(&'a str),
    Remove,
}

/// One place where a field is used.
struct Use<'a> {
    kind: FieldType,
    scope: Vec<String>,
    /// Paragraph and index of the segment, for text.
    place: Option<(&'a str, usize)>,
    value: String,
    upper: bool,
}

/// Longer paragraphs are prose; shorter ones are values such as a name or a version.
const PROSE_LENGTH: usize = 80;

/// Keeps going after errors to report all of them, because an agent fixes many errors in one round
/// much faster than one at a time.
pub fn compile<'a>(outline: &'a Outline, labels: &'a Labels) -> Compiled<'a> {
    let everywhere = labels
        .fields
        .iter()
        .filter_map(|field| Some((field.name.as_str(), field.everywhere.as_deref()?)));
    let mut compiler = Compiler {
        outline,
        labels,
        entries: HashMap::new(),
        covered: HashMap::new(),
        labelled: HashMap::new(),
        spans: Vec::new(),
        taken: HashSet::new(),
        unique: HashSet::new(),
        uses: HashMap::new(),
        everywhere: Everywhere::new(everywhere),
        out: Compiled::default(),
    };
    compiler.run();
    compiler.out
}

struct Compiler<'a> {
    outline: &'a Outline,
    labels: &'a Labels,
    entries: HashMap<&'a str, Entry<'a>>,
    /// Cells hidden by the merged cell to their left.
    covered: HashMap<&'a str, &'a str>,
    /// Labels from `blocks`, by paragraph or cell id.
    labelled: HashMap<&'a str, Segments>,
    spans: Vec<Span<'a>>,
    /// Ids in `labelled` that were used.
    taken: HashSet<&'a str>,
    /// Paragraphs that appear exactly once in every new document.
    unique: HashSet<&'a str>,
    uses: HashMap<String, Vec<Use<'a>>>,
    everywhere: Everywhere,
    out: Compiled<'a>,
}

impl<'a> Compiler<'a> {
    fn run(&mut self) {
        for part in &self.outline.parts {
            self.register(&part.items);
        }
        self.read_fields();
        self.read_spans();
        self.read_blocks();
        for part in &self.outline.parts {
            // Notes only stay when the paragraph they belong to stays, exactly once.
            for note in part.items.iter().filter_map(Item::paragraph) {
                if note
                    .anchor
                    .as_ref()
                    .is_some_and(|anchor| !self.unique.contains(anchor.as_str()))
                {
                    self.out.ignored.insert(&note.id);
                }
            }
            let patterns = self.sequence(&part.items, 0, part.items.len(), &[]);
            if patterns.is_empty() && self.outline.kind == Kind::Xlsx {
                self.error(None, "Không thể bỏ mọi trang tính của file Excel.");
            }
            self.out.parts.push(patterns);
        }
        self.report_unused();
        self.settle_fields();
        self.check_shared_lists();
    }

    fn error(&mut self, id: Option<&str>, message: impl Into<String>) {
        self.out.broken = true;
        self.out.issues.push(Issue::error(id, message));
    }

    fn warn(&mut self, id: Option<&str>, message: impl Into<String>) {
        self.out.issues.push(Issue::warning(id, message));
    }

    fn register(&mut self, siblings: &'a [Item]) {
        for (index, item) in siblings.iter().enumerate() {
            // In Excel a cell and its text share one id, which refers to the cell.
            self.entries
                .entry(item.id())
                .or_insert(Entry::Item(siblings, index));
            match item {
                Item::Paragraph(_) => {}
                Item::Table(table) => self.register(&table.rows),
                Item::Row(row) => {
                    for (index, cell) in row.cells.iter().enumerate() {
                        self.entries.insert(&cell.id, Entry::Cell(cell));
                        let covered = row.cells[index + 1..]
                            .iter()
                            .take(cell.columns as usize - 1);
                        self.covered
                            .extend(covered.map(|other| (other.id.as_str(), cell.id.as_str())));
                        self.register(&cell.items);
                    }
                }
            }
        }
    }

    fn range(&mut self, from: &'a str, to: &'a str, what: &str) -> Option<Range<'a>> {
        let (Some(&a), Some(&b)) = (self.entries.get(from), self.entries.get(to)) else {
            let missing = if self.entries.contains_key(from) {
                to
            } else {
                from
            };
            self.error(
                Some(missing),
                format!("{what}: không có mã {missing} trong file mẫu."),
            );
            return None;
        };
        let (Entry::Item(siblings, a), Entry::Item(others, b)) = (a, b) else {
            let hint = if self.outline.kind == Kind::Xlsx {
                "dòng, ví dụ s1!5"
            } else {
                "đoạn, bảng hoặc dòng của bảng"
            };
            self.error(
                Some(from),
                format!("{what}: {from}–{to} là ô. Vùng phải tính theo {hint}."),
            );
            return None;
        };
        if !std::ptr::eq(siblings, others) {
            self.error(
                Some(from),
                format!("{what}: {from} và {to} không cùng cấp. Hai đầu của một vùng phải cùng là đoạn/bảng ở một nơi, hoặc cùng là dòng của một bảng."),
            );
            return None;
        }
        if a > b {
            self.error(Some(from), format!("{what}: {from} nằm sau {to}."));
            return None;
        }
        Some(Range {
            siblings,
            from: a,
            to: b,
        })
    }

    fn read_fields(&mut self) {
        let labels = self.labels;
        for field in &labels.fields {
            self.check_name(&field.name);
            if self.out.field(&field.name).is_some() {
                self.error(
                    None,
                    format!("Trường \"{}\" được khai báo hai lần.", field.name),
                );
                continue;
            }
            self.out.fields.push(FieldInfo {
                name: field.name.clone(),
                label: field.label.clone(),
                guide: field.guide.clone(),
                kind: FieldType::Text,
                scope: Vec::new(),
                everywhere: field.everywhere.as_deref().map(clean),
            });
        }
        for repeat in &labels.repeats {
            self.check_name(&repeat.name);
            if self.out.field(&repeat.name).is_some() {
                self.error(
                    None,
                    format!(
                        "\"{}\" vừa là tên trường vừa là tên phần lặp. Hãy đặt khác nhau.",
                        repeat.name
                    ),
                );
            }
        }
    }

    /// Names end up inside tags, where people type and read them.
    fn check_name(&mut self, name: &str) {
        let valid = name.starts_with(|char: char| char.is_ascii_lowercase())
            && name
                .chars()
                .all(|char| char.is_ascii_lowercase() || char.is_ascii_digit() || char == '_');
        if !valid {
            self.error(None, format!("Tên \"{name}\" không hợp lệ. Tên chỉ gồm chữ thường không dấu, số và dấu gạch dưới, ví dụ ten_du_an."));
        }
    }

    fn read_spans(&mut self) {
        let labels = self.labels;
        for content in &labels.contents {
            let field = &content.field;
            if self.out.field(field).is_none() {
                self.error(
                    Some(&content.from),
                    format!("Trường \"{field}\" chưa được khai báo trong fields."),
                );
            }
            if self.outline.kind == Kind::Xlsx {
                let message = format!(
                    "File Excel không dùng contents. Hãy gán từng ô bằng blocks, hoặc dùng repeats cho các dòng {}–{}.",
                    content.from, content.to
                );
                self.error(Some(&content.from), message);
                continue;
            }
            let Some(range) = self.range(
                &content.from,
                &content.to,
                &format!("Vùng nội dung \"{field}\""),
            ) else {
                continue;
            };
            if let Some(table) = range.items().iter().find(|item| item.paragraph().is_none()) {
                let id = table.id();
                self.error(
                    Some(id),
                    format!("Vùng nội dung \"{field}\" chứa bảng {id}. Hãy tách vùng ra và gán nhãn riêng cho bảng: dòng lặp thì dùng repeats, bảng không cần nữa thì dùng remove."),
                );
            }
            self.spans.push(Span {
                range,
                kind: SpanKind::Content(field),
                opened: false,
            });
        }
        for repeat in &labels.repeats {
            let name = &repeat.name;
            let region = self.range(
                &repeat.region_from,
                &repeat.region_to,
                &format!("Vùng lặp \"{name}\""),
            );
            let example = self.range(
                &repeat.example_from,
                &repeat.example_to,
                &format!("Bản mẫu của \"{name}\""),
            );
            let (Some(region), Some(mut example)) = (region, example) else {
                continue;
            };
            let text = region.items().iter().find_map(Item::paragraph);
            if let (Kind::Xlsx, Some(text)) = (self.outline.kind, text) {
                let id = &text.id;
                self.error(
                    Some(id),
                    format!("Vùng lặp \"{name}\" phải gồm các dòng, ví dụ s1!5–s1!9, hoặc các trang tính. {id} không phải dòng."),
                );
                continue;
            }
            if !example.is_among(region.siblings)
                || example.from < region.from
                || example.to > region.to
            {
                let RepeatLabel {
                    example_from,
                    example_to,
                    region_from,
                    region_to,
                    ..
                } = repeat;
                self.error(Some(example_from), format!("Phần lặp \"{name}\": bản mẫu {example_from}–{example_to} phải nằm trong vùng {region_from}–{region_to}."));
                continue;
            }
            // Empty lines between instances belong to the example, so new documents keep their spacing.
            while example.to < region.to && region.siblings[example.to + 1].is_blank() {
                example.to += 1;
            }
            self.spans.push(Span {
                range: region,
                kind: SpanKind::Repeat(example, repeat),
                opened: false,
            });
        }
        for removed in &labels.remove {
            let Some(range) = self.range(&removed.from, &removed.to, "Phần bỏ đi") else {
                continue;
            };
            let sheet = range
                .items()
                .iter()
                .find_map(|item| item.id().strip_suffix("!tab"));
            if let Some(sheet) = sheet {
                let message = format!(
                    "Không bỏ riêng tên trang tính được. Hãy gán nhãn cho {sheet}!tab, hoặc bỏ cả trang tính bằng mã {sheet}."
                );
                self.error(Some(range.first().id()), message);
                continue;
            }
            self.spans.push(Span {
                range,
                kind: SpanKind::Remove,
                opened: false,
            });
        }
    }

    fn read_blocks(&mut self) {
        let labels = self.labels;
        for block in &labels.blocks {
            let id = block.id.as_str();
            let Some((&key, &entry)) = self.entries.get_key_value(id) else {
                self.error(Some(id), format!("Không có mã {id} trong file mẫu."));
                continue;
            };
            let original = match entry {
                Entry::Cell(cell) => cell.plain(),
                Entry::Item(siblings, index) => match &siblings[index] {
                    Item::Paragraph(paragraph) => paragraph.plain(),
                    other => {
                        let what = if matches!(other, Item::Table(_)) {
                            "bảng"
                        } else {
                            "dòng"
                        };
                        self.error(
                            Some(id),
                            format!("{id} là {what}. Hãy gán nhãn cho từng ô."),
                        );
                        continue;
                    }
                },
            };
            if let Some(cell) = self.covered.get(id) {
                let message = format!("{id} nằm trong ô gộp {cell}. Hãy gán nhãn cho {cell}.");
                self.error(Some(id), message);
                continue;
            }
            let segments = Segments::parse(&block.text);
            let unknown: Vec<String> = segments
                .names()
                .filter(|name| self.out.field(name).is_none())
                .map(Into::into)
                .collect();
            if !unknown.is_empty() {
                for name in unknown {
                    self.error(
                        Some(id),
                        format!("Trường \"{name}\" ở {id} chưa được khai báo trong fields."),
                    );
                }
            } else if !segments.has_field() {
                if clean(&block.text) != original {
                    self.warn(
                        Some(id),
                        format!("Nhãn ở {id} không có trường nào nên được bỏ qua."),
                    );
                }
            } else if segments
                .list
                .windows(2)
                .any(|pair| pair[0].is_field() && pair[1].is_field())
            {
                self.error(Some(id), format!("{id}: hai trường đứng sát nhau, không có chữ ngăn cách nên không tách được. Hãy gộp thành một trường."));
            } else if self.labelled.insert(key, segments).is_some() {
                self.error(
                    Some(id),
                    format!("{id} được gán nhãn hai lần trong blocks."),
                );
            }
        }
    }

    fn record(
        &mut self,
        kind: FieldType,
        scope: &[String],
        field: &str,
        value: String,
        place: Option<(&'a str, usize)>,
    ) {
        // Project-wide fields always sit at the top level, even when they occur inside a repeat.
        let info = self.out.field(field);
        let everywhere = info.and_then(|field| field.everywhere.as_deref());
        let upper = everywhere.is_some_and(|text| is_upper(&value) && !is_upper(text));
        let scope = if everywhere.is_some() {
            Vec::new()
        } else {
            scope.to_vec()
        };
        self.uses.entry(field.into()).or_default().push(Use {
            kind,
            scope,
            place,
            value,
            upper,
        });
    }

    /// Builds patterns for sibling items from `from` up to but not including `end`.
    fn sequence(
        &mut self,
        siblings: &'a [Item],
        from: usize,
        end: usize,
        scope: &[String],
    ) -> Vec<Pattern<'a>> {
        let mut out = Vec::new();
        let mut index = from;
        while index < end {
            let item = &siblings[index];
            let at = index;
            index += 1;
            if self.out.ignored.contains(item.id()) {
                continue;
            }
            if let Some(span) = self.span_at(siblings, at) {
                if span.range.to >= end {
                    self.error(
                        Some(item.id()),
                        format!(
                            "Vùng {}–{} chồng lên một vùng khác.",
                            item.id(),
                            span.range.last().id()
                        ),
                    );
                }
                out.extend(self.open_span(span, scope));
                index = end.min(span.range.to + 1);
                continue;
            }
            match item {
                Item::Paragraph(paragraph) => {
                    let label = self.take_label(&paragraph.id);
                    out.extend(self.paragraph(
                        paragraph,
                        label,
                        scope,
                        Some(Range {
                            siblings,
                            from: at,
                            to: at,
                        }),
                    ));
                }
                Item::Table(table) => {
                    let rows = self.sequence(&table.rows, 0, table.rows.len(), scope);
                    out.push(Pattern::Table(table, rows));
                }
                Item::Row(row) => {
                    if !item.is_blank() || row.cells.iter().any(|cell| self.has_label(cell)) {
                        let cells = row
                            .cells
                            .iter()
                            .map(|cell| self.cell(cell, scope))
                            .collect();
                        out.push(Pattern::Row(row, cells));
                    }
                }
            }
        }
        out
    }

    /// Finds the next area that starts here and marks it as opened.
    fn span_at(&mut self, siblings: &'a [Item], index: usize) -> Option<Span<'a>> {
        // When two areas start at the same item, the wider one encloses the other.
        let order = |span: &Span| {
            let kind = match span.kind {
                SpanKind::Repeat(..) => 0,
                SpanKind::Content(_) => 1,
                SpanKind::Remove => 2,
            };
            (std::cmp::Reverse(span.range.to), kind)
        };
        let span = self
            .spans
            .iter_mut()
            .filter(|span| {
                !span.opened && span.range.is_among(siblings) && span.range.from == index
            })
            .min_by_key(|span| order(span))?;
        span.opened = true;
        Some(*span)
    }

    fn open_span(&mut self, span: Span<'a>, scope: &[String]) -> Option<Pattern<'a>> {
        let range = span.range;
        let (example, label) = match span.kind {
            SpanKind::Remove => {
                self.out.removed.push(range);
                if scope.is_empty() {
                    let items = range.items().iter();
                    items.for_each(|item| all_ids(item, &mut self.out.ignored));
                    return None;
                }
                return Some(Pattern::Content(content(range.first().id(), None, range)));
            }
            SpanKind::Content(field) => {
                self.record(FieldType::Content, scope, field, String::new(), None);
                self.out.contents.push((field, range));
                if let Some(image) = range
                    .items()
                    .iter()
                    .filter_map(Item::paragraph)
                    .find(|paragraph| paragraph.fixed.is_some())
                {
                    self.warn(Some(&image.id), format!("{} ở {} nằm trong vùng nội dung \"{field}\" nên sẽ bị bỏ khỏi template.", image.plain(), image.id));
                }
                return Some(Pattern::Content(content(
                    range.first().id(),
                    Some(field),
                    range,
                )));
            }
            SpanKind::Repeat(example, label) => (example, label),
        };
        let index = self.out.repeats.len();
        let same = |other: &&RepeatInfo| other.name == label.name;
        if let Some(other) = self.out.repeats.iter().find(same)
            && other.scope != scope
        {
            let first = other.region.first().id();
            let message = format!(
                "Phần lặp \"{}\" ở {} và ở {first} không cùng cấp: một chỗ nằm trong phần lặp khác. Hãy đặt hai tên khác nhau.",
                label.name,
                range.first().id()
            );
            self.error(Some(range.first().id()), message);
        }
        self.out.repeats.push(RepeatInfo {
            name: label.name.clone(),
            label: label.label.clone(),
            scope: scope.to_vec(),
            region: range,
            example,
        });
        self.ignore_removed_instances(range, example);
        let mut scope = scope.to_vec();
        scope.push(label.name.clone());
        let body = self.sequence(range.siblings, example.from, example.to + 1, &scope);
        let is_empty = |pattern: &Pattern| {
            let nothing = |content: &Content| content.field.is_none();
            matches!(pattern, Pattern::Content(content) if nothing(content))
        };
        let nested = |pattern: &Pattern| matches!(pattern, Pattern::Repeat(..));
        let is_sheet = |item: &Item| matches!(item, Item::Table(_));
        let problem = if body.iter().all(is_empty) {
            "bản mẫu không có nội dung, hoặc đã bị bỏ hết. Hãy chọn một lần lặp khác làm bản mẫu."
        } else if self.outline.kind == Kind::Xlsx
            && is_sheet(range.first())
            && body.iter().any(nested)
        {
            "các trang tính lặp lại không được chứa một phần lặp trang tính khác. Hãy dùng một phần lặp cho mọi trang tính giống nhau."
        } else {
            return Some(Pattern::Repeat(index, body));
        };
        let message = format!("Phần lặp \"{}\": {problem}", label.name);
        self.error(Some(range.first().id()), message);
        None
    }

    /// Irregular instances that are marked for removal are not used for matching. Neither are parts of instances.
    fn ignore_removed_instances(&mut self, region: Range<'a>, example: Range<'a>) {
        let waiting = |span: &Span| matches!(span.kind, SpanKind::Remove) && !span.opened;
        if !self.spans.iter().any(waiting) {
            return;
        }
        let mut inside = HashSet::new();
        for (item, index) in region.items().iter().zip(region.from..) {
            if !(example.from..=example.to).contains(&index) {
                all_ids(item, &mut inside);
            }
        }
        for span in self.spans.iter_mut().filter(|span| waiting(span)) {
            let items = span.range.items();
            if items.iter().all(|item| inside.contains(item.id())) {
                span.opened = true;
                items
                    .iter()
                    .for_each(|item| all_ids(item, &mut self.out.ignored));
            }
        }
    }

    fn cell(&mut self, cell: &'a Cell, scope: &[String]) -> Vec<Pattern<'a>> {
        let Some(label) = self.take_label(&cell.id) else {
            return self.sequence(&cell.items, 0, cell.items.len(), scope);
        };
        let id = &cell.id;
        let first = cell.items.iter().find_map(Item::paragraph);
        let filled: Vec<&Item> = cell.items.iter().filter(|item| !item.is_blank()).collect();
        if self.outline.kind == Kind::Docx
            && let Some(only) = label.only_field()
        {
            if filled.iter().any(|item| matches!(item, Item::Table(_))) {
                self.error(
                    Some(id),
                    format!("Ô {id} chứa một bảng con. Hãy gán nhãn cho từng ô của bảng con."),
                );
                return Vec::new();
            }
            let info = self
                .out
                .field(only)
                .expect("checked when the label was read");
            // When a cell has several paragraphs or bullets, new documents may use them as well.
            let listed = filled
                .first()
                .and_then(|item| item.paragraph())
                .is_some_and(|paragraph| paragraph.list.is_some() && paragraph.fixed.is_none());
            if info.everywhere.is_none() && (filled.len() > 1 || listed) {
                let range = Range {
                    siblings: &cell.items,
                    from: 0,
                    to: cell.items.len() - 1,
                };
                let field = self.name_of(only);
                let value = filled
                    .iter()
                    .map(|item| item.plain())
                    .collect::<Vec<_>>()
                    .join("\n");
                self.record(FieldType::Content, scope, field, value, None);
                self.out.contents.push((field, range));
                return vec![Pattern::Content(content(id, Some(field), range))];
            }
        }
        let target = filled.first().map_or(first, |item| item.paragraph());
        match target {
            Some(target) if filled.len() <= 1 => self
                .paragraph(target, Some(label), scope, None)
                .into_iter()
                .collect(),
            _ => {
                let ids = cell
                    .items
                    .iter()
                    .map(Item::id)
                    .collect::<Vec<_>>()
                    .join(", ");
                self.error(Some(id), format!("Ô {id} có {} đoạn. Hãy gán nhãn riêng cho từng đoạn ({ids}), hoặc để cả ô là một trường.", filled.len()));
                Vec::new()
            }
        }
    }

    fn paragraph(
        &mut self,
        item: &'a Paragraph,
        label: Option<Segments>,
        scope: &[String],
        range: Option<Range<'a>>,
    ) -> Option<Pattern<'a>> {
        let id = &item.id;
        let whole = label
            .as_ref()
            .is_some_and(|label| label.only_field().is_some());
        // The value can take the place of a formula, but it cannot be written into the middle of one.
        let value = item.fixed == Some(Fixed::Formula) && whole;
        if let Some(fixed) = item.fixed.filter(|_| !value) {
            if let Some(label) = label {
                match label.only_field() {
                    Some(field) if fixed == Fixed::Image => {
                        self.record(FieldType::Image, scope, field, String::new(), None);
                        self.out.segments.insert(id, label);
                    }
                    _ if fixed == Fixed::Formula => self.error(
                        Some(id),
                        format!("{id} là công thức nên không chèn trường vào giữa được. Hãy để nguyên công thức, hoặc gán cả ô là một trường."),
                    ),
                    _ => self.error(
                        Some(id),
                        format!("{id} là {}, không điền chữ vào được.", item.plain()),
                    ),
                }
            }
            return Some(Pattern::Paragraph(item));
        }
        let Some(label) = label else {
            if item.is_blank() {
                return None;
            }
            let segments = self.everywhere.split(&item.text);
            return Some(self.keep(item, segments, scope));
        };
        // Long prose outside repeats: a new document may need more paragraphs than the sample.
        if let (Some(only), Some(range)) = (label.only_field(), range)
            && scope.is_empty()
            && item.heading.is_none()
            && self.outline.kind == Kind::Docx
            && clean(&item.text).chars().count() > PROSE_LENGTH
            && self
                .out
                .field(only)
                .is_some_and(|field| field.everywhere.is_none())
        {
            let field = self.name_of(only);
            self.record(FieldType::Content, scope, field, clean(&item.text), None);
            self.out.contents.push((field, range));
            return Some(Pattern::Content(content(id, Some(field), range)));
        }
        let split = |segment: Segment| match segment {
            Segment::Text(text) => self.everywhere.split(&text),
            field => vec![field],
        };
        let segments = label.list.into_iter().flat_map(split).collect();
        Some(self.keep(item, segments, scope))
    }

    /// The name of a field with the lifetime of the labels.
    fn name_of(&self, name: &str) -> &'a str {
        let field = self.labels.fields.iter().find(|field| field.name == name);
        &field.expect("checked when the label was read").name
    }

    /// Records a paragraph that stays in the template, possibly with fields.
    fn keep(
        &mut self,
        item: &'a Paragraph,
        segments: Vec<Segment>,
        scope: &[String],
    ) -> Pattern<'a> {
        let segments = Segments::new(segments);
        match segments.read(&item.text) {
            Some(values) => {
                for found in values {
                    let Segment::Field { name, .. } = &segments.list[found.segment] else {
                        continue;
                    };
                    self.record(
                        FieldType::Text,
                        scope,
                        name,
                        found.value,
                        Some((&item.id, found.segment)),
                    );
                }
            }
            None => {
                let message = format!(
                    "{}: \"{}\" không khớp với nội dung gốc \"{}\". Hãy chép lại nguyên văn nội dung gốc rồi chỉ thay phần cần điền.",
                    item.id,
                    shorten(&segments.show(), 90),
                    shorten(&clean(&item.text), 90)
                );
                self.error(Some(&item.id), message);
            }
        }
        self.out.segments.insert(&item.id, segments);
        if scope.is_empty() {
            self.unique.insert(&item.id);
        }
        Pattern::Paragraph(item)
    }

    fn has_label(&self, cell: &Cell) -> bool {
        self.labelled.contains_key(cell.id.as_str())
            || cell
                .items
                .iter()
                .any(|item| self.labelled.contains_key(item.id()))
    }

    fn take_label(&mut self, id: &'a str) -> Option<Segments> {
        let label = self.labelled.get(id)?;
        self.taken.insert(id);
        Some(label.clone())
    }

    fn report_unused(&mut self) {
        for span in self.spans.clone() {
            let name = match span.kind {
                _ if span.opened => continue,
                SpanKind::Remove => {
                    let mut gone = self.out.ignored.clone();
                    let removed = self.out.removed.iter().flat_map(Range::items);
                    removed.for_each(|item| all_ids(item, &mut gone));
                    if !span
                        .range
                        .items()
                        .iter()
                        .all(|item| gone.contains(item.id()))
                    {
                        let message = format!(
                            "Phần bỏ đi {}–{} vượt qua ranh giới của một vùng lặp. Hãy tách nó thành từng phần nằm hẳn bên trong hoặc bên ngoài vùng đó.",
                            span.range.first().id(),
                            span.range.last().id()
                        );
                        self.error(Some(span.range.first().id()), message);
                    }
                    continue;
                }
                SpanKind::Repeat(_, label) => format!("Phần lặp \"{}\"", label.name),
                SpanKind::Content(field) => format!("Vùng nội dung \"{field}\""),
            };
            let first = span.range.first().id();
            let message = format!(
                "{name} (từ {first}) nằm ngoài bản mẫu của một phần lặp khác, hoặc nằm trong vùng đã bỏ. Trong phần lặp, chỉ gán nhãn bên trong bản mẫu."
            );
            self.error(Some(first), message);
        }
        let labels = self.labels;
        let unused: Vec<&str> = labels
            .blocks
            .iter()
            .map(|block| block.id.as_str())
            .filter(|id| self.labelled.contains_key(id) && !self.taken.contains(id))
            .collect();
        if !unused.is_empty() {
            let more = if unused.len() > 8 { "…" } else { "" };
            let ids = unused[..unused.len().min(8)].join(", ");
            self.warn(None, format!("Bỏ qua nhãn ở {ids}{more} vì nằm ngoài bản mẫu của phần lặp hoặc trong vùng đã gán."));
        }
    }

    /// Settles the type and scope of every field once all of its uses are known.
    fn settle_fields(&mut self) {
        for index in 0..self.out.fields.len() {
            let name = self.out.fields[index].name.clone();
            let Some(uses) = self.uses.get_mut(&name) else {
                // Does not get in the way of matching, so further problems can be found in the same round.
                let message = match &self.out.fields[index].everywhere {
                    Some(text) => format!(
                        "Không tìm thấy chuỗi \"{text}\" của trường \"{name}\" trong phần giữ lại của file mẫu."
                    ),
                    None => format!("Trường \"{name}\" đã khai báo nhưng không dùng ở đâu."),
                };
                self.out.issues.push(Issue::error(None, message));
                continue;
            };
            mark_upper_case(uses);
            for used in uses.iter() {
                if let (true, Some((id, segment))) = (used.upper, used.place)
                    && let Some(Segment::Field { upper, .. }) = self
                        .out
                        .segments
                        .get_mut(id)
                        .and_then(|segments| segments.list.get_mut(segment))
                {
                    *upper = true;
                }
            }
            let has = |kind| uses.iter().any(|used| used.kind == kind);
            // Standing alone in one place and inside a sentence in another: it can only be a short string.
            let kind = [FieldType::Text, FieldType::Content, FieldType::Image]
                .into_iter()
                .find(|&kind| has(kind))
                .expect("a used field has a type");
            let mixed = kind != FieldType::Image && has(FieldType::Image);
            let scope = uses
                .iter()
                .map(|used| used.scope.as_slice())
                .reduce(common_prefix)
                .unwrap_or_default()
                .to_vec();
            (self.out.fields[index].kind, self.out.fields[index].scope) = (kind, scope);
            if mixed {
                self.error(None, format!("Trường \"{name}\" vừa dùng cho hình vừa dùng cho chữ. Hãy tách thành hai trường."));
            }
        }
        let fields = &self.out.fields;
        self.out.contents.retain(|(name, _)| {
            fields
                .iter()
                .any(|field| field.name == *name && field.kind == FieldType::Content)
        });
        let parts = std::mem::take(&mut self.out.parts);
        self.out.parts = parts
            .into_iter()
            .map(|patterns| self.settle_patterns(patterns))
            .collect();
        for index in 0..self.out.repeats.len() {
            let repeat = &self.out.repeats[index];
            if !self
                .out
                .fields
                .iter()
                .any(|field| field.scope.contains(&repeat.name))
            {
                let message = format!(
                    "Phần lặp \"{}\" không có trường nào bên trong nên mọi lần lặp sẽ giống hệt nhau. Hãy gán nhãn cho nội dung của bản mẫu.",
                    repeat.name
                );
                let first = repeat.example.first().id();
                self.error(Some(first), message);
            }
        }
    }

    /// Two lists get one name if they are the same list in two places. Something should show that they are.
    fn check_shared_lists(&mut self) {
        let mut messages = Vec::new();
        for (index, place) in self.out.repeats.iter().enumerate() {
            let others = self.out.repeats.iter().enumerate();
            let others = others.filter(|(other, _)| *other != index);
            let others: Vec<&RepeatInfo> = others
                .map(|(_, other)| other)
                .filter(|other| other.name == place.name)
                .collect();
            let linked = |other: &&RepeatInfo| {
                self.share_a_field(place, other)
                    || self.reads(&place.example, &other.region)
                    || self.reads(&other.example, &place.region)
            };
            if let Some(other) = others.first()
                && !others.iter().any(linked)
            {
                let ids =
                    |range: &Range<'a>| format!("{}–{}", range.first().id(), range.last().id());
                let message = format!(
                    "Phần lặp \"{}\" ở {} dùng chung tên với {} nhưng không có trường hay công thức nào liên quan. Nếu là danh sách khác, hãy đặt tên riêng. Nếu là cùng một danh sách, hãy dùng chung tên trường.",
                    place.name,
                    ids(&place.region),
                    ids(&other.region)
                );
                messages.push((place.region.first().id(), message));
            }
        }
        for (id, message) in messages {
            self.warn(Some(id), message);
        }
    }

    fn share_a_field(&self, a: &RepeatInfo<'a>, b: &RepeatInfo<'a>) -> bool {
        !self
            .fields_in(&a.example)
            .is_disjoint(&self.fields_in(&b.example))
    }

    /// Names of the fields in a range, except for those that have the same value everywhere.
    fn fields_in(&self, range: &Range<'a>) -> HashSet<&str> {
        let inside = paragraphs(range.items());
        let ids: HashSet<&str> = inside.iter().map(|item| item.id.as_str()).collect();
        let short = ids.iter().filter_map(|id| self.out.segments.get(id));
        let long = self.out.contents.iter();
        let long = long.filter(|(_, range)| ids.contains(range.first().id()));
        let local = |name: &&str| {
            let field = self.out.field(name);
            field.is_some_and(|field| field.everywhere.is_none())
        };
        short
            .flat_map(Segments::names)
            .chain(long.map(|(name, _)| *name))
            .filter(local)
            .collect()
    }

    /// Whether formulas in one range of an Excel file use rows or sheets of another range.
    fn reads(&self, formulas: &Range, range: &Range) -> bool {
        let sheets = &self.outline.parts[0].items;
        let name = |sheet: &Item| match sheet {
            Item::Table(table) => table.rows.first()?.paragraph().map(|tab| tab.text.clone()),
            _ => None,
        };
        let ids: HashSet<&str> = range.items().iter().map(Item::id).collect();
        paragraphs(formulas.items()).into_iter().any(|paragraph| {
            let formula = paragraph.formula.as_deref().unwrap_or_default();
            let own = paragraph.id.split('!').next().unwrap_or_default();
            tokens(formula).into_iter().any(|token| {
                let Token::Reference(Reference { sheet, from, .. }) = token else {
                    return false;
                };
                let sheet = match sheet {
                    None => own,
                    Some(other) => sheets
                        .iter()
                        .find(|item| name(item).is_some_and(|name| same_name(&name, &other)))
                        .map_or("", Item::id),
                };
                let row = from.and_then(|from| from.row).map(|row| row.at);
                ids.contains(sheet)
                    || row.is_some_and(|row| ids.contains(format!("{sheet}!{row}").as_str()))
            })
        })
    }

    /// Content areas of fields that turned out to be short strings become ordinary paragraphs.
    fn settle_patterns(&mut self, patterns: Vec<Pattern<'a>>) -> Vec<Pattern<'a>> {
        let mut out = Vec::new();
        for pattern in patterns {
            out.push(match pattern {
                Pattern::Table(table, rows) => Pattern::Table(table, self.settle_patterns(rows)),
                Pattern::Row(row, cells) => Pattern::Row(row, cells.into_iter().map(|cell| self.settle_patterns(cell)).collect()),
                Pattern::Repeat(repeat, body) => Pattern::Repeat(repeat, self.settle_patterns(body)),
                Pattern::Content(Content { id, field: Some(field), .. }) if self.out.field(field).is_some_and(|info| info.kind == FieldType::Text) => {
                    let Some(paragraph) = self.single_paragraph(id) else {
                        self.error(Some(id), format!("Trường \"{field}\" vừa nằm trong câu ở chỗ khác vừa là vùng nhiều đoạn ở {id}. Hãy tách thành hai trường."));
                        continue;
                    };
                    let text = clean(&paragraph.text);
                    let upper = self.uses[field].iter().any(|used| used.upper && used.value == text);
                    self.out.segments.insert(&paragraph.id, Segments::new(vec![Segment::Field { name: field.into(), upper }]));
                    Pattern::Paragraph(paragraph)
                }
                other => other,
            });
        }
        out
    }

    fn single_paragraph(&self, id: &str) -> Option<&'a Paragraph> {
        match *self.entries.get(id)? {
            Entry::Item(siblings, index) => siblings[index].paragraph(),
            Entry::Cell(cell) => {
                let mut filled = cell.items.iter().filter(|item| !item.is_blank());
                let first = filled.next().or(cell.items.first())?;
                if filled.next().is_some() {
                    None
                } else {
                    first.paragraph()
                }
            }
        }
    }
}

/// Ids of an item and of everything inside it.
fn all_ids<'a>(item: &'a Item, out: &mut HashSet<&'a str>) {
    out.insert(item.id());
    match item {
        Item::Paragraph(_) => {}
        Item::Table(table) => table.rows.iter().for_each(|row| all_ids(row, out)),
        Item::Row(row) => {
            for cell in &row.cells {
                out.insert(&cell.id);
                cell.items.iter().for_each(|item| all_ids(item, out));
            }
        }
    }
}

/// Same name in ALL CAPS on the cover page: remember the case instead of reporting two values.
fn mark_upper_case(uses: &mut [Use]) {
    let Some(normal) = uses
        .iter()
        .map(|used| &used.value)
        .find(|value| !value.is_empty() && !is_upper(value))
        .cloned()
    else {
        return;
    };
    for used in uses {
        used.upper |= is_upper(&used.value) && same_ignoring_case(&used.value, &normal);
    }
}

fn content<'a>(id: &'a str, field: Option<&'a str>, range: Range<'a>) -> Content<'a> {
    let paragraphs = || range.items().iter().filter_map(Item::paragraph);
    Content {
        id,
        field,
        kinds: range.items().iter().map(std::mem::discriminant).collect(),
        headings: paragraphs()
            .filter_map(|paragraph| paragraph.heading)
            .collect(),
        texts: paragraphs()
            .map(|paragraph| clean(&paragraph.text))
            .collect(),
    }
}

fn common_prefix<'s>(a: &'s [String], b: &'s [String]) -> &'s [String] {
    let same = a.iter().zip(b).take_while(|(a, b)| a == b).count();
    &a[..same]
}
