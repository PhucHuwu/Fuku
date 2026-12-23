//! Picks the code for the type of file at hand.

use crate::{
    compile::Compiled,
    docx,
    labels::Issue,
    model::{Kind, Outline, Result},
    ooxml::package::Package,
    template::{Data, Template},
    xlsx,
};

/// Reads a sample and splits it into items with ids.
pub fn read_outline(data: &[u8]) -> Result<Outline> {
    match kind_of(data)? {
        Kind::Docx => Ok(docx::read::DocxFile::open(data)?.outline),
        Kind::Xlsx => Ok(xlsx::read::XlsxFile::open(data)?.outline),
    }
}

fn kind_of(data: &[u8]) -> Result<Kind> {
    let mut package = Package::open(data)?;
    let main = package.main_part()?;
    // Excel also has a binary format, which gets its own error message later.
    let excel = main.ends_with(".bin") || {
        let root = package.root(&main)?;
        package.dom.is(root, "workbook")
    };
    Ok(if excel { Kind::Xlsx } else { Kind::Docx })
}

/// Builds the template, and tells what got lost on the way.
pub(crate) fn build(
    sample: &[u8],
    kind: Kind,
    compiled: &Compiled,
) -> Result<(Template, Vec<Issue>)> {
    match kind {
        Kind::Docx => Ok((docx::build::build(sample, compiled)?, Vec::new())),
        Kind::Xlsx => xlsx::build::build(sample, compiled),
    }
}

/// Fills a template with content.
pub fn render(template: &Template, data: &Data) -> Result<Vec<u8>> {
    match template.manifest.kind {
        Kind::Docx => docx::render::render(template, data),
        Kind::Xlsx => xlsx::render::render(template, data),
    }
}
