//! What the user interface can ask for. Errors are messages for the user.

use std::{collections::BTreeMap, fs, io::ErrorKind, path::PathBuf, sync::Arc};

use fuku_documents::{
    Entry, Event, FieldView, Job, Outline, Project, Shape, StoreError, Summary, export,
    read_source, run, srs,
};
use fuku_engine::ChatGpt;
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_opener::OpenerExt;

use crate::{
    connection::{Connection, has_claude, key, save_key},
    desk::{Desk, Outcome},
};

type Answer<T = ()> = Result<T, String>;
type OnDesk<'a> = State<'a, Desk>;

/// Larger files are almost certainly not notes or requirements.
const LARGEST_SOURCE: u64 = 50 * 1024 * 1024;

fn text(error: impl ToString) -> String {
    error.to_string()
}

#[derive(Serialize)]
pub struct ConnectionView {
    connection: Option<Connection>,
    has_key: bool,
    has_claude: bool,
}

#[tauri::command]
pub fn connection(desk: OnDesk) -> Answer<ConnectionView> {
    let connection = Connection::load(&desk.data)?;
    let has_key = match &connection {
        Some(Connection::Server { url, .. }) => key(url)?.is_some(),
        _ => false,
    };
    Ok(ConnectionView {
        connection,
        has_key,
        has_claude: has_claude(&desk.engines),
    })
}

/// `key` is only given when the user typed a new one.
#[tauri::command]
pub fn save_connection(desk: OnDesk, connection: Connection, key: Option<String>) -> Answer {
    connection.check()?;
    if let (Connection::Server { url, .. }, Some(key)) = (&connection, key) {
        save_key(url, key.trim())?;
    }
    connection.save(&desk.data)
}

/// Returns false when the user cancelled.
#[tauri::command]
pub async fn check_connection(desk: OnDesk<'_>) -> Answer<bool> {
    let options = desk.options()?;
    let check = async { fuku_engine::check_connection(options).await.map_err(text) };
    Ok(desk.run(None, check).await? != Outcome::Cancelled)
}

/// Opens the sign-in page of ChatGPT and waits. Returns false when the user cancelled.
#[tauri::command]
pub async fn sign_in(app: AppHandle, desk: OnDesk<'_>) -> Answer<bool> {
    let options = Connection::ChatGpt.options(&desk.data, &desk.engines)?;
    let work = async move {
        let sign_in = ChatGpt::start(&options).await.map_err(text)?;
        app.opener()
            .open_url(&sign_in.url, None::<&str>)
            .map_err(|error| format!("Không mở được trình duyệt: {error}"))?;
        sign_in.finish().await.map_err(text)
    };
    if desk.run(None, work).await? == Outcome::Cancelled {
        return Ok(false);
    }
    Connection::ChatGpt.save(&desk.data)?;
    Ok(true)
}

#[tauri::command]
pub async fn sign_out(desk: OnDesk<'_>) -> Answer {
    let options = Connection::ChatGpt.options(&desk.data, &desk.engines)?;
    ChatGpt::sign_out(&options).await.map_err(text)
}

#[tauri::command]
pub fn cancel(desk: OnDesk) {
    desk.cancel();
}

/// What the user fills in about a document.
#[tauri::command]
pub fn document_info() -> Vec<FieldView> {
    srs().info()
}

#[tauri::command]
pub fn projects(desk: OnDesk) -> Answer<Vec<Summary>> {
    desk.store
        .list(|project| project.targets(srs()).len())
        .map_err(text)
}

#[tauri::command]
pub fn create_project(
    desk: OnDesk,
    name: String,
    info: BTreeMap<String, String>,
) -> Answer<String> {
    let project = Project {
        name: named(&name)?,
        pack: srs().spec.id.clone(),
        info,
        ..Project::default()
    };
    Ok(desk.store.create(project).map_err(text)?.id)
}

fn named(name: &str) -> Answer<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Hãy nhập tên dự án.".into());
    }
    Ok(name.into())
}

#[tauri::command]
pub fn delete_project(desk: OnDesk, id: String) -> Answer {
    if desk.running_project().as_ref() == Some(&id) {
        return Err("AI đang viết tài liệu này. Hãy dừng trước khi xóa.".into());
    }
    desk.store.delete(&id).map_err(text)
}

#[derive(Serialize)]
pub struct ProjectView {
    project: Project,
    /// Everything that can be cited, the answers included.
    sources: Vec<fuku_documents::Source>,
    sections: Vec<SectionRow>,
}

#[derive(Serialize)]
pub struct SectionRow {
    id: String,
    title: String,
    /// Heading of the group it belongs to, for items of the outline.
    group: Option<String>,
    shape: Shape,
}

#[tauri::command]
pub fn project(desk: OnDesk, id: String) -> Answer<ProjectView> {
    let project = desk.store.load(&id).map_err(text)?;
    let groups: BTreeMap<&str, &str> = project
        .outline
        .iter()
        .flat_map(|outline| &outline.groups)
        .flat_map(|group| {
            group
                .items
                .iter()
                .map(|item| (item.id.as_str(), group.title.as_str()))
        })
        .collect();
    let sections = project
        .targets(srs())
        .into_iter()
        .map(|target| SectionRow {
            group: groups
                .get(target.id.as_str())
                .map(|title| title.to_string()),
            id: target.id,
            title: target.title,
            shape: target.shape,
        })
        .collect();
    Ok(ProjectView {
        sources: project.all_sources(),
        sections,
        project,
    })
}

#[tauri::command]
pub fn save_info(desk: OnDesk, id: String, name: String, info: BTreeMap<String, String>) -> Answer {
    let name = named(&name)?;
    let change = |project: &mut Project| {
        (project.name, project.info) = (name, info);
        Ok(())
    };
    desk.store.update(&id, change).map_err(text)
}

/// Returns a message for every file that could not be read.
#[tauri::command]
pub async fn add_sources(desk: OnDesk<'_>, id: String, files: Vec<PathBuf>) -> Answer<Vec<String>> {
    let store = Arc::clone(&desk.store);
    let work = move || {
        let mut problems = Vec::new();
        for file in files {
            let name = file
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            let read = || {
                let size = fs::metadata(&file).map_err(text)?.len();
                if size > LARGEST_SOURCE {
                    return Err("File lớn hơn 50 MB.".to_string());
                }
                // Reading can take a while, so the project is not locked meanwhile.
                read_source("TL", &name, &fs::read(&file).map_err(text)?).map_err(text)
            };
            match read() {
                Ok(mut source) => store
                    .update(&id, |project| {
                        if project.sources.iter().any(|known| {
                            known.name == source.name && texts(known).eq(texts(&source))
                        }) {
                            return Err(format!("{name}: tài liệu này đã có."));
                        }
                        source.rename(&project.next_id("TL"));
                        project.sources.push(source);
                        Ok(())
                    })
                    .or_else(|error| match error {
                        StoreError::Refused(message) => {
                            problems.push(message);
                            Ok(())
                        }
                        error => Err(text(error)),
                    })?,
                Err(problem) => problems.push(format!("{name}: {problem}")),
            }
        }
        Ok(problems)
    };
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(text)?
}

fn texts(source: &fuku_documents::Source) -> impl Iterator<Item = &String> {
    source.passages.iter().map(|passage| &passage.text)
}

#[tauri::command]
pub fn remove_source(desk: OnDesk, id: String, source: String) -> Answer {
    let change = |project: &mut Project| {
        let uses = project.uses_of(srs(), &source);
        if !uses.is_empty() {
            return Err(format!(
                "Chưa xóa được vì tài liệu này đang là nguồn của: {}.",
                uses.join(", ")
            ));
        }
        project.sources.retain(|known| known.id != source);
        Ok(())
    };
    desk.store.update(&id, change).map_err(text)
}

/// Question id → answer.
#[tauri::command]
pub fn save_answers(desk: OnDesk, id: String, answers: BTreeMap<String, String>) -> Answer {
    let change = |project: &mut Project| {
        for question in project.questions.iter_mut().flatten() {
            if let Some(answer) = answers.get(&question.id) {
                question.answer = answer.trim().into();
            }
        }
        Ok(())
    };
    desk.store.update(&id, change).map_err(text)
}

#[tauri::command]
pub fn save_outline(desk: OnDesk, id: String, outline: Outline) -> Answer {
    let prefix = srs().unit_prefix();
    desk.store
        .update(&id, |project| project.set_outline(outline, prefix))
        .map_err(text)
}

#[tauri::command]
pub fn save_section(
    desk: OnDesk,
    id: String,
    section: String,
    content: Entry,
    assumptions: Vec<String>,
) -> Answer {
    let change = |project: &mut Project| {
        let target = project
            .target(srs(), &section)
            .ok_or("Mục này không còn trong tài liệu.")?;
        let sources = project
            .sections
            .get(&section)
            .map(|section| section.sources.clone());
        project.save_section(
            &target,
            content,
            sources.unwrap_or_default(),
            assumptions,
            false,
        )
    };
    desk.store.update(&id, change).map_err(text)
}

#[tauri::command]
pub fn approve_section(desk: OnDesk, id: String, section: String, approved: bool) -> Answer {
    let change = |project: &mut Project| {
        let section = project
            .sections
            .get_mut(&section)
            .ok_or("Mục này chưa được viết.")?;
        section.approved = approved;
        Ok(())
    };
    desk.store.update(&id, change).map_err(text)
}

#[derive(Clone, Serialize)]
struct Progress {
    project: String,
    event: Event,
}

/// Has the agent do one step. Progress is sent as `progress` events. Returns false when the user cancelled.
#[tauri::command]
pub async fn start_job(app: AppHandle, desk: OnDesk<'_>, id: String, job: Job) -> Answer<bool> {
    let options = desk.options()?;
    let store = Arc::clone(&desk.store);
    let project = id.clone();
    let report = move |event| {
        let progress = Progress {
            project: id.clone(),
            event,
        };
        let _ = app.emit("progress", progress);
    };
    let key = project.clone();
    let work = async move {
        run(options, store, &project, srs(), job, report)
            .await
            .map_err(text)
    };
    Ok(desk.run(Some(key), work).await? != Outcome::Cancelled)
}

/// Id of the project the agent is working on.
#[tauri::command]
pub fn running_job(desk: OnDesk) -> Option<String> {
    desk.running_project()
}

#[tauri::command]
pub async fn export_project(desk: OnDesk<'_>, id: String, file: PathBuf) -> Answer {
    let project = desk.store.load(&id).map_err(text)?;
    let data = export(&project, srs()).map_err(text)?;
    fs::write(&file, data).map_err(|error| match error.kind() {
        // Word locks the document it shows.
        ErrorKind::PermissionDenied | ErrorKind::ResourceBusy => {
            "Không ghi được file. Nếu file đang mở trong Word, hãy đóng lại hoặc lưu với tên khác."
                .into()
        }
        _ if error.raw_os_error() == Some(32) && cfg!(windows) => {
            "File đang mở trong Word. Hãy đóng lại hoặc lưu với tên khác.".into()
        }
        _ => format!("Không lưu được: {error}"),
    })
}

/// Opens an exported document in Word.
#[tauri::command]
pub fn open_file(app: AppHandle, file: PathBuf) -> Answer {
    // Nothing else may be started from the user interface.
    if file.extension().is_none_or(|extension| extension != "docx") || !file.is_file() {
        return Err("Không tìm thấy file.".into());
    }
    app.opener()
        .open_path(file.to_string_lossy(), None::<&str>)
        .map_err(|error| format!("Không mở được file: {error}"))
}
