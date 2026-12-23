//! Writes documents from the user's own sources.
//!
//! The agent reads numbered passages and has to name the ones it used. Code checks that they exist, keeps the ids of
//! requirements stable, and fills the template. Every step is saved, so work can stop and go on at any point.

mod author;
mod content;
mod export;
mod pack;
mod project;
mod prompt;
mod source;
mod store;

pub use author::{AuthorError, Event, Job, run};
pub use content::blocks;
pub use export::export;
pub use pack::{FieldView, Pack, SectionView, Shape, srs};
pub use project::{Entry, Group, Outline, Planned, Project, Question, Section, Text};
pub use source::{Passage, Source, SourceError, read_source};
pub use store::{Store, StoreError, Summary};
