//! A conversation in the terminal, with the same agent as in the app.

use std::{
    fs,
    io::{Write as _, stdout},
    path::{Path, PathBuf},
    sync::Arc,
    time::Instant,
};

use fuku_engine::{News, Options};
use fuku_extensions::{Extensions, Vault};
use fuku_workspace::{
    Access, Chat, Entry, Event, Latex, Message, Portion, Project, Services, Skills, State, User,
};

use crate::Outcome;

/// Only what needs no key can be tried here.
struct Empty;

impl Vault for Empty {
    fn load(&self) -> Result<Option<String>, String> {
        Ok(None)
    }

    fn save(&self, _: &str) -> Result<(), String> {
        Ok(())
    }

    fn clear(&self) -> Result<(), String> {
        Ok(())
    }
}

/// Things from the marketplace, for this conversation only.
async fn borrow(with: &[String], skills: Arc<Skills>) -> Outcome<(Services, Arc<Skills>)> {
    let place = tempfile::tempdir()?;
    let extensions = Extensions::new(place.path(), skills);
    let vaults = |_: &str| Arc::new(Empty) as Arc<dyn Vault>;
    for key in with {
        extensions.add(key, None).await?;
        if let Some(id) = key.strip_prefix("service/") {
            extensions.connect(id, None, &vaults).await?;
        }
    }
    let tell = |what: &str, _reads: bool, ok: bool| {
        println!(
            "\n  service {what}{}",
            if ok { "" } else { " (không được)" }
        );
    };
    let services = extensions.services("", &vaults, tell).await;
    for missing in &services.missing {
        println!("Không kết nối được {missing}");
    }
    Ok((services, extensions.skills(None)))
}

#[expect(clippy::too_many_arguments, reason = "one for each option")]
pub async fn run(
    options: Options,
    folder: &Path,
    skills: PathBuf,
    latex: Latex,
    professional: bool,
    access: Access,
    with: &[String],
    messages: Vec<String>,
    output: &Path,
) -> Outcome {
    let project = Project::open(folder, Some(Arc::new(latex)))?;
    let (services, skills) = borrow(with, Arc::new(Skills::new(skills))).await?;
    let start = Instant::now();
    let report = move |event| {
        let Event::Entry { entry } = event else {
            return;
        };
        let line = match entry {
            Entry::Tool { action, target, ok } => {
                let mark = if ok { "" } else { " (không được)" };
                format!("{action} {target}{mark}")
            }
            Entry::Question { questions } => {
                let asked = questions.iter().map(|question| {
                    format!("? {} ({})", question.question, question.options.join(" / "))
                });
                asked.collect::<Vec<_>>().join("\n          ")
            }
            Entry::Plan { steps } => {
                let steps = steps.iter().map(|step| {
                    let mark = match step.state {
                        State::Todo => ' ',
                        State::Doing => '>',
                        State::Done => 'x',
                    };
                    format!("[{mark}] {}", step.text)
                });
                steps.collect::<Vec<_>>().join("\n          ")
            }
            Entry::Proposal {
                document, version, ..
            } => format!("proposal: {document} {version}"),
            Entry::Approval { tool, input, .. } => format!("waits: {tool} {input}"),
            _ => return,
        };
        println!("\n  [{:>4}s] {line}", start.elapsed().as_secs());
    };
    let mut chat = Chat::open(
        options,
        Arc::clone(&project),
        skills,
        services,
        &[],
        &User::default(),
        report,
    )
    .await?;
    for text in messages {
        println!("\n> {text}\n");
        project.documents.next_turn();
        let message = Message {
            text,
            professional,
            access,
            ..Message::default()
        };
        let said = |news: News| {
            if let News::Text(text) = news {
                print!("{text}");
                let _ = stdout().flush();
            }
        };
        chat.send(&message, said).await?;
        println!();
    }
    let used = chat.usage().clone();
    println!(
        "\nTokens: {} read ({} cached, {} calls), {} written, {} s.",
        used.input,
        used.cached,
        used.calls,
        used.output,
        start.elapsed().as_secs()
    );
    if let Some(context) = used.context {
        let memory = chat.mind().view(context);
        println!("In mind: {} of {:?}", context.used, context.size);
        for Portion {
            part,
            tokens,
            names,
        } in memory.parts
        {
            println!("  {part:?}: {tokens} {names:?}");
        }
    }
    for limit in used.limits {
        println!(
            "{:.0}% of the plan used ({:?}).",
            limit.used * 100.0,
            limit.period
        );
    }
    chat.close().await;
    write(&project, true, output)
}

/// Writes the documents of a project as files, without any AI.
pub fn export(folder: &Path, latex: Latex, sources: bool, output: &Path) -> Outcome {
    let project = Project::open(folder, Some(Arc::new(latex)))?;
    write(&project, sources, output)
}

fn write(project: &Project, sources: bool, output: &Path) -> Outcome {
    fs::create_dir_all(output)?;
    for name in project.documents.list() {
        let file = output.join(&name);
        let data = project.export(&name, None, sources)?;
        fs::write(&file, data)?;
        println!("Đã tạo {}", file.display());
    }
    Ok(())
}
