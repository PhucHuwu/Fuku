//! PowerPoint files as they look when somebody opens them.

use serde::Serialize;

use super::{
    drawing::{Basis, Drawer, TABLES},
    media::{Media, Pictures},
    page::{Page, Thing},
    shape::{Fill, Theme, emu, is_on},
};
use crate::{
    model::Result,
    ooxml::{
        dom::{Dom, Node},
        package::Package,
    },
    slides::{noted, slide_parts},
};

/// Of files that do not say how large their slides are, in points.
const SIZE: [f32; 2] = [960.0, 540.0];
/// Of letters about which nothing is said.
const LETTERS: f32 = 18.0;

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Deck {
    pub slides: Vec<Slide>,
    /// By the names that the slides use.
    #[serde(skip)]
    pub pictures: Pictures,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Slide {
    pub page: Page,
    /// Whether it is left out when the slides are shown to others.
    pub hidden: bool,
    /// What the speaker says.
    pub notes: String,
}

/// A slide, the layout behind it or the master behind that.
struct Layer {
    root: Node,
    media: Media,
}

impl Layer {
    fn read(package: &mut Package, part: &str) -> Result<Self> {
        Ok(Self {
            root: package.root(part)?,
            media: Media::load(package, part)?,
        })
    }

    fn is(&self, dom: &Dom, name: &str) -> bool {
        dom.attr(self.root, name)
            .is_none_or(|value| is_on(Some(value)))
    }
}

pub fn slides(data: &[u8]) -> Result<Deck> {
    let mut package = Package::open(data)?;
    let main = package.main_part()?;
    let root = package.root(&main)?;
    let parts = slide_parts(&mut package, &main, root)?;
    let mut tables = vec![package.dom.parse(TABLES)?];
    if let Some(styles) = package.related(&main, "tableStyles") {
        let styles = package.root(&styles)?;
        tables.splice(0..0, package.dom.children(styles));
    }
    let dom = &package.dom;
    let size = dom.child(root, "sldSz");
    let side = |at: usize| {
        let own = size.and_then(|size| emu(dom.attr(size, ["cx", "cy"][at])));
        own.filter(|own| *own > 0.0).unwrap_or(SIZE[at])
    };
    let size = [side(0), side(1)];
    let first = dom
        .attr(root, "firstSlideNum")
        .and_then(|first| first.parse().ok());
    let first: usize = first.unwrap_or(1);
    let letters = dom.child(root, "defaultTextStyle");
    let mut deck = Deck::default();
    for (index, part) in parts.iter().enumerate() {
        let notes = noted(&mut package, part)?;
        let slide = Layer::read(&mut package, part)?;
        let layout = package.related(part, "slideLayout");
        let master = layout
            .as_ref()
            .and_then(|layout| package.related(layout, "slideMaster"));
        let theme = master
            .as_ref()
            .and_then(|master| package.related(master, "theme"));
        let mut read = |part: Option<String>| {
            let part = part.filter(|part| package.has(part));
            part.map(|part| Layer::read(&mut package, &part))
                .transpose()
        };
        let (layout, master) = (read(layout)?, read(master)?);
        let theme = theme.filter(|theme| package.has(theme));
        let theme = theme.map(|theme| package.root(&theme)).transpose()?;
        let dom = &package.dom;
        let mut theme = theme.map_or_else(Theme::default, |root| Theme::read(dom, root));
        if let Some(map) = master
            .as_ref()
            .and_then(|master| dom.child(master.root, "clrMap"))
        {
            theme.palette.rename(dom, map);
        }
        // From the back to the front.
        let layers: Vec<&Layer> = [&master, &layout]
            .into_iter()
            .flatten()
            .chain([&slide])
            .collect();
        for layer in &layers {
            if let Some(map) = dom.path(layer.root, &["clrMapOvr", "overrideClrMapping"]) {
                theme.palette.rename(dom, map);
            }
        }
        let styles = |name: &str| dom.path(master.as_ref()?.root, &["txStyles", name]);
        let basis = Basis {
            roots: layers
                .iter()
                .rev()
                .skip(1)
                .map(|layer| layer.root)
                .collect(),
            styles: ["titleStyle", "bodyStyle"]
                .map(|name| styles(name).into_iter().collect())
                .into_iter()
                .chain([letters.into_iter().chain(styles("otherStyle")).collect()])
                .collect(),
            tables: tables.clone(),
            number: Some(first + index),
        };
        let mut page = Page {
            width: size[0],
            height: size[1],
            fill: Some("#FFFFFF".into()),
            ..Page::default()
        };
        // Those of the master and of the layout can be switched off.
        let shown = [
            slide.is(dom, "showMasterSp")
                && layout
                    .as_ref()
                    .is_none_or(|layout| layout.is(dom, "showMasterSp")),
            slide.is(dom, "showMasterSp"),
            true,
        ];
        let shown = &shown[3 - layers.len()..];
        let ground = layers
            .iter()
            .rposition(|layer| dom.path(layer.root, &["cSld", "bg"]).is_some());
        for (place, layer) in layers.iter().enumerate() {
            let mut drawer = Drawer {
                package: &package,
                dom,
                theme: &theme,
                media: &layer.media,
                pictures: &mut deck.pictures,
                basis: basis.clone(),
                size: LETTERS,
            };
            if ground == Some(place) {
                behind(&mut drawer, layer.root, &mut page);
            }
            let tree = dom.path(layer.root, &["cSld", "spTree"]);
            if let Some(tree) = tree.filter(|_| shown[place]) {
                page.loose
                    .extend(drawer.things(tree, place + 1 == layers.len()));
            }
        }
        deck.slides.push(Slide {
            page,
            hidden: !slide.is(dom, "show"),
            notes,
        });
    }
    Ok(deck)
}

/// What a slide stands on: a colour, or a picture that is as large as the slide.
fn behind(drawer: &mut Drawer, layer: Node, page: &mut Page) {
    let (dom, theme) = (drawer.dom, drawer.theme);
    let own = dom.path(layer, &["cSld", "bg"]);
    let fill = own.and_then(|own| match dom.child(own, "bgPr") {
        Some(format) => theme.fill(dom, format),
        None => theme.styled(dom, dom.child(own, "bgRef")?),
    });
    match fill {
        Some(Fill::Picture(id)) => {
            let mut thing = Thing {
                width: page.width,
                height: page.height,
                ..Thing::default()
            };
            drawer.show(&mut thing, Some(&id));
            // A picture that is not known would only hide what stands on it.
            page.loose
                .splice(0..0, thing.picture.is_some().then_some(thing));
        }
        Some(fill) => page.fill = fill.css().or(page.fill.take()),
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        testing::{file, relations},
        view::page::{Block, Piece, Text},
    };

    const SPACES: &str = r#"xmlns:p="p" xmlns:a="a" xmlns:r="r" xmlns:c="c""#;

    fn place(at: [u32; 2], size: [u32; 2]) -> String {
        let [x, y, w, h] = [at[0], at[1], size[0], size[1]].map(|points| points * 12700);
        format!(r#"<a:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{w}" cy="{h}"/></a:xfrm>"#)
    }

    fn shape(holder: &str, format: &str, text: &str) -> String {
        format!(
            r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="x"/><p:nvPr>{holder}</p:nvPr></p:nvSpPr><p:spPr>{format}</p:spPr><p:txBody><a:bodyPr/><a:p>{text}</a:p></p:txBody></p:sp>"#
        )
    }

    fn said(text: &str) -> String {
        format!("<a:r><a:t>{text}</a:t></a:r>")
    }

    /// A file whose only slide has a layout and a master, which has a logo and says how titles look.
    fn deck(slide: &str, more: &[(&str, &str)]) -> Deck {
        let title = r#"<p:ph type="title"/>"#;
        let logo = shape("", &place([900, 500], [40, 20]), &said("FUKU"));
        let master = format!(
            r#"<p:sldMaster {SPACES}><p:cSld><p:bg><p:bgPr><a:solidFill><a:schemeClr val="bg1"/></a:solidFill></p:bgPr></p:bg><p:spTree>{logo}{}</p:spTree></p:cSld><p:clrMap bg1="lt1" tx1="dk1"/><p:txStyles><p:titleStyle><a:lvl1pPr algn="ctr"><a:defRPr sz="4400" b="1"><a:solidFill><a:schemeClr val="accent2"/></a:solidFill></a:defRPr></a:lvl1pPr></p:titleStyle><p:bodyStyle><a:lvl1pPr marL="228600" indent="-228600"><a:buChar char="•"/><a:defRPr sz="2800"/></a:lvl1pPr></p:bodyStyle></p:txStyles></p:sldMaster>"#,
            shape(title, &place([10, 10], [800, 80]), &said("Bấm để sửa")),
        );
        let layout = format!(
            r#"<p:sldLayout {SPACES}><p:cSld><p:spTree>{}{}</p:spTree></p:cSld></p:sldLayout>"#,
            shape(title, &place([60, 30], [840, 90]), &said("Bấm để sửa")),
            shape(r#"<p:ph idx="1"/>"#, &place([60, 150], [840, 300]), ""),
        );
        let mut parts = vec![
            (
                "_rels/.rels",
                relations(&[("r1", "officeDocument", "ppt/presentation.xml")]),
            ),
            (
                "ppt/presentation.xml",
                format!(
                    r#"<p:presentation {SPACES} firstSlideNum="4"><p:sldIdLst><p:sldId id="256" r:id="r1"/></p:sldIdLst><p:sldSz cx="12192000" cy="6858000"/></p:presentation>"#
                ),
            ),
            (
                "ppt/_rels/presentation.xml.rels",
                relations(&[("r1", "slide", "slides/slide1.xml")]),
            ),
            (
                "ppt/slides/slide1.xml",
                format!(
                    r#"<p:sld {SPACES} show="0"><p:cSld><p:spTree>{slide}</p:spTree></p:cSld></p:sld>"#
                ),
            ),
            (
                "ppt/slides/_rels/slide1.xml.rels",
                relations(&[
                    ("r1", "slideLayout", "../slideLayouts/slideLayout1.xml"),
                    ("p1", "image", "../media/image1.png"),
                    ("c1", "chart", "../charts/chart1.xml"),
                ]),
            ),
            ("ppt/slideLayouts/slideLayout1.xml", layout),
            (
                "ppt/slideLayouts/_rels/slideLayout1.xml.rels",
                relations(&[("r1", "slideMaster", "../slideMasters/slideMaster1.xml")]),
            ),
            ("ppt/slideMasters/slideMaster1.xml", master),
        ];
        parts.extend(more.iter().map(|(name, text)| (*name, text.to_string())));
        let parts: Vec<(&str, &str)> = parts
            .iter()
            .map(|(name, text)| (*name, &text[..]))
            .collect();
        slides(&file(&parts)).unwrap()
    }

    /// The first paragraph in a thing: how it stands, its sign, and its first text.
    fn first(thing: &Thing) -> (&'static str, Option<&str>, &Text) {
        let Some(Block::Line(line)) = thing.blocks.first() else {
            panic!("no text: {thing:?}");
        };
        let Some(Piece::Text(text)) = line.pieces.first() else {
            panic!("no text: {line:?}");
        };
        (
            line.align,
            line.label.as_ref().map(|label| &label.text[..]),
            text,
        )
    }

    #[test]
    fn a_slide_gets_what_it_does_not_say_from_its_layout_and_its_master() {
        let slide = [
            shape(r#"<p:ph type="title"/>"#, "", &said("Phương án")),
            shape(r#"<p:ph idx="1"/>"#, "", &said("Thuê ngoài")),
            // Nobody has written anything here.
            shape(r#"<p:ph type="body" idx="7"/>"#, &place([0, 0], [9, 9]), ""),
            shape(
                "",
                &place([5, 5], [50, 20]),
                r#"<a:fld type="slidenum"><a:t>‹#›</a:t></a:fld>"#,
            ),
        ];
        let deck = deck(&slide.concat(), &[]);
        let Slide { page, hidden, .. } = &deck.slides[0];
        assert_eq!(
            (page.width, page.height, page.fill.as_deref()),
            (960.0, 540.0, Some("#FFFFFF"))
        );
        assert!(hidden);
        let [logo, title, body, number] = &page.loose[..] else {
            panic!("{:?}", page.loose);
        };
        assert_eq!(first(logo).2.text, "FUKU");
        assert_eq!(
            [title.x, title.y, title.width, title.height],
            [60.0, 30.0, 840.0, 90.0]
        );
        let (align, sign, text) = first(title);
        assert_eq!((align, sign, &text.text[..]), ("center", None, "Phương án"));
        assert_eq!(
            (text.size, text.bold, text.color.as_deref()),
            (44.0, true, Some("#ED7D31"))
        );
        assert_eq!(
            (body.y, first(body).1, first(body).2.size),
            (150.0, Some("•"), 28.0)
        );
        assert_eq!(first(number).2.text, "4");
    }

    #[test]
    fn pictures_charts_and_tables_are_shown() {
        let framed = |data: &str| {
            let place = place([0, 0], [300, 200]).replace("a:xfrm", "p:xfrm");
            format!(
                r#"<p:graphicFrame>{place}<a:graphic><a:graphicData>{data}</a:graphicData></a:graphic></p:graphicFrame>"#
            )
        };
        let cell = |more: &str, text: &str| {
            format!(
                "<a:tc {more}><a:txBody><a:p>{}</a:p></a:txBody></a:tc>",
                said(text)
            )
        };
        let table = format!(
            r#"<a:tbl><a:tblPr firstRow="1"><a:tableStyleId>{{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}}</a:tableStyleId></a:tblPr><a:tblGrid><a:gridCol w="1270000"/><a:gridCol w="2540000"/></a:tblGrid><a:tr h="254000">{}{}</a:tr><a:tr h="254000">{}{}</a:tr></a:tbl>"#,
            cell(r#"gridSpan="2""#, "Tiêu chí"),
            cell(r#"hMerge="1""#, ""),
            cell("", "Chi phí"),
            cell("", "Thấp"),
        );
        let slide = [
            format!(
                r#"<p:pic><p:blipFill><a:blip r:embed="p1"/><a:srcRect l="25000"/></p:blipFill><p:spPr>{}</p:spPr></p:pic>"#,
                place([1, 2], [30, 40])
            ),
            framed(r#"<c:chart r:id="c1"/>"#),
            framed(&table),
            framed(r#"<c:chart r:id="gone"/>"#),
        ];
        let chart = r#"<c:chartSpace><c:chart><c:plotArea><c:pieChart><c:ser><c:val><c:numLit><c:pt idx="0"><c:v>3</c:v></c:pt></c:numLit></c:val></c:ser></c:pieChart></c:plotArea></c:chart></c:chartSpace>"#;
        let deck = deck(
            &slide.concat(),
            &[
                ("ppt/media/image1.png", "a picture"),
                ("ppt/charts/chart1.xml", chart),
            ],
        );
        let [_, picture, chart, table, gone] = &deck.slides[0].page.loose[..] else {
            panic!("{:?}", deck.slides[0].page.loose);
        };
        assert_eq!(
            (picture.crop, picture.height),
            ([0.0, 0.0, 0.0, 0.25], 40.0)
        );
        assert_eq!(
            deck.pictures[picture.picture.as_ref().unwrap()],
            b"a picture"
        );
        let chart = &deck.pictures[chart.picture.as_ref().unwrap()];
        assert!(std::str::from_utf8(chart).unwrap().starts_with("<svg"));
        let Block::Table(grid) = &table.blocks[0] else {
            panic!("no table");
        };
        assert_eq!(
            (&grid.widths[..], grid.rows.len()),
            (&[100.0, 200.0][..], 2)
        );
        let cells = [0, 1].map(|row| &grid.rows[row].cells);
        assert_eq!(
            (cells[0].len(), cells[0][0].columns, cells[1].len()),
            (1, 2, 2)
        );
        assert_eq!(cells[0][0].fill.as_deref(), Some("#4472C4"));
        assert!(gone.picture.is_none() && gone.unseen.is_some());
    }
}
