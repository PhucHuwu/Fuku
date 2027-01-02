//! Word files for people who review a document: with the comments beside it, and with what has changed since a version
//! that they know.

use chrono::Local;
use fuku_template::review::{self, Note, Reviewed, Signed};

use crate::{Project, Result};

/// Who signs when the user has given no name.
const NOBODY: &str = "Fuku";

/// What a file for a review has besides the text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Review {
    /// Marks what is different from this version.
    pub since: Option<u32>,
    pub comments: bool,
}

impl Project {
    /// The name under which comments and changes of the user stand in files.
    pub fn signature(&self) -> String {
        let name = self.fronts.author();
        if name.is_empty() { NOBODY.into() } else { name }
    }

    pub fn export_review(
        &self,
        name: &str,
        version: Option<u32>,
        sources: bool,
        review: Review,
    ) -> Result<Reviewed> {
        if !name.ends_with(".docx") {
            return Err("Chỉ tài liệu Word mới có comment và tracked changes.".into());
        }
        let data = self.export(name, version, sources)?;
        let since = review.since;
        let old = since.map(|since| self.export(name, Some(since), sources));
        let own = self.signature();
        let comments = review.comments.then(|| self.documents.comments(name));
        let notes = comments.unwrap_or_default().into_iter().map(|one| Note {
            quote: one.quote,
            by: one.by.unwrap_or_else(|| own.clone()),
            text: one.text,
        });
        // Word shows this as it is, in the time of the writer.
        let at = Local::now().format("%Y-%m-%dT%H:%M:%SZ").to_string();
        let signed = Signed { by: &own, at: &at };
        review::write(
            &data,
            old.transpose()?.as_deref(),
            &notes.collect::<Vec<_>>(),
            signed,
        )
        .map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests;
