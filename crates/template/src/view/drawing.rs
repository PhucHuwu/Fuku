//! The shapes of sheets and slides. Excel and PowerPoint store them in the same way.

use super::{
    media::{Media, Pictures},
    page::{Block, Flow, Grid, GridCell, GridRow, Thing, Unseen},
    shape::{Fill, Frame, Stroke, Theme, emu, frame, is_on, stretch},
    words::{Words, share},
};
use crate::ooxml::{
    dom::{Dom, Node},
    package::Package,
};

/// Between the edges of a shape and its text: top, right, bottom and left.
const INSET: [f32; 4] = [3.6, 7.2, 3.6, 7.2];

/// The look of tables that PowerPoint takes at first. Files of other programs name it without saying what it is.
pub const TABLES: &str = concat!(
    r#"<a:tblStyle styleId="{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}">"#,
    r#"<a:wholeTbl><a:tcTxStyle><a:schemeClr val="dk1"/></a:tcTxStyle><a:tcStyle><a:tcBdr>"#,
    r#"<a:left><a:ln w="12700"><a:solidFill><a:schemeClr val="lt1"/></a:solidFill></a:ln></a:left>"#,
    r#"<a:right><a:ln w="12700"><a:solidFill><a:schemeClr val="lt1"/></a:solidFill></a:ln></a:right>"#,
    r#"<a:top><a:ln w="12700"><a:solidFill><a:schemeClr val="lt1"/></a:solidFill></a:ln></a:top>"#,
    r#"<a:bottom><a:ln w="12700"><a:solidFill><a:schemeClr val="lt1"/></a:solidFill></a:ln></a:bottom>"#,
    r#"<a:insideH><a:ln w="12700"><a:solidFill><a:schemeClr val="lt1"/></a:solidFill></a:ln></a:insideH>"#,
    r#"<a:insideV><a:ln w="12700"><a:solidFill><a:schemeClr val="lt1"/></a:solidFill></a:ln></a:insideV>"#,
    r#"</a:tcBdr><a:fill><a:solidFill><a:schemeClr val="accent1"><a:tint val="20000"/></a:schemeClr></a:solidFill></a:fill>"#,
    r#"</a:tcStyle></a:wholeTbl>"#,
    r#"<a:band1H><a:tcStyle><a:fill><a:solidFill><a:schemeClr val="accent1"><a:tint val="40000"/></a:schemeClr>"#,
    r#"</a:solidFill></a:fill></a:tcStyle></a:band1H>"#,
    r#"<a:lastCol><a:tcTxStyle b="on"><a:schemeClr val="lt1"/></a:tcTxStyle><a:tcStyle><a:fill><a:solidFill>"#,
    r#"<a:schemeClr val="accent1"/></a:solidFill></a:fill></a:tcStyle></a:lastCol>"#,
    r#"<a:firstCol><a:tcTxStyle b="on"><a:schemeClr val="lt1"/></a:tcTxStyle><a:tcStyle><a:fill><a:solidFill>"#,
    r#"<a:schemeClr val="accent1"/></a:solidFill></a:fill></a:tcStyle></a:firstCol>"#,
    r#"<a:lastRow><a:tcTxStyle b="on"><a:schemeClr val="lt1"/></a:tcTxStyle><a:tcStyle><a:tcBdr><a:top><a:ln w="38100">"#,
    r#"<a:solidFill><a:schemeClr val="lt1"/></a:solidFill></a:ln></a:top></a:tcBdr><a:fill><a:solidFill>"#,
    r#"<a:schemeClr val="accent1"/></a:solidFill></a:fill></a:tcStyle></a:lastRow>"#,
    r#"<a:firstRow><a:tcTxStyle b="on"><a:schemeClr val="lt1"/></a:tcTxStyle><a:tcStyle><a:tcBdr><a:bottom><a:ln w="38100">"#,
    r#"<a:solidFill><a:schemeClr val="lt1"/></a:solidFill></a:ln></a:bottom></a:tcBdr><a:fill><a:solidFill>"#,
    r#"<a:schemeClr val="accent1"/></a:solidFill></a:fill></a:tcStyle></a:firstRow></a:tblStyle>"#,
);
/// Tables without any look, and those that only have lines.
const BARE: &str = "{2D5ABB26-0587-4C30-8999-92F81FD0307C}";
const RULED: &str = "{5940675A-B579-460E-94D1-54222C63F5DA}";

/// Where the shapes of a slide find what they do not say themselves.
#[derive(Clone, Default)]
pub struct Basis {
    /// The layout and the master, in this order.
    pub roots: Vec<Node>,
    /// Formats of titles, of texts in the places of the layout, and of all others.
    pub styles: Vec<Vec<Node>>,
    /// Looks of tables.
    pub tables: Vec<Node>,
    /// Of the slide.
    pub number: Option<usize>,
}

pub struct Drawer<'v> {
    pub package: &'v Package,
    pub dom: &'v Dom,
    pub theme: &'v Theme,
    /// Of the part that the shapes stand in.
    pub media: &'v Media,
    pub pictures: &'v mut Pictures,
    pub basis: Basis,
    /// Of letters about which nothing is said, in points.
    pub size: f32,
}

/// What an empty place on a slide is for, if the shape is one.
pub fn holder(dom: &Dom, shape: Node) -> Option<Node> {
    let names = ["nvSpPr", "nvPicPr", "nvGraphicFramePr"];
    let own = names.iter().find_map(|name| dom.child(shape, name))?;
    dom.path(own, &["nvPr", "ph"])
}

/// The places of a master have only few kinds.
fn kind(dom: &Dom, holder: Node) -> &str {
    match dom.attr(holder, "type").unwrap_or("obj") {
        "title" | "ctrTitle" => "title",
        kind @ ("dt" | "ftr" | "sldNum") => kind,
        _ => "body",
    }
}

impl Drawer<'_> {
    /// All shapes below an element, from the back to the front. `filled` is whether places of a slide are shown.
    pub fn things(&mut self, tree: Node, filled: bool) -> Vec<Thing> {
        let shapes = self.dom.children(tree).into_iter();
        shapes
            .filter_map(|shape| {
                let shape = self.known(shape)?;
                if !filled && holder(self.dom, shape).is_some() {
                    return None;
                }
                let place = self.place(shape)?;
                self.thing(shape, place)
            })
            .collect()
    }

    /// Newer kinds of shapes stand in the file twice, the second time for older programs.
    pub fn known(&self, shape: Node) -> Option<Node> {
        const KINDS: [&str; 5] = ["sp", "pic", "cxnSp", "grpSp", "graphicFrame"];
        // The newest charts, ink, three-dimensional models, links to other slides. For older programs there is a picture.
        const NEWEST: [&str; 5] = ["cx", "aink", "am3d", "ps", "sle"];
        let dom = self.dom;
        if !dom.is(shape, "AlternateContent") {
            return KINDS.contains(&dom.name(shape)).then_some(shape);
        }
        let mut sides = dom.children(shape).into_iter().filter(|&side| {
            let needs = dom.attr(side, "Requires").unwrap_or_default();
            !NEWEST.iter().any(|newest| needs.starts_with(newest))
        });
        sides.find_map(|side| {
            let mut inside = dom.children(side).into_iter();
            inside.find(|&node| KINDS.contains(&dom.name(node)))
        })
    }

    /// The places of the layout and of the master that a shape stands in.
    fn based(&self, shape: Node) -> Vec<Node> {
        let dom = self.dom;
        let mut found = Vec::new();
        let Some(mut wanted) = holder(dom, shape) else {
            return found;
        };
        for (depth, &root) in self.basis.roots.iter().enumerate() {
            let shapes = dom.find(root, &["sp", "pic", "graphicFrame"]).into_iter();
            let places = shapes.filter_map(|shape| Some((shape, holder(dom, shape)?)));
            let places: Vec<(Node, Node)> = places.collect();
            let index = dom.attr(wanted, "idx").filter(|_| depth == 0);
            let named = places
                .iter()
                .find(|(_, place)| index.is_some() && dom.attr(*place, "idx") == index);
            let similar = || {
                let mut places = places.iter();
                places.find(|(_, place)| kind(dom, *place) == kind(dom, wanted))
            };
            if let Some(&(shape, place)) = named.or_else(similar) {
                found.push(shape);
                wanted = place;
            }
        }
        found
    }

    pub fn place(&self, shape: Node) -> Option<Frame> {
        let dom = self.dom;
        let own = |shape: Node| {
            let formats = ["spPr", "grpSpPr"].into_iter();
            let format = formats.filter_map(|name| dom.child(shape, name)).next();
            dom.child(format.unwrap_or(shape), "xfrm")
        };
        let place = own(shape).or_else(|| self.based(shape).into_iter().find_map(own));
        place.map(|place| frame(dom, place))
    }

    /// A shape at its place. Nothing for places that nobody has filled.
    pub fn thing(&mut self, shape: Node, place: Frame) -> Option<Thing> {
        let dom = self.dom;
        let names = [
            "nvSpPr",
            "nvPicPr",
            "nvCxnSpPr",
            "nvGrpSpPr",
            "nvGraphicFramePr",
        ];
        let own = names.iter().find_map(|name| dom.child(shape, name));
        let own = own.and_then(|own| dom.child(own, "cNvPr"));
        if own.is_some_and(|own| is_on(dom.attr(own, "hidden"))) {
            return None;
        }
        let based = self.based(shape);
        let formats = [shape].into_iter().chain(based.iter().copied());
        let formats: Vec<Node> = formats.filter_map(|one| dom.child(one, "spPr")).collect();
        let style = dom.child(shape, "style");
        let mut thing = Thing::default();
        match dom.name(shape) {
            "sp" | "cxnSp" => {
                thing = self.theme.shape(dom, &formats, style, place.size);
                if let Some(id) = thing.picture.take() {
                    self.show(&mut thing, Some(&id));
                }
                let body = dom.child(shape, "txBody");
                let body = body.filter(|&body| !self.words(shape, body, &based).is_empty(body));
                match body {
                    Some(body) => self.say(&mut thing, shape, body, &based),
                    None if holder(dom, shape).is_some() => return None,
                    None => {}
                }
            }
            "pic" => {
                thing = self.theme.shape(dom, &formats, style, place.size);
                let fill = dom.child(shape, "blipFill");
                let id = fill.and_then(|fill| dom.attr(dom.child(fill, "blip")?, "embed"));
                self.show(&mut thing, id);
                thing.crop = fill.map_or([0.0; 4], |fill| crop(dom, fill));
            }
            "grpSp" => {
                let group = dom.path(shape, &["grpSpPr", "xfrm"])?;
                let stretch = stretch(dom, group);
                for child in dom.children(shape) {
                    let Some(child) = self.known(child) else {
                        continue;
                    };
                    let place = self.place(child).map(&stretch);
                    let part = place.and_then(|place| self.thing(child, place));
                    thing.inside.extend(part);
                }
            }
            _ => self.framed(&mut thing, shape, place)?,
        }
        if let Some(unseen) = thing
            .unseen
            .as_mut()
            .filter(|unseen| unseen.name.is_empty())
        {
            let name = own.and_then(|own| dom.attr(own, "name"));
            unseen.name = name.unwrap_or_default().into();
        }
        [thing.x, thing.y] = place.at;
        [thing.width, thing.height] = place.size;
        (thing.turn, thing.flip) = (place.turn, place.flip);
        thing.flow = Flow::Over;
        Some(thing)
    }

    /// Tables, charts, SmartArt and what other programs made.
    fn framed(&mut self, thing: &mut Thing, shape: Node, place: Frame) -> Option<()> {
        let dom = self.dom;
        let data = dom.path(shape, &["graphic", "graphicData"])?;
        let inside = *dom.children(data).first()?;
        match dom.name(inside) {
            "tbl" => thing.blocks = vec![Block::Table(self.table(inside))],
            "chart" => {
                let id = dom.attr(inside, "id").unwrap_or_default();
                thing.picture = self
                    .media
                    .chart(dom, self.theme, id, place.size, self.pictures);
                if thing.picture.is_none() {
                    thing.unseen = Some(Unseen::of("chart"));
                }
            }
            "relIds" => {
                let id = dom.attr(inside, "dm").unwrap_or_default();
                let words = self.plain();
                match self.media.drawn(id, &words, place.size) {
                    Some(things) => thing.inside = things,
                    None => thing.unseen = Some(Unseen::of("object")),
                }
            }
            _ => {
                // Newer files have a picture of what the other program shows.
                let picture = dom.find(inside, &["pic"]).first().copied();
                if let Some(mut picture) = picture.and_then(|picture| self.thing(picture, place)) {
                    std::mem::swap(thing, &mut picture);
                } else {
                    thing.unseen = Some(Unseen::of("object"));
                }
                let object = dom.find(data, &["oleObj"]).first().copied();
                let program = object.and_then(|object| dom.attr(object, "progId"));
                if let (Some(unseen), Some(program)) = (&mut thing.unseen, program) {
                    unseen.kind = "object";
                    unseen.name = program.split('.').next().unwrap_or_default().into();
                }
            }
        }
        Some(())
    }

    /// Puts a picture into a thing, by its id. A picture that browsers do not know is only named.
    pub fn show(&mut self, thing: &mut Thing, id: Option<&str>) {
        let Some(id) = id else { return };
        thing.picture = self.media.picture(self.package, id, self.pictures);
        if thing.picture.is_none() {
            thing.unseen = Some(Unseen::of("picture"));
        }
    }

    /// For text that is in no shape of its own.
    fn plain(&self) -> Words<'_> {
        Words {
            dom: self.dom,
            theme: self.theme,
            lists: self.basis.styles.last().cloned().unwrap_or_default(),
            color: None,
            strong: false,
            size: self.size,
            scale: 1.0,
            tight: 0.0,
            number: self.basis.number,
        }
    }

    fn words(&self, shape: Node, body: Node, based: &[Node]) -> Words<'_> {
        let dom = self.dom;
        let usual = match holder(dom, shape).map(|holder| kind(dom, holder)) {
            Some("title") => 0,
            Some("body") => 1,
            _ => 2,
        };
        let usual = self.basis.styles.get(usual).into_iter().flatten();
        let bodies = based.iter().filter_map(|&one| dom.child(one, "txBody"));
        let bodies = [body].into_iter().chain(bodies);
        let lists = bodies.filter_map(|body| dom.child(body, "lstStyle"));
        let style = dom.path(shape, &["style", "fontRef"]);
        let fit = dom.path(body, &["bodyPr", "normAutofit"]);
        let fit = |name: &str| share(fit.and_then(|fit| dom.attr(fit, name)));
        Words {
            lists: lists.chain(usual.copied()).collect(),
            color: style.and_then(|style| self.theme.palette.color(dom, style, None)),
            scale: fit("fontScale").unwrap_or(1.0),
            tight: fit("lnSpcReduction").unwrap_or(0.0),
            ..self.plain()
        }
    }

    fn say(&self, thing: &mut Thing, shape: Node, body: Node, based: &[Node]) {
        let dom = self.dom;
        let bodies = based.iter().filter_map(|&one| dom.child(one, "txBody"));
        let bodies = [body].into_iter().chain(bodies);
        let bodies: Vec<Node> = bodies
            .filter_map(|body| dom.child(body, "bodyPr"))
            .collect();
        thing.settle(dom, &bodies, INSET);
        thing.blocks = self.words(shape, body, based).blocks(body);
    }

    fn table(&self, table: Node) -> Grid {
        let dom = self.dom;
        let own = dom.child(table, "tblPr");
        let is = |name: &str| own.is_some_and(|own| is_on(dom.attr(own, name)));
        let id = own.and_then(|own| dom.child(own, "tableStyleId"));
        let id = id.map(|id| dom.text(id).trim().to_string());
        let styled = |id: &str| {
            let mut styles = self.basis.tables.iter();
            styles.find(|&&style| dom.attr(style, "styleId") == Some(id))
        };
        let usual = || styled(dom.attr(*self.basis.tables.last()?, "styleId")?);
        let style = match id.as_deref() {
            None | Some("" | BARE | RULED) => None,
            Some(id) => styled(id).or_else(usual),
        };
        let ruled = id.as_deref() == Some(RULED);
        let columns = dom.child(table, "tblGrid");
        let columns = columns.map_or(Vec::new(), |grid| dom.children_named(grid, "gridCol"));
        let widths = columns.iter().map(|&column| emu(dom.attr(column, "w")));
        let widths: Vec<f32> = widths.map(|width| width.unwrap_or(0.0)).collect();
        let rows = dom.children_named(table, "tr");
        let (head, last) = (usize::from(is("firstRow")), rows.len().saturating_sub(1));
        let row = |(at, row): (usize, &Node)| {
            let cells = dom.children_named(*row, "tc").into_iter().enumerate();
            let real = |cell: Node| {
                !["hMerge", "vMerge"]
                    .map(|name| is_on(dom.attr(cell, name)))
                    .contains(&true)
            };
            let cells = cells.filter(|(_, cell)| real(*cell)).map(|(column, cell)| {
                let [top, right, bottom, left] =
                    [at == 0, column + 1 == widths.len(), at == last, column == 0];
                // Rows and columns with a look of their own end at each side of their own.
                let (whole, across, down) = (
                    [top, right, bottom, left],
                    [true, right, true, left],
                    [top, true, bottom, true],
                );
                let striped = is("bandRow") && at >= head;
                // The strongest ones come first.
                let parts = [
                    ("firstRow", is("firstRow") && top, across),
                    ("lastRow", is("lastRow") && bottom, across),
                    ("firstCol", is("firstCol") && left, down),
                    ("lastCol", is("lastCol") && right, down),
                    ("band1H", striped && (at - head) % 2 == 0, across),
                    ("band2H", striped && (at - head) % 2 == 1, across),
                    ("wholeTbl", true, whole),
                ];
                let parts = parts.into_iter().filter(|(_, is, _)| *is);
                let parts =
                    parts.filter_map(|(name, _, edges)| Some((dom.child(*style?, name)?, edges)));
                let mut cell = self.cell(cell, &parts.collect::<Vec<_>>());
                for line in cell.lines.iter_mut().filter(|line| ruled && line.is_none()) {
                    *line = Some("1pt solid #000000".into());
                }
                cell
            });
            GridRow {
                height: emu(dom.attr(*row, "h")).unwrap_or(0.0),
                cells: cells.collect(),
                ..GridRow::default()
            }
        };
        Grid {
            align: "left",
            indent: 0.0,
            rows: rows.iter().enumerate().map(row).collect(),
            widths,
        }
    }

    /// `parts` are those of the look of the table, each with the sides on which it ends: top, right, bottom, left.
    fn cell(&self, cell: Node, parts: &[(Node, [bool; 4])]) -> GridCell {
        let dom = self.dom;
        let own = dom.child(cell, "tcPr");
        let value = |name: &str| own.and_then(|own| dom.attr(own, name));
        let span = |name: &str| dom.attr(cell, name).and_then(|span| span.parse().ok());
        let styled = |name: &'static str| {
            parts
                .iter()
                .filter_map(move |&(part, _)| dom.child(part, name))
        };
        let fill = own.and_then(|own| self.theme.fill(dom, own)).or_else(|| {
            styled("tcStyle").find_map(|style| {
                let fill = dom
                    .child(style, "fill")
                    .and_then(|fill| self.theme.fill(dom, fill));
                fill.or_else(|| self.theme.styled(dom, dom.child(style, "fillRef")?))
            })
        });
        let sides = [
            ("lnT", "top", "insideH"),
            ("lnR", "right", "insideV"),
            ("lnB", "bottom", "insideH"),
            ("lnL", "left", "insideV"),
        ];
        let line = |side: usize| {
            let (own_name, outer, inner) = sides[side];
            if let Some(line) = own.and_then(|own| dom.child(own, own_name)) {
                return self.theme.stroke(dom, Some(line), None);
            }
            parts.iter().find_map(|(part, edges)| {
                let name = if edges[side] { outer } else { inner };
                let line = dom.path(*part, &["tcStyle", "tcBdr", name])?;
                self.theme.stroke(dom, dom.child(line, "ln"), Some(line))
            })
        };
        let written = |stroke: Stroke| {
            let kind = if stroke.dashes.is_empty() {
                "solid"
            } else {
                "dashed"
            };
            format!("{}pt {kind} {}", stroke.thick, stroke.color)
        };
        let mut letters = styled("tcTxStyle");
        let strong = letters
            .clone()
            .any(|style| dom.attr(style, "b") == Some("on"));
        let color = letters.find_map(|style| self.theme.palette.color(dom, style, None));
        let body = dom.child(cell, "txBody");
        let words = Words {
            color,
            strong,
            ..self.plain()
        };
        let room = |name: &str, usual: f32| emu(value(name)).unwrap_or(usual);
        GridCell {
            columns: span("gridSpan").unwrap_or(1),
            rows: span("rowSpan").unwrap_or(1),
            fill: fill.as_ref().and_then(Fill::css),
            lines: [0, 1, 2, 3].map(|side| line(side).map(written)),
            align: match value("anchor") {
                Some("ctr") => "middle",
                Some("b") => "bottom",
                _ => "top",
            },
            padding: [room("marL", INSET[3]), room("marR", INSET[1])],
            room: [room("marT", INSET[0]), room("marB", INSET[2])],
            turned: match value("vert") {
                Some("vert270") => Some("up"),
                Some("vert" | "eaVert") => Some("down"),
                _ => None,
            },
            blocks: body.map_or(Vec::new(), |body| words.blocks(body)),
        }
    }
}

/// How much of a picture is cut off: top, right, bottom and left.
pub fn crop(dom: &Dom, fill: Node) -> [f32; 4] {
    let area = dom.child(fill, "srcRect");
    ["t", "r", "b", "l"].map(|side| {
        let share = share(area.and_then(|area| dom.attr(area, side)));
        share.unwrap_or(0.0).clamp(0.0, 0.95)
    })
}
