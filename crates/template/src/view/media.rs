//! What pages show that is stored outside of their text: pictures, charts and SmartArt.

use std::collections::{BTreeMap, HashMap};

use super::{
    chart,
    page::{Flow, Thing},
    shape::{Theme, frame},
    words::Words,
};
use crate::{
    model::Result,
    ooxml::{
        dom::{Dom, Node},
        package::{Package, Relationship},
    },
};

/// By the names that the pages use.
pub type Pictures = BTreeMap<String, Vec<u8>>;

/// What one part of a file uses.
#[derive(Clone, Default)]
pub struct Media {
    links: Vec<Relationship>,
    /// Charts and the like, by the ids that the part has for them.
    roots: HashMap<String, Node>,
}

impl Media {
    pub fn load(package: &mut Package, part: &str) -> Result<Self> {
        const READ: [&str; 3] = ["chart", "diagramData", "diagramDrawing"];
        let links = package.relationships(part);
        let mut roots = HashMap::new();
        for link in &links {
            if READ.contains(&&link.kind[..])
                && package.has(&link.target)
                // One that is broken is shown as something that cannot be shown.
                && let Ok(root) = package.root(&link.target)
            {
                roots.insert(link.id.clone(), root);
            }
        }
        Ok(Self { links, roots })
    }

    pub fn roots(&self) -> impl Iterator<Item = Node> {
        self.roots.values().copied()
    }

    /// Takes a picture that browsers know. Returns its name.
    pub fn picture(&self, package: &Package, id: &str, pictures: &mut Pictures) -> Option<String> {
        const KNOWN: [&str; 7] = ["png", "jpg", "jpeg", "gif", "bmp", "svg", "webp"];
        let link = self.links.iter().find(|link| link.id == id)?;
        let ending = link.target.rsplit('.').next()?.to_ascii_lowercase();
        if !KNOWN.contains(&&ending[..]) {
            return None;
        }
        let data = package.bytes(&link.target).ok()?;
        pictures
            .entry(link.target.clone())
            .or_insert_with(|| data.to_vec());
        Some(link.target.clone())
    }

    /// Draws a chart. Returns the name of the picture. Nothing for charts that are not known here.
    pub fn chart(
        &self,
        dom: &Dom,
        theme: &Theme,
        id: &str,
        size: [f32; 2],
        pictures: &mut Pictures,
    ) -> Option<String> {
        let picture = chart::draw(dom, theme, *self.roots.get(id)?, size)?;
        let link = self.links.iter().find(|link| link.id == id)?;
        let name = link.target.replace(".xml", ".svg");
        pictures.insert(name.clone(), picture.into_bytes());
        Some(name)
    }

    /// The shapes of a SmartArt drawing, by the id of its data.
    pub fn drawn(&self, id: &str, words: &Words, size: [f32; 2]) -> Option<Vec<Thing>> {
        let dom = words.dom;
        let data = *self.roots.get(id)?;
        let link = *dom.find(data, &["dataModelExt"]).first()?;
        let drawing = *self.roots.get(dom.attr(link, "relId")?)?;
        let shapes = dom.find(drawing, &["sp"]);
        let mut things = Vec::new();
        for shape in shapes {
            let Some(format) = dom.child(shape, "spPr") else {
                continue;
            };
            let place = dom.child(format, "xfrm");
            let place = place.map(|place| frame(dom, place)).unwrap_or_default();
            let style = dom.child(shape, "style");
            let mut thing = words.theme.shape(dom, &[format], style, place.size);
            thing.flow = Flow::Over;
            [thing.x, thing.y] = place.at;
            (thing.turn, thing.flip) = (place.turn, place.flip);
            things.push(thing);
            let Some(text) = dom.child(shape, "txBody") else {
                continue;
            };
            let room = dom.child(shape, "txXfrm");
            let room = room.map_or(place, |room| frame(dom, room));
            let color = style.and_then(|style| dom.child(style, "fontRef"));
            let words = Words {
                color: color.and_then(|color| words.theme.palette.color(dom, color, None)),
                lists: dom.child(text, "lstStyle").into_iter().collect(),
                ..*words
            };
            if words.is_empty(text) {
                continue;
            }
            let mut said = Thing {
                width: room.size[0],
                height: room.size[1],
                x: room.at[0],
                y: room.at[1],
                flow: Flow::Over,
                blocks: words.blocks(text),
                ..Thing::default()
            };
            let body = dom.child(text, "bodyPr");
            said.settle(dom, body.as_slice(), [3.6, 7.2, 3.6, 7.2]);
            things.push(said);
        }
        // Drawings of an unknown size fill the room that the text has for them.
        let ends = things.iter().map(|thing| thing.y + thing.height);
        (!things.is_empty() && ends.fold(0.0, f32::max) < size[1] * 2.0).then_some(things)
    }
}
