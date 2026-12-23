//! A conversation in the terminal, with the same agent as in the app.

use std::{
    fs,
    io::{Write as _, stdout},
    path::{Path, PathBuf},
    sync::Arc,
    time::Instant,
};

use fuku_engine::Options;
use fuku_workspace::{Chat, Entry, Event, Latex, Message, Project, Skills};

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
        if let Event::Entry {
            entry: Entry::Tool { action, target, ok },
        } = event
        {
            let mark = if ok { "" } else { " (không được)" };
            println!(
                "\n  [{:>4}s] {action} {target}{mark}",
                start.elapsed().as_secs()
            );
        }
    };
    let mut chat = Chat::open(options, Arc::clone(&project), skills, &[], report).await?;
    for text in messages {
        println!("\n> {text}\n");
        project.documents.next_turn();
        let message = Message {
            text,
            professional,
            ..Message::default()
        };
        let said = |text: &str| {
            print!("{text}");
            let _ = stdout().flush();
        };
        chat.send(&message, said).await?;
        println!();
    }
    chat.close().await;
    fs::create_dir_all(output)?;
    for name in project.documents.list() {
        let file = output.join(&name);
        fs::write(
            &file,
            project.documents.export(&name, None, &project.files)?,
        )?;
        println!("Đã tạo {}", file.display());
    }
    Ok(())
}
