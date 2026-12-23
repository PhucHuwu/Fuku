//! Picks the code for the type of file at hand.

use crate::{
    compile::Compiled,
    docx,
    model::{Kind, Outline, Result, TemplateError},
    ooxml::package::Package,
    template::{Data, Template},
};

/// Reads a sample and splits it into items with ids.
pub fn read_outline(data: &[u8]) -> Result<Outline> {
    match kind_of(data)? {
        Kind::Docx => Ok(docx::read::DocxFile::open(data)?.outline),
        Kind::Xlsx => Err(unsupported()),
    }
}

fn kind_of(data: &[u8]) -> Result<Kind> {
    let main = Package::open(data)?.main_part()?;
    Ok(if main.starts_with("xl/") {
        Kind::Xlsx
    } else {
        Kind::Docx
    })
}

pub(crate) fn build(sample: &[u8], kind: Kind, compiled: &Compiled) -> Result<Template> {
    match kind {
        Kind::Docx => docx::build::build(sample, compiled),
        Kind::Xlsx => Err(unsupported()),
    }
}

/// Fills a template with content.
pub fn render(template: &Template, data: &Data) -> Result<Vec<u8>> {
    match template.manifest.kind {
        Kind::Docx => docx::render::render(template, data),
        Kind::Xlsx => Err(unsupported()),
    }
}

fn unsupported() -> TemplateError {
    TemplateError::new("Chưa hỗ trợ file Excel.")
}
