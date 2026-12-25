//! Word only accepts properties in a fixed order.

use crate::ooxml::dom::{Dom, Node};

const PARAGRAPH: &str = "pStyle keepNext keepLines pageBreakBefore framePr widowControl numPr suppressLineNumbers pBdr shd tabs suppressAutoHyphens kinsoku wordWrap overflowPunct topLinePunct autoSpaceDE autoSpaceDN bidi adjustRightInd snapToGrid spacing ind contextualSpacing mirrorIndents suppressOverlap jc textDirection textAlignment textboxTightWrap outlineLvl divId cnfStyle rPr sectPr pPrChange";
const RUN: &str = "rStyle rFonts b bCs i iCs caps smallCaps strike dstrike outline shadow emboss imprint noProof snapToGrid vanish webHidden color spacing w kern position sz szCs highlight u effect bdr shd fitText vertAlign rtl cs em lang eastAsianLayout specVanish oMath";
const TABLE: &str = "tblStyle tblpPr tblOverlap bidiVisual tblStyleRowBandSize tblStyleColBandSize tblW jc tblCellSpacing tblInd tblBorders shd tblLayout tblCellMar tblLook tblCaption tblDescription";
const CELL: &str = "cnfStyle tcW gridSpan hMerge vMerge tcBorders shd noWrap tcMar textDirection tcFitText vAlign hideMark";
const SECTION: &str = "headerReference footerReference footnotePr endnotePr type pgSz pgMar paperSrc pgBorders lnNumType pgNumType cols formProt vAlign noEndnote titlePg textDirection bidi rtlGutter docGrid printerSettings";
const STYLE: &str = "name aliases basedOn next link autoRedefine hidden uiPriority semiHidden unhideWhenUsed qFormat locked personal personalCompose personalReply rsid pPr rPr tblPr trPr tcPr tblStylePr";

/// The place of a property among those that may stand beside it.
fn rank(dom: &Dom, properties: Node, name: &str) -> usize {
    let order = match dom.name(properties) {
        "pPr" => PARAGRAPH,
        "rPr" => RUN,
        "tblPr" => TABLE,
        "tcPr" => CELL,
        "sectPr" => SECTION,
        "style" => STYLE,
        _ => "",
    };
    let mut names = order.split(' ');
    names.position(|other| other == name).unwrap_or(usize::MAX)
}

/// Adds a property where Word expects it. It takes the place of an older one.
pub fn put(dom: &mut Dom, properties: Node, property: Node) {
    let name = dom.name(property).to_string();
    for old in dom.children_named(properties, &name) {
        dom.detach(old);
    }
    let own = rank(dom, properties, &name);
    let after = dom
        .children(properties)
        .into_iter()
        .find(|&other| rank(dom, properties, dom.name(other)) > own);
    match after {
        Some(next) => dom.insert_before(property, next),
        None => dom.append(properties, property),
    }
}

/// Adds a property with these attributes.
pub fn set(dom: &mut Dom, properties: Node, name: &str, attributes: &[(&str, &str)]) -> Node {
    let property = dom.create(properties, name);
    for (name, value) in attributes {
        dom.set_attr(property, name, *value);
    }
    put(dom, properties, property);
    property
}

pub fn unset(dom: &mut Dom, properties: Node, names: &[&str]) {
    for name in names {
        for old in dom.children_named(properties, name) {
            dom.detach(old);
        }
    }
}

/// The properties of an element, such as `pPr` of a paragraph. They stand at its start.
pub fn properties(dom: &mut Dom, element: Node, name: &str) -> Node {
    if let Some(found) = dom.child(element, name) {
        return found;
    }
    let properties = dom.create(element, name);
    dom.prepend(element, properties);
    properties
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn properties_stand_in_the_order_of_the_schema() {
        let mut dom = Dom::default();
        let paragraph = dom
            .parse(r#"<w:p><w:pPr><w:pStyle w:val="A"/><w:jc w:val="left"/></w:pPr></w:p>"#)
            .unwrap();
        let properties = properties(&mut dom, paragraph, "pPr");
        set(&mut dom, properties, "jc", &[("w:val", "center")]);
        set(&mut dom, properties, "keepNext", &[]);
        set(&mut dom, properties, "ind", &[("w:left", "0")]);
        let names: Vec<&str> = dom
            .children(properties)
            .into_iter()
            .map(|node| dom.name(node))
            .collect();
        assert_eq!(names, ["pStyle", "keepNext", "ind", "jc"]);
        assert_eq!(dom.value(properties, &["jc"]), Some("center"));
        unset(&mut dom, properties, &["ind", "keepNext"]);
        assert_eq!(dom.children(properties).len(), 2);
    }
}
