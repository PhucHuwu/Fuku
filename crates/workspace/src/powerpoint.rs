//! Writes slides as a PowerPoint file. All of it can be changed there: titles and texts belong to a layout, tables are
//! tables, and the colours are those of the theme.

use std::fmt::Write as _;

use fuku_diagram::Diagram;
use fuku_template::stage::{Board, Ink, Mark, NewSlide, NotesMaster, Scene, Stage};

use crate::{
    Files, Look, Result,
    grid::{Cell, Grid, Row},
    markdown::{Block, Span, plain},
    packed::packed,
    slides::{
        AFTER, AFTER_ITEM, Area, BELOW_COVER, BODY, CELL, CODE, COVER, Deck, HEIGHT, INDENT, INSET,
        Part, PartLook, Slide, SlideKind, Staging, TITLE, WIDTH, heading, words,
    },
    word::escape,
};

/// PowerPoint counts this many to the point.
const EMU: f32 = 12700.0;
/// Pixels for every unit of a drawing, enough for a large screen.
const SHARPNESS: f32 = 3.0;
/// Round corners of cards, in points.
const ROUND: f32 = 10.0;
/// Numbers of slides, masters and layouts must not be the same as others, and start here.
const FIRST_SLIDE: usize = 256;
const FIRST_MASTER: usize = 2_147_483_648;
const HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
const SPACES: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main""#;
const RELATION: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
/// Lines of text stand as close as Fuku has measured them.
const STEADY: &str =
    r#"<a:lnSpc><a:spcPct val="100000"/></a:lnSpc><a:spcBef><a:spcPts val="0"/></a:spcBef>"#;
/// Every tree of shapes starts with it.
const GROUP: &str = r#"<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>"#;
/// Words in a placeholder stand as the layout says.
const INHERITED: &str = "<a:bodyPr><a:normAutofit/></a:bodyPr><a:lstStyle/>";
const MAPPED: &str = "<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>";
/// Where the footer and the number of a slide stand.
const FOOTER: Area = Area {
    left: 48.0,
    top: 502.0,
    width: 600.0,
    height: 20.0,
};
const NUMBER_PLACE: Area = Area {
    left: 832.0,
    top: 502.0,
    width: 80.0,
    height: 20.0,
};

/// `staging` is the file of a company that takes the slides in. Without one, they have the look of Fuku.
pub fn write(text: &str, files: &Files, look: &Look, staging: Option<&Staging>) -> Result<Vec<u8>> {
    let deck = Deck::of(text, files, look, staging);
    let writer = Writer::new(&deck, staging.map(|staging| &staging.stage), files);
    let slides = deck.slides.iter().zip(1..);
    let slides: Vec<NewSlide> = slides
        .map(|(slide, number)| writer.slide(slide, number))
        .collect();
    let Some(Staging { stage, .. }) = staging else {
        return own(&deck, slides);
    };
    let notes = NotesMaster {
        xml: &notes_master(),
        theme: &theme(&deck),
    };
    // The file can call the same things by other names, so this says itself what it means.
    let sections = sections(&deck).replace("<p:ext ", &format!("<p:ext {SPACES} "));
    stage
        .write(&slides, &sections, Some(notes))
        .map_err(|error| format!("Không tạo được file PowerPoint: {error}"))
}

/// A file with Fuku's own masters and layouts.
fn own(deck: &Deck, slides: Vec<NewSlide>) -> Result<Vec<u8>> {
    let mut file = File::default();
    let count = slides.len();
    for (slide, number) in slides.into_iter().zip(1..) {
        file.slide(slide, number);
    }
    file.add("ppt/presentation.xml", presentation(deck));
    file.relate("ppt/_rels/presentation.xml.rels", &{
        let slides = (1..=count)
            .map(|number| relation(number + 2, "slide", &format!("slides/slide{number}.xml")));
        let mut all = vec![
            relation(1, "slideMaster", "slideMasters/slideMaster1.xml"),
            relation(2, "notesMaster", "notesMasters/notesMaster1.xml"),
        ];
        all.extend(slides);
        all
    });
    file.relate(
        "_rels/.rels",
        &[relation(1, "officeDocument", "ppt/presentation.xml")],
    );
    file.masters(deck);
    file.add("[Content_Types].xml", file.kinds());
    packed(&file.parts).map_err(|error| format!("Không tạo được file PowerPoint: {error}"))
}

fn emu(points: f32) -> i64 {
    (points * EMU).round() as i64
}

fn relation(number: usize, kind: &str, target: &str) -> String {
    format!(r#"<Relationship Id="rId{number}" Type="{RELATION}/{kind}" Target="{target}"/>"#)
}

fn place(area: Area) -> String {
    let [x, y, width, height] = [area.left, area.top, area.width, area.height].map(emu);
    format!(r#"<a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{width}" cy="{height}"/></a:xfrm>"#)
}

fn color(name: &str) -> String {
    format!(r#"<a:solidFill><a:schemeClr val="{name}"/></a:solidFill>"#)
}

/// A shape that takes its place and its look from the layout, unless `own` says something else.
fn placeholder(id: usize, name: &str, kind: &str, own: &str, frame: &str, text: &str) -> String {
    format!(
        r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{name}"/><p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr><p:nvPr><p:ph {kind}/></p:nvPr></p:nvSpPr><p:spPr>{own}</p:spPr><p:txBody>{frame}{text}</p:txBody></p:sp>"#
    )
}

/// The files that make up the document.
#[derive(Default)]
struct File {
    parts: Vec<(String, Vec<u8>)>,
    pictures: usize,
}

impl File {
    fn add(&mut self, name: impl Into<String>, content: impl Into<Vec<u8>>) {
        self.parts.push((name.into(), content.into()));
    }

    fn relate(&mut self, name: &str, relations: &[String]) {
        let all = relations.concat();
        self.add(
            name,
            format!(
                r#"{HEAD}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{all}</Relationships>"#
            ),
        );
    }

    /// What every file inside is.
    fn kinds(&self) -> String {
        let mut xml = format!(
            r#"{HEAD}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/><Default Extension="jpg" ContentType="image/jpeg"/>"#
        );
        for (name, _) in &self.parts {
            let folder = name.strip_prefix("ppt/").unwrap_or_default();
            let kind = match folder.split_once('/') {
                Some(("slides", file)) if file.ends_with(".xml") => "presentationml.slide",
                Some(("slideLayouts", file)) if file.ends_with(".xml") => {
                    "presentationml.slideLayout"
                }
                Some(("slideMasters", file)) if file.ends_with(".xml") => {
                    "presentationml.slideMaster"
                }
                Some(("notesMasters", file)) if file.ends_with(".xml") => {
                    "presentationml.notesMaster"
                }
                Some(("notesSlides", file)) if file.ends_with(".xml") => {
                    "presentationml.notesSlide"
                }
                Some(("theme", _)) => "theme",
                None if folder == "presentation.xml" => "presentationml.presentation.main",
                _ => continue,
            };
            let _ = write!(
                xml,
                r#"<Override PartName="/{name}" ContentType="application/vnd.openxmlformats-officedocument.{kind}+xml"/>"#
            );
        }
        xml.push_str("</Types>");
        xml
    }

    fn slide(&mut self, slide: NewSlide, number: usize) {
        let layout = slide.scene as usize + 1;
        let layout = format!("../slideLayouts/slideLayout{layout}.xml");
        let mut relations = vec![relation(1, "slideLayout", &layout)];
        for (kind, data) in slide.pictures {
            self.pictures += 1;
            let name = format!("image{}.{kind}", self.pictures);
            self.add(format!("ppt/media/{name}"), data);
            let place = format!("../media/{name}");
            relations.push(relation(relations.len() + 1, "image", &place));
        }
        if let Some(notes) = slide.notes {
            let place = format!("../notesSlides/notesSlide{number}.xml");
            relations.push(relation(relations.len() + 1, "notesSlide", &place));
            self.add(format!("ppt/notesSlides/notesSlide{number}.xml"), notes);
            self.relate(
                &format!("ppt/notesSlides/_rels/notesSlide{number}.xml.rels"),
                &[
                    relation(1, "notesMaster", "../notesMasters/notesMaster1.xml"),
                    relation(2, "slide", &format!("../slides/slide{number}.xml")),
                ],
            );
        }
        self.add(format!("ppt/slides/slide{number}.xml"), slide.xml);
        self.relate(
            &format!("ppt/slides/_rels/slide{number}.xml.rels"),
            &relations,
        );
    }

    fn masters(&mut self, deck: &Deck) {
        let theme = theme(deck);
        self.add("ppt/theme/theme1.xml", theme.clone());
        self.add("ppt/theme/theme2.xml", theme);
        self.add("ppt/slideMasters/slideMaster1.xml", master());
        let mut relations: Vec<String> = (1..=4)
            .map(|number| {
                relation(
                    number,
                    "slideLayout",
                    &format!("../slideLayouts/slideLayout{number}.xml"),
                )
            })
            .collect();
        relations.push(relation(5, "theme", "../theme/theme1.xml"));
        self.relate("ppt/slideMasters/_rels/slideMaster1.xml.rels", &relations);
        for (layout, number) in layouts().into_iter().zip(1..) {
            self.add(format!("ppt/slideLayouts/slideLayout{number}.xml"), layout);
            self.relate(
                &format!("ppt/slideLayouts/_rels/slideLayout{number}.xml.rels"),
                &[relation(
                    1,
                    "slideMaster",
                    "../slideMasters/slideMaster1.xml",
                )],
            );
        }
        self.add("ppt/notesMasters/notesMaster1.xml", notes_master());
        self.relate(
            "ppt/notesMasters/_rels/notesMaster1.xml.rels",
            &[relation(1, "theme", "../theme/theme2.xml")],
        );
    }
}

/// The colours of what stands on slides, as fillings.
struct Tones {
    /// Empty where the file says it itself.
    text: String,
    head: String,
    card: String,
    band: String,
    above: String,
    line: String,
    /// Whether the file can say something about lines and sides that would move the text.
    steady: bool,
}

impl Tones {
    fn of(stage: Option<&Stage>) -> Self {
        let Some(stage) = stage else {
            return Self {
                text: String::new(),
                head: color("tx2"),
                card: color("bg2"),
                band: color("tx2"),
                above: color("bg1"),
                line: r#"<a:solidFill><a:srgbClr val="D4D4D8"/></a:solidFill>"#.into(),
                steady: false,
            };
        };
        let fill = |ink: &Ink| format!("<a:solidFill>{}</a:solidFill>", ink.xml);
        let paint = &stage.paint;
        Self {
            text: fill(&paint.text),
            head: fill(&paint.head),
            card: fill(&paint.card),
            band: fill(&paint.band),
            above: fill(&paint.above),
            line: fill(&paint.line),
            steady: true,
        }
    }
}

/// Writes slides for the look of Fuku or for that of a company.
struct Writer<'a> {
    deck: &'a Deck,
    stage: Option<&'a Stage>,
    files: &'a Files,
    tones: Tones,
}

impl<'a> Writer<'a> {
    fn new(deck: &'a Deck, stage: Option<&'a Stage>, files: &'a Files) -> Self {
        Self {
            deck,
            stage,
            files,
            tones: Tones::of(stage),
        }
    }

    fn sheet(&self, next: usize) -> Sheet<'_> {
        Sheet {
            xml: String::new(),
            next,
            pictures: Vec::new(),
            tones: &self.tones,
        }
    }

    fn board(&self, scene: Scene) -> Option<&Board> {
        self.stage.map(|stage| &stage.boards[&scene])
    }

    fn title(&self, sheet: &mut Sheet, slide: &Slide, title: &Part) {
        let text = |size: f32| Text::new(size, &self.tones).blocks(&title.blocks);
        let (kind, own, text) = match self.board(slide.scene) {
            Some(board) => {
                // Letters that are as large as in the layout follow it.
                let same = (board.title.size - title.size).abs() < 0.1;
                let size = if same { 0.0 } else { title.size };
                (&board.title.name[..], String::new(), text(size))
            }
            None => {
                let (kind, usual) = match slide.kind {
                    SlideKind::Cover => (r#"type="ctrTitle""#, COVER),
                    SlideKind::Chapter => (r#"type="title""#, COVER),
                    SlideKind::Content => (r#"type="title""#, TITLE),
                };
                let own = (title.area != usual).then(|| place(title.area));
                (kind, own.unwrap_or_default(), text(title.size))
            }
        };
        sheet.placeholder("Tiêu đề", kind, &own, &text);
    }

    /// Text that belongs to the layout, so that it follows when the user picks another one.
    fn body(&self, sheet: &mut Sheet, slide: &Slide, part: &Part) {
        let text = Text::of(part, &self.tones);
        let (name, kind, usual) = match slide.scene {
            Scene::Cover => ("Phụ đề", r#"type="subTitle" idx="1""#, BELOW_COVER),
            Scene::Chapter => ("Nội dung", r#"type="body" idx="1""#, BELOW_COVER),
            _ => ("Nội dung", r#"idx="1""#, BODY),
        };
        match self.board(slide.scene) {
            Some(board) => match &board.body {
                Some(body) => {
                    let steady = slide.kind == SlideKind::Content;
                    let text = Text { steady, ..text }.blocks(&part.blocks);
                    let frame = match steady {
                        true => {
                            r#"<a:bodyPr numCol="1" anchor="t"><a:normAutofit/></a:bodyPr><a:lstStyle/>"#
                        }
                        false => INHERITED,
                    };
                    sheet.held(name, &body.name, "", frame, &text);
                }
                None => sheet.text(part, &text.colored(&self.tones.text).blocks(&part.blocks)),
            },
            None => {
                let moved = part.area != usual && slide.kind == SlideKind::Content;
                let own = if moved {
                    place(part.area)
                } else {
                    String::new()
                };
                sheet.placeholder(name, kind, &own, &text.blocks(&part.blocks));
            }
        }
    }

    /// The footer and the number of a slide, where the layout has them.
    fn edges(&self, sheet: &mut Sheet, slide: &Slide, number: usize) {
        let (footer, count) = match self.board(slide.scene) {
            Some(board) => {
                let name = |mark: &Option<Mark>| mark.as_ref().map(|mark| mark.name.clone());
                (name(&board.footer), name(&board.number))
            }
            None => (
                Some(r#"type="ftr" sz="quarter" idx="11""#.to_string()),
                Some(r#"type="sldNum" sz="quarter" idx="12""#.to_string()),
            ),
        };
        if let Some(kind) = footer.filter(|_| !self.deck.footer.is_empty()) {
            let text = Text::new(0.0, &self.tones).line(&self.deck.footer);
            sheet.placeholder("Chân trang", &kind, "", &text);
        }
        if let Some(kind) = count.filter(|_| self.deck.numbers) {
            let text = format!(
                r#"<a:p><a:fld id="{{B6F15528-21DE-4FAA-801E-634DDDAF4B2B}}" type="slidenum"><a:rPr lang="vi-VN"/><a:t>{number}</a:t></a:fld></a:p>"#
            );
            sheet.placeholder("Số slide", &kind, "", &text);
        }
    }

    fn slide(&self, slide: &Slide, number: usize) -> NewSlide {
        let mut sheet = self.sheet(2);
        if let Some(title) = &slide.title {
            self.title(&mut sheet, slide, title);
        }
        for part in &slide.parts {
            match part.look {
                _ if slide.scene != Scene::Open => self.body(&mut sheet, slide, part),
                PartLook::Text => {
                    let text = Text::of(part, &self.tones).colored(&self.tones.text);
                    sheet.text(part, &text.blocks(&part.blocks));
                }
                PartLook::Card | PartLook::Number => sheet.card(part),
                PartLook::Table => sheet.table(part),
                PartLook::Drawing => self.drawing(&mut sheet, part),
            }
        }
        if slide.kind == SlideKind::Content {
            self.edges(&mut sheet, slide, number);
        }
        NewSlide {
            scene: slide.scene,
            xml: format!(
                "{HEAD}<p:sld {SPACES}><p:cSld><p:spTree>{GROUP}{}</p:spTree></p:cSld>{MAPPED}</p:sld>",
                sheet.xml
            ),
            pictures: sheet.pictures,
            notes: self.notes(slide),
        }
    }

    /// What the speaker says, and what the slide relies on.
    fn notes(&self, slide: &Slide) -> Option<String> {
        let mut text = Text::new(0.0, &self.tones).blocks(&slide.said);
        if !slide.cited.is_empty() {
            text = text.line(&format!("Nguồn: {}", slide.cited.join("; ")));
        }
        if text.xml.is_empty() {
            return None;
        }
        let mut sheet = self.sheet(3);
        sheet.placeholder("Ghi chú", r#"type="body" idx="1""#, "", &text);
        Some(format!(
            r#"{HEAD}<p:notes {SPACES}><p:cSld><p:spTree>{GROUP}<p:sp><p:nvSpPr><p:cNvPr id="2" name="Slide"/><p:cNvSpPr><a:spLocks noGrp="1" noRot="1" noChangeAspect="1"/></p:cNvSpPr><p:nvPr><p:ph type="sldImg"/></p:nvPr></p:nvSpPr><p:spPr/></p:sp>{}</p:spTree></p:cSld>{MAPPED}</p:notes>"#,
            sheet.xml
        ))
    }

    /// A drawing with its caption. What cannot be drawn stays text.
    fn drawing(&self, sheet: &mut Sheet, part: &Part) {
        let found = part.blocks.iter().find_map(|block| match block {
            Block::Diagram((kind, text)) => {
                let diagram = Diagram::parse(kind, text).ok()?;
                let data = diagram.draw().png(SHARPNESS).ok()?;
                Some(("png", data, diagram.describe()))
            }
            Block::Picture { path, text } => {
                let (kind, data) = self.files.picture(path).ok()?;
                Some((kind, data, text.clone()))
            }
            _ => None,
        });
        let Some((kind, data, words)) = found else {
            return;
        };
        sheet.pictures.push((kind.into(), data));
        let (id, relation) = (sheet.id(), sheet.pictures.len() + 1);
        let _ = write!(
            sheet.xml,
            r#"<p:pic><p:nvPicPr><p:cNvPr id="{id}" name="Hình {id}" descr="{}"/><p:cNvPicPr><a:picLocks noChangeAspect="1"/></p:cNvPicPr><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed="rId{relation}"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr>{}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></p:spPr></p:pic>"#,
            escape(&words),
            place(part.drawing)
        );
        let after: Vec<Block> = part
            .blocks
            .iter()
            .filter(|block| matches!(block, Block::Paragraph(_)))
            .cloned()
            .collect();
        if !after.is_empty() {
            let gap = part.size * AFTER / 2.0;
            let top = part.drawing.top + part.drawing.height + gap;
            let area = Area {
                top,
                height: part.area.top + part.area.height - top,
                ..part.area
            };
            let mut text = Text::new(part.size, &self.tones).colored(&self.tones.text);
            text.middle = true;
            sheet.text(
                &Part {
                    area,
                    ..part.clone()
                },
                &text.blocks(&after),
            );
        }
    }
}

/// The shapes of one slide.
struct Sheet<'a> {
    xml: String,
    next: usize,
    pictures: Vec<(String, Vec<u8>)>,
    tones: &'a Tones,
}

/// How far a text stands away from the edges of its shape, and how much further from the upper one.
fn frame(inset: f32, lift: f32) -> String {
    let (inset, top) = (emu(inset), emu(inset + lift));
    format!(
        r#"<a:bodyPr wrap="square" lIns="{inset}" tIns="{top}" rIns="{inset}" bIns="{inset}" anchor="t"><a:normAutofit/></a:bodyPr><a:lstStyle/>"#
    )
}

impl Sheet<'_> {
    fn id(&mut self) -> usize {
        self.next += 1;
        self.next - 1
    }

    fn placeholder(&mut self, name: &str, kind: &str, own: &str, text: &impl AsText) {
        self.held(name, kind, own, INHERITED, text);
    }

    /// A placeholder that says something about its room.
    fn held(&mut self, name: &str, kind: &str, own: &str, frame: &str, text: &impl AsText) {
        let id = self.id();
        self.xml.push_str(&placeholder(
            id,
            &format!("{name} {id}"),
            kind,
            own,
            frame,
            text.xml(),
        ));
    }

    fn shape(&mut self, name: &str, area: Area, look: &str, frame: &str, text: &Text) {
        let (id, frame_area) = (self.id(), place(area));
        let own = if look.is_empty() {
            r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/>"#
        } else {
            look
        };
        let boxed = if look.is_empty() { r#" txBox="1""# } else { "" };
        let _ = write!(
            self.xml,
            r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="{name} {id}"/><p:cNvSpPr{boxed}/><p:nvPr/></p:nvSpPr><p:spPr>{frame_area}{own}</p:spPr><p:txBody>{frame}{}</p:txBody></p:sp>"#,
            text.xml()
        );
    }

    fn text(&mut self, part: &Part, text: &Text) {
        // Without room at the edges, all of them start at the same line.
        self.shape("Chữ", part.area, "", &frame(0.0, 0.0), text);
    }

    fn card(&mut self, part: &Part) {
        let least = part.area.width.min(part.area.height).max(1.0);
        let round = (ROUND / least * 100_000.0).min(50_000.0) as usize;
        let look = format!(
            r#"<a:prstGeom prst="roundRect"><a:avLst><a:gd name="adj" fmla="val {round}"/></a:avLst></a:prstGeom>{}<a:ln><a:noFill/></a:ln>"#,
            self.tones.card
        );
        let text = Text::of(part, self.tones).colored(&self.tones.text);
        let text = text.blocks(&part.blocks);
        // The shape itself keeps its text out of the corners.
        let corner = round as f32 / 100_000.0 * least * 0.292_89;
        let frame = frame(INSET - corner, part.lift);
        self.shape("Thẻ", part.area, &look, &frame, &text);
    }

    fn table(&mut self, part: &Part) {
        let Some(Block::Table(rows)) = part.blocks.first() else {
            return;
        };
        let id = self.id();
        let _ = write!(
            self.xml,
            r#"<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="{id}" name="Bảng {id}"/><p:cNvGraphicFramePr><a:graphicFrameLocks noGrp="1"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr>{}<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table"><a:tbl><a:tblPr firstRow="1"/><a:tblGrid>"#,
            place(part.area).replace("a:xfrm>", "p:xfrm>")
        );
        for width in &part.widths {
            let _ = write!(self.xml, r#"<a:gridCol w="{}"/>"#, emu(*width));
        }
        self.xml.push_str("</a:tblGrid>");
        let edges = format!(
            r#"marL="{0}" marR="{0}" marT="{1}" marB="{1}""#,
            emu(CELL.0),
            emu(CELL.1)
        );
        let none = |side: &str| format!(r#"<a:{side} w="0"><a:noFill/></a:{side}>"#);
        let count = part.widths.len();
        for (row, height) in Grid::of(rows).rows.iter().zip(&part.heights) {
            let _ = write!(self.xml, r#"<a:tr h="{}">"#, emu(*height));
            let (words, level): (&[Cell], usize) = match row {
                Row::Head(cells) | Row::Cells(cells) => (cells, 0),
                Row::Title(name) => (std::slice::from_ref(name), 0),
                Row::Group(level, name) => (std::slice::from_ref(name), *level),
            };
            let whole = matches!(row, Row::Title(_) | Row::Group(..)) && count > 1;
            let fill = match row {
                Row::Title(_) | Row::Head(_) => self.tones.band.clone(),
                Row::Group(..) => self.tones.card.clone(),
                Row::Cells(_) => "<a:noFill/>".into(),
            };
            let further = match emu(level as f32 * part.size) {
                0 => String::new(),
                left => format!(r#"<a:pPr marL="{left}" indent="0"/>"#),
            };
            for cell in 0..count {
                let color = match row.on_top() {
                    true => &self.tones.above,
                    false => &self.tones.text,
                };
                let mut text = Text::new(part.size, self.tones).colored(color);
                text.bold = !matches!(row, Row::Cells(_));
                let empty = Vec::new();
                let text = text.paragraph(words.get(cell).unwrap_or(&empty), &further);
                let line = if row.on_top() {
                    none("lnB")
                } else {
                    format!(r#"<a:lnB w="9525">{}</a:lnB>"#, self.tones.line)
                };
                // The cells below a name that goes over all columns are there, but nobody sees them.
                let span = match cell {
                    0 if whole => format!(r#" gridSpan="{count}""#),
                    _ if whole => r#" hMerge="1""#.into(),
                    _ => String::new(),
                };
                let _ = write!(
                    self.xml,
                    r#"<a:tc{span}><a:txBody><a:bodyPr/><a:lstStyle/>{}</a:txBody><a:tcPr {edges} anchor="ctr">{}{}{}{line}{fill}</a:tcPr></a:tc>"#,
                    text.xml(),
                    none("lnL"),
                    none("lnR"),
                    none("lnT"),
                );
            }
            self.xml.push_str("</a:tr>");
        }
        self.xml
            .push_str("</a:tbl></a:graphicData></a:graphic></p:graphicFrame>");
    }
}

/// What can stand in a shape.
trait AsText {
    fn xml(&self) -> &str;
}

impl AsText for str {
    fn xml(&self) -> &str {
        self
    }
}

impl AsText for String {
    fn xml(&self) -> &str {
        self
    }
}

impl AsText for Text<'_> {
    fn xml(&self) -> &str {
        if self.xml.is_empty() {
            r#"<a:p><a:endParaRPr lang="vi-VN"/></a:p>"#
        } else {
            &self.xml
        }
    }
}

/// Paragraphs of a shape.
struct Text<'a> {
    xml: String,
    /// Of the letters in points, or 0 to take what the layout says.
    size: f32,
    /// How much more room than usual is between paragraphs.
    loose: f32,
    bold: bool,
    /// A filling. Empty for that of the layout.
    color: &'a str,
    middle: bool,
    /// Whether lines and sides are said here, whatever the layout says.
    steady: bool,
    tones: &'a Tones,
}

/// In hundredths of a point.
fn hundredths(size: f32) -> i64 {
    (size * 100.0).round() as i64
}

impl<'a> Text<'a> {
    fn new(size: f32, tones: &'a Tones) -> Self {
        Self {
            xml: String::new(),
            size,
            loose: 1.0,
            bold: false,
            color: "",
            middle: false,
            steady: false,
            tones,
        }
    }

    fn of(part: &Part, tones: &'a Tones) -> Self {
        Self {
            loose: part.loose,
            ..Self::new(part.size, tones)
        }
    }

    /// For text that is in no place of a layout.
    fn colored(self, color: &'a str) -> Self {
        Self {
            color,
            steady: self.tones.steady,
            ..self
        }
    }

    fn line(self, text: &str) -> Self {
        let span = Span {
            text: text.into(),
            ..Span::default()
        };
        self.paragraph(&[span], "")
    }

    fn blocks(mut self, blocks: &[Block]) -> Self {
        self.write(blocks, 0);
        self
    }

    fn paragraph(mut self, spans: &[Span], properties: &str) -> Self {
        self.push(spans, properties, self.size);
        self
    }

    fn write(&mut self, blocks: &[Block], depth: usize) {
        let step = if self.size > 0.0 { self.size } else { 12.0 } * INDENT;
        let gap = self.size * self.loose;
        let lines = match self.steady {
            true => STEADY,
            false => "",
        };
        let after = |share: f32| {
            let points = hundredths(gap * share);
            format!(r#"{lines}<a:spcAft><a:spcPts val="{points}"/></a:spcAft>"#)
        };
        let side = match (self.middle, self.steady) {
            (true, _) => r#" algn="ctr""#,
            (false, true) => r#" algn="l""#,
            (false, false) => "",
        };
        let left = emu(step * depth as f32);
        for block in blocks {
            let plain_text = format!(
                r#"<a:pPr marL="{left}" indent="0"{}>{}<a:buNone/></a:pPr>"#,
                side,
                after(AFTER)
            );
            match block {
                Block::Paragraph(spans) => self.push(spans, &plain_text, self.size),
                Block::Heading(level, spans) => {
                    let size = heading(*level, &plain(spans), self.size);
                    let before = (self.bold, self.color);
                    (self.bold, self.color) = (true, &self.tones.head);
                    self.push(spans, &plain_text, size);
                    (self.bold, self.color) = before;
                }
                Block::List { .. } | Block::Steps { .. } => {
                    let (start, items) = match block {
                        Block::List { start, items } => (*start, items),
                        Block::Steps { start, items, .. } => (Some(*start), items),
                        _ => continue,
                    };
                    let left = emu(step * (depth + 1) as f32);
                    let mut from = start.unwrap_or(1);
                    for (item, number) in items.iter().zip(from..) {
                        let mark = match start {
                            Some(_) => format!(
                                r#"<a:buFont typeface="+mj-lt"/><a:buAutoNum type="arabicPeriod"{}/>"#,
                                match from.clamp(1, 32767) {
                                    1 => String::new(),
                                    from => format!(r#" startAt="{from}""#),
                                }
                            ),
                            None => format!(
                                r#"<a:buFont typeface="Arial"/><a:buChar char="{}"/>"#,
                                if depth.is_multiple_of(2) {
                                    '•'
                                } else {
                                    '–'
                                }
                            ),
                        };
                        // PowerPoint counts on its own, until a paragraph without a number comes in between.
                        let others = item.iter().skip(1);
                        if others
                            .clone()
                            .any(|block| !matches!(block, Block::List { .. }))
                        {
                            from = number + 1;
                        }
                        let colored = match self.color == self.tones.text {
                            true => self.tones.head.replace("solidFill", "buClr"),
                            false => String::new(),
                        };
                        let properties = format!(
                            r#"<a:pPr marL="{left}" indent="-{}" lvl="{}"{side}>{}{colored}{mark}</a:pPr>"#,
                            emu(step),
                            depth.min(8),
                            after(AFTER_ITEM)
                        );
                        let mut rest = &item[..];
                        if let Some((Block::Paragraph(spans), others)) = item.split_first() {
                            self.push(spans, &properties, self.size);
                            rest = others;
                        }
                        self.write(rest, depth + 1);
                    }
                }
                Block::Code(text) => {
                    let span = Span {
                        text: text.clone(),
                        code: true,
                        ..Span::default()
                    };
                    self.push(&[span], &plain_text, self.size * CODE);
                }
                Block::Table(rows) => {
                    for row in Grid::of(rows).rows {
                        let span = Span {
                            text: row.text().replace(" | ", " – "),
                            ..Span::default()
                        };
                        self.push(&[span], &plain_text, self.size);
                    }
                }
                Block::Quote(blocks) => self.write(blocks, depth),
                Block::Diagram(_) | Block::Picture { .. } | Block::Contents | Block::PageBreak => {}
            }
        }
    }

    fn push(&mut self, spans: &[Span], properties: &str, size: f32) {
        let _ = write!(self.xml, "<a:p>{properties}");
        let sized = if size > 0.0 {
            format!(r#" sz="{}""#, hundredths(size))
        } else {
            String::new()
        };
        for span in spans {
            let mut marks = sized.clone();
            for (on, mark) in [
                (span.bold || self.bold, r#" b="1""#),
                (span.italic, r#" i="1""#),
                (span.strike, r#" strike="sngStrike""#),
            ] {
                if on {
                    marks.push_str(mark);
                }
            }
            let mut look = self.color.to_string();
            if span.code {
                look.push_str(r#"<a:latin typeface="Consolas"/><a:cs typeface="Consolas"/>"#);
            }
            let look = format!(r#"<a:rPr lang="vi-VN"{marks}>{look}</a:rPr>"#);
            for (index, line) in span.text.split('\n').enumerate() {
                if index > 0 {
                    let _ = write!(self.xml, "<a:br>{look}</a:br>");
                }
                if !line.is_empty() {
                    let _ = write!(self.xml, "<a:r>{look}<a:t>{}</a:t></a:r>", escape(line));
                }
            }
        }
        let _ = write!(self.xml, r#"<a:endParaRPr lang="vi-VN"{sized}/></a:p>"#);
    }
}

/// Sections that start with every chapter. Nothing if there is only one.
fn sections(deck: &Deck) -> String {
    let mut sections: Vec<(String, Vec<usize>)> = Vec::new();
    for (index, slide) in deck.slides.iter().enumerate() {
        let title = slide.title.as_ref().map(|title| words(&title.blocks));
        let starts = slide.kind != SlideKind::Content || sections.is_empty();
        if starts {
            sections.push((title.unwrap_or_else(|| "Mở đầu".into()), Vec::new()));
        }
        if let Some((_, slides)) = sections.last_mut() {
            slides.push(FIRST_SLIDE + index);
        }
    }
    let mut more = String::new();
    if sections.len() > 1 {
        more.push_str(r#"<p:ext uri="{521415D9-36F7-43E2-AB2F-B90AF26B5E84}"><p14:sectionLst xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main">"#);
        for (index, (name, slides)) in sections.iter().enumerate() {
            let slides: String = slides
                .iter()
                .map(|id| format!(r#"<p14:sldId id="{id}"/>"#))
                .collect();
            let _ = write!(
                more,
                r#"<p14:section name="{}" id="{{F0C0F0C0-0000-4000-8000-{index:012X}}}"><p14:sldIdLst>{slides}</p14:sldIdLst></p14:section>"#,
                escape(name)
            );
        }
        more.push_str("</p14:sectionLst></p:ext>");
    }
    more
}

/// The list of the slides, in sections that start with every chapter.
fn presentation(deck: &Deck) -> String {
    let slides: String = (0..deck.slides.len())
        .map(|index| {
            format!(
                r#"<p:sldId id="{}" r:id="rId{}"/>"#,
                FIRST_SLIDE + index,
                index + 3
            )
        })
        .collect();
    let sections = sections(deck);
    let more = match sections.is_empty() {
        true => sections,
        false => format!("<p:extLst>{sections}</p:extLst>"),
    };
    let slides = if slides.is_empty() {
        slides
    } else {
        format!("<p:sldIdLst>{slides}</p:sldIdLst>")
    };
    format!(
        r#"{HEAD}<p:presentation {SPACES} saveSubsetFonts="1"><p:sldMasterIdLst><p:sldMasterId id="{FIRST_MASTER}" r:id="rId1"/></p:sldMasterIdLst><p:notesMasterIdLst><p:notesMasterId r:id="rId2"/></p:notesMasterIdLst>{slides}<p:sldSz cx="{}" cy="{}"/><p:notesSz cx="6858000" cy="9144000"/><p:defaultTextStyle>{}</p:defaultTextStyle>{more}</p:presentation>"#,
        emu(WIDTH),
        emu(HEIGHT),
        levels(18.0, "tx1", false)
    )
}

/// How the text of a kind of shape looks, for as many levels as PowerPoint knows.
fn levels(size: f32, name: &str, bold: bool) -> String {
    let size = hundredths(size);
    let bold = if bold { r#" b="1""# } else { "" };
    let level = |level: usize| {
        format!(
            r#"<a:lvl{level}pPr marL="{}" algn="l" defTabSz="914400" rtl="0" eaLnBrk="1" latinLnBrk="0" hangingPunct="1"><a:defRPr sz="{size}"{bold} kern="1200">{}<a:latin typeface="+mn-lt"/><a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/></a:defRPr></a:lvl{level}pPr>"#,
            (level - 1) * 342_900,
            color(name)
        )
    };
    (1..=9).map(level).collect()
}

/// A text of the master or of a layout that shows people what goes there.
fn prompt(text: &str) -> String {
    format!(r#"<a:p><a:r><a:rPr lang="vi-VN"/><a:t>{text}</a:t></a:r></a:p>"#)
}

fn first_level(size: f32, name: &str, bold: bool, align: &str) -> String {
    let bold = if bold { r#" b="1""# } else { "" };
    format!(
        r#"<a:lstStyle><a:lvl1pPr marL="0" indent="0" algn="{align}"><a:buNone/><a:defRPr sz="{}"{bold}>{}</a:defRPr></a:lvl1pPr></a:lstStyle>"#,
        hundredths(size),
        color(name)
    )
}

/// The room for text in a layout, at the edge of its place.
fn body(anchor: &str) -> String {
    format!(
        r#"<a:bodyPr vert="horz" wrap="square" lIns="0" tIns="0" rIns="0" bIns="0" anchor="{anchor}"><a:normAutofit/></a:bodyPr>"#
    )
}

fn field() -> String {
    r#"<a:p><a:fld id="{B6F15528-21DE-4FAA-801E-634DDDAF4B2B}" type="slidenum"><a:rPr lang="vi-VN"/><a:t>‹#›</a:t></a:fld></a:p>"#.into()
}

/// The footer and the number of a slide.
fn edges(first: usize) -> String {
    let muted = |align: &str| {
        format!(
            r#"{}<a:lstStyle><a:lvl1pPr algn="{align}"><a:defRPr sz="1200"><a:solidFill><a:srgbClr val="6B7280"/></a:solidFill></a:defRPr></a:lvl1pPr></a:lstStyle>"#,
            body("ctr")
        )
    };
    let geometry = r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#;
    placeholder(
        first,
        "Chân trang",
        r#"type="ftr" sz="quarter" idx="11""#,
        &format!("{}{geometry}", place(FOOTER)),
        &muted("l"),
        r#"<a:p><a:endParaRPr lang="vi-VN"/></a:p>"#,
    ) + &placeholder(
        first + 1,
        "Số slide",
        r#"type="sldNum" sz="quarter" idx="12""#,
        &format!("{}{geometry}", place(NUMBER_PLACE)),
        &muted("r"),
        &field(),
    )
}

fn master() -> String {
    let geometry = r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#;
    let title = placeholder(
        2,
        "Tiêu đề",
        r#"type="title""#,
        &format!("{}{geometry}", place(TITLE)),
        &format!("{}<a:lstStyle/>", body("t")),
        &prompt("Tiêu đề của slide"),
    );
    let text = placeholder(
        3,
        "Nội dung",
        r#"type="body" idx="1""#,
        &format!("{}{geometry}", place(BODY)),
        &format!("{}<a:lstStyle/>", body("t")),
        &prompt("Nội dung"),
    );
    let layouts: String = (1..=4)
        .map(|number| {
            format!(
                r#"<p:sldLayoutId id="{}" r:id="rId{number}"/>"#,
                FIRST_MASTER + number
            )
        })
        .collect();
    let bullets: String = (1..=9)
        .map(|level| {
            let left = 304_800 * level;
            format!(
                r#"<a:lvl{level}pPr marL="{left}" indent="-304800" algn="l" defTabSz="914400" rtl="0" eaLnBrk="1" latinLnBrk="0" hangingPunct="1"><a:spcAft><a:spcPts val="600"/></a:spcAft><a:buFont typeface="Arial"/><a:buChar char="•"/><a:defRPr sz="2000" kern="1200">{}<a:latin typeface="+mn-lt"/><a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/></a:defRPr></a:lvl{level}pPr>"#,
                color("tx1")
            )
        })
        .collect();
    format!(
        r#"{HEAD}<p:sldMaster {SPACES}><p:cSld><p:bg><p:bgPr>{}<a:effectLst/></p:bgPr></p:bg><p:spTree>{GROUP}{title}{text}{}</p:spTree></p:cSld><p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/><p:sldLayoutIdLst>{layouts}</p:sldLayoutIdLst><p:hf hdr="0" dt="0"/><p:txStyles><p:titleStyle><a:lvl1pPr algn="l" defTabSz="914400" rtl="0" eaLnBrk="1" latinLnBrk="0" hangingPunct="1"><a:spcBef><a:spcPct val="0"/></a:spcBef><a:buNone/><a:defRPr sz="3200" b="1" kern="1200">{}<a:latin typeface="+mj-lt"/><a:ea typeface="+mj-ea"/><a:cs typeface="+mj-cs"/></a:defRPr></a:lvl1pPr></p:titleStyle><p:bodyStyle>{bullets}</p:bodyStyle><p:otherStyle>{}</p:otherStyle></p:txStyles></p:sldMaster>"#,
        color("bg1"),
        edges(4),
        color("tx2"),
        levels(18.0, "tx1", false)
    )
}

/// Circles that are only a little lighter than what is behind them.
fn circles(first: usize) -> String {
    let circle = |id: usize, left: f32, top: f32, size: f32| {
        let area = Area {
            left,
            top,
            width: size,
            height: size,
        };
        format!(
            r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name="Hình nền {id}"/><p:cNvSpPr/><p:nvPr userDrawn="1"/></p:nvSpPr><p:spPr>{}<a:prstGeom prst="ellipse"><a:avLst/></a:prstGeom><a:solidFill><a:schemeClr val="bg1"><a:alpha val="7000"/></a:schemeClr></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr><p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:endParaRPr lang="vi-VN"/></a:p></p:txBody></p:sp>"#,
            place(area)
        )
    };
    circle(first, 700.0, 250.0, 380.0) + &circle(first + 1, 830.0, 60.0, 220.0)
}

fn layouts() -> [String; 4] {
    let layout = |kind: &str, name: &str, back: &str, shapes: &str| {
        format!(
            r#"{HEAD}<p:sldLayout {SPACES} type="{kind}" preserve="1"><p:cSld name="{name}">{back}<p:spTree>{GROUP}{shapes}</p:spTree></p:cSld>{MAPPED}</p:sldLayout>"#
        )
    };
    let dark = format!(
        "<p:bg><p:bgPr>{}<a:effectLst/></p:bgPr></p:bg>",
        color("tx2")
    );
    let title = placeholder(
        2,
        "Tiêu đề",
        r#"type="title""#,
        "",
        "<a:bodyPr/><a:lstStyle/>",
        &prompt("Tiêu đề của slide"),
    );
    let large = |kind: &str, size: f32| {
        placeholder(
            2,
            "Tiêu đề",
            kind,
            &place(COVER),
            &format!("{}{}", body("b"), first_level(size, "bg1", true, "l")),
            &prompt("Tiêu đề"),
        )
    };
    let below = |kind: &str, words: &str| {
        placeholder(
            3,
            words,
            kind,
            &place(BELOW_COVER),
            &format!("{}{}", body("t"), first_level(20.0, "bg1", false, "l")),
            &prompt(words),
        )
    };
    let content = placeholder(
        3,
        "Nội dung",
        r#"idx="1""#,
        "",
        "<a:bodyPr/><a:lstStyle/>",
        &prompt("Nội dung"),
    );
    [
        layout(
            "title",
            "Bìa",
            &dark,
            &format!(
                "{}{}{}",
                circles(4),
                large(r#"type="ctrTitle""#, 44.0),
                below(r#"type="subTitle" idx="1""#, "Phụ đề")
            ),
        ),
        layout(
            "secHead",
            "Chương",
            &dark,
            &format!(
                "{}{}{}",
                circles(4),
                large(r#"type="title""#, 40.0),
                below(r#"type="body" idx="1""#, "Nội dung")
            ),
        ),
        layout(
            "obj",
            "Tiêu đề và nội dung",
            "",
            &format!("{title}{content}{}", edges(4)),
        ),
        layout(
            "titleOnly",
            "Chỉ có tiêu đề",
            "",
            &format!("{title}{}", edges(3)),
        ),
    ]
}

fn notes_master() -> String {
    let geometry = r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#;
    let text = placeholder(
        3,
        "Ghi chú",
        r#"type="body" sz="quarter" idx="1""#,
        &format!(
            r#"<a:xfrm><a:off x="685800" y="4400550"/><a:ext cx="5486400" cy="3600450"/></a:xfrm>{geometry}"#
        ),
        r#"<a:bodyPr vert="horz" lIns="91440" tIns="45720" rIns="91440" bIns="45720"/><a:lstStyle/>"#,
        &prompt("Ghi chú của người nói"),
    );
    format!(
        r#"{HEAD}<p:notesMaster {SPACES}><p:cSld><p:bg><p:bgPr>{}<a:effectLst/></p:bgPr></p:bg><p:spTree>{GROUP}<p:sp><p:nvSpPr><p:cNvPr id="2" name="Slide"/><p:cNvSpPr><a:spLocks noGrp="1" noRot="1" noChangeAspect="1"/></p:cNvSpPr><p:nvPr><p:ph type="sldImg" idx="2"/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x="685800" y="1143000"/><a:ext cx="5486400" cy="3086100"/></a:xfrm>{geometry}<a:noFill/><a:ln w="12700"><a:solidFill><a:prstClr val="black"/></a:solidFill></a:ln></p:spPr></p:sp>{text}</p:spTree></p:cSld><p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/><p:notesStyle>{}</p:notesStyle></p:notesMaster>"#,
        color("bg1"),
        levels(12.0, "tx1", false)
    )
}

/// The colours and the font. PowerPoint wants three looks for every kind of filling and line.
fn theme(deck: &Deck) -> String {
    let hex = |color: &str| color.trim_start_matches('#').to_uppercase();
    let (main, light, font) = (hex(&deck.color), hex(&deck.tint), escape(&deck.font));
    let fill = r#"<a:solidFill><a:schemeClr val="phClr"/></a:solidFill>"#;
    let line = |width: usize| {
        format!(
            r#"<a:ln w="{width}" cap="flat" cmpd="sng" algn="ctr">{fill}<a:prstDash val="solid"/></a:ln>"#
        )
    };
    let effect = "<a:effectStyle><a:effectLst/></a:effectStyle>";
    let face =
        format!(r#"<a:latin typeface="{font}"/><a:ea typeface=""/><a:cs typeface="{font}"/>"#);
    format!(
        r#"{HEAD}<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="Fuku"><a:themeElements><a:clrScheme name="Fuku"><a:dk1><a:srgbClr val="1F2937"/></a:dk1><a:lt1><a:srgbClr val="FFFFFF"/></a:lt1><a:dk2><a:srgbClr val="{main}"/></a:dk2><a:lt2><a:srgbClr val="{light}"/></a:lt2><a:accent1><a:srgbClr val="{main}"/></a:accent1><a:accent2><a:srgbClr val="D97706"/></a:accent2><a:accent3><a:srgbClr val="0F766E"/></a:accent3><a:accent4><a:srgbClr val="BE123C"/></a:accent4><a:accent5><a:srgbClr val="6D5BA6"/></a:accent5><a:accent6><a:srgbClr val="64748B"/></a:accent6><a:hlink><a:srgbClr val="1D4ED8"/></a:hlink><a:folHlink><a:srgbClr val="6D28D9"/></a:folHlink></a:clrScheme><a:fontScheme name="Fuku"><a:majorFont>{face}</a:majorFont><a:minorFont>{face}</a:minorFont></a:fontScheme><a:fmtScheme name="Fuku"><a:fillStyleLst>{fill}{fill}{fill}</a:fillStyleLst><a:lnStyleLst>{}{}{}</a:lnStyleLst><a:effectStyleLst>{effect}{effect}{effect}</a:effectStyleLst><a:bgFillStyleLst>{fill}{fill}{fill}</a:bgFillStyleLst></a:fmtScheme></a:themeElements><a:objectDefaults/><a:extraClrSchemeLst/></a:theme>"#,
        line(6350),
        line(12700),
        line(19050)
    )
}

#[cfg(test)]
mod tests {
    use std::{
        collections::{BTreeMap, BTreeSet},
        fs,
        io::{Cursor, Read as _},
    };

    use super::*;

    const TEXT: &str = "# Báo cáo A & B\n\nCho Ban giám đốc\n\n> Chào mọi người [[a.txt:1]]\n\n# Hiện trạng\n\n## Chờ lâu\n\n### 180\nlượt < 200\n\n### 11 phút\nchờ\n\n## Việc\n\n1. Một\n\n   Thêm\n2. Hai [[a.txt:2-3]]\n3. **Ba**\n   - Con\n\n## Bảng\n\n| Mã | Tên |\n|---|---|\n| UC01 | Mượn<br>Trả |\n\n## Hình\n\n```states\nBắt đầu -> Mới: Tạo\nMới -> Kết thúc\n```\n\n*Hình 1. Vòng đời*\n";

    /// The text parts of a file by their names, and the names of all.
    fn opened(text: &str, look: &Look) -> (BTreeMap<String, String>, BTreeSet<String>) {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("a.txt"), "Một\nHai\nBa\n").unwrap();
        let data = write(text, &Files::open(folder.path()).unwrap(), look, None).unwrap();
        let mut zip = zip::ZipArchive::new(Cursor::new(data)).unwrap();
        let names: BTreeSet<String> = zip.file_names().map(|name| name.unwrap().into()).collect();
        let mut parts = BTreeMap::new();
        for name in names.iter().filter(|name| !name.contains("media/")) {
            let mut part = String::new();
            let mut file = zip.by_name(name).unwrap();
            file.read_to_string(&mut part).unwrap();
            parts.insert(name.clone(), part);
        }
        (parts, names)
    }

    fn values<'a>(xml: &'a str, name: &str) -> Vec<&'a str> {
        let start = format!(" {name}=\"");
        let found = xml.split(&start).skip(1);
        found.map(|rest| rest.split('"').next().unwrap()).collect()
    }

    #[test]
    fn every_part_is_there_and_has_its_kind() {
        let (parts, names) = opened(TEXT, &Look::default());
        for (name, part) in parts.iter().filter(|(name, _)| name.ends_with(".rels")) {
            let folder = name.split("_rels/").next().unwrap();
            for target in values(part, "Target") {
                let whole = match target.strip_prefix("../") {
                    Some(rest) => format!("ppt/{rest}"),
                    None => format!("{folder}{target}"),
                };
                assert!(names.contains(&whole), "{name}: {target}");
            }
        }
        let kinds = &parts["[Content_Types].xml"];
        let declared: BTreeSet<&str> = values(kinds, "PartName").into_iter().collect();
        let others = |name: &&String| {
            !name.ends_with(".rels") && !name.contains("media/") && !name.starts_with('[')
        };
        for name in names.iter().filter(others) {
            assert!(declared.contains(&format!("/{name}")[..]), "{name}");
        }
        assert_eq!(
            names.iter().filter(|name| name.contains("media/")).count(),
            1
        );
    }

    #[test]
    fn titles_belong_to_layouts_and_everything_can_be_changed() {
        let (parts, _) = opened(TEXT, &Look::default());
        let slide = |number: usize| &parts[&format!("ppt/slides/slide{number}.xml")];
        assert!(slide(1).contains(r#"<p:ph type="ctrTitle"/>"#));
        assert!(slide(1).contains("Báo cáo A &amp; B"));
        assert!(slide(3).contains(r#"<p:ph type="title"/>"#));
        assert_eq!(slide(3).matches(r#"prst="roundRect""#).count(), 2);
        assert!(slide(3).contains("lượt &lt; 200"));
        let used = |number: usize| &parts[&format!("ppt/slides/_rels/slide{number}.xml.rels")];
        for (number, layout) in [(1, 1), (2, 2), (3, 4), (4, 3), (5, 4)] {
            let layout = format!("slideLayout{layout}.xml");
            assert!(used(number).contains(&layout), "{number}");
        }
        // Tables are tables, with a line for every row and breaks inside of cells.
        assert_eq!(slide(5).matches("<a:tr ").count(), 2);
        assert!(slide(5).contains("<a:t>Mượn</a:t></a:r><a:br>"));
        // Whoever cannot see a drawing hears what it says.
        let words = values(slide(6), "descr");
        assert!(words[0].starts_with("State diagram"), "{words:?}");
        assert!(slide(6).contains("Hình 1. Vòng đời"));
    }

    #[test]
    fn lists_count_on_their_own() {
        let (parts, _) = opened(TEXT, &Look::default());
        let slide = &parts["ppt/slides/slide4.xml"];
        let marks: Vec<&str> = slide
            .split("<a:buAutoNum ")
            .skip(1)
            .map(|rest| rest.split("/>").next().unwrap())
            .collect();
        // The paragraph below the first item would start the count again.
        let again = r#"type="arabicPeriod" startAt="2""#;
        assert_eq!(marks, [r#"type="arabicPeriod""#, again, again]);
        assert!(slide.contains(r#"<a:buChar char="–"/>"#));
    }

    #[test]
    fn notes_hold_what_is_said_and_where_it_comes_from() {
        let (parts, _) = opened(TEXT, &Look::default());
        let notes = &parts["ppt/notesSlides/notesSlide1.xml"];
        assert!(notes.contains("Chào mọi người") && notes.contains("Nguồn: a.txt, dòng 1"));
        assert!(parts["ppt/notesSlides/notesSlide4.xml"].contains("Nguồn: a.txt, dòng 2–3"));
        assert!(!parts.contains_key("ppt/notesSlides/notesSlide3.xml"));
        assert!(!parts.values().any(|part| part.contains("[[")));
    }

    #[test]
    fn chapters_become_sections() {
        let (parts, _) = opened(TEXT, &Look::default());
        let whole = &parts["ppt/presentation.xml"];
        // The list of the sections itself starts the same way.
        let starts = whole.split("<p14:section name=\"").skip(1);
        let names: Vec<&str> = starts.map(|rest| rest.split('"').next().unwrap()).collect();
        assert_eq!(names, ["Báo cáo A &amp; B", "Hiện trạng"]);
        assert_eq!(whole.matches("<p14:sldId ").count(), 6);
    }

    #[test]
    fn colours_and_the_font_are_those_of_the_theme() {
        let look = Look {
            slide_font: "Arial".into(),
            slide_color: "#0f766e".into(),
            header: "Công ty X".into(),
            numbers: false,
            ..Look::default()
        };
        let (parts, _) = opened(TEXT, &look);
        let theme = &parts["ppt/theme/theme1.xml"];
        assert!(theme.contains(r#"<a:dk2><a:srgbClr val="0F766E"/>"#));
        assert!(theme.contains(r#"<a:latin typeface="Arial"/>"#));
        let slide = &parts["ppt/slides/slide3.xml"];
        assert!(slide.contains("Công ty X") && !slide.contains("slidenum"));
        assert!(!slide.contains("0F766E") && !slide.contains("Arial\"/><a:ea"));
        let usual = opened(TEXT, &Look::default()).0;
        assert!(usual["ppt/theme/theme1.xml"].contains(r#"typeface="Times New Roman""#));
        assert!(usual["ppt/slides/slide3.xml"].contains("slidenum"));
    }

    #[test]
    fn a_document_without_words_is_still_a_file() {
        let (parts, _) = opened("", &Look::default());
        assert!(!parts["ppt/presentation.xml"].contains("sldIdLst"));
    }
}
