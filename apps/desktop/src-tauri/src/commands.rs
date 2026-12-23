//! What the user interface can ask for. Errors are messages for the user.

use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::Arc,
};

use base64::prelude::{BASE64_STANDARD, Engine as _};
use fuku_engine::{ChatGpt, Limit};
use fuku_workspace::{
    Comment, Conversation, Deleted, Diagram, Document, Found, Heading, Hit, Kind, Message,
    Outdated, Reading, Skill,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

use crate::{
    connection::{Connection, has_claude, key, save_key},
    desk::{Desk, Outcome, last_event, title},
    preferences::{self, Preferences, Taken},
};

type Answer<T = ()> = Result<T, String>;
type OnDesk<'a> = State<'a, Arc<Desk>>;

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
    desk.forget();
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
    desk.forget();
    Connection::ChatGpt.save(&desk.data)?;
    Ok(true)
}

#[tauri::command]
pub async fn sign_out(desk: OnDesk<'_>) -> Answer {
    desk.forget();
    let options = Connection::ChatGpt.options(&desk.data, &desk.engines)?;
    ChatGpt::sign_out(&options).await.map_err(text)
}

#[tauri::command]
pub fn cancel(desk: OnDesk) {
    desk.cancel();
}

const RECENT: &str = "recent.json";
const MOST_RECENT: usize = 20;

/// Folders the user has opened, newest first.
#[tauri::command]
pub fn recent_projects(desk: OnDesk) -> Vec<PathBuf> {
    let data = fs::read(desk.data.join(RECENT)).unwrap_or_default();
    let folders: Vec<PathBuf> = serde_json::from_slice(&data).unwrap_or_default();
    folders
        .into_iter()
        .filter(|folder| folder.is_dir())
        .collect()
}

#[tauri::command]
pub fn open_project(desk: OnDesk, folder: PathBuf) -> Answer {
    desk.project(folder.clone())?;
    let mut folders = recent_projects(desk.clone());
    folders.retain(|known| *known != folder);
    folders.insert(0, folder);
    folders.truncate(MOST_RECENT);
    save_recent(&desk.data, &folders)
}

/// Removes a folder from the list. The folder itself stays as it is.
#[tauri::command]
pub fn forget_project(desk: OnDesk, folder: PathBuf) -> Answer {
    let mut folders = recent_projects(desk.clone());
    folders.retain(|known| *known != folder);
    save_recent(&desk.data, &folders)
}

fn save_recent(data: &Path, folders: &[PathBuf]) -> Answer {
    let list = serde_json::to_vec(folders).map_err(text)?;
    fs::create_dir_all(data)
        .and_then(|()| fs::write(data.join(RECENT), list))
        .map_err(|error| format!("Không lưu được danh sách dự án: {error}"))
}

#[derive(Serialize)]
pub struct Overview {
    conversations: Vec<Heading>,
    documents: Vec<String>,
    /// The conversation the agent is answering in.
    answering: Option<String>,
}

#[tauri::command]
pub fn overview(desk: OnDesk, folder: PathBuf) -> Answer<Overview> {
    let project = desk.project(folder)?;
    Ok(Overview {
        conversations: project.conversations.list(),
        documents: project.documents.list(),
        answering: desk.answering().map(|record| record.id.clone()),
    })
}

#[derive(Serialize)]
pub struct ConversationView {
    conversation: Conversation,
    /// Number of the last event that is included.
    number: u64,
    running: bool,
}

#[tauri::command]
pub fn conversation(desk: OnDesk, folder: PathBuf, id: String) -> Answer<ConversationView> {
    if let Some(record) = desk.answering().filter(|record| record.id == id) {
        let (conversation, number) = record.snapshot();
        return Ok(ConversationView {
            conversation,
            number,
            running: true,
        });
    }
    let number = last_event();
    let conversation = desk.project(folder)?.conversations.load(&id)?;
    Ok(ConversationView {
        conversation,
        number,
        running: false,
    })
}

/// Returns the id in the trash.
#[tauri::command]
pub fn delete_conversation(desk: OnDesk, folder: PathBuf, id: String) -> Answer<String> {
    if desk.answering().is_some_and(|record| record.id == id) {
        return Err("AI đang trả lời ở cuộc trò chuyện này. Hãy dừng trước khi xóa.".into());
    }
    desk.forget();
    desk.project(folder)?.delete_conversation(&id)
}

#[tauri::command]
pub fn rename_conversation(desk: OnDesk, folder: PathBuf, id: String, name: String) -> Answer {
    if name.trim().is_empty() {
        return Err("Hãy nhập tên.".into());
    }
    let project = desk.project(folder)?;
    desk.change_conversation(&project, &id, |one| one.title = title(&name))
}

#[tauri::command]
pub fn pin_conversation(desk: OnDesk, folder: PathBuf, id: String, pinned: bool) -> Answer {
    let project = desk.project(folder)?;
    desk.change_conversation(&project, &id, |one| one.pinned = pinned)
}

/// Returns the id of a new conversation that goes on after the entry at `index`.
#[tauri::command]
pub fn fork_conversation(
    desk: OnDesk,
    folder: PathBuf,
    id: String,
    index: usize,
) -> Answer<String> {
    let project = desk.project(folder)?;
    let mut fork = desk.conversation(&project, &id)?.fork(index)?;
    project.conversations.save(&mut fork)?;
    Ok(fork.id)
}

#[tauri::command]
pub async fn export_conversation(
    desk: OnDesk<'_>,
    folder: PathBuf,
    id: String,
    file: PathBuf,
) -> Answer {
    let project = desk.project(folder)?;
    let conversation = desk.conversation(&project, &id)?;
    blocking(move || write(&file, &project.export_conversation(&conversation)?)).await
}

/// Makes a document from an answer. Returns its name.
#[tauri::command]
pub fn keep_answer(desk: OnDesk, folder: PathBuf, title: String, text: String) -> Answer<String> {
    let project = desk.project(folder)?;
    project.documents.keep(&title, &text, &project.files)
}

#[tauri::command]
pub async fn search_conversations(
    desk: OnDesk<'_>,
    folder: PathBuf,
    text: String,
) -> Answer<Vec<Hit>> {
    let project = desk.project(folder)?;
    blocking(move || Ok(project.conversations.search(&text))).await
}

#[tauri::command]
pub fn instructions(desk: OnDesk, folder: PathBuf) -> Answer<String> {
    Ok(desk.project(folder)?.instructions())
}

#[tauri::command]
pub fn save_instructions(desk: OnDesk, folder: PathBuf, text: String) -> Answer {
    desk.project(folder)?.save_instructions(&text)?;
    // The next message starts an agent that knows them.
    desk.forget();
    Ok(())
}

#[derive(Deserialize)]
pub struct Sent {
    text: String,
    files: Vec<String>,
    document: Option<String>,
    quote: Option<String>,
    skill: Option<String>,
    professional: bool,
}

/// Starts an answer, which arrives as `chat` events. Returns the id of the conversation.
#[tauri::command]
pub async fn send(
    app: AppHandle,
    desk: OnDesk<'_>,
    folder: String,
    conversation: Option<String>,
    rewind: Option<usize>,
    message: Sent,
) -> Answer<String> {
    let Sent {
        text,
        files,
        document,
        quote,
        skill,
        professional,
    } = message;
    if text.trim().is_empty() {
        return Err("Hãy nhập tin nhắn.".into());
    }
    let message = Message {
        text,
        files,
        document,
        quote,
        skill,
        professional,
    };
    desk.send(app, folder, conversation, rewind, message)
}

#[tauri::command]
pub async fn files(desk: OnDesk<'_>, folder: PathBuf) -> Answer<Vec<Found>> {
    let project = desk.project(folder)?;
    blocking(move || Ok(project.files.list())).await
}

#[tauri::command]
pub async fn read_file(desk: OnDesk<'_>, folder: PathBuf, path: String) -> Answer<Reading> {
    let project = desk.project(folder)?;
    blocking(move || project.files.read(&path).map(|reading| (*reading).clone())).await
}

/// Returns the path of the file in the project.
#[tauri::command]
pub async fn attach(desk: OnDesk<'_>, folder: PathBuf, file: PathBuf) -> Answer<String> {
    let project = desk.project(folder)?;
    blocking(move || project.files.attach(&file)).await
}

/// A picture as an address that the web view can show.
#[tauri::command]
pub async fn picture(desk: OnDesk<'_>, folder: PathBuf, path: String) -> Answer<String> {
    let project = desk.project(folder)?;
    blocking(move || {
        let (kind, data) = project.files.picture(&path)?;
        let kind = if kind == "jpg" { "jpeg" } else { kind };
        let data = BASE64_STANDARD.encode(data);
        Ok(format!("data:image/{kind};base64,{data}"))
    })
    .await
}

/// `data` is in Base64. Returns the path of the picture in the project.
#[tauri::command]
pub async fn paste_picture(
    desk: OnDesk<'_>,
    folder: PathBuf,
    name: String,
    data: String,
) -> Answer<String> {
    let project = desk.project(folder)?;
    blocking(move || {
        let data = BASE64_STANDARD.decode(data).map_err(text)?;
        project.files.paste(&name, &data)
    })
    .await
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Answer<T> + Send + 'static,
) -> Answer<T> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(text)?
}

#[tauri::command]
pub fn document(
    desk: OnDesk,
    folder: PathBuf,
    name: String,
    version: Option<u32>,
) -> Answer<Document> {
    desk.project(folder)?.documents.load(&name, version)
}

/// Either the PDF or what has to be corrected before there can be one.
#[derive(Default, Serialize)]
pub struct PreviewView {
    /// In Base64.
    pdf: Option<String>,
    sources: Vec<String>,
    problems: Vec<String>,
}

#[tauri::command]
pub async fn preview_document(
    desk: OnDesk<'_>,
    folder: PathBuf,
    name: String,
    version: Option<u32>,
) -> Answer<PreviewView> {
    let project = desk.project(folder)?;
    blocking(move || {
        let preview = project.documents.preview(&name, version, &project.files);
        Ok(match preview {
            Ok(preview) => PreviewView {
                pdf: Some(BASE64_STANDARD.encode(preview.pdf)),
                sources: preview.sources,
                problems: Vec::new(),
            },
            Err(problems) => PreviewView {
                problems: problems.iter().map(ToString::to_string).collect(),
                ..PreviewView::default()
            },
        })
    })
    .await
}

#[tauri::command]
pub fn restore_document(desk: OnDesk, folder: PathBuf, name: String, version: u32) -> Answer {
    let project = desk.project(folder)?;
    desk.take_documents()?;
    project.documents.restore(&name, version, &project.files)
}

/// Returns the id in the trash.
#[tauri::command]
pub fn delete_document(desk: OnDesk, folder: PathBuf, name: String) -> Answer<String> {
    let project = desk.project(folder)?;
    desk.take_documents()?;
    project.delete_document(&name)
}

#[tauri::command]
pub fn comments(desk: OnDesk, folder: PathBuf, name: String) -> Answer<Vec<Comment>> {
    Ok(desk.project(folder)?.documents.comments(&name))
}

#[tauri::command]
pub fn save_comments(
    desk: OnDesk,
    folder: PathBuf,
    name: String,
    comments: Vec<Comment>,
) -> Answer {
    desk.project(folder)?
        .documents
        .save_comments(&name, &comments)
}

/// Documents with sources that have changed since, and how many.
#[tauri::command]
pub async fn outdated(desk: OnDesk<'_>, folder: PathBuf) -> Answer<Vec<(String, usize)>> {
    let project = desk.project(folder)?;
    blocking(move || Ok(project.outdated())).await
}

#[tauri::command]
pub async fn outdated_sources(
    desk: OnDesk<'_>,
    folder: PathBuf,
    name: String,
) -> Answer<Vec<Outdated>> {
    let project = desk.project(folder)?;
    blocking(move || project.documents.outdated(&name, &project.files)).await
}

#[tauri::command]
pub async fn confirm_sources(desk: OnDesk<'_>, folder: PathBuf, name: String) -> Answer {
    let project = desk.project(folder)?;
    desk.idle()?;
    blocking(move || project.documents.confirm_sources(&name, &project.files)).await
}

#[tauri::command]
pub async fn follow_sources(desk: OnDesk<'_>, folder: PathBuf, name: String) -> Answer<usize> {
    let project = desk.project(folder)?;
    desk.take_documents()?;
    blocking(move || project.documents.follow_sources(&name, &project.files)).await
}

#[tauri::command]
pub fn trash(desk: OnDesk, folder: PathBuf) -> Answer<Vec<Deleted>> {
    Ok(desk.project(folder)?.trash.list())
}

/// Returns the name of the document or the id of the conversation.
#[tauri::command]
pub fn bring_back(desk: OnDesk, folder: PathBuf, id: String) -> Answer<(Kind, String)> {
    desk.project(folder)?.bring_back(&id)
}

#[tauri::command]
pub fn delete_for_good(desk: OnDesk, folder: PathBuf, id: String) -> Answer {
    desk.project(folder)?.trash.delete(&id)
}

#[tauri::command]
pub fn empty_trash(desk: OnDesk, folder: PathBuf) -> Answer {
    desk.project(folder)?.trash.empty()
}

/// Saves what the user has written. `version` is the one they started from.
#[tauri::command]
pub fn save_document(
    desk: OnDesk,
    folder: PathBuf,
    name: String,
    version: u32,
    text: String,
) -> Answer {
    let project = desk.project(folder)?;
    desk.take_documents()?;
    project
        .documents
        .rewrite(&name, version, &text, &project.files)
}

#[tauri::command]
pub fn rename_document(desk: OnDesk, folder: PathBuf, name: String, new: String) -> Answer {
    let project = desk.project(folder)?;
    desk.take_documents()?;
    project.documents.rename(&name, &new)
}

/// Returns the name of the copy.
#[tauri::command]
pub fn duplicate_document(desk: OnDesk, folder: PathBuf, name: String) -> Answer<String> {
    let project = desk.project(folder)?;
    desk.take_documents()?;
    project.documents.duplicate(&name, &project.files)
}

/// The same checks that the agent uses, without the agent.
#[tauri::command]
pub async fn check_document(desk: OnDesk<'_>, folder: PathBuf, name: String) -> Answer<String> {
    let project = desk.project(folder)?;
    blocking(move || project.check(&name)).await
}

#[tauri::command]
pub async fn trace_coverage(
    desk: OnDesk<'_>,
    folder: PathBuf,
    requirements: String,
    tests: String,
) -> Answer<String> {
    let project = desk.project(folder)?;
    blocking(move || project.trace(&requirements, &tests)).await
}

#[tauri::command]
pub async fn export_document(
    desk: OnDesk<'_>,
    folder: PathBuf,
    name: String,
    version: Option<u32>,
    sources: bool,
    file: PathBuf,
) -> Answer {
    let project = desk.project(folder)?;
    blocking(move || {
        let (documents, files) = (&project.documents, &project.files);
        let data = if sources {
            documents.export(&name, version, files)?
        } else {
            documents.export_without_sources(&name, version, files)?
        };
        write(&file, &data)
    })
    .await
}

/// Saves all documents in one zip file. Returns what is wrong with those that are left out.
#[tauri::command]
pub async fn export_all(desk: OnDesk<'_>, folder: PathBuf, file: PathBuf) -> Answer<Vec<String>> {
    let project = desk.project(folder)?;
    blocking(move || {
        let (data, problems) = project.export_all()?;
        write(&file, &data)?;
        Ok(problems)
    })
    .await
}

/// Saves a document in LaTeX as a zip file for other LaTeX programs.
#[tauri::command]
pub async fn export_latex(
    desk: OnDesk<'_>,
    folder: PathBuf,
    name: String,
    version: Option<u32>,
    file: PathBuf,
) -> Answer {
    let project = desk.project(folder)?;
    blocking(move || {
        let data = project
            .documents
            .export_latex(&name, version, &project.files)?;
        write(&file, &data)
    })
    .await
}

fn write(file: &Path, data: &[u8]) -> Answer {
    fs::write(file, data).map_err(|error| match error.kind() {
        // Word and Excel lock the file they show.
        ErrorKind::PermissionDenied | ErrorKind::ResourceBusy => LOCKED.into(),
        _ if error.raw_os_error() == Some(32) && cfg!(windows) => LOCKED.into(),
        _ => format!("Không lưu được: {error}"),
    })
}

#[derive(Serialize)]
pub struct Drawing {
    svg: String,
    /// The diagram in words.
    description: String,
}

#[tauri::command]
pub async fn draw_diagram(kind: String, text: String) -> Answer<Drawing> {
    blocking(move || {
        let diagram = Diagram::parse(&kind, &text)?;
        Ok(Drawing {
            svg: diagram.draw().svg,
            description: diagram.describe(),
        })
    })
    .await
}

#[tauri::command]
pub async fn save_diagram(kind: String, text: String, file: PathBuf) -> Answer {
    blocking(move || write(&file, &Diagram::parse(&kind, &text)?.draw().png(3.0)?)).await
}

#[tauri::command]
pub fn skills(desk: OnDesk) -> Vec<Skill> {
    desk.skills.list()
}

/// Adds the skills of a folder or a zip file. Returns their titles.
#[tauri::command]
pub async fn install_skills(desk: OnDesk<'_>, from: PathBuf) -> Answer<Vec<String>> {
    let skills = Arc::clone(&desk.skills);
    blocking(move || skills.install(&from)).await
}

#[tauri::command]
pub fn delete_skill(desk: OnDesk, id: String) -> Answer {
    desk.skills.delete(&id)
}

/// Saves a skill as a zip file for a colleague.
#[tauri::command]
pub async fn export_skill(desk: OnDesk<'_>, id: String, file: PathBuf) -> Answer {
    let skills = Arc::clone(&desk.skills);
    blocking(move || write(&file, &skills.export(&id)?)).await
}

#[tauri::command]
pub fn preferences(desk: OnDesk) -> Preferences {
    Preferences::load(&desk.data)
}

#[tauri::command]
pub fn save_preferences(desk: OnDesk, preferences: Preferences) -> Answer {
    preferences.save(&desk.data)?;
    // The next message starts an agent that knows them.
    desk.forget();
    Ok(())
}

#[derive(Serialize)]
pub struct UsageView {
    answers: Vec<Taken>,
    limits: Vec<Limit>,
}

#[tauri::command]
pub fn usage(desk: OnDesk) -> UsageView {
    let connection = Connection::load(&desk.data);
    let claude = matches!(connection, Ok(Some(Connection::Claude { .. })));
    UsageView {
        answers: preferences::taken(&desk.data),
        limits: if claude { desk.limits() } else { Vec::new() },
    }
}

const LOCKED: &str = "Không ghi được file. Nếu file đang mở trong chương trình khác, hãy đóng lại hoặc lưu với tên khác.";

/// Opens an exported document in Word, Excel or a PDF reader.
#[tauri::command]
pub fn open_file(app: AppHandle, file: PathBuf) -> Answer {
    // Nothing else may be started from the user interface.
    let allowed = file
        .extension()
        .is_some_and(|end| end == "docx" || end == "xlsx" || end == "pdf");
    if !allowed || !file.is_file() {
        return Err("Không tìm thấy file.".into());
    }
    app.opener()
        .open_path(file.to_string_lossy(), None::<&str>)
        .map_err(|error| format!("Không mở được file: {error}"))
}
