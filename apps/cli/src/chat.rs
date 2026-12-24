//! A conversation in the terminal, with the same agent as in the app.

use std::{
    fs,
    io::{Write as _, stdout},
    path::{Path, PathBuf},
    sync::Arc,
    time::Instant,
};

use fuku_engine::{News, Options};
use fuku_workspace::{Chat, Entry, Event, Latex, Message, Portion, Project, Skills, State, User};

use crate::Outcome;

pub async fn run(
    options: Options,
    folder: &Path,
    skills: PathBuf,
    latex: Latex,
    professional: bool,
    messages: Vec<String>,
    output: &Path,
) -> Outcome {
    let project = Project::open(folder, Some(Arc::new(latex)))?;
    let skills = Arc::new(Skills::new(skills));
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
            _ => return,
        };
        println!("\n  [{:>4}s] {line}", start.elapsed().as_secs());
    };
    let mut chat = Chat::open(
        options,
        Arc::clone(&project),
        skills,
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
        let (documents, files) = (&project.documents, &project.files);
        let data = if sources {
            documents.export(&name, None, files)?
        } else {
            documents.export_without_sources(&name, None, files)?
        };
        fs::write(&file, data)?;
        println!("Đã tạo {}", file.display());
    }
    Ok(())
}
