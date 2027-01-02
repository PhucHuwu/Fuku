//! What the user interface can ask for. Errors are messages for the user.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use base64::prelude::{BASE64_STANDARD, Engine as _};
use fuku_engine::{ChatGpt, ClaudeState, Limit, LocalServer, Model, ModelLimits, local_servers};
use fuku_extensions::{Added, Client, Item, ServiceError};
use fuku_workspace::{
    About, Access, Answered, Baseline, Change, Checked, Choice, Citation, Comment, Confirmed,
    Conversation, Deck, Deleted, Diagram, Disputed, Document, Facts, Filled, Found, Front, Handed,
    Heading, Hit, Holds, Kind, Listed, Listing, Matter, Mention, Message, Misused, NewComment,
    NewFront, Opened, Origin, Outdated, Page, Picked, Places, Point, Posed, Program, Quality,
    Questions, Reading, Replies, Returned, Review, Scene, Settling, Shift, Shown, Sight, Skill,
    Stage, Template, Term, Testable, Told, Tracing, Verdict, Wanted, Wishes, Written, whole,
    write_sample,
};
use serde::{Deserialize, Serialize};
use sysinfo::System;
use tauri::{AppHandle, Manager, State, Url, WebviewWindow};
use tauri_plugin_opener::OpenerExt;

use crate::{
    connection::{self, Connection, SERVICES, Service, save_key, vault},
    desk::{Desk, Outcome, last_event, title},
    journal,
    notice::{self, Place},
    preferences::{self, Preferences, Taken},
    release::{self, Release, Renewal},
};

type Answer<T = ()> = Result<T, String>;
type OnDesk<'a> = State<'a, Arc<Desk>>;

fn text(error: impl ToString) -> String {
    error.to_string()
}

/// The connections of the user. The first one is in use.
#[tauri::command]
pub fn connections(desk: OnDesk) -> Answer<Vec<Connection>> {
    connection::load(&desk.data)
}

#[tauri::command]
pub fn services() -> &'static [Service] {
    &SERVICES
}

/// Tries a connection and takes it into use when it works. `key` is only given when the user typed a new one.
/// Returns false when the user cancelled.
#[tauri::command]
pub async fn connect(
    desk: OnDesk<'_>,
    connection: Connection,
    key: Option<String>,
) -> Answer<bool> {
    connection.check()?;
    let options = connection.options(&desk.data, &desk.engines, key.as_deref())?;
    let check = async { fuku_engine::check_connection(options).await.map_err(text) };
    if desk.run(check).await? == Outcome::Cancelled {
        return Ok(false);
    }
    let key = key.as_deref().map(str::trim).filter(|key| !key.is_empty());
    if let (Connection::Server { url, .. }, Some(key)) = (&connection, key) {
        save_key(url, key)?;
    }
    desk.forget();
    connection::take(&desk.data, connection)?;
    Ok(true)
}

/// Takes a connection into use that has worked before, perhaps with another model.
#[tauri::command]
pub fn switch_connection(desk: OnDesk, connection: Connection) -> Answer {
    connection.check()?;
    desk.forget();
    connection::take(&desk.data, connection)
}

#[tauri::command]
pub async fn delete_connection(desk: OnDesk<'_>, connection: Connection) -> Answer {
    desk.forget();
    if let Connection::ChatGpt { .. } = connection {
        let options = connection.options(&desk.data, &desk.engines, None)?;
        ChatGpt::sign_out(&options).await.map_err(text)?;
    }
    connection::forget(&desk.data, &connection)
}

/// The models that the user can choose from. Empty when the server has no list.
#[tauri::command]
pub async fn models(
    desk: OnDesk<'_>,
    connection: Connection,
    key: Option<String>,
) -> Answer<Vec<Model>> {
    connection
        .models(&desk.data, &desk.engines, key.as_deref())
        .await
}

/// What is on this machine already, so that the user does not have to know.
#[derive(Serialize)]
pub struct Detected {
    claude: ClaudeState,
    servers: Vec<LocalServer>,
}

#[tauri::command]
pub async fn detect(desk: OnDesk<'_>) -> Answer<Detected> {
    let (claude, servers) = tokio::join!(
        connection::claude(&desk.data, &desk.engines),
        local_servers()
    );
    Ok(Detected { claude, servers })
}

#[tauri::command]
pub async fn claude_state(desk: OnDesk<'_>) -> Answer<ClaudeState> {
    Ok(connection::claude(&desk.data, &desk.engines).await)
}

/// Returns false when the user cancelled.
#[tauri::command]
pub async fn install_claude(desk: OnDesk<'_>) -> Answer<bool> {
    let install = async { fuku_engine::install_claude(None).await.map_err(text) };
    Ok(desk.run(install).await? != Outcome::Cancelled)
}

/// Opens Claude Code in a window of its own, where the user signs in.
#[tauri::command]
pub fn open_claude(desk: OnDesk) -> Answer {
    let claude = Connection::Claude { model: None };
    let options = claude.options(&desk.data, &desk.engines, None)?;
    fuku_engine::open_claude(&options).map_err(text)
}

/// Opens the sign-in page of ChatGPT and waits. Returns false when the user cancelled.
#[tauri::command]
pub async fn sign_in(app: AppHandle, desk: OnDesk<'_>) -> Answer<bool> {
    let chat_gpt = Connection::ChatGpt {
        model: None,
        limits: ModelLimits::default(),
    };
    let options = chat_gpt.options(&desk.data, &desk.engines, None)?;
    let work = async move {
        let sign_in = ChatGpt::start(&options).await.map_err(text)?;
        app.opener()
            .open_url(&sign_in.url, None::<&str>)
            .map_err(|error| format!("Không mở được trình duyệt: {error}"))?;
        sign_in.finish().await.map_err(text)
    };
    Ok(desk.run(work).await? != Outcome::Cancelled)
}

fn browse(app: &AppHandle, page: &str) -> Answer {
    app.opener()
        .open_url(page, None::<&str>)
        .map_err(|error| format!("Không mở được trình duyệt: {error}"))
}

/// Opens the page where a service gives out keys.
#[tauri::command]
pub fn open_page(app: AppHandle, service: String) -> Answer {
    let service = SERVICES.iter().find(|known| known.name == service);
    browse(&app, service.ok_or("Không có provider này.")?.page)
}

const HOME: &str = "https://github.com/PhucHuwu/Fuku";

/// A page about Fuku itself.
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OwnPage {
    Home,
    Releases,
    Privacy,
    /// Where users report a problem.
    Issues,
}

/// The text is what a report begins with.
fn address(page: OwnPage, text: Option<&str>) -> String {
    let path = match page {
        OwnPage::Home => "",
        OwnPage::Releases => "/releases/latest",
        OwnPage::Privacy => "/blob/main/PRIVACY.md",
        OwnPage::Issues => "/issues/new",
    };
    let page = format!("{HOME}{path}");
    match text {
        Some(text) => Url::parse_with_params(&page, [("body", text)]).map_or(page, String::from),
        None => page,
    }
}

#[tauri::command]
pub fn open_own_page(app: AppHandle, page: OwnPage, text: Option<String>) -> Answer {
    browse(&app, &address(page, text.as_deref()))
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

const SAMPLE: &str = "Đặt lịch khám (mẫu)";

/// Makes a small made-up project to try Fuku with, and returns its folder.
#[tauri::command]
pub async fn sample_project(app: AppHandle, desk: OnDesk<'_>) -> Answer<PathBuf> {
    let home = match std::env::var_os("FUKU_DATA") {
        // Tests leave nothing behind.
        Some(_) => desk.data.clone(),
        None => {
            let folders = app.path();
            let home = folders.document_dir().or_else(|_| folders.home_dir());
            home.map_err(text)?
        }
    };
    let folder = home.join(SAMPLE);
    blocking(move || write_sample(&folder).map(|()| folder)).await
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

#[tauri::command]
pub fn archive_conversation(desk: OnDesk, folder: PathBuf, id: String, archived: bool) -> Answer {
    let project = desk.project(folder)?;
    desk.change_conversation(&project, &id, |one| one.archived = archived)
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

/// Documents that change when the user goes back to the moment before the message at `index`.
#[tauri::command]
pub fn changes_since(
    desk: OnDesk,
    folder: PathBuf,
    id: String,
    index: usize,
) -> Answer<Vec<Change>> {
    let project = desk.project(folder)?;
    Ok(project.changes_since(&project.conversations.load(&id)?, index))
}

/// Goes back to the moment before the message at `index`, with the `messages`, with some `documents`, or with both.
#[tauri::command]
pub fn revert(
    desk: OnDesk,
    folder: PathBuf,
    id: String,
    index: usize,
    messages: bool,
    documents: Vec<String>,
) -> Answer {
    let project = desk.project(folder)?;
    desk.take_documents()?;
    let mut conversation = project.conversations.load(&id)?;
    project.revert(&mut conversation, index, messages, &documents)?;
    project.conversations.store(&mut conversation)
}

#[tauri::command]
pub fn unrevert(desk: OnDesk, folder: PathBuf, id: String) -> Answer {
    let project = desk.project(folder)?;
    desk.take_documents()?;
    let mut conversation = project.conversations.load(&id)?;
    project.unrevert(&mut conversation)?;
    project.conversations.store(&mut conversation)
}

/// Lets the agent sum up a conversation, so that the model has room again. The rest arrives as `chat` events.
#[tauri::command]
pub async fn compact(app: AppHandle, desk: OnDesk<'_>, folder: String, id: String) -> Answer {
    desk.compact(app, folder, &id)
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
pub async fn search_documents(
    desk: OnDesk<'_>,
    folder: PathBuf,
    text: String,
) -> Answer<Vec<Mention>> {
    let project = desk.project(folder)?;
    blocking(move || Ok(project.search_documents(&text))).await
}

#[tauri::command]
pub async fn search_files(desk: OnDesk<'_>, folder: PathBuf, text: String) -> Answer<Vec<Mention>> {
    let project = desk.project(folder)?;
    blocking(move || Ok(project.files.mentions(&text))).await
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
    access: Access,
    /// Places of the entries that wait for permission and get it.
    #[serde(default)]
    approved: Vec<usize>,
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
        access,
        approved,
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
        access,
        ..Message::default()
    };
    desk.send(app, folder, conversation, rewind, message, &approved)
}

/// The user decides about what the agent proposes for a document. `text` is what they have left of it. Waiting means
/// that they want to think again. `conversation` is where they have clicked, if it was in one.
#[tauri::command]
pub fn decide(
    desk: OnDesk,
    folder: PathBuf,
    name: String,
    version: u32,
    verdict: Verdict,
    text: Option<String>,
    conversation: Option<String>,
) -> Answer {
    let project = desk.project(folder)?;
    desk.idle()?;
    let documents = &project.documents;
    let from = documents.load(&name, Some(version)).ok();
    let from = match from.and_then(|document| document.origin) {
        Some(Origin::Agent { conversation, .. }) => Some(conversation),
        _ => None,
    };
    let done = match verdict {
        Verdict::Accepted => documents.accept(&name, version, text.as_deref(), &project.files),
        Verdict::Rejected => documents.reject(&name, version),
        Verdict::Waiting => documents.propose_again(&name, version),
        Verdict::Gone => Ok(()),
    };
    // A rejected version cannot be loaded, so it tells where it is from only when it is back.
    let from = from.or_else(
        || match documents.load(&name, Some(version)).ok()?.origin? {
            Origin::Agent { conversation, .. } => Some(conversation),
            _ => None,
        },
    );
    let verdict = if done.is_ok() { verdict } else { Verdict::Gone };
    let places: BTreeSet<String> = from.into_iter().chain(conversation).collect();
    for id in places {
        // The conversation may be gone.
        let _ = desk.change_conversation(&project, &id, |one| one.decide(&name, version, verdict));
    }
    done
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

/// Pictures as addresses that the web view can show.
type Addresses = BTreeMap<String, String>;

fn addresses(pictures: BTreeMap<String, Vec<u8>>) -> Addresses {
    let address = |(name, data): (String, Vec<u8>)| {
        let kind = match name.rsplit('.').next().unwrap_or_default() {
            "jpg" | "jpeg" => "jpeg",
            "svg" => "svg+xml",
            kind => kind,
        };
        let data = BASE64_STANDARD.encode(data);
        let address = format!("data:image/{kind};base64,{data}");
        (name, address)
    };
    pictures.into_iter().map(address).collect()
}

#[derive(Serialize)]
pub struct SightView {
    #[serde(flatten)]
    sight: Sight,
    pictures: Addresses,
    /// Of a PDF, in Base64.
    data: Option<String>,
}

/// A file as it looks in the program that it was made with.
#[tauri::command]
pub async fn view_file(desk: OnDesk<'_>, folder: PathBuf, path: String) -> Answer<SightView> {
    let project = desk.project(folder)?;
    blocking(move || {
        let mut sight = project.files.view(&path)?;
        let data = match &sight {
            Sight::Pdf { data } => Some(BASE64_STANDARD.encode(data)),
            _ => None,
        };
        Ok(SightView {
            pictures: addresses(sight.take_pictures()),
            sight,
            data,
        })
    })
    .await
}

/// Everything about one call in the description of an API.
#[tauri::command]
pub async fn api_call(
    desk: OnDesk<'_>,
    folder: PathBuf,
    path: String,
    place: fuku_workspace::CallPlace,
) -> Answer<fuku_workspace::ApiCall> {
    let project = desk.project(folder)?;
    blocking(move || project.files.api_call(&path, place)).await
}

#[derive(Serialize)]
pub struct PaperView {
    #[serde(flatten)]
    paper: fuku_workspace::Paper,
    pictures: Addresses,
    /// What stands in the text for each citation.
    labels: BTreeMap<String, Citation>,
}

/// A document as the Word file looks that the user would get.
#[tauri::command]
pub async fn view_document(
    desk: OnDesk<'_>,
    folder: PathBuf,
    name: String,
    version: Option<u32>,
    sources: bool,
) -> Answer<PaperView> {
    let project = desk.project(folder)?;
    blocking(move || {
        let Written { mut paper, labels } = project.paper(&name, version, sources)?;
        Ok(PaperView {
            pictures: addresses(std::mem::take(&mut paper.pictures)),
            paper,
            labels,
        })
    })
    .await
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

/// What the window shows, as PNG in Base64.
#[tauri::command]
pub async fn capture(window: WebviewWindow) -> Answer<String> {
    blocking(move || Ok(BASE64_STANDARD.encode(fuku_capture::capture(&window)?))).await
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

/// Returns the path of a file with the text in the project.
#[tauri::command]
pub async fn paste_text(desk: OnDesk<'_>, folder: PathBuf, text: String) -> Answer<String> {
    let project = desk.project(folder)?;
    blocking(move || project.files.paste_text(&text)).await
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Answer<T> + Send + 'static,
) -> Answer<T> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(text)?
}

#[derive(Serialize)]
pub struct DocumentView {
    #[serde(flatten)]
    document: Document,
    /// Its text without sources, if it has any.
    bare: Option<String>,
}

#[tauri::command]
pub fn document(
    desk: OnDesk,
    folder: PathBuf,
    name: String,
    version: Option<u32>,
) -> Answer<DocumentView> {
    let document = desk.project(folder)?.documents.load(&name, version)?;
    let bare = document.bare();
    Ok(DocumentView { document, bare })
}

/// The slides of a document, with the place of everything on them.
#[tauri::command]
pub async fn slides(
    desk: OnDesk<'_>,
    folder: PathBuf,
    name: String,
    version: Option<u32>,
    sources: bool,
) -> Answer<Deck> {
    let project = desk.project(folder)?;
    blocking(move || project.deck(&name, version, sources)).await
}

/// The slides that a text would become, while the user is still changing it.
#[tauri::command]
pub async fn draw_slides(
    desk: OnDesk<'_>,
    folder: PathBuf,
    name: String,
    text: String,
) -> Answer<Deck> {
    let project = desk.project(folder)?;
    blocking(move || Ok(project.draw(&name, &text))).await
}

#[derive(Serialize)]
pub struct BackdropsView {
    pages: BTreeMap<Scene, Page>,
    pictures: Addresses,
}

/// What stands behind the words of a document's slides, when they have the look of a company.
#[tauri::command]
pub async fn backdrops(
    desk: OnDesk<'_>,
    folder: PathBuf,
    name: String,
) -> Answer<Option<BackdropsView>> {
    let project = desk.project(folder)?;
    blocking(move || {
        Ok(project.backdrops(&name).map(|found| BackdropsView {
            pages: found.pages,
            pictures: addresses(found.pictures),
        }))
    })
    .await
}

/// Either the PDF or what has to be corrected before there can be one.
#[derive(Default, Serialize)]
pub struct PreviewView {
    /// In Base64.
    pdf: Option<String>,
    sources: Vec<String>,
    problems: Vec<String>,
    /// What the user should know about its look.
    notices: Vec<String>,
}

#[tauri::command]
pub async fn preview_document(
    desk: OnDesk<'_>,
    folder: PathBuf,
    name: String,
    version: Option<u32>,
    sources: bool,
) -> Answer<PreviewView> {
    let project = desk.project(folder)?;
    blocking(move || {
        Ok(match project.preview(&name, version, sources) {
            Ok(preview) => PreviewView {
                pdf: Some(BASE64_STANDARD.encode(preview.pdf)),
                sources: preview.sources,
                notices: preview.notices,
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

/// Changes single comments. Returns all that the document has then.
#[tauri::command]
pub fn change_comments(
    desk: OnDesk,
    folder: PathBuf,
    name: String,
    changes: Vec<NewComment>,
) -> Answer<Vec<Comment>> {
    desk.project(folder)?.change_comments(&name, changes)
}

/// Writes the corrections in these comments into the document. Returns how many could be written.
#[tauri::command]
pub async fn take_corrections(
    desk: OnDesk<'_>,
    folder: PathBuf,
    name: String,
    comments: Vec<Comment>,
) -> Answer<usize> {
    let project = desk.project(folder)?;
    desk.take_documents()?;
    blocking(move || project.correct(&name, &comments)).await
}

/// What somebody has noted and changed in a file that was made from a document.
#[tauri::command]
pub async fn returned(
    desk: OnDesk<'_>,
    folder: PathBuf,
    name: String,
    file: PathBuf,
) -> Answer<Returned> {
    let project = desk.project(folder)?;
    blocking(move || project.returned(&name, &whole(&file)?)).await
}

/// Keeps what the user has chosen of it.
#[tauri::command]
pub async fn take_returned(
    desk: OnDesk<'_>,
    folder: PathBuf,
    name: String,
    comments: Vec<Comment>,
    filled: Vec<Filled>,
) -> Answer {
    let project = desk.project(folder)?;
    if !filled.is_empty() {
        desk.take_documents()?;
    }
    blocking(move || project.take_returned(&name, comments, &filled).map(drop)).await
}

/// What is open in all documents, and what has been answered.
#[tauri::command]
pub async fn questions(desk: OnDesk<'_>, folder: PathBuf) -> Answer<Questions> {
    let project = desk.project(folder)?;
    blocking(move || Ok(project.questions())).await
}

#[tauri::command]
pub fn keep_answers(desk: OnDesk, folder: PathBuf, answers: Vec<Answered>) -> Answer {
    desk.project(folder)?.keep_answers(answers)
}

#[tauri::command]
pub fn forget_answer(desk: OnDesk, folder: PathBuf, answer: Answered) -> Answer {
    desk.project(folder)?.forget_answer(&answer)
}

/// Places of the project that disagree with each other, as the agent has found them.
#[tauri::command]
pub async fn conflicts(desk: OnDesk<'_>, folder: PathBuf) -> Answer<Vec<Disputed>> {
    let project = desk.project(folder)?;
    blocking(move || Ok(project.conflicts())).await
}

/// Documents with test cases to run.
#[tauri::command]
pub async fn testable(desk: OnDesk<'_>, folder: PathBuf) -> Answer<Vec<Testable>> {
    let project = desk.project(folder)?;
    blocking(move || Ok(project.testable())).await
}

#[tauri::command]
pub async fn runs(desk: OnDesk<'_>, folder: PathBuf) -> Answer<Vec<Listing>> {
    let project = desk.project(folder)?;
    blocking(move || Ok(project.runs())).await
}

#[tauri::command]
pub async fn run(desk: OnDesk<'_>, folder: PathBuf, id: String) -> Answer<Opened> {
    let project = desk.project(folder)?;
    blocking(move || project.run(&id)).await
}

/// Which tests to run again after a change.
#[tauri::command]
pub async fn retest(
    desk: OnDesk<'_>,
    folder: PathBuf,
    since: Option<fuku_workspace::Since>,
    named: Vec<String>,
) -> Answer<fuku_workspace::Proposal> {
    let project = desk.project(folder)?;
    blocking(move || project.retest(since.as_ref(), &named)).await
}

/// What a change would touch.
#[tauri::command]
pub async fn impact(
    desk: OnDesk<'_>,
    folder: PathBuf,
    change: String,
    named: Vec<String>,
    words: Vec<String>,
) -> Answer<fuku_workspace::Impact> {
    let project = desk.project(folder)?;
    blocking(move || Ok(project.impact(&change, &named, &words))).await
}

/// Returns the id of the new run.
#[tauri::command]
pub async fn start_run(
    desk: OnDesk<'_>,
    folder: PathBuf,
    about: About,
    choice: Choice,
) -> Answer<String> {
    let project = desk.project(folder)?;
    blocking(move || project.start_run(about, &choice)).await
}

/// Takes the new texts of tests that were not run yet.
#[tauri::command]
pub async fn refresh_run(desk: OnDesk<'_>, folder: PathBuf, id: String) -> Answer<Opened> {
    let project = desk.project(folder)?;
    blocking(move || project.refresh_run(&id)).await
}

#[tauri::command]
pub async fn mark_tests(
    desk: OnDesk<'_>,
    folder: PathBuf,
    id: String,
    places: Vec<usize>,
    outcome: Option<fuku_workspace::Outcome>,
) -> Answer<Opened> {
    let project = desk.project(folder)?;
    blocking(move || project.mark_tests(&id, &places, outcome.as_ref())).await
}

#[tauri::command]
pub async fn change_run(
    desk: OnDesk<'_>,
    folder: PathBuf,
    id: String,
    about: About,
    finished: bool,
) -> Answer {
    let project = desk.project(folder)?;
    blocking(move || project.change_run(&id, about, finished)).await
}

/// Returns the id to bring it back with.
#[tauri::command]
pub async fn delete_run(desk: OnDesk<'_>, folder: PathBuf, id: String) -> Answer<String> {
    let project = desk.project(folder)?;
    blocking(move || project.delete_run(&id)).await
}

/// Copies a picture that shows what came out. Returns its path in the project.
#[tauri::command]
pub async fn take_evidence(desk: OnDesk<'_>, folder: PathBuf, file: PathBuf) -> Answer<String> {
    let project = desk.project(folder)?;
    blocking(move || project.take_evidence(&file)).await
}

/// Writes the report of a run, or its bugs, as a document. Returns its name.
#[tauri::command]
pub async fn report_run(
    desk: OnDesk<'_>,
    folder: PathBuf,
    id: String,
    bugs: bool,
) -> Answer<String> {
    let project = desk.project(folder)?;
    desk.take_documents()?;
    blocking(move || {
        if bugs {
            project.report_bugs(&id)
        } else {
            project.report_run(&id)
        }
    })
    .await
}

#[tauri::command]
pub async fn export_run(desk: OnDesk<'_>, folder: PathBuf, id: String, file: PathBuf) -> Answer {
    let project = desk.project(folder)?;
    blocking(move || write(&file, &project.export_run(&id)?)).await
}

#[tauri::command]
pub fn settle_conflicts(desk: OnDesk, folder: PathBuf, settled: Vec<Settling>) -> Answer {
    desk.project(folder)?.settle_conflicts(&settled)
}

/// Saves questions as an Excel file in which the customer writes the answers.
#[tauri::command]
pub async fn export_questions(
    desk: OnDesk<'_>,
    folder: PathBuf,
    posed: Vec<Posed>,
    file: PathBuf,
) -> Answer {
    let project = desk.project(folder)?;
    blocking(move || write(&file, &project.export_questions(&posed)?)).await
}

/// The answers in a file that the customer has sent back.
#[tauri::command]
pub async fn read_replies(desk: OnDesk<'_>, folder: PathBuf, file: PathBuf) -> Answer<Replies> {
    let project = desk.project(folder)?;
    blocking(move || project.read_replies(&whole(&file)?)).await
}

#[tauri::command]
pub async fn documents(desk: OnDesk<'_>, folder: PathBuf) -> Answer<Vec<Listed>> {
    let project = desk.project(folder)?;
    blocking(move || Ok(project.documents.entries())).await
}

/// What the user still has to decide in a document.
#[tauri::command]
pub async fn open_points(desk: OnDesk<'_>, folder: PathBuf, name: String) -> Answer<Vec<Point>> {
    let project = desk.project(folder)?;
    blocking(move || project.open_points(&name)).await
}

#[tauri::command]
pub async fn facts(desk: OnDesk<'_>, folder: PathBuf, name: String) -> Answer<Facts> {
    let project = desk.project(folder)?;
    blocking(move || project.facts(&name)).await
}

/// Says how far a document has come. Without a stage it is a draft again.
#[tauri::command]
pub fn set_stage(desk: OnDesk, folder: PathBuf, name: String, stage: Option<Stage>) -> Answer {
    desk.project(folder)?.documents.set_stage(&name, stage)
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
    project.rename_document(&name, &new)
}

/// Returns the name of the copy.
#[tauri::command]
pub fn duplicate_document(desk: OnDesk, folder: PathBuf, name: String) -> Answer<String> {
    let project = desk.project(folder)?;
    desk.take_documents()?;
    project.duplicate(&name)
}

/// What to look at before a document leaves the team.
#[tauri::command]
pub async fn readiness(desk: OnDesk<'_>, folder: PathBuf, name: String) -> Answer<Vec<Checked>> {
    let project = desk.project(folder)?;
    blocking(move || project.readiness(&name)).await
}

#[tauri::command]
pub async fn accept_findings(
    desk: OnDesk<'_>,
    folder: PathBuf,
    name: String,
    matter: Matter,
    texts: Vec<String>,
    accepted: bool,
) -> Answer {
    let project = desk.project(folder)?;
    blocking(move || project.accept_findings(&name, matter, texts, accepted)).await
}

#[tauri::command]
pub fn baselines(desk: OnDesk, folder: PathBuf) -> Answer<Vec<Baseline>> {
    Ok(desk.project(folder)?.baselines())
}

/// Keeps all documents as they are now.
#[tauri::command]
pub async fn make_baseline(
    desk: OnDesk<'_>,
    folder: PathBuf,
    name: String,
    note: String,
) -> Answer<Baseline> {
    desk.idle()?;
    let project = desk.project(folder)?;
    blocking(move || project.make_baseline(&name, &note)).await
}

#[tauri::command]
pub fn change_baseline(
    desk: OnDesk,
    folder: PathBuf,
    id: String,
    name: String,
    note: String,
) -> Answer {
    desk.project(folder)?.change_baseline(&id, &name, &note)
}

#[tauri::command]
pub fn delete_baseline(desk: OnDesk, folder: PathBuf, id: String) -> Answer {
    desk.project(folder)?.delete_baseline(&id)
}

/// What has changed from a baseline to another one, or to now.
#[tauri::command]
pub async fn compare_baseline(
    desk: OnDesk<'_>,
    folder: PathBuf,
    id: String,
    to: Option<String>,
) -> Answer<Vec<Shift>> {
    let project = desk.project(folder)?;
    blocking(move || project.compare_baseline(&id, to.as_deref())).await
}

#[tauri::command]
pub async fn export_changes(
    desk: OnDesk<'_>,
    folder: PathBuf,
    id: String,
    to: Option<String>,
    file: PathBuf,
) -> Answer {
    let project = desk.project(folder)?;
    blocking(move || write(&file, &project.export_changes(&id, to.as_deref())?)).await
}

/// Saves all documents of a baseline in one zip file. Returns what is wrong with those that are left out.
#[tauri::command]
pub async fn export_baseline(
    desk: OnDesk<'_>,
    folder: PathBuf,
    id: String,
    sources: bool,
    file: PathBuf,
) -> Answer<Vec<String>> {
    let project = desk.project(folder)?;
    blocking(move || {
        let (data, problems) = project.open_baseline(&id)?.export_all(sources)?;
        write(&file, &data)?;
        Ok(problems)
    })
    .await
}

#[tauri::command]
pub fn terms(desk: OnDesk, folder: PathBuf) -> Answer<Vec<Term>> {
    Ok(desk.project(folder)?.terms())
}

/// The next agent hears of them.
#[tauri::command]
pub fn save_terms(desk: OnDesk, folder: PathBuf, terms: Vec<Term>) -> Answer {
    desk.project(folder)?.save_terms(terms)?;
    desk.forget();
    Ok(())
}

#[tauri::command]
pub async fn misused_words(desk: OnDesk<'_>, folder: PathBuf) -> Answer<Vec<Misused>> {
    let project = desk.project(folder)?;
    blocking(move || project.misused_words()).await
}

/// All places with some words in the documents.
#[tauri::command]
pub async fn places(desk: OnDesk<'_>, folder: PathBuf, wanted: Wanted) -> Answer<Vec<Places>> {
    let project = desk.project(folder)?;
    blocking(move || project.places(&wanted)).await
}

/// Returns the documents that were changed, with the versions they had before.
#[tauri::command]
pub async fn replace_text(
    desk: OnDesk<'_>,
    folder: PathBuf,
    wanted: Wanted,
    text: String,
    picked: Vec<Picked>,
) -> Answer<Vec<(String, u32)>> {
    let project = desk.project(folder)?;
    desk.take_documents()?;
    blocking(move || project.replace(&wanted, &text, &picked)).await
}

/// What makes requirements hard to build or to test.
#[tauri::command]
pub async fn qualities(desk: OnDesk<'_>, folder: PathBuf) -> Answer<Vec<Quality>> {
    let project = desk.project(folder)?;
    blocking(move || Ok(project.qualities())).await
}

/// Which documents of the whole project name which requirements.
#[tauri::command]
pub async fn tracing(desk: OnDesk<'_>, folder: PathBuf) -> Answer<Tracing> {
    let project = desk.project(folder)?;
    blocking(move || Ok(project.tracing())).await
}

/// What a document says about an id, in one of its versions.
#[tauri::command]
pub async fn traced_text(
    desk: OnDesk<'_>,
    folder: PathBuf,
    name: String,
    id: String,
    version: Option<u32>,
) -> Answer<Told> {
    let project = desk.project(folder)?;
    blocking(move || project.traced_text(&name, &id, version)).await
}

/// These still fit, although the requirements that they name have changed.
#[tauri::command]
pub async fn confirm_links(desk: OnDesk<'_>, folder: PathBuf, links: Vec<Confirmed>) -> Answer {
    let project = desk.project(folder)?;
    blocking(move || project.confirm_links(&links)).await
}

#[tauri::command]
pub async fn export_tracing(desk: OnDesk<'_>, folder: PathBuf, file: PathBuf) -> Answer {
    let project = desk.project(folder)?;
    blocking(move || write(&file, &project.export_tracing()?)).await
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
    blocking(move || write(&file, &project.export(&name, version, sources)?)).await
}

/// The same with comments and tracked changes, for people who review it in Word.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn export_review(
    desk: OnDesk<'_>,
    folder: PathBuf,
    name: String,
    version: Option<u32>,
    sources: bool,
    since: Option<u32>,
    comments: bool,
    file: PathBuf,
) -> Answer {
    let project = desk.project(folder)?;
    let review = Review { since, comments };
    blocking(move || {
        let found = project.export_review(&name, version, sources, review)?;
        write(&file, &found.data)
    })
    .await
}

/// What the Word file of a document has besides its text.
#[tauri::command]
pub async fn front(desk: OnDesk<'_>, folder: PathBuf, name: String) -> Answer<Front> {
    let project = desk.project(folder)?;
    blocking(move || project.front(&name)).await
}

#[derive(Serialize)]
pub struct ShownView {
    #[serde(flatten)]
    shown: Shown,
    pictures: Addresses,
    /// In Base64.
    pdf: Option<String>,
}

/// The first pages of that file, before anything is saved.
#[tauri::command]
pub async fn show_front(
    desk: OnDesk<'_>,
    folder: PathBuf,
    name: String,
    front: NewFront,
) -> Answer<ShownView> {
    let project = desk.project(folder)?;
    blocking(move || {
        let mut shown = project.show_front(&name, &front)?;
        let pictures = addresses(std::mem::take(&mut shown.front.pictures));
        let pdf = shown.pdf.take().map(|pdf| BASE64_STANDARD.encode(pdf));
        Ok(ShownView {
            shown,
            pictures,
            pdf,
        })
    })
    .await
}

/// Says whether the document has a new version, because its text names the same facts.
#[tauri::command]
pub async fn save_front(
    desk: OnDesk<'_>,
    folder: PathBuf,
    name: String,
    front: NewFront,
) -> Answer<bool> {
    let project = desk.project(folder)?;
    desk.idle()?;
    let rewritten = blocking(move || project.save_front(&name, &front)).await?;
    if rewritten {
        desk.forget();
    }
    Ok(rewritten)
}

#[tauri::command]
pub async fn add_template(desk: OnDesk<'_>, folder: PathBuf, file: PathBuf) -> Answer<Template> {
    let project = desk.project(folder)?;
    blocking(move || project.add_template(&file)).await
}

#[tauri::command]
pub fn delete_template(desk: OnDesk, folder: PathBuf, name: String) -> Answer {
    desk.project(folder)?.delete_template(&name)
}

/// What a document has for other programs.
#[tauri::command]
pub async fn holds(
    desk: OnDesk<'_>,
    folder: PathBuf,
    name: String,
    version: Option<u32>,
) -> Answer<Holds> {
    let project = desk.project(folder)?;
    blocking(move || project.holds(&name, version)).await
}

/// Writes a document for another program. Without a file, this only shows what would be in it.
#[tauri::command]
pub async fn hand_over(
    desk: OnDesk<'_>,
    folder: PathBuf,
    name: String,
    version: Option<u32>,
    program: Program,
    wishes: Wishes,
    file: Option<PathBuf>,
) -> Answer<Handed> {
    let project = desk.project(folder)?;
    blocking(move || {
        let handed = project.hand_over(&name, version, program, &wishes)?;
        if let Some(file) = file {
            write(&file, &handed.data)?;
        }
        Ok(handed)
    })
    .await
}

/// Saves all documents in one zip file. Returns what is wrong with those that are left out.
#[tauri::command]
pub async fn export_all(
    desk: OnDesk<'_>,
    folder: PathBuf,
    sources: bool,
    file: PathBuf,
) -> Answer<Vec<String>> {
    let project = desk.project(folder)?;
    blocking(move || {
        let (data, problems) = project.export_all(sources)?;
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
    blocking(move || write(&file, &project.export_latex(&name, version)?)).await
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
    /// What is wrong or hard to read in it.
    remarks: Vec<String>,
}

#[tauri::command]
pub async fn draw_diagram(kind: String, text: String) -> Answer<Drawing> {
    blocking(move || {
        let diagram = Diagram::parse(&kind, &text)?;
        Ok(Drawing {
            svg: diagram.draw().svg,
            description: diagram.describe(),
            remarks: diagram.problems(),
        })
    })
    .await
}

#[tauri::command]
pub async fn save_diagram(kind: String, text: String, file: PathBuf) -> Answer {
    blocking(move || write(&file, &Diagram::parse(&kind, &text)?.draw().png(3.0)?)).await
}

/// The skills that a project uses.
#[tauri::command]
pub fn skills(desk: OnDesk, folder: Option<String>) -> Vec<Skill> {
    desk.extensions.skills(folder.as_deref()).list()
}

#[tauri::command]
pub fn delete_skill(desk: OnDesk, id: String) -> Answer {
    desk.forget();
    desk.extensions.remove(&format!("skill/{id}"), &vault)
}

/// What is installed and what can be, as it is for a project.
#[tauri::command]
pub fn extensions(desk: OnDesk, folder: Option<String>) -> Vec<Item> {
    desk.extensions.list(folder.as_deref())
}

/// Installs something from the catalogue, for one project or for all of them.
#[tauri::command]
pub async fn add_extension(desk: OnDesk<'_>, key: String, folder: Option<String>) -> Answer {
    desk.extensions.add(&key, folder.as_deref()).await?;
    desk.forget();
    Ok(())
}

/// Installs what is in a folder or a zip file.
#[tauri::command]
pub async fn add_files(desk: OnDesk<'_>, from: PathBuf, folder: Option<String>) -> Answer<Added> {
    let own = Arc::clone(&desk);
    blocking(move || {
        let added = own.extensions.add_files(&from, folder.as_deref());
        own.forget();
        added
    })
    .await
}

#[tauri::command]
pub async fn add_from_github(
    desk: OnDesk<'_>,
    address: String,
    folder: Option<String>,
) -> Answer<Added> {
    let adding = desk.extensions.add_from_github(&address, folder.as_deref());
    let added = adding.await?;
    desk.forget();
    Ok(added)
}

/// Adds a service by its address. Returns its key.
#[tauri::command]
pub fn add_service(
    desk: OnDesk,
    title: String,
    url: String,
    folder: Option<String>,
) -> Answer<String> {
    desk.forget();
    desk.extensions.add_service(&title, &url, folder.as_deref())
}

/// A folder outside of the project that the agent may read.
#[derive(Serialize)]
pub struct Reference {
    key: String,
    place: PathBuf,
    everywhere: bool,
    /// Whether Fuku keeps it for the single files that were added in this project.
    own: bool,
    /// Nothing when the folder cannot be opened now, such as on a drive that is not connected.
    files: Option<Vec<Found>>,
}

#[tauri::command]
pub async fn references(desk: OnDesk<'_>, folder: PathBuf) -> Answer<Vec<Reference>> {
    let project = desk.project(folder.clone())?;
    let desk = Arc::clone(&desk);
    blocking(move || {
        let folder = folder.to_string_lossy();
        let items = desk.extensions.list(Some(&folder));
        let everywhere = |key: &str| items.iter().any(|item| item.key == key && item.everywhere);
        let own = desk.extensions.own_references(&folder);
        let mut listed = project.files.list_references();
        let folders = desk.extensions.references(&folder).into_iter();
        let folders = folders.map(|(key, _, place)| {
            let found = listed.iter_mut().find(|(known, _)| *known == place);
            Reference {
                everywhere: everywhere(&key),
                own: place == own,
                files: found.and_then(|(_, files)| files.take()),
                key,
                place,
            }
        });
        Ok(folders.collect())
    })
    .await
}

/// Lets the agent read files and folders outside of the project. Returns what went wrong with single ones.
#[tauri::command]
pub async fn refer(desk: OnDesk<'_>, folder: PathBuf, from: Vec<PathBuf>) -> Answer<Vec<String>> {
    let project = desk.project(folder.clone())?;
    let desk = Arc::clone(&desk);
    blocking(move || {
        desk.forget();
        let folder = folder.to_string_lossy();
        desk.extensions.refer(&project.files, &folder, &from)
    })
    .await
}

/// Deletes one of the files that were added for reference, or all of them. They are copies.
#[tauri::command]
pub fn delete_references(desk: OnDesk, folder: String, name: Option<String>) -> Answer {
    desk.forget();
    desk.extensions.delete_references(&folder, name.as_deref())
}

#[tauri::command]
pub fn drop_reference(desk: OnDesk, key: String, folder: String) -> Answer {
    desk.forget();
    desk.extensions.drop_reference(&key, &folder)
}

/// Lets the agent read a folder outside of the project. Returns its key.
#[tauri::command]
pub fn add_library(desk: OnDesk, from: PathBuf, folder: Option<String>) -> Answer<String> {
    desk.forget();
    desk.extensions.add_library(&from, folder.as_deref())
}

#[tauri::command]
pub fn switch_extension(desk: OnDesk, key: String, folder: Option<String>, on: bool) -> Answer {
    desk.forget();
    desk.extensions.switch(&key, folder.as_deref(), on)
}

#[tauri::command]
pub async fn remove_extension(desk: OnDesk<'_>, key: String) -> Answer {
    let own = Arc::clone(&desk);
    blocking(move || {
        own.forget();
        own.extensions.remove(&key, &vault)
    })
    .await
}

/// What a service needs before it works.
#[derive(Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Reached {
    Ready,
    /// The user has to sign in or give a key.
    Locked,
}

/// Checks that a service works and asks what it can do.
#[tauri::command]
pub async fn connect_service(desk: OnDesk<'_>, id: String, key: Option<String>) -> Answer<Reached> {
    let result = desk.extensions.connect(&id, key.as_deref(), &vault).await;
    desk.forget();
    match result {
        Ok(()) => Ok(Reached::Ready),
        Err(ServiceError::NotSignedIn) => Ok(Reached::Locked),
        Err(error) => Err(error.to_string()),
    }
}

/// Keeps what a service knows Fuku by, where the user has to get that.
#[tauri::command]
pub async fn bring_client(desk: OnDesk<'_>, id: String, client: String, secret: String) -> Answer {
    let own = Arc::clone(&desk);
    blocking(move || {
        let client = Client::read(&client, &secret)?;
        own.extensions.bring_client(&id, &client, &vault)
    })
    .await
}

/// Whether to ask for the right to change something when the user signs in the next time.
#[tauri::command]
pub fn let_service_write(desk: OnDesk, id: String, writes: bool) -> Answer {
    desk.extensions.let_write(&id, writes)
}

/// How signing in to a service has ended.
#[derive(Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SignedIn {
    Done,
    Cancelled,
    /// The service does not let Fuku register itself.
    NeedsClient,
}

/// Opens the page of a service where the user signs in, and waits.
#[tauri::command]
pub async fn sign_in_service(app: AppHandle, desk: OnDesk<'_>, id: String) -> Answer<SignedIn> {
    let own = Arc::clone(&desk);
    let lacking = Arc::new(AtomicBool::new(false));
    let lacks = Arc::clone(&lacking);
    let work = async move {
        let sign_in = match own.extensions.sign_in(&id, &vault).await {
            Err(ServiceError::NeedsClient) => {
                lacks.store(true, Ordering::Relaxed);
                return Ok(());
            }
            sign_in => sign_in.map_err(text)?,
        };
        app.opener()
            .open_url(&sign_in.url, None::<&str>)
            .map_err(|error| format!("Không mở được trình duyệt: {error}"))?;
        sign_in.finish().await.map_err(text)?;
        own.extensions.signed_in(&id)?;
        let connected = own.extensions.connect(&id, None, &vault).await;
        own.forget();
        connected.map_err(text)
    };
    let outcome = desk.run(work).await?;
    Ok(if lacking.load(Ordering::Relaxed) {
        SignedIn::NeedsClient
    } else if outcome == Outcome::Cancelled {
        SignedIn::Cancelled
    } else {
        SignedIn::Done
    })
}

/// Whether the agent may use an ability of a service.
#[tauri::command]
pub fn allow_ability(desk: OnDesk, id: String, ability: String, allowed: bool) -> Answer {
    desk.forget();
    desk.extensions.allow(&id, &ability, allowed)
}

/// Opens the page about something that is offered.
#[tauri::command]
pub fn open_extension(app: AppHandle, desk: OnDesk, key: String) -> Answer {
    let items = desk.extensions.list(None);
    let item = items.into_iter().find(|item| item.key == key);
    let page = item.and_then(|item| item.page);
    app.opener()
        .open_url(page.ok_or("Không có trang giới thiệu.")?, None::<&str>)
        .map_err(|error| format!("Không mở được trình duyệt: {error}"))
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
    desk.configure(&preferences);
    Ok(())
}

#[derive(Serialize)]
pub struct UsageView {
    answers: Vec<Taken>,
    limits: Vec<Limit>,
}

#[tauri::command]
pub fn usage(desk: OnDesk) -> UsageView {
    let connections = connection::load(&desk.data).unwrap_or_default();
    let claude = matches!(connections.first(), Some(Connection::Claude { .. }));
    UsageView {
        answers: preferences::taken(&desk.data),
        limits: if claude { desk.limits() } else { Vec::new() },
    }
}

#[tauri::command]
pub fn forget_usage(desk: OnDesk) -> Answer {
    preferences::forget_taken(&desk.data)
}

/// Writes a table for Excel, which only takes the mark at the beginning for a sign of UTF-8.
#[tauri::command]
pub fn save_table(file: PathBuf, text: String) -> Answer {
    write(&file, format!("\u{feff}{text}").as_bytes())
}

#[derive(Serialize)]
pub struct AboutApp {
    version: String,
    /// What is new in this version, in Markdown.
    news: String,
    /// The operating system and the kind of processor.
    system: String,
    web_view: String,
    /// Where Fuku keeps its own files, apart from those of the projects.
    data: PathBuf,
}

#[tauri::command]
pub fn about_app(app: AppHandle, desk: OnDesk) -> AboutApp {
    let system = System::long_os_version().unwrap_or_default();
    AboutApp {
        version: app.package_info().version.to_string(),
        news: release::news(release::NEWS, Preferences::load(&desk.data).language),
        system: format!("{system} {}", System::cpu_arch()),
        web_view: tauri::webview_version().unwrap_or_default(),
        data: desk.data.clone(),
    }
}

/// Asks GitHub whether there is a newer version.
#[tauri::command]
pub async fn newer_version(app: AppHandle, desk: OnDesk<'_>) -> Answer<Option<Release>> {
    let language = Preferences::load(&desk.data).language;
    release::newer(&app, language).await
}

/// Fetches the newer version, while the user goes on working.
#[tauri::command]
pub async fn fetch_update(app: AppHandle, renewal: State<'_, Renewal>) -> Answer {
    renewal.fetch(&app).await
}

/// Installs what `fetch_update` has brought, and starts Fuku again.
#[tauri::command]
pub async fn install_update(app: AppHandle, desk: OnDesk<'_>) -> Answer {
    // The engines belong to the files that are about to be replaced.
    desk.cancel();
    desk.forget();
    let own = app.clone();
    blocking(move || {
        std::thread::sleep(Duration::from_millis(500));
        own.state::<Renewal>().install()
    })
    .await?;
    app.request_restart();
    Ok(())
}

#[tauri::command]
pub fn notify(app: AppHandle, title: String, text: String, place: Place) -> Answer {
    notice::show(&app, &title, &text, &place)
}

/// Shows Fuku's own files, or those of a project, in the file manager.
#[tauri::command]
pub fn open_folder(app: AppHandle, desk: OnDesk, project: Option<PathBuf>) -> Answer {
    let folder = match project {
        Some(project) => {
            desk.project(project.clone())?;
            project
        }
        None => desk.data.clone(),
    };
    app.opener()
        .open_path(folder.to_string_lossy(), None::<&str>)
        .map_err(|error| format!("Không mở được thư mục: {error}"))
}

/// What developers want to know beyond the usual.
#[tauri::command]
pub fn set_developer(desk: OnDesk, detailed: bool, keep_latex: bool) {
    journal::set_detailed(detailed);
    let folder = journal::folder(&desk.data).join("latex");
    desk.latex.keep_failures(keep_latex.then_some(folder));
}

#[tauri::command]
pub fn log_lines(desk: OnDesk) -> Vec<journal::Line> {
    journal::lines(&desk.data)
}

/// Writes down what has happened in the user interface.
#[tauri::command]
pub fn write_log(level: log::Level, from: &str, text: &str) {
    // The names of commands and of pages come from the user interface itself.
    log::log!(target: "fuku_ui", level, "{from}: {text}");
}

#[tauri::command]
pub fn clear_log(desk: OnDesk) -> Answer {
    journal::clear(&desk.data).map_err(text)
}

/// Saves the log as text.
#[tauri::command]
pub fn export_log(path: PathBuf, lines: &str) -> Answer {
    fs::write(path, lines).map_err(|_| LOCKED.into())
}

#[tauri::command]
pub fn open_log(app: AppHandle, desk: OnDesk) -> Answer {
    app.opener()
        .open_path(journal::folder(&desk.data).to_string_lossy(), None::<&str>)
        .map_err(|error| format!("Không mở được thư mục: {error}"))
}

/// Prepares LaTeX anew, which takes a few seconds.
#[tauri::command]
pub async fn renew_latex(desk: OnDesk<'_>) -> Answer {
    let latex = Arc::clone(&desk.latex);
    let renewing = tauri::async_runtime::spawn_blocking(move || latex.renew());
    renewing
        .await
        .map_err(text)?
        .map_err(|error| format!("Không dựng được PDF trên máy này: {error}"))
}

const LOCKED: &str = "Không ghi được file. Nếu file đang mở trong chương trình khác, hãy đóng lại hoặc lưu với tên khác.";

/// Opens an exported document in Word, Excel, PowerPoint, a PDF reader or a browser.
#[tauri::command]
pub fn open_file(app: AppHandle, file: PathBuf) -> Answer {
    // Nothing else may be started from the user interface.
    let allowed = file.extension().is_some_and(|end| {
        ["docx", "xlsx", "pptx", "pdf", "html"]
            .iter()
            .any(|known| end.eq_ignore_ascii_case(known))
    });
    if !allowed || !file.is_file() {
        return Err("Không tìm thấy file.".into());
    }
    app.opener()
        .open_path(file.to_string_lossy(), None::<&str>)
        .map_err(|error| format!("Không mở được file: {error}"))
}

/// The same for a file of the project.
#[tauri::command]
pub async fn open_source(
    app: AppHandle,
    desk: OnDesk<'_>,
    folder: PathBuf,
    path: String,
) -> Answer {
    let project = desk.project(folder)?;
    let file = blocking(move || project.files.place(&path)).await?;
    open_file(app, file)
}

/// Shows an exported file in the file manager.
#[tauri::command]
pub async fn show_file(app: AppHandle, file: PathBuf) -> Answer {
    if !file.is_file() {
        return Err("Không tìm thấy file.".into());
    }
    // Some systems take their time to answer.
    let show = move || app.opener().reveal_item_in_dir(&file).map_err(text);
    let shown = blocking(show).await;
    shown.map_err(|error| format!("Không mở được thư mục: {error}"))
}

/// What the user interface keeps about its looks, for another computer. There are no keys in it.
#[tauri::command]
pub async fn export_settings(file: PathBuf, settings: serde_json::Value) -> Answer {
    blocking(move || write(&file, &serde_json::to_vec_pretty(&settings).map_err(text)?)).await
}

#[tauri::command]
pub async fn import_settings(file: PathBuf) -> Answer<serde_json::Value> {
    blocking(move || {
        let data = fs::read(&file).map_err(|error| format!("Không đọc được file: {error}"))?;
        let settings = serde_json::from_slice(&data);
        settings.map_err(|_| "File này không phải cài đặt của Fuku.".into())
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_begins_with_a_text() {
        let report = address(OwnPage::Issues, Some("Fuku 0.1.2\nWindows 11 & Edge"));
        let expected = format!("{HOME}/issues/new?body=Fuku+0.1.2%0AWindows+11+%26+Edge");
        assert_eq!(report, expected);
        assert_eq!(address(OwnPage::Home, None), HOME);
    }
}
