//! What the app keeps while it runs.

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};

use fuku_engine::{Context, Limit, News, Options};
use fuku_workspace::{Chat, Conversation, Entry, Event, Latex, Message, Project, Skills};
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tokio::task::AbortHandle;

use crate::{
    connection,
    preferences::{self, Preferences},
};

pub struct Desk {
    pub data: PathBuf,
    pub engines: PathBuf,
    pub skills: Arc<Skills>,
    latex: Arc<Latex>,
    projects: Mutex<HashMap<PathBuf, Arc<Project>>>,
    /// The one thing the AI is doing. Two at once would only use up the account faster.
    task: Mutex<Option<Task>>,
    /// The conversation whose agent is still there, so that the next message goes on where it was.
    live: Mutex<Option<Live>>,
    /// Goes up when agents must not be kept, so that one that is still answering is not kept either.
    forgotten: AtomicU64,
    /// How much of the plan is used up, as the last answer of Claude Code told.
    limits: Mutex<Vec<Limit>>,
}

struct Task {
    /// The conversation it is for, or nothing for signing in and checking the connection.
    conversation: Option<Arc<Record>>,
    handle: AbortHandle,
}

struct Live {
    record: Arc<Record>,
    chat: Chat,
}

impl Desk {
    pub fn new(data: PathBuf, engines: PathBuf) -> Self {
        Self {
            skills: Arc::new(Skills::new(data.join("skills"))),
            latex: Arc::new(Latex::new(&engines, data.join("latex"))),
            data,
            engines,
            projects: Mutex::default(),
            task: Mutex::default(),
            live: Mutex::default(),
            forgotten: AtomicU64::default(),
            limits: Mutex::default(),
        }
    }

    pub fn options(&self) -> Result<Options, String> {
        let connections = connection::load(&self.data)?;
        let connection = connections.first();
        let connection = connection.ok_or("Hãy kết nối tài khoản AI trước.")?;
        let options = connection.options(&self.data, &self.engines, None)?;
        Ok(Options {
            effort: Preferences::load(&self.data).effort,
            ..options
        })
    }

    pub fn limits(&self) -> Vec<Limit> {
        lock(&self.limits).clone()
    }

    pub fn project(&self, folder: PathBuf) -> Result<Arc<Project>, String> {
        let mut projects = lock(&self.projects);
        if let Some(project) = projects.get(&folder) {
            return Ok(Arc::clone(project));
        }
        let project = Project::open(&folder, Some(Arc::clone(&self.latex)))?;
        projects.insert(folder, Arc::clone(&project));
        Ok(project)
    }

    /// Runs something that can be cancelled. Only one at a time.
    pub async fn run<T: Send + 'static>(
        &self,
        conversation: Option<Arc<Record>>,
        work: impl Future<Output = Result<T, String>> + Send + 'static,
    ) -> Result<Outcome<T>, String> {
        let running = {
            let mut task = lock(&self.task);
            if task.as_ref().is_some_and(Task::running) {
                return Err(BUSY.into());
            }
            let running = tokio::spawn(work);
            let handle = running.abort_handle();
            *task = Some(Task {
                conversation,
                handle,
            });
            running
        };
        match running.await {
            Ok(result) => result.map(Outcome::Done),
            Err(error) if error.is_cancelled() => Ok(Outcome::Cancelled),
            Err(_) => Err("Fuku gặp lỗi bên trong. Phần đã lưu vẫn còn.".into()),
        }
    }

    pub fn cancel(&self) {
        if let Some(task) = lock(&self.task).as_ref() {
            task.handle.abort();
        }
    }

    pub fn busy(&self) -> bool {
        lock(&self.task).as_ref().is_some_and(Task::running)
    }

    /// The conversation the agent is answering in.
    pub fn answering(&self) -> Option<Arc<Record>> {
        let task = lock(&self.task);
        task.as_ref()
            .filter(|task| task.running())?
            .conversation
            .clone()
    }

    /// Ends the agent that is waiting for the next message, because the account or the conversation is gone.
    pub fn forget(&self) {
        self.forgotten.fetch_add(1, Ordering::SeqCst);
        lock(&self.live).take();
    }

    /// A conversation as it is now, also while the agent is answering.
    pub fn conversation(&self, project: &Project, id: &str) -> Result<Conversation, String> {
        match self.answering().filter(|record| record.id == id) {
            Some(record) => Ok(record.snapshot().0),
            None => project.conversations.load(id),
        }
    }

    /// Changes the title or the like, also while the agent is answering.
    pub fn change_conversation(
        &self,
        project: &Project,
        id: &str,
        change: impl FnOnce(&mut Conversation),
    ) -> Result<(), String> {
        let live = lock(&self.live);
        let record = match self.answering().filter(|record| record.id == id) {
            Some(record) => Some(record),
            None => live
                .as_ref()
                .filter(|live| live.record.id == id)
                .map(|live| Arc::clone(&live.record)),
        };
        match record {
            Some(record) => {
                let mut conversation = lock(&record.conversation);
                change(&mut conversation);
                project.conversations.store(&mut conversation)
            }
            None => {
                let mut conversation = project.conversations.load(id)?;
                change(&mut conversation);
                project.conversations.store(&mut conversation)
            }
        }
    }

    /// Before the user changes a document. The agent must not write at the same time, nor go on from the old text.
    pub fn take_documents(&self) -> Result<(), String> {
        self.idle()?;
        self.forget();
        Ok(())
    }

    pub fn idle(&self) -> Result<(), String> {
        match self.answering() {
            Some(_) => Err("AI đang làm việc. Hãy chờ hoặc dừng trước khi tự sửa tài liệu.".into()),
            None => Ok(()),
        }
    }

    /// Adds the message to a conversation and lets the agent answer in the background. `rewind` is the entry of an
    /// earlier message that this one replaces.
    pub fn send(
        self: &Arc<Self>,
        app: AppHandle,
        folder: String,
        conversation: Option<String>,
        rewind: Option<usize>,
        message: Message,
    ) -> Result<String, String> {
        if self.busy() {
            return Err(BUSY.into());
        }
        let options = self.options()?;
        let project = self.project(PathBuf::from(&folder))?;
        let skill = message.skill.as_deref();
        let skill = skill.map(|id| self.skills.load(id)).transpose()?;
        let skill = skill.map(|skill| skill.title);
        let live = lock(&self.live).take();
        // An agent cannot forget what was said, so a new one takes over.
        let live =
            live.filter(|live| rewind.is_none() && conversation.as_ref() == Some(&live.record.id));
        let (record, chat) = match live {
            Some(Live { record, chat }) => (record, Some(chat)),
            None => {
                let conversation = match conversation {
                    Some(id) => {
                        let mut conversation = project.conversations.load(&id)?;
                        // A name that the user chose stays.
                        let first = conversation.entries.first();
                        let unnamed = matches!(first, Some(Entry::User { text, .. }) if title(text) == conversation.title);
                        project.let_go(&mut conversation)?;
                        if let Some(index) = rewind {
                            conversation.rewind(index)?;
                        }
                        if conversation.entries.is_empty() && unnamed {
                            conversation.title = title(&message.text);
                        }
                        conversation
                    }
                    None => Conversation {
                        title: title(&message.text),
                        ..Conversation::default()
                    },
                };
                let record = Record::new(app, folder, Arc::clone(&project), conversation)?;
                (Arc::new(record), None)
            }
        };
        let earlier = record.snapshot().0.entries;
        record.closed.store(false, Ordering::Relaxed);
        record.add(Event::Entry {
            entry: Entry::User {
                text: message.text.clone(),
                files: message.files.clone(),
                quote: message.quote.clone(),
                skill,
                versions: Some(project.documents.newest()),
            },
        });
        project.documents.next_turn();
        let id = record.id.clone();
        self.answer(options, record, chat, earlier, Some(message));
        Ok(id)
    }

    /// Lets the agent sum up a conversation in the background, so that the model has room again.
    pub fn compact(
        self: &Arc<Self>,
        app: AppHandle,
        folder: String,
        conversation: &str,
    ) -> Result<(), String> {
        if self.busy() {
            return Err(BUSY.into());
        }
        let options = self.options()?;
        let project = self.project(PathBuf::from(&folder))?;
        let live = lock(&self.live).take();
        let live = live.filter(|live| live.record.id == conversation);
        let (record, chat) = match live {
            Some(Live { record, chat }) => (record, Some(chat)),
            None => {
                let mut conversation = project.conversations.load(conversation)?;
                project.let_go(&mut conversation)?;
                let record = Record::new(app, folder, project, conversation)?;
                (Arc::new(record), None)
            }
        };
        let earlier = record.snapshot().0.entries;
        if matches!(earlier.last(), None | Some(Entry::Summary { .. })) {
            return Err("Chưa có gì mới để thu gọn.".into());
        }
        record.closed.store(false, Ordering::Relaxed);
        self.answer(options, record, chat, earlier, None);
        Ok(())
    }

    /// Without a message, the agent only sums up what was said.
    fn answer(
        self: &Arc<Self>,
        options: Options,
        record: Arc<Record>,
        chat: Option<Chat>,
        earlier: Vec<Entry>,
        message: Option<Message>,
    ) {
        let forgotten = self.forgotten.load(Ordering::SeqCst);
        let desk = Arc::clone(self);
        let skills = Arc::clone(&self.skills);
        let preferences = Preferences::load(&self.data);
        let (kept, writing) = (Arc::clone(&record), record);
        let data = self.data.clone();
        let work = async move {
            let mut chat = match chat {
                Some(chat) => chat,
                None => {
                    let reporting = Arc::clone(&writing);
                    let report = move |event| reporting.add(event);
                    let project = Arc::clone(&writing.project);
                    let about = preferences.about.text();
                    let opened =
                        Chat::open(options, project, skills, &earlier, &about, report).await;
                    opened.map_err(|error| error.to_string())?
                }
            };
            let mut limits = Vec::new();
            if let Some(message) = &message {
                let said = |news: News| {
                    writing.add(match news {
                        News::Text(text) => Event::Text { text: text.into() },
                        News::Context(context) => Event::Context { context },
                    });
                };
                let answered = chat.send(message, said).await;
                answered.map_err(|error| error.to_string())?;
                preferences::note(&data, chat.usage());
                limits.clone_from(&chat.usage().limits);
                if !(preferences.compact && chat.usage().context.is_some_and(is_nearly_full)) {
                    return Ok((Some(chat), limits));
                }
            }
            writing.add(Event::Compacting);
            match chat.summarize().await {
                Ok(text) if !text.trim().is_empty() => {
                    preferences::note(&data, chat.usage());
                    writing.add(Event::Entry {
                        entry: Entry::Summary { text },
                    });
                    // The next message starts an agent that only knows the summary.
                    Ok((None, limits))
                }
                // The answer is there. The engine makes room in its own way when it has to.
                _ if message.is_some() => Ok((None, limits)),
                Ok(_) => Err("AI chưa tóm tắt được cuộc trò chuyện. Hãy thử lại.".into()),
                Err(error) => Err(error.to_string()),
            }
        };
        tauri::async_runtime::spawn(async move {
            match desk.run(Some(Arc::clone(&kept)), work).await {
                Ok(Outcome::Done((chat, limits))) => {
                    if !limits.is_empty() {
                        *lock(&desk.limits) = limits;
                    }
                    let record = Arc::clone(&kept);
                    let mut live = lock(&desk.live);
                    // The account, the model or the rules may have changed since the message was sent.
                    if desk.forgotten.load(Ordering::SeqCst) == forgotten {
                        *live = chat.map(|chat| Live { record, chat });
                    }
                }
                Ok(Outcome::Cancelled) => kept.add(Event::Entry {
                    entry: Entry::Stopped,
                }),
                Err(text) => kept.add(Event::Entry {
                    entry: Entry::Error { text },
                }),
            }
            kept.finish();
        });
    }
}

/// From here on it is better to sum up than to wait until something is cut off.
fn is_nearly_full(context: Context) -> bool {
    context
        .size
        .is_some_and(|size| context.used * 5 >= size * 4)
}

const BUSY: &str = "AI đang trả lời ở một cuộc trò chuyện khác. Hãy chờ hoặc dừng việc đó trước.";

impl Task {
    fn running(&self) -> bool {
        !self.handle.is_finished()
    }
}

#[derive(Debug, PartialEq)]
pub enum Outcome<T> {
    Done(T),
    Cancelled,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn title(text: &str) -> String {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty());
    let line = line.unwrap_or("Cuộc trò chuyện mới");
    let short: String = line.chars().take(60).collect();
    if short.len() < line.len() {
        short + "…"
    } else {
        short
    }
}

/// Number of the last event, so that the user interface can tell which ones it has already.
static EVENTS: AtomicU64 = AtomicU64::new(0);

pub fn last_event() -> u64 {
    EVENTS.load(Ordering::SeqCst)
}

/// A conversation while it is going on: kept on disk and shown to the user at the same time.
pub struct Record {
    pub id: String,
    app: AppHandle,
    folder: String,
    project: Arc<Project>,
    conversation: Mutex<Conversation>,
    /// A tool may still finish after the user has stopped the agent.
    closed: AtomicBool,
}

#[derive(Clone, Serialize)]
struct Progress<'a> {
    folder: &'a str,
    conversation: &'a str,
    number: u64,
    /// Nothing when the agent is done.
    event: Option<&'a Event>,
}

impl Record {
    fn new(
        app: AppHandle,
        folder: String,
        project: Arc<Project>,
        mut conversation: Conversation,
    ) -> Result<Self, String> {
        project.conversations.save(&mut conversation)?;
        Ok(Self {
            id: conversation.id.clone(),
            app,
            folder,
            project,
            conversation: Mutex::new(conversation),
            closed: AtomicBool::new(false),
        })
    }

    pub fn snapshot(&self) -> (Conversation, u64) {
        // No event can come in between.
        let conversation = lock(&self.conversation);
        (conversation.clone(), last_event())
    }

    fn add(&self, event: Event) {
        if self.closed.load(Ordering::Relaxed) {
            return;
        }
        let mut conversation = lock(&self.conversation);
        conversation.apply(&event);
        // Words come too fast to save each of them.
        if !matches!(event, Event::Text { .. }) {
            let _ = self.project.conversations.save(&mut conversation);
        }
        self.tell(Some(&event));
    }

    fn finish(&self) {
        self.closed.store(true, Ordering::Relaxed);
        let mut conversation = lock(&self.conversation);
        let _ = self.project.conversations.save(&mut conversation);
        self.tell(None);
    }

    fn tell(&self, event: Option<&Event>) {
        let progress = Progress {
            folder: &self.folder,
            conversation: &self.id,
            number: EVENTS.fetch_add(1, Ordering::SeqCst) + 1,
            event,
        };
        let _ = self.app.emit("chat", progress);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[tokio::test]
    async fn one_task_at_a_time_and_it_can_be_cancelled() {
        let folder = tempfile::tempdir().unwrap();
        let desk = Arc::new(Desk::new(folder.path().into(), folder.path().into()));
        let other = Arc::clone(&desk);
        let long = tokio::spawn(async move {
            let forever = async {
                tokio::time::sleep(Duration::from_secs(60)).await;
                Ok(())
            };
            other.run(None, forever).await
        });
        while !desk.busy() {
            tokio::task::yield_now().await;
        }
        assert!(desk.run(None, async { Ok(()) }).await.is_err());
        desk.cancel();
        assert_eq!(long.await.unwrap(), Ok(Outcome::Cancelled));
        assert_eq!(desk.run(None, async { Ok(1) }).await, Ok(Outcome::Done(1)));
    }

    #[test]
    fn a_nearly_full_model_is_noticed() {
        let context = |used, size| Context { used, size };
        assert!(is_nearly_full(context(80, Some(100))));
        assert!(!is_nearly_full(context(79, Some(100))));
        assert!(!is_nearly_full(context(1_000_000, None)));
    }

    #[test]
    fn titles_are_short() {
        assert_eq!(title("\n Viết SRS \nchi tiết"), "Viết SRS");
        assert_eq!(title(&"ă".repeat(99)).chars().count(), 61);
    }
}
