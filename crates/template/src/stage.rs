//! Writes slides into a PowerPoint file of a company. Its masters, layouts, colours, fonts and pictures stay, and its
//! own slides go. What the places of a layout look like is not worked out here: slides that use them are written into
//! the file and looked at, so whatever a place takes from its layout, its master or the theme is found in one way.

use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};

use crate::{
    docx::house::Choices,
    model::{Result, TemplateError},
    ooxml::{
        dom::{Dom, Node},
        package::Package,
    },
    slides::slide_parts,
    view::{
        self,
        color::Color,
        drawing::holder,
        media::Pictures,
        page::{Block, Page, Piece, Thing},
        shape::{Theme, frame},
    },
};

const MAIN: &str =
    "application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml";
const KIND: &str = "application/vnd.openxmlformats-officedocument.presentationml";
const THEME: &str = "application/vnd.openxmlformats-officedocument.theme+xml";
const SPACES: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main""#;
/// Numbers of slides must not be the same as others, and start here.
const FIRST_SLIDE: usize = 256;
/// Stands before the number of a place on the slides that are only looked at. No file has this letter.
const PROBE: char = '\u{e000}';
/// Of letters on a colour, as in the guidelines for the web.
const CONTRAST: f32 = 4.5;
/// A picture on a slide itself that covers this much of it belongs to its look.
const LARGE: f32 = 0.25;

/// What a slide is for. Each kind has a layout.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum Scene {
    Cover,
    Chapter,
    /// A title and one text.
    #[default]
    Content,
    /// A title above anything else.
    Open,
}

impl Scene {
    pub const ALL: [Self; 4] = [Self::Cover, Self::Chapter, Self::Content, Self::Open];
}

/// A place for words on a layout, and how they look there.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Mark {
    /// In points, without the room at its edges.
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
    /// Of the letters, in points.
    pub size: f32,
    pub font: Option<String>,
    pub color: String,
    pub bold: bool,
    pub caps: bool,
    pub align: &'static str,
    /// Whether the words stand at the top, in the middle or at the bottom.
    pub stands: &'static str,
    /// What the file calls it, such as `type="title"`.
    #[serde(skip)]
    pub name: String,
}

/// A layout with its places.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Board {
    pub title: Mark,
    pub body: Option<Mark>,
    pub footer: Option<Mark>,
    pub number: Option<Mark>,
    /// What stands behind the words.
    #[serde(skip)]
    pub page: Page,
    /// The part of the file.
    #[serde(skip)]
    layout: String,
    /// What the file says in the footer.
    #[serde(skip)]
    pub footer_text: String,
}

/// A colour as the file has it, and as the web writes it.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Ink {
    #[serde(skip)]
    pub xml: String,
    pub css: String,
}

/// The colours for what the layouts say nothing about.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Paint {
    pub text: Ink,
    /// Of headings and of the signs in front of lists.
    pub head: Ink,
    /// Behind cards.
    pub card: Ink,
    /// Behind the heads of tables, and the letters on it.
    pub band: Ink,
    pub above: Ink,
    /// Between the rows of tables.
    pub line: Ink,
}

/// A layout that the user can choose. The name says which master it has, if there are several.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Layout {
    pub id: String,
    pub name: String,
}

/// A PowerPoint file that slides are written into.
#[derive(Clone, Debug, Default)]
pub struct Stage {
    data: Vec<u8>,
    pub width: f32,
    pub height: f32,
    pub boards: BTreeMap<Scene, Board>,
    pub paint: Paint,
    /// Those that the boards use.
    pub pictures: Pictures,
    pub layouts: Vec<Layout>,
    /// What the user should know about the file.
    pub warnings: Vec<String>,
}

/// A slide that is not in the file yet. Its relationships are counted: the layout has `rId1`, pictures follow.
#[derive(Clone, Debug, Default)]
pub struct NewSlide {
    pub scene: Scene,
    pub xml: String,
    /// The ending and the content of each.
    pub pictures: Vec<(String, Vec<u8>)>,
    /// What the speaker says. Its relationships are the master of the notes and the slide.
    pub notes: Option<String>,
}

/// For files that have no notes yet.
pub struct NotesMaster<'a> {
    pub xml: &'a str,
    pub theme: &'a str,
}

/// What an empty place of a layout is for.
struct Place {
    kind: String,
    /// As it stands on a slide.
    name: String,
    text: String,
}

impl Place {
    fn is_title(&self) -> bool {
        matches!(&self.kind[..], "title" | "ctrTitle")
    }

    fn is_body(&self) -> bool {
        matches!(&self.kind[..], "" | "obj" | "body" | "subTitle")
    }
}

struct Found {
    part: String,
    /// The part with the master behind it.
    master: String,
    /// Whether it is the master that the slides of the file use, or the first one.
    main: bool,
    name: String,
    kind: String,
    places: Vec<Place>,
    /// How many slides of the file use it.
    used: usize,
}

impl Found {
    fn bodies(&self) -> usize {
        self.places.iter().filter(|place| place.is_body()).count()
    }

    fn named(&self, words: &[&str]) -> bool {
        let name = self.name.to_lowercase();
        words.iter().any(|word| name.contains(word))
    }

    /// How well it suits a kind of slide. Nothing if it does not.
    fn suits(&self, scene: Scene) -> Option<u8> {
        let has = |kind: &str| self.places.iter().any(|place| place.kind == kind);
        let score = match scene {
            Scene::Cover if self.kind == "title" => 4,
            Scene::Cover if has("ctrTitle") => 3,
            Scene::Cover if self.named(&["cover", "bìa", "title slide"]) => 2,
            Scene::Chapter if self.kind == "secHead" => 4,
            Scene::Chapter if self.named(&["section", "chương", "divider", "phân mục"]) => 3,
            Scene::Content if self.kind == "obj" => 4,
            Scene::Content if self.kind == "tx" => 3,
            Scene::Content if self.bodies() == 1 && !has("subTitle") && self.kind != "secHead" => 2,
            Scene::Content if self.bodies() > 1 => 1,
            Scene::Open if self.kind == "titleOnly" => 4,
            Scene::Open if self.bodies() == 0 && !has("ctrTitle") => 2,
            _ => return None,
        };
        Some(score)
    }
}

/// The elements of a list whose ids lead to parts, in their order.
fn linked(package: &Package, part: &str, root: Node, list: &str) -> Vec<String> {
    let dom = &package.dom;
    let relations = package.relationships(part);
    let all = dom.child(root, list).map(|list| dom.children(list));
    let target = |entry: Node| {
        let name = dom.link_name(entry)?;
        let mut attributes = dom.attributes(entry).iter();
        let (_, id) = attributes.find(|(key, _)| **key == *name)?;
        let relation = relations.iter().find(|relation| relation.id == *id)?;
        Some(relation.target.clone())
    };
    all.unwrap_or_default()
        .into_iter()
        .filter_map(target)
        .filter(|part| package.has(part))
        .collect()
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn places(dom: &Dom, root: Node) -> Vec<Place> {
    let Some(tree) = dom.path(root, &["cSld", "spTree"]) else {
        return Vec::new();
    };
    let shapes = dom.find(tree, &["sp"]).into_iter();
    let place = |shape: Node| {
        let holder = holder(dom, shape)?;
        let attr = |name: &str| dom.attr(holder, name);
        // Words that run from the bottom to the top are not for whole sentences.
        if attr("orient") == Some("vert") {
            return None;
        }
        let named = ["type", "idx"].into_iter().filter_map(|name| {
            let value = attr(name)?;
            Some(format!(r#"{name}="{}""#, escape(value)))
        });
        let body = dom.child(shape, "txBody");
        Some(Place {
            kind: attr("type").unwrap_or_default().into(),
            name: named.collect::<Vec<_>>().join(" "),
            text: body.map_or(String::new(), |body| {
                dom.text(body)
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
            }),
        })
    };
    shapes.filter_map(place).collect()
}

/// The layout for a kind of slide: what the user says, then what suits best, then what the slides of the file use.
fn choose(all: &[Found], scene: Scene, choices: &Choices) -> Option<usize> {
    let own = choices.layouts.get(&scene);
    let own = own.and_then(|own| all.iter().position(|found| found.part == *own));
    let best = || {
        let suited = all.iter().enumerate().filter_map(|(at, found)| {
            let score = found.suits(scene)?;
            Some((score, found.main, found.used, std::cmp::Reverse(at)))
        });
        suited.max().map(|(.., at)| at.0)
    };
    own.or_else(best)
}

/// The relationships of the slides leave, and everything that only they used.
fn clear(package: &mut Package, main: &str, root: Node) -> Result<()> {
    for rel in package.relationships(main) {
        if rel.kind == "slide" {
            package.forget(&rel);
        }
    }
    for rel in package.relationships("") {
        // It would say that somebody has changed the file, which is true.
        if rel.kind == "origin" {
            package.forget(&rel);
        }
    }
    package.make_plain(main, MAIN);
    package.forget_properties()?;
    let dom = &mut package.dom;
    for name in ["sldIdLst", "custShowLst", "modifyVerifier"] {
        for node in dom.children_named(root, name) {
            dom.detach(node);
        }
    }
    // Sections name slides that are gone.
    for list in dom.children_named(root, "extLst") {
        for own in dom.children(list) {
            if dom.has(own, &["sectionLst"]) {
                dom.detach(own);
            }
        }
        if dom.children(list).is_empty() {
            dom.detach(list);
        }
    }
    Ok(())
}

/// Links of a layout to slides that are gone.
fn unlink(package: &mut Package) -> Result<()> {
    let behind = |name: &String| {
        ["ppt/slideLayouts/", "ppt/slideMasters/"]
            .iter()
            .any(|folder| name.starts_with(folder))
    };
    for part in package.names().into_iter().filter(behind) {
        let lost = package.relationships(&part).into_iter();
        let lost = lost.filter(|rel| rel.kind == "slide" && !package.has(&rel.target));
        let lost: Vec<String> = lost.map(|rel| rel.id).collect();
        if lost.is_empty() {
            continue;
        }
        let root = package.root(&part)?;
        let dom = &mut package.dom;
        for link in dom.find(root, &["hlinkClick", "hlinkHover"]) {
            if dom
                .attr(link, "id")
                .is_some_and(|id| lost.iter().any(|one| one == id))
            {
                dom.detach(link);
            }
        }
    }
    Ok(())
}

/// Puts an element where the schema wants it: before the first of some others.
fn insert(dom: &mut Dom, root: Node, node: Node, before: &[&str]) {
    let children = dom.children(root);
    let next = children
        .into_iter()
        .find(|&child| before.contains(&dom.name(child)));
    match next {
        Some(next) => dom.insert_before(node, next),
        None => dom.append(root, node),
    }
}

fn luminance([red, green, blue]: [f32; 3]) -> f32 {
    let linear = |value: f32| match value {
        ..=0.04045 => value / 12.92,
        _ => ((value + 0.055) / 1.055).powf(2.4),
    };
    0.2126 * linear(red) + 0.7152 * linear(green) + 0.0722 * linear(blue)
}

fn contrast(one: Color, other: Color) -> f32 {
    let (one, other) = (luminance(one.parts()), luminance(other.parts()));
    (one.max(other) + 0.05) / (one.min(other) + 0.05)
}

impl Paint {
    /// From the colour that the text of the file has on its slides.
    fn of(package: &mut Package, theme: &Theme, text: &str) -> Result<Self> {
        let palette = &theme.palette;
        let named =
            |name: &str, more: &str| format!(r#"<a:schemeClr val="{name}">{more}</a:schemeClr>"#);
        let mut ink = |xml: String| -> Result<(Ink, Color)> {
            let root = package.dom.parse(&format!("<x {SPACES}>{xml}</x>"))?;
            let color = palette.color(&package.dom, root, None);
            let color = color.unwrap_or(Color::BLACK);
            let css = color.to_string();
            Ok((Ink { xml, css }, color))
        };
        let own = Color::read(text).unwrap_or(Color::BLACK);
        let same = ["tx1", "bg1", "tx2", "bg2"].into_iter().find(|name| {
            let named = palette.named(name);
            named.is_some_and(|named| named.to_string() == own.to_string())
        });
        let plain = own.to_string();
        let plain = plain.trim_start_matches('#');
        let colored = |more: &str| match same {
            Some(name) => named(name, more),
            None => format!(r#"<a:srgbClr val="{plain}">{more}</a:srgbClr>"#),
        };
        let white = match palette.named("bg1") {
            Some(color) if color.to_string() == Color::WHITE.to_string() => named("bg1", ""),
            _ => r#"<a:srgbClr val="FFFFFF"/>"#.into(),
        };
        let (above, white) = ink(white)?;
        let mut band = None;
        for share in ["", "75000", "50000", "25000"] {
            let more = match share {
                "" => String::new(),
                share => format!(r#"<a:lumMod val="{share}"/>"#),
            };
            let (found, color) = ink(named("accent1", &more))?;
            if contrast(color, white) >= CONTRAST {
                band = Some(found);
                break;
            }
        }
        let band = match band {
            Some(band) => band,
            None => ink(r#"<a:srgbClr val="1F2937"/>"#.into())?.0,
        };
        // Light letters stand on something dark, whatever it is.
        let dark = luminance(own.parts()) > 0.4;
        let (text, _) = ink(colored(""))?;
        let (head, card) = if dark {
            let card = colored(r#"<a:alpha val="12000"/>"#);
            (text.clone(), card)
        } else {
            let card = named(
                "accent1",
                r#"<a:lumMod val="10000"/><a:lumOff val="90000"/>"#,
            );
            (band.clone(), card)
        };
        Ok(Self {
            text,
            head,
            card: ink(card)?.0,
            band,
            above,
            // Not every program knows lines that one can look through.
            line: ink(colored(match dark {
                true => r#"<a:alpha val="30000"/>"#,
                false => r#"<a:lumMod val="20000"/><a:lumOff val="80000"/>"#,
            }))?
            .0,
        })
    }
}

/// The first words of a thing that stand on the slides that are only looked at, and the number of their place.
fn probed(thing: &Thing) -> Option<(usize, Mark)> {
    let Some(Block::Line(line)) = thing.blocks.first() else {
        return None;
    };
    let text = line.pieces.iter().find_map(|piece| match piece {
        Piece::Text(text) => Some(text),
        _ => None,
    })?;
    let number = text.text.strip_prefix(PROBE)?.parse().ok()?;
    let [top, right, bottom, left] = thing.inset;
    let mark = Mark {
        left: thing.x + left,
        top: thing.y + top,
        width: (thing.width - left - right).max(1.0),
        height: (thing.height - top - bottom).max(1.0),
        size: text.size,
        font: text.font.clone(),
        color: text.color.clone().unwrap_or_else(|| "#000000".into()),
        bold: text.bold,
        caps: text.caps,
        align: line.align,
        stands: thing.stands,
        name: String::new(),
    };
    Some((number, mark))
}

impl Stage {
    pub fn open(data: &[u8], choices: &Choices) -> Result<Self> {
        let mut package = Package::open(data)?;
        let main = package.main_part()?;
        let root = package.root(&main)?;
        let own = slide_parts(&mut package, &main, root)?;
        let mut used: HashMap<String, usize> = HashMap::new();
        for slide in &own {
            if let Some(layout) = package.related(slide, "slideLayout") {
                *used.entry(layout).or_default() += 1;
            }
        }
        // Files can have several masters. The one that the slides use counts.
        let first = own.iter().find_map(|slide| {
            package.related(&package.related(slide, "slideLayout")?, "slideMaster")
        });
        let masters = linked(&package, &main, root, "sldMasterIdLst");
        let first = first.or_else(|| masters.first().cloned());
        let mut layouts = Vec::new();
        for master in &masters {
            let head = package.root(master)?;
            let own = linked(&package, master, head, "sldLayoutIdLst");
            layouts.extend(own.into_iter().map(|part| (master, part)));
        }
        let mut all = Vec::new();
        for (master, part) in layouts {
            let root = package.root(&part)?;
            let dom = &package.dom;
            let places = places(dom, root);
            if !places.iter().any(Place::is_title) {
                continue;
            }
            let name = dom.child(root, "cSld");
            let name = name.and_then(|slide| dom.attr(slide, "name"));
            all.push(Found {
                name: name.unwrap_or(&part).trim().into(),
                kind: dom.attr(root, "type").unwrap_or_default().into(),
                used: used.get(&part).copied().unwrap_or(0),
                main: first.as_ref() == Some(master),
                master: master.clone(),
                places,
                part,
            });
        }
        if all.is_empty() {
            return Err(TemplateError::new(
                "File này không có layout nào có ô tiêu đề nên chưa dùng làm mẫu được. Hãy thêm ô tiêu đề vào Slide Master trong PowerPoint rồi thử lại.",
            ));
        }
        let pick = |scene| choose(&all, scene, choices);
        let content = pick(Scene::Content)
            .or_else(|| pick(Scene::Open))
            .unwrap_or(0);
        let cover = pick(Scene::Cover).unwrap_or(content);
        let chosen = [
            cover,
            pick(Scene::Chapter).unwrap_or(cover),
            content,
            pick(Scene::Open).unwrap_or(content),
        ];
        let mut stage = Self {
            data: data.to_vec(),
            layouts: all
                .iter()
                .map(|found| Layout {
                    id: found.part.clone(),
                    name: {
                        let place = masters.iter().position(|one| *one == found.master);
                        match (masters.len(), place) {
                            (2.., Some(place)) => format!("{}. {}", place + 1, found.name),
                            _ => found.name.clone(),
                        }
                    },
                })
                .collect(),
            ..Self::default()
        };
        for (scene, at) in Scene::ALL.into_iter().zip(chosen) {
            let layout = all[at].part.clone();
            let board = Board {
                layout,
                ..Board::default()
            };
            stage.boards.insert(scene, board);
        }
        stage.look(&all, chosen)?;
        if stage.has_loose_looks(&own)? {
            stage.warnings.push("Nền hoặc hình trang trí nằm trên từng slide mẫu chứ không nằm trong Slide Master nên không được giữ. Trong PowerPoint, hãy đưa chúng vào layout (View > Slide Master) rồi thêm lại file.".into());
        }
        let master = &all[chosen[3]].master;
        let head = package.root(master)?;
        let theme = package.related(master, "theme");
        let theme = theme.map(|theme| package.root(&theme)).transpose()?;
        let mut theme = theme.map_or_else(Theme::default, |root| Theme::read(&package.dom, root));
        if let Some(map) = package.dom.child(head, "clrMap") {
            theme.palette.rename(&package.dom, map);
        }
        let board = &stage.boards[&Scene::Open];
        let behind = package.root(&board.layout)?;
        if let Some(map) = package
            .dom
            .path(behind, &["clrMapOvr", "overrideClrMapping"])
        {
            theme.palette.rename(&package.dom, map);
        }
        let text = [Scene::Open, Scene::Content].into_iter().find_map(|scene| {
            let body = stage.boards[&scene].body.as_ref()?;
            Some(body.color.clone())
        });
        let text = text.unwrap_or_else(|| board.title.color.clone());
        stage.paint = Paint::of(&mut package, &theme, &text)?;
        Ok(stage)
    }

    /// The layout of each kind of slide.
    pub fn chosen(&self) -> BTreeMap<Scene, String> {
        let boards = self.boards.iter();
        boards
            .map(|(scene, board)| (*scene, board.layout.clone()))
            .collect()
    }

    /// Writes a slide for each layout, and finds out what its places look like.
    fn look(&mut self, all: &[Found], chosen: [usize; 4]) -> Result<()> {
        let slides = Scene::ALL.into_iter().zip(chosen).map(|(scene, at)| {
            let shapes = all[at].places.iter().enumerate().map(|(number, place)| {
                format!(
                    r#"<p:sp><p:nvSpPr><p:cNvPr id="{}" name=""/><p:cNvSpPr/><p:nvPr><p:ph {}/></p:nvPr></p:nvSpPr><p:spPr/><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:r><a:t>{PROBE}{number}</a:t></a:r></a:p></p:txBody></p:sp>"#,
                    number + 2,
                    place.name
                )
            });
            NewSlide {
                scene,
                xml: format!(
                    r#"<p:sld {SPACES}><p:cSld><p:spTree>{}</p:spTree></p:cSld></p:sld>"#,
                    shapes.collect::<String>()
                ),
                ..NewSlide::default()
            }
        });
        let slides: Vec<NewSlide> = slides.collect();
        let data = self.write(&slides, "", None)?;
        let shown = view::slides(&data)?;
        self.pictures = shown.pictures;
        for ((scene, at), slide) in Scene::ALL.into_iter().zip(chosen).zip(shown.slides) {
            let mut page = slide.page;
            (self.width, self.height) = (page.width, page.height);
            let mut marks: BTreeMap<usize, Mark> = BTreeMap::new();
            page.loose.retain(|thing| match probed(thing) {
                Some((number, mark)) => {
                    marks.insert(number, mark);
                    false
                }
                None => true,
            });
            let places = &all[at].places;
            let mut mark = |wanted: &dyn Fn(&Place) -> bool| {
                // The largest one, since others are for captions, dates and the like.
                let found = marks
                    .iter()
                    .filter(|(number, _)| wanted(&places[**number]))
                    .max_by(|(_, one), (_, other)| {
                        let size = |mark: &Mark| mark.width * mark.height;
                        size(one).total_cmp(&size(other))
                    });
                let number = found.map(|(number, _)| *number)?;
                let mark = marks.remove(&number)?;
                Some(Mark {
                    name: places[number].name.clone(),
                    ..mark
                })
            };
            let title = mark(&Place::is_title);
            let title = title.ok_or_else(|| {
                TemplateError::new(format!(
                    "Layout \"{}\" không cho biết ô tiêu đề nằm ở đâu.",
                    all[at].name
                ))
            })?;
            let subtitle = (scene == Scene::Cover)
                .then(|| mark(&|place| place.kind == "subTitle"))
                .flatten();
            let board = self.boards.get_mut(&scene).expect("every scene has one");
            board.title = title;
            board.body = subtitle.or_else(|| mark(&Place::is_body));
            board.footer = mark(&|place| place.kind == "ftr");
            board.number = mark(&|place| place.kind == "sldNum");
            let footer = places.iter().find(|place| place.kind == "ftr");
            let text = footer.map_or("", |place| &place.text);
            // What programs write there when nobody has said anything.
            let empty = ["", "footer", "footer text", "chân trang", "‹#›", "<footer>"];
            board.footer_text = match empty.contains(&&text.to_lowercase()[..]) {
                true => String::new(),
                false => text.into(),
            };
            board.page = page;
        }
        Ok(())
    }

    /// Whether slides of the file have a background or a large picture of their own.
    fn has_loose_looks(&self, slides: &[String]) -> Result<bool> {
        let mut package = Package::open(&self.data)?;
        for part in slides {
            let root = package.root(part)?;
            let dom = &package.dom;
            if dom.path(root, &["cSld", "bg"]).is_some() {
                return Ok(true);
            }
            let Some(tree) = dom.path(root, &["cSld", "spTree"]) else {
                continue;
            };
            let large = dom.children_named(tree, "pic").into_iter().any(|picture| {
                let place = dom.path(picture, &["spPr", "xfrm"]);
                let size = place.map_or([0.0; 2], |place| frame(dom, place).size);
                size[0] * size[1] >= self.width * self.height * LARGE
            });
            if large {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// The file with other slides. `more` is what stands at the end of the presentation, such as its sections.
    pub fn write(
        &self,
        slides: &[NewSlide],
        more: &str,
        notes: Option<NotesMaster>,
    ) -> Result<Vec<u8>> {
        let mut package = Package::open(&self.data)?;
        let main = package.main_part()?;
        let root = package.root(&main)?;
        clear(&mut package, &main, root)?;
        let noted = slides.iter().any(|slide| slide.notes.is_some());
        let mut speaker = package.related(&main, "notesMaster");
        if let Some(own) = notes.filter(|_| noted && speaker.is_none()) {
            let add = |package: &mut Package, name: &str, kind: &str, xml: &str| {
                package.add_part(name, kind, xml.as_bytes().to_vec())
            };
            let theme = add(&mut package, "ppt/theme/theme1.xml", THEME, own.theme);
            let name = "ppt/notesMasters/notesMaster1.xml";
            let part = add(
                &mut package,
                name,
                &format!("{KIND}.notesMaster+xml"),
                own.xml,
            );
            package.relate(&part, "theme", &theme);
            let id = package.relate(&main, "notesMaster", &part);
            let list = package.dom.parse(&format!(
                r#"<p:notesMasterIdLst {SPACES}><p:notesMasterId r:id="{id}"/></p:notesMasterIdLst>"#
            ))?;
            let before = ["handoutMasterIdLst", "sldIdLst", "sldSz", "notesSz"];
            insert(&mut package.dom, root, list, &before);
            speaker = Some(part);
        }
        let mut listed = String::new();
        for (slide, number) in slides.iter().zip(0..) {
            let layout = &self.boards[&slide.scene].layout;
            let name = format!("ppt/slides/slide{}.xml", number + 1);
            let kind = format!("{KIND}.slide+xml");
            let part = package.add_part(&name, &kind, slide.xml.clone().into_bytes());
            package.relate(&part, "slideLayout", layout);
            for (ending, data) in &slide.pictures {
                let kind = match &ending[..] {
                    "jpg" | "jpeg" => "image/jpeg".into(),
                    ending => format!("image/{ending}"),
                };
                let name = format!("ppt/media/slide1.{ending}");
                let picture = package.add_part(&name, &kind, data.clone());
                package.relate(&part, "image", &picture);
            }
            if let (Some(notes), Some(speaker)) = (&slide.notes, &speaker) {
                let name = format!("ppt/notesSlides/notesSlide{}.xml", number + 1);
                let kind = format!("{KIND}.notesSlide+xml");
                let notes = package.add_part(&name, &kind, notes.clone().into_bytes());
                package.relate(&notes, "notesMaster", speaker);
                package.relate(&notes, "slide", &part);
                package.relate(&part, "notesSlide", &notes);
            }
            let id = package.relate(&main, "slide", &part);
            listed += &format!(r#"<p:sldId id="{}" r:id="{id}"/>"#, FIRST_SLIDE + number);
        }
        if !slides.is_empty() {
            let list = package
                .dom
                .parse(&format!("<p:sldIdLst {SPACES}>{listed}</p:sldIdLst>"))?;
            insert(&mut package.dom, root, list, &["sldSz", "notesSz"]);
        }
        if !more.is_empty() {
            let list = match package.dom.child(root, "extLst") {
                Some(list) => list,
                None => {
                    let list = package.dom.create(root, "extLst");
                    package.dom.append(root, list);
                    list
                }
            };
            let own = package.dom.parse(more)?;
            package.dom.append(list, own);
        }
        unlink(&mut package)?;
        package.prune();
        Ok(package.save())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        read_slides,
        testing::{file, relations},
    };

    /// In points.
    fn at([left, top, width, height]: [u32; 4]) -> String {
        let [x, y, w, h] = [left, top, width, height].map(|points| points * 12_700);
        format!(r#"<a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></a:xfrm>"#)
    }

    fn holds(kind: &str, place: [u32; 4], words: &str) -> String {
        format!(
            r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="x"/><p:cNvSpPr/><p:nvPr><p:ph {kind}/></p:nvPr></p:nvSpPr><p:spPr>{}</p:spPr><p:txBody><a:bodyPr lIns="0" tIns="0" rIns="0" bIns="0"/><a:p><a:r><a:t>{words}</a:t></a:r></a:p></p:txBody></p:sp>"#,
            at(place)
        )
    }

    const LOGO: &str = r#"<p:pic><p:nvPicPr><p:cNvPr id="9" name="Logo"/><p:cNvPicPr/><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="l1"/></p:blipFill><p:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="127000" cy="127000"/></a:xfrm></p:spPr></p:pic>"#;

    fn layout(kind: &str, name: &str, places: &[String]) -> String {
        format!(
            r#"<p:sldLayout {SPACES} {kind}><p:cSld name="{name}"><p:spTree>{}</p:spTree></p:cSld></p:sldLayout>"#,
            places.concat()
        )
    }

    /// A file with three layouts, a logo on its master and one slide with notes and a picture.
    fn company(map: &str, layouts: &[String; 3]) -> Vec<u8> {
        let master = format!(
            r#"<p:sldMaster {SPACES}><p:cSld><p:spTree>{LOGO}{}{}</p:spTree></p:cSld><p:clrMap {map}/><p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="r1"/><p:sldLayoutId id="2147483650" r:id="r2"/><p:sldLayoutId id="2147483651" r:id="r3"/></p:sldLayoutIdLst><p:txStyles><p:titleStyle><a:lvl1pPr algn="ctr"><a:defRPr sz="3600" b="1"><a:solidFill><a:schemeClr val="accent1"/></a:solidFill></a:defRPr></a:lvl1pPr></p:titleStyle><p:bodyStyle><a:lvl1pPr><a:defRPr sz="2000"><a:solidFill><a:schemeClr val="tx1"/></a:solidFill></a:defRPr></a:lvl1pPr></p:bodyStyle></p:txStyles></p:sldMaster>"#,
            holds(r#"type="title""#, [30, 20, 660, 60], ""),
            holds(r#"type="body" idx="1""#, [30, 100, 660, 380], ""),
        );
        let theme = r#"<a:theme xmlns:a="a"><a:themeElements><a:clrScheme name="x"><a:dk1><a:srgbClr val="111111"/></a:dk1><a:lt1><a:srgbClr val="FFFFFF"/></a:lt1><a:accent1><a:srgbClr val="F2C100"/></a:accent1></a:clrScheme></a:themeElements></a:theme>"#;
        let slide = format!(
            r#"<p:sld {SPACES}><p:cSld><p:spTree>{}<p:pic><p:blipFill><a:blip r:embed="r2"/></p:blipFill><p:spPr>{}</p:spPr></p:pic></p:spTree></p:cSld></p:sld>"#,
            holds(r#"type="title""#, [0, 0, 10, 10], "Cũ"),
            at([0, 0, 700, 500])
        );
        let to = "../slideMasters/slideMaster1.xml";
        let of_layout = relations(&[("r1", "slideMaster", to)]);
        let parts = [
            (
                "_rels/.rels",
                relations(&[("r1", "officeDocument", "ppt/presentation.xml")]),
            ),
            (
                "ppt/presentation.xml",
                format!(
                    r#"<p:presentation {SPACES}><p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="r1"/></p:sldMasterIdLst><p:sldIdLst><p:sldId id="256" r:id="r2"/></p:sldIdLst><p:sldSz cx="9144000" cy="6858000"/><p:notesSz cx="1" cy="1"/><p:extLst><p:ext uri="x"><p14:sectionLst xmlns:p14="s"/></p:ext></p:extLst></p:presentation>"#
                ),
            ),
            (
                "ppt/_rels/presentation.xml.rels",
                relations(&[
                    ("r1", "slideMaster", "slideMasters/slideMaster1.xml"),
                    ("r2", "slide", "slides/slide1.xml"),
                ]),
            ),
            ("ppt/slides/slide1.xml", slide),
            (
                "ppt/slides/_rels/slide1.xml.rels",
                relations(&[
                    ("r1", "slideLayout", "../slideLayouts/slideLayout2.xml"),
                    ("r2", "image", "../media/old.png"),
                    ("r3", "notesSlide", "../notesSlides/notesSlide1.xml"),
                ]),
            ),
            ("ppt/notesSlides/notesSlide1.xml", "<p:notes/>".into()),
            ("ppt/media/old.png", "old".into()),
            ("ppt/media/logo.png", "logo".into()),
            ("ppt/slideMasters/slideMaster1.xml", master),
            (
                "ppt/slideMasters/_rels/slideMaster1.xml.rels",
                relations(&[
                    ("r1", "slideLayout", "../slideLayouts/slideLayout1.xml"),
                    ("r2", "slideLayout", "../slideLayouts/slideLayout2.xml"),
                    ("r3", "slideLayout", "../slideLayouts/slideLayout3.xml"),
                    ("t1", "theme", "../theme/theme1.xml"),
                    ("l1", "image", "../media/logo.png"),
                ]),
            ),
            ("ppt/theme/theme1.xml", theme.into()),
            ("ppt/slideLayouts/slideLayout1.xml", layouts[0].clone()),
            ("ppt/slideLayouts/slideLayout2.xml", layouts[1].clone()),
            ("ppt/slideLayouts/slideLayout3.xml", layouts[2].clone()),
            (
                "ppt/slideLayouts/_rels/slideLayout1.xml.rels",
                of_layout.clone(),
            ),
            (
                "ppt/slideLayouts/_rels/slideLayout2.xml.rels",
                of_layout.clone(),
            ),
            ("ppt/slideLayouts/_rels/slideLayout3.xml.rels", of_layout),
        ];
        let parts: Vec<(&str, &str)> = parts
            .iter()
            .map(|(name, text)| (*name, &text[..]))
            .collect();
        file(&parts)
    }

    fn usual() -> [String; 3] {
        let title = holds(r#"type="title""#, [30, 20, 660, 60], "Tiêu đề");
        let footer = holds(r#"type="ftr" idx="11""#, [30, 500, 300, 20], "Công ty X");
        [
            layout(
                r#"type="title""#,
                "Bìa",
                &[
                    holds(r#"type="ctrTitle""#, [60, 150, 600, 120], ""),
                    holds(r#"type="subTitle" idx="1""#, [60, 290, 600, 60], ""),
                ],
            ),
            layout(
                r#"type="obj""#,
                "Chữ",
                &[
                    title.clone(),
                    holds(r#"idx="1""#, [30, 110, 660, 370], ""),
                    footer.clone(),
                ],
            ),
            layout(r#"type="titleOnly""#, "Trống", &[title, footer]),
        ]
    }

    const LIGHT: &str = r#"bg1="lt1" tx1="dk1""#;

    #[test]
    fn layouts_are_found_with_their_places() {
        let stage = Stage::open(&company(LIGHT, &usual()), &Choices::default()).unwrap();
        assert_eq!((stage.width, stage.height), (720.0, 540.0));
        let names: Vec<&str> = Scene::ALL
            .iter()
            .map(|scene| {
                let layout = &stage.boards[scene].layout;
                let found = stage.layouts.iter().find(|one| one.id == *layout);
                &found.unwrap().name[..]
            })
            .collect();
        // Without a layout for chapters, they look like the cover.
        assert_eq!(names, ["Bìa", "Bìa", "Chữ", "Trống"]);
        let board = &stage.boards[&Scene::Content];
        let Mark {
            left,
            width,
            size,
            bold,
            align,
            ..
        } = board.title;
        assert_eq!(
            (left, width, size, bold, align),
            (30.0, 660.0, 36.0, true, "center")
        );
        assert_eq!(board.title.color, "#F2C100");
        assert_eq!(board.body.as_ref().unwrap().height, 370.0);
        assert_eq!(board.footer_text, "Công ty X");
        assert_eq!(
            stage.boards[&Scene::Cover].body.as_ref().unwrap().top,
            290.0
        );
        // The logo is there, and the words that were only written to look at them are not.
        assert_eq!(board.page.loose.len(), 1);
        assert!(stage.pictures.contains_key("ppt/media/logo.png"));
        // A large picture on a slide itself does not go along.
        assert_eq!(stage.warnings.len(), 1);
    }

    #[test]
    fn white_letters_can_be_read_on_the_colour_of_the_company() {
        let light = Stage::open(&company(LIGHT, &usual()), &Choices::default()).unwrap();
        let paint = &light.paint;
        assert_eq!(paint.text.css, "#111111");
        assert!(paint.band.xml.contains("lumMod"), "{paint:?}");
        let [band, white] =
            [&paint.band.css, &paint.above.css].map(|css| Color::read(css).unwrap());
        assert!(contrast(band, white) >= CONTRAST);
        // On something dark, headings are as light as the text.
        let dark = company(r#"bg1="dk1" tx1="lt1""#, &usual());
        let paint = Stage::open(&dark, &Choices::default()).unwrap().paint;
        assert_eq!(
            (&paint.text.css[..], &paint.head.css[..]),
            ("#FFFFFF", "#FFFFFF")
        );
        assert!(paint.card.css.starts_with("rgba(255"));
    }

    #[test]
    fn slides_of_the_file_go_and_others_come() {
        let stage = Stage::open(&company(LIGHT, &usual()), &Choices::default()).unwrap();
        let slide = NewSlide {
            scene: Scene::Cover,
            xml: format!(
                r#"<p:sld {SPACES}><p:cSld><p:spTree>{}<p:pic><p:blipFill><a:blip r:embed="rId2"/></p:blipFill></p:pic></p:spTree></p:cSld></p:sld>"#,
                holds(r#"type="ctrTitle""#, [0, 0, 1, 1], "Mới")
            ),
            pictures: vec![("png".into(), b"new".to_vec())],
            notes: Some(format!("<p:notes {SPACES}/>")),
        };
        let master = NotesMaster {
            xml: "<p:notesMaster/>",
            theme: r#"<a:theme xmlns:a="a"/>"#,
        };
        let more = r#"<p:ext uri="new"/>"#;
        let data = stage.write(&[slide], more, Some(master)).unwrap();
        let told = read_slides(&data).unwrap();
        let titles: Vec<&str> = told.iter().map(|slide| &slide.title[..]).collect();
        assert_eq!(titles, ["Mới"]);
        let package = Package::open(&data).unwrap();
        let used = package.related("ppt/slides/slide1.xml", "slideLayout");
        assert_eq!(used.unwrap(), "ppt/slideLayouts/slideLayout1.xml");
        assert_eq!(package.relationships("ppt/slides/slide1.xml").len(), 3);
        assert!(package.has("ppt/media/logo.png") && !package.has("ppt/media/old.png"));
        let notes = package
            .related("ppt/slides/slide1.xml", "notesSlide")
            .unwrap();
        assert!(package.related(&notes, "notesMaster").is_some());
        let whole = package.text("ppt/presentation.xml");
        assert!(!whole.contains("sectionLst") && whole.contains(r#"uri="new""#));
        let order = [
            "sldMasterIdLst",
            "notesMasterIdLst",
            "sldIdLst",
            "sldSz",
            "extLst",
        ];
        let places = order.map(|name| whole.find(&format!("<p:{name}")).unwrap());
        assert!(places.is_sorted(), "{whole}");
        assert_eq!(package.content_type("ppt/presentation.xml").unwrap(), MAIN);
    }

    #[test]
    fn the_user_can_choose_another_layout() {
        let data = company(LIGHT, &usual());
        let id = "ppt/slideLayouts/slideLayout3.xml";
        let choices = Choices {
            layouts: [(Scene::Chapter, id.into())].into(),
            ..Choices::default()
        };
        let stage = Stage::open(&data, &choices).unwrap();
        assert_eq!(stage.chosen()[&Scene::Chapter], id);
        // One that is no longer there counts for nothing.
        let choices = Choices {
            layouts: [(Scene::Chapter, "gone.xml".into())].into(),
            ..Choices::default()
        };
        let chosen = Stage::open(&data, &choices).unwrap().chosen();
        assert_eq!(chosen[&Scene::Chapter], chosen[&Scene::Cover]);
    }

    #[test]
    fn a_file_without_titles_is_of_no_use() {
        let empty = || layout("", "Trống", &[]);
        let data = company(LIGHT, &[empty(), empty(), empty()]);
        let error = Stage::open(&data, &Choices::default()).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("không có layout nào có ô tiêu đề")
        );
    }
}
