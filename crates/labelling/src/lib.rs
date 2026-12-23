//! Lets an agent label a sample document. The agent reads the sample as text, saves labels, and gets the
//! problems found by the self-check back until the template works.

mod feedback;
mod outline;
mod prompt;
mod session;

pub use outline::pages;
pub use session::{Labelled, LabellingError, MAX_ATTEMPTS, Progress, label};
