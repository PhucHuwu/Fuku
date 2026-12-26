use std::{
    fmt,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use fuku_engine::{EngineError, Options, Session, Tool};
use fuku_template::{CheckResult, Labels, TemplateError, check_labels, read_outline};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::{
    feedback::feedback,
    outline::{LINE_BREAK, pages},
    prompt,
};

/// How often the agent may save labels. Enough to correct mistakes, but it cannot go on forever at the user's expense.
pub const MAX_ATTEMPTS: usize = 10;
/// How often the agent is sent back when it stops without labels that work.
const REMINDERS: usize = 2;

/// Labels and what the self-check says about them.
pub struct Labelled {
    /// The last labels that work, otherwise the last ones saved.
    pub labels: Labels,
    pub result: CheckResult,
    pub attempts: usize,
}

/// What is going on, to be shown to the user.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    Reading {
        page: usize,
        pages: usize,
    },
    Checked {
        attempt: usize,
        errors: usize,
        warnings: usize,
    },
}

/// A failure whose message can be shown to the user as is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LabellingError {
    Sample(TemplateError),
    Engine(EngineError),
    NothingSaved,
}

impl fmt::Display for LabellingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Sample(error) => error.fmt(f),
            Self::Engine(error) => error.fmt(f),
            Self::NothingSaved => {
                f.write_str("AI đã dừng mà chưa gán nhãn. Hãy thử lại hoặc chọn model khác.")
            }
        }
    }
}

impl std::error::Error for LabellingError {}

#[derive(Deserialize, JsonSchema)]
struct ReadSample {
    #[schemars(description = "The page of text to read, from 1")]
    page: usize,
}

#[derive(Default)]
struct State {
    attempts: usize,
    best: Option<Labelled>,
    problems: Option<String>,
}

/// Has an agent label a sample. When labels could be saved but do not work, `result` holds the errors.
pub async fn label(
    options: Options,
    file_name: &str,
    sample: Vec<u8>,
    progress: impl Fn(Progress) + Send + Sync + 'static,
) -> Result<Labelled, LabellingError> {
    let outline = read_outline(&sample).map_err(LabellingError::Sample)?;
    let pages = pages(&outline);
    let request = prompt::first(file_name, pages.len());
    let state = Arc::new(Mutex::new(State::default()));
    let tools = tools(pages, sample, Arc::clone(&state), Arc::new(progress));
    let outcome = converse(options, tools, &request, &state).await;
    let mut state = lock(&state);
    let attempts = state.attempts;
    let best = state.best.take();
    match (best, outcome) {
        // Work that passed is worth keeping even when the engine failed afterwards.
        (Some(best), Err(_)) if best.result.success.is_some() => Ok(Labelled { attempts, ..best }),
        (_, Err(error)) => Err(LabellingError::Engine(error)),
        (Some(best), Ok(())) => Ok(Labelled { attempts, ..best }),
        (None, Ok(())) => Err(LabellingError::NothingSaved),
    }
}

async fn converse(
    options: Options,
    tools: Vec<Tool>,
    request: &str,
    state: &Mutex<State>,
) -> Result<(), EngineError> {
    let mut session = Session::open(options, tools).await?;
    session.ask(request).await?;
    for _ in 0..REMINDERS {
        let reminder = {
            let state = lock(state);
            let done = |best: &Labelled| best.result.success.is_some();
            if state.best.as_ref().is_some_and(done) || state.attempts >= MAX_ATTEMPTS {
                break;
            }
            prompt::again(state.problems.as_deref())
        };
        session.ask(&reminder).await?;
    }
    session.close().await;
    Ok(())
}

fn tools(
    pages: Vec<String>,
    sample: Vec<u8>,
    state: Arc<Mutex<State>>,
    progress: Arc<dyn Fn(Progress) + Send + Sync>,
) -> Vec<Tool> {
    let report = Arc::clone(&progress);
    let read = Tool::new(
        "read_sample",
        "Read a page of text of the sample, with the ID of each paragraph, row and cell",
        move |ReadSample { page }| {
            let count = pages.len();
            let index = page.checked_sub(1).filter(|&index| index < count);
            let index = index.ok_or(format!("The sample has the pages 1 to {count}."))?;
            report(Progress::Reading { page, pages: count });
            Ok(format!("Trang {page}/{count}\n{}", pages[index]))
        },
    );
    let save = Tool::new(
        "save_labels",
        "Save all labels of the sample and check them. Returns errors, warnings and the text that stays as it is",
        move |mut labels: Labels| {
            for block in &mut labels.blocks {
                block.text = block.text.replace(LINE_BREAK, "\n");
            }
            let attempt = {
                let mut state = lock(&state);
                if state.attempts >= MAX_ATTEMPTS {
                    return Err("No more attempts to save are left. Stop here.".into());
                }
                state.attempts += 1;
                state.attempts
            };
            let result = check_labels(&sample, &labels).map_err(|error| error.to_string())?;
            let errors = result.errors().count();
            progress(Progress::Checked {
                attempt,
                errors,
                warnings: result.issues.len() - errors,
            });
            let answer = feedback(&result);
            let mut state = lock(&state);
            let works = |labelled: &Labelled| labelled.result.success.is_some();
            state.problems = answer.as_ref().err().cloned();
            if result.success.is_some() || !state.best.as_ref().is_some_and(works) {
                state.best = Some(Labelled {
                    labels,
                    result,
                    attempts: attempt,
                });
            }
            answer
        },
    );
    vec![read, save]
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}
