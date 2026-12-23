//! Pictures and shapes, which Word and Excel store in the same way.

use super::dom::{Dom, Node};

/// Removes descriptions of pictures and shapes, and the names of picture files. Nobody sees them, so content of the
/// old project would stay there without being noticed.
pub fn forget_descriptions(dom: &mut Dom, root: Node) {
    for properties in dom.find(root, &["docPr", "cNvPr"]) {
        for name in ["descr", "title"] {
            dom.remove_attr(properties, name);
        }
    }
    for picture in dom.find(root, &["pic"]) {
        let holder = dom
            .closest(picture, "inline")
            .or_else(|| dom.closest(picture, "anchor"));
        let names = [
            dom.path(picture, &["nvPicPr", "cNvPr"]),
            holder.and_then(|holder| dom.child(holder, "docPr")),
        ];
        for properties in names.into_iter().flatten() {
            dom.set_attr(properties, "name", "Picture");
        }
    }
    // Pictures in the format of old versions.
    for picture in dom.find(root, &["shape", "rect", "imagedata"]) {
        for name in ["alt", "title", "o:title"] {
            dom.remove_attr(picture, name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forgets_what_nobody_sees() {
        let mut dom = Dom::default();
        let root = dom
            .parse(concat!(
                r#"<w:p><wp:inline><wp:docPr id="1" name="logo.png" descr="Logo An Tâm"/><a:graphic><pic:pic><pic:nvPicPr>"#,
                r#"<pic:cNvPr id="0" name="D:\an-tam.png"/></pic:nvPicPr></pic:pic></a:graphic></wp:inline>"#,
                r#"<v:shape alt="Logo cũ"><v:imagedata r:id="rId5" o:title="logo"/></v:shape>"#,
                r#"<xdr:sp><xdr:cNvPr id="3" name="TextBox 3" title="Ghi chú"/></xdr:sp></w:p>"#,
            ))
            .unwrap();
        forget_descriptions(&mut dom, root);
        let xml = dom.serialize(root);
        assert_eq!(
            xml.split_once("?>").unwrap().1.trim(),
            concat!(
                r#"<w:p><wp:inline><wp:docPr id="1" name="Picture"/><a:graphic><pic:pic><pic:nvPicPr>"#,
                r#"<pic:cNvPr id="0" name="Picture"/></pic:nvPicPr></pic:pic></a:graphic></wp:inline>"#,
                r#"<v:shape><v:imagedata r:id="rId5"/></v:shape>"#,
                r#"<xdr:sp><xdr:cNvPr id="3" name="TextBox 3"/></xdr:sp></w:p>"#,
            )
        );
    }
}
