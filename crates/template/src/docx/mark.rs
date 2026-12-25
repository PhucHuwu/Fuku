//! Words behind the text of every page of a Word file, such as "BẢN NHÁP".

use std::collections::{BTreeMap, BTreeSet};

use super::styles::is_on;
use crate::{
    model::Result,
    ooxml::{
        dom::{Dom, Node},
        package::Package,
    },
};

const HEADER: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml";
const WORD: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const RELATIONS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// Word knows such pictures by this part of their name.
const NAME: &str = "PowerPlusWaterMarkObject";

/// How Word itself draws text as a picture.
const KIND: &str = r##"<v:shapetype id="_x0000_t136" coordsize="21600,21600" o:spt="136" adj="10800" path="m@7,l@8,m@5,21600l@6,21600e"><v:formulas><v:f eqn="sum #0 0 10800"/><v:f eqn="prod #0 2 1"/><v:f eqn="sum 21600 0 @1"/><v:f eqn="sum 0 0 @2"/><v:f eqn="sum 21600 0 @3"/><v:f eqn="if @0 @3 0"/><v:f eqn="if @0 21600 @1"/><v:f eqn="if @0 0 @2"/><v:f eqn="if @0 @4 21600"/><v:f eqn="mid @5 @6"/><v:f eqn="mid @8 @5"/><v:f eqn="mid @7 @8"/><v:f eqn="mid @6 @7"/><v:f eqn="sum @6 0 @5"/></v:formulas><v:path textpathok="t" o:connecttype="custom" o:connectlocs="@9,0;@10,10800;@11,21600;@12,10800" o:connectangles="270,180,90,0"/><v:textpath on="t" fitshape="t"/><v:handles><v:h position="#0,bottomRight" xrange="6629,14971"/></v:handles><o:lock v:ext="edit" text="t" shapetype="t"/></v:shapetype>"##;

/// Puts a text behind all pages, in place of one that is there. People can change it in Word or take it away. The
/// first sections can stay without it.
pub fn put(data: &[u8], text: &str, without: usize) -> Result<Vec<u8>> {
    let mut package = Package::open(data)?;
    let main = package.main_part()?;
    let root = package.root(&main)?;
    let even = match package.related(&main, "settings") {
        Some(settings) => {
            let settings = package.root(&settings)?;
            is_set(&package.dom, settings, "evenAndOddHeaders")
        }
        None => false,
    };
    let mut sections = package.dom.find(root, &["sectPr"]);
    if sections.is_empty() {
        let dom = &mut package.dom;
        let body = dom.child(root, "body").unwrap_or(root);
        let section = dom.create(body, "sectPr");
        dom.append(body, section);
        sections.push(section);
    }
    let (width, height) = size(text, room(&package.dom, sections[0]));
    let mut given: BTreeSet<&str> = BTreeSet::new();
    for &section in sections.iter().skip(without) {
        for (kind, shown) in [
            ("default", true),
            ("first", is_set(&package.dom, section, "titlePg")),
            ("even", even),
        ] {
            let links = package.dom.children_named(section, "headerReference");
            let mut links = links.iter();
            let own = links.any(|&link| package.dom.attr(link, "type") == Some(kind));
            // Sections without an own header have that of the section before.
            if (own || shown) && given.insert(kind) && !own {
                add_header(&mut package, &main, section, kind);
            }
        }
    }
    let headers: BTreeMap<String, Node> = package
        .related_roots(&main, "header")?
        .into_iter()
        .collect();
    for (number, header) in headers.into_values().enumerate() {
        let dom = &mut package.dom;
        for old in dom.find(header, &["shape"]) {
            let is_mark = dom.attr(old, "id").is_some_and(|id| id.contains(NAME));
            if let Some(run) = dom.closest(old, "r").filter(|_| is_mark) {
                dom.detach(run);
            }
        }
        let line = dom.parse(&picture(text, width, height, number + 1))?;
        let first = dom.find(header, &["p"]).first().copied();
        match first {
            Some(first) => dom.append(first, line),
            None => {
                let first = dom.create(header, "p");
                dom.append(header, first);
                dom.append(first, line);
            }
        }
    }
    Ok(package.save())
}

fn is_set(dom: &Dom, node: Node, name: &str) -> bool {
    let switch = dom.child(node, name);
    switch.is_some_and(|switch| dom.attr(switch, "val").is_none_or(is_on))
}

fn add_header(package: &mut Package, main: &str, section: Node, kind: &str) {
    let folder = main.rsplit_once('/').map_or("", |(folder, _)| folder);
    let header = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:hdr xmlns:w="{WORD}"><w:p/></w:hdr>"#
    );
    let name = package.add_part(
        &format!("{folder}/header1.xml"),
        HEADER,
        header.into_bytes(),
    );
    let id = package.relate(main, "header", &name);
    let dom = &mut package.dom;
    let link = dom.create(section, "headerReference");
    dom.set_attr(link, "w:type", kind);
    dom.set_attr(link, "xmlns:r", RELATIONS);
    dom.set_attr(link, "r:id", id);
    dom.prepend(section, link);
}

/// The width of the text on a page, in points.
fn room(dom: &Dom, section: Node) -> f32 {
    let length = |name: &str, side: &str, usual: f32| {
        let part = dom.child(section, name);
        let value = part.and_then(|part| dom.attr(part, side)?.parse::<f32>().ok());
        value.map_or(usual, |value| value / 20.0)
    };
    let side = length("pgSz", "w", 595.3).min(length("pgSz", "h", 841.9));
    let sides = length("pgMar", "left", 72.0) + length("pgMar", "right", 72.0);
    (side - sides).max(200.0)
}

/// Width and height of a text that goes across the text of a page from corner to corner.
pub fn size(text: &str, room: f32) -> (f32, f32) {
    // Roughly how wide the letters of common fonts are, for one point of a line.
    let letters = text.chars().map(|char| match char {
        ' ' | '.' | ',' | 'i' | 'l' | 'I' => 0.24,
        char if char.is_uppercase() => 0.6,
        _ => 0.42,
    });
    let ratio = letters.sum::<f32>().max(1.5);
    let height = room * std::f32::consts::SQRT_2 / (ratio + 1.0);
    (height * ratio, height)
}

fn picture(text: &str, width: f32, height: f32, number: usize) -> String {
    let text = text
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;");
    format!(
        r##"<w:r xmlns:w="{WORD}"><w:rPr><w:noProof/></w:rPr><w:pict xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office" xmlns:w10="urn:schemas-microsoft-com:office:word">{KIND}<v:shape id="{NAME}{id}" o:spid="_x0000_s{spid}" type="#_x0000_t136" style="position:absolute;margin-left:0;margin-top:0;width:{width:.1}pt;height:{height:.1}pt;rotation:315;z-index:-251658752;mso-position-horizontal:center;mso-position-horizontal-relative:margin;mso-position-vertical:center;mso-position-vertical-relative:margin" o:allowincell="f" fillcolor="silver" stroked="f"><v:fill opacity=".5"/><v:textpath style="font-family:&quot;Times New Roman&quot;;font-size:1pt" string="{text}"/><w10:wrap anchorx="margin" anchory="margin"/></v:shape></w:pict></w:r>"##,
        id = 357_476_640 + number,
        spid = 2048 + number,
    )
}
