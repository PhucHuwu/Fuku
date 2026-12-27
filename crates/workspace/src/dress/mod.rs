//! Lets a PDF follow a Word file of a company: its cover, its headers and footers, its fonts, headings, lists, tables and
//! so on.

mod fonts;
mod look;
mod tex;

use std::{
    collections::BTreeSet,
    hash::{DefaultHasher, Hash as _, Hasher as _},
    sync::{Arc, Mutex, PoisonError},
};

use fuku_latex::Sample;
use fuku_template::house::{self, Facts, House, Role, Shape};

use crate::{
    Files, Result,
    word::{self, Look},
};

/// An invented text that has everything. The file takes it in like a document, and what it looks like there is measured.
const PROBE: &str = include_str!("probe.md");
/// Looks that are kept, as every one takes a moment.
const KEPT: usize = 12;

/// The look of a file for a document.
pub(crate) struct Dress {
    pub sample: Arc<Sample>,
    /// Fonts of the file that this computer does not have.
    pub missing: BTreeSet<String>,
}

/// A Word file, and what it is filled with.
pub(crate) struct Model<'a> {
    pub data: &'a [u8],
    /// The same file, ready to take a document in.
    pub house: House,
    pub facts: &'a Facts,
    /// Whether tables are written into the look of the file. Fuku's own covers have none.
    pub fits: bool,
}

/// Those that were made last, the newest at the end.
#[derive(Default)]
pub(crate) struct Dresses(Mutex<Vec<(u64, Arc<Dress>)>>);

impl Dresses {
    /// `choices` are those that the house was opened with.
    pub fn get(
        &self,
        model: Model,
        choices: &impl std::fmt::Debug,
        files: &Files,
        look: &Look,
    ) -> Result<Arc<Dress>> {
        let mut hasher = DefaultHasher::new();
        model.data.hash(&mut hasher);
        format!("{choices:?} {:?} {look:?}", model.facts).hash(&mut hasher);
        let key = hasher.finish();
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(at) = kept.iter().position(|(known, _)| *known == key) {
            let found = kept.remove(at);
            let dress = Arc::clone(&found.1);
            kept.push(found);
            return Ok(dress);
        }
        let dress = Arc::new(model.dress(files, look)?);
        if kept.len() >= KEPT {
            kept.remove(0);
        }
        kept.push((key, Arc::clone(&dress)));
        Ok(dress)
    }
}

impl Model<'_> {
    fn dress(self, files: &Files, look: &Look) -> Result<Dress> {
        let Self {
            data,
            mut house,
            facts,
            fits,
        } = self;
        let failed = |error: fuku_template::TemplateError| error.to_string();
        let shape: Shape = house.shape();
        let shown = !house.needs().roles.contains(&Role::Title);
        let room = fits.then(|| house.room());
        let content = word::content(PROBE, files, look, room.as_ref(), usize::MAX, None)?;
        let probe = house.show(&content, facts).map_err(failed)?;
        let own = house::show(data).map_err(failed)?;
        let value = |role: Role| {
            let value = facts.values.get(&role).map(|value| value.trim());
            value.filter(|value| !value.is_empty())
        };
        let name = look::Name {
            title: value(Role::Title),
            author: value(Role::Author),
            shown,
        };
        let made = look::look(&probe, &own, &shape, &name)
            .ok_or("Không đọc được cách trình bày của file mẫu.")?;
        Ok(Dress {
            sample: Arc::new(made.sample),
            missing: made.missing,
        })
    }
}
