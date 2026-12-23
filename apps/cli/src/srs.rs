//! Goes through all steps of an SRS at once, to try prompts and models.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use fuku_documents::{Event, Job, Project, Store, export, read_source, run, srs};
use fuku_engine::Options;

use crate::{Outcome, output, read, runtime};

pub fn write(options: Options, files: &[PathBuf], name: &str, target: &Path) -> Outcome {
    let mut project = Project {
        name: name.into(),
        ..Project::default()
    };
    for file in files {
        let id = project.next_id("TL");
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        let source =
            read_source(&id, &name, &read(file)?).map_err(|error| format!("{name}: {error}"))?;
        println!("{id}: {name}, {} đoạn", source.passages.len());
        project.sources.push(source);
    }
    let folder = output::new_folder(target, name)?;
    let store = Arc::new(Store::new(folder.join("project")));
    let project = store.create(project)?;
    println!("Đang gửi nội dung các tài liệu cho {}…", options.engine);
    let runtime = runtime()?;
    for job in [Job::Questions, Job::Outline, Job::Write] {
        // Without open questions the first step has made the outline already.
        if job == Job::Outline && store.load(&project.id)?.outline.is_some() {
            continue;
        }
        runtime.block_on(run(
            options.clone(),
            Arc::clone(&store),
            &project.id,
            srs(),
            job,
            show,
        ))?;
    }
    let project = store.load(&project.id)?;
    for question in project.questions.iter().flatten() {
        println!(
            "Câu hỏi: {} [{}]\n  {}",
            question.text,
            question.options.join(" / "),
            question.why
        );
    }
    let file = folder.join("SRS.docx");
    output::create(&file, &export(&project, srs())?)?;
    println!("Đã tạo {}", file.display());
    Ok(())
}

fn show(event: Event) {
    match event {
        Event::Reading { name, page, pages } => println!("  Đọc {name}, trang {page}/{pages}"),
        Event::Asked { count } => println!("  Có {count} câu hỏi"),
        Event::Outlined { count } => println!("  Có {count} use case"),
        Event::Writing {
            title, done, total, ..
        } => println!("  [{}/{total}] Viết {title}", done + 1),
        Event::Saved { .. } => {}
    }
}
