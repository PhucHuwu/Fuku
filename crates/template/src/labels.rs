//! What the agent returns. Edits made by the user in the app change this same structure.
//! Descriptions are part of the prompt.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Anything not mentioned stays as it is in every new document.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(
    description = "Labels of the sample. What is not mentioned stays as it is in every new document"
)]
pub struct Labels {
    #[schemars(description = "All fields")]
    pub fields: Vec<FieldLabel>,
    #[serde(default)]
    #[schemars(description = "Paragraphs or cells to fill in")]
    pub blocks: Vec<BlockLabel>,
    #[serde(default)]
    #[schemars(
        description = "Regions of one or more paragraphs in a row, which can be longer or shorter in a new document"
    )]
    pub contents: Vec<ContentLabel>,
    #[serde(default)]
    #[schemars(
        description = "Parts that repeat with the same structure, for example each use case or each row of a table"
    )]
    pub repeats: Vec<RepeatLabel>,
    #[serde(default)]
    #[schemars(
        description = "Content that only the old project has and that needs no place in a new document"
    )]
    pub remove: Vec<RemoveLabel>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FieldLabel {
    #[schemars(
        regex(pattern = "^[a-z][a-z0-9_]*$"),
        description = "Lowercase letters without accents, digits and underscores, for example ten_du_an"
    )]
    pub name: String,
    #[schemars(description = "The name that the user sees, in Vietnamese with accents")]
    pub label: String,
    #[schemars(
        description = "In Vietnamese: what a new document needs here, in which style and with which IDs"
    )]
    pub guide: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        description = "Only for a text of the old project that occurs in many places, for example the name of the project or the ID of the document. Every place with it becomes the field, also in headers and footers"
    )]
    pub everywhere: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct BlockLabel {
    pub id: String,
    #[schemars(
        description = "The exact original content, with the part to fill in replaced by {{ten_truong}}"
    )]
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ContentLabel {
    pub field: String,
    pub from: String,
    pub to: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RepeatLabel {
    #[schemars(
        regex(pattern = "^[a-z][a-z0-9_]*$"),
        description = "Name of the repetition, written like the name of a field. If the same list is in several places in the same order, for example an overview table and the details, declare one repetition for each place with the same name and the same names of fields"
    )]
    pub name: String,
    #[schemars(
        description = "The name of one repetition that the user sees, for example Use case"
    )]
    pub label: String,
    #[schemars(description = "First ID of the whole repeated region")]
    pub region_from: String,
    #[schemars(description = "Last ID of the whole repeated region")]
    pub region_to: String,
    #[schemars(description = "First ID of the repetition that is the pattern")]
    pub example_from: String,
    #[schemars(description = "Last ID of that repetition")]
    pub example_to: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RemoveLabel {
    pub from: String,
    pub to: String,
    #[schemars(description = "Why it is removed")]
    pub why: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// Must be fixed before the template can be used.
    Error,
    /// Needs a human look.
    Warning,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Issue {
    pub level: Level,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub message: String,
}

impl Issue {
    pub(crate) fn error(id: Option<&str>, message: impl Into<String>) -> Self {
        Self {
            level: Level::Error,
            id: id.map(Into::into),
            message: message.into(),
        }
    }

    pub(crate) fn warning(id: Option<&str>, message: impl Into<String>) -> Self {
        Self {
            level: Level::Warning,
            id: id.map(Into::into),
            message: message.into(),
        }
    }

    pub fn is_error(&self) -> bool {
        self.level == Level::Error
    }
}
