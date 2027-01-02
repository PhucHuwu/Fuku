//! Turns sample documents into templates and fills them.
//!
//! An agent only labels the sample. Code builds the template from the labels, fills the sample's own
//! content back in and compares the result with the sample, so wrong labels are found without trusting the agent.

mod check;
mod compile;
mod docx;
mod fonts;
mod format;
mod labels;
mod matching;
mod model;
mod ooxml;
mod remarks;
mod segments;
mod slides;
pub mod stage;
mod tags;
mod template;
#[cfg(test)]
mod testing;
pub mod view;
mod xlsx;

pub use check::{CheckResult, Kept, Success, check_labels};
pub use compile::{FieldInfo, FieldType};
pub use docx::{house, mark, review};
pub use format::{read_outline, render};
pub use labels::{
    BlockLabel, ContentLabel, FieldLabel, Issue, Labels, Level, RemoveLabel, RepeatLabel,
};
pub use model::{
    Cell, Fixed, Item, Kind, List, ListKind, Outline, Paragraph, Part, Result, Row, Table,
    TemplateError,
};
pub use remarks::{Remark, Remarks, Spot, Tracked, read_remarks};
pub use slides::{SlideText, read_slides};
pub use tags::Delimiters;
pub use template::{
    BlockKind, ContentBlock, Data, Manifest, RepeatSpec, SheetSpec, Template, Value,
};
pub use xlsx::casebook;
