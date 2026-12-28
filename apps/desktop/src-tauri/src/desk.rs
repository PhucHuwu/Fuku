//! What the app keeps while it runs.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Instant,
};

use fuku_engine::{Engine, Limit, News, Options, Usage};
use fuku_extensions::Extensions;
use fuku_workspace::{
    Chat, Conversation, Entry, Event, Latex, Message, Project, Services, Skills, Spent, Templates,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tokio::{
    sync::oneshot,
    task::{AbortHandle, JoinHandle},
};

use crate::{
    awake::Awake,
    connection::{self, vault},
    preferences::{self, Preferences},
};

pub struct Desk {
    pub data: PathBuf,
    pub engines: PathBuf,
    pub skills: Arc<Skills>,
    pub extensions: Extensions,
    /// Word files of companies, for all projects.
    templates: Arc<Templates>,
    pub latex: Arc<Latex>,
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
        let skills = Arc::new(Skills::new(data.join("skills")));
        Self {
            extensions: Extensions::new(&data, Arc::clone(&skills)),
            skills,
            templates: Arc::new(Templates::new(data.join("templates"))),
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
        // The user can have changed them on any page.
        let references = self.extensions.references(&folder.to_string_lossy());
        let references: Vec<_> = references
            .into_iter()
            .map(|(_, name, place)| (name, place))
            .collect();
        if let Some(project) = projects.get(&folder) {
            project.files.set_references(&references);
            return Ok(Arc::clone(project));
        }
        let project = Project::open(&folder, Some(Arc::clone(&self.latex)))?;
        project.share_templates(Arc::clone(&self.templates));
        let known = Preferences::load(&self.data);
        project.configure(&known.word, &known.private, &known.about.name);
        project.files.set_references(&references);
        projects.insert(folder, Arc::clone(&project));
        Ok(project)
    }

    /// The projects and the next agent follow what the user has chosen.
    pub fn configure(&self, preferences: &Preferences) {
        let Preferences {
            word,
            private,
            about,
            ..
        } = preferences;
        for project in lock(&self.projects).values() {
            project.configure(word, private, &about.name);
        }
        self.forget();
    }

    /// Runs something that can be cancelled. Only one at a time.
    pub async fn run<T: Send + 'static>(
        &self,
        work: impl Future<Output = Result<T, String>> + Send + 'static,
    ) -> Result<Outcome<T>, String> {
        end(self.start(None, work)?).await
    }

    fn start<T: Send + 'static>(
        &self,
        conversation: Option<Arc<Record>>,
        work: impl Future<Output = Result<T, String>> + Send + 'static,
    ) -> Result<JoinHandle<Result<T, String>>, String> {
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
        Ok(running)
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
        mut message: Message,
        approved: &[usize],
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
                            project.withdraw_since(&conversation, index);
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
        // Entries have other numbers when a message is replaced.
        let approved = if rewind.is_none() { approved } else { &[] };
        (message.approved, message.news) = lock(&record.conversation).settle(approved);
        let earlier = record.snapshot().0.entries;
        let asked = Entry::User {
            text: message.text.clone(),
            files: message.files.clone(),
            quote: message.quote.clone(),
            skill,
            versions: Some(project.documents.newest()),
        };
        let id = record.id.clone();
        self.answer(options, record, chat, earlier, Some((asked, message)))?;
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
        self.answer(options, record, chat, earlier, None)
    }

    /// What the services that the project uses let the agent do.
    async fn connect(&self, record: &Arc<Record>) -> Services {
        let record = Arc::clone(record);
        let folder = record.folder.clone();
        let tell = move |target: &str, reads, ok| {
            let action = if reads { "service" } else { "change" };
            let (action, target) = (action.into(), target.into());
            record.add(Event::Entry {
                entry: Entry::Tool { action, target, ok },
            });
        };
        let services = self.extensions.services(&folder, &vault, tell);
        services.await
    }

    /// Without a message, the agent only sums up what was said.
    fn answer(
        self: &Arc<Self>,
        options: Options,
        record: Arc<Record>,
        chat: Option<Chat>,
        earlier: Vec<Entry>,
        message: Option<(Entry, Message)>,
    ) -> Result<(), String> {
        let (asked, message) = message.unzip();
        let forgotten = self.forgotten.load(Ordering::SeqCst);
        let desk = Arc::clone(self);
        let skills = self.extensions.skills(Some(&record.folder));
        let preferences = Preferences::load(&self.data);
        let (kept, writing) = (Arc::clone(&record), record);
        let data = self.data.clone();
        let start = Instant::now();
        let model = options.model.clone();
        let server = options.provider.as_ref();
        let model = server.map(|server| server.model.clone()).or(model);
        let model = model.unwrap_or_else(|| {
            let name = match options.engine {
                Engine::Claude => "Claude",
                _ => "ChatGPT",
            };
            name.into()
        });
        let project = Path::new(&kept.folder).file_name().unwrap_or_default();
        let project = project.to_string_lossy().into_owned();
        // Also used for an answer that ended too early.
        let note = move |record: &Record, usage: &Usage| {
            let spent = Spent {
                model: if usage.model.is_empty() {
                    model.clone()
                } else {
                    usage.model.clone()
                },
                input: usage.input,
                cached: usage.cached,
                output: usage.output,
                calls: usage.calls,
                seconds: start.elapsed().as_secs(),
            };
            if spent.input + spent.output == 0 {
                return;
            }
            preferences::note(&data, &project, &spent);
            record.add(Event::Entry {
                entry: Entry::Usage(spent),
            });
        };
        let noting = note.clone();
        let connecting = Arc::clone(self);
        *lock(&kept.usage) = Usage::default();
        let (begin, begun) = oneshot::channel::<()>();
        let work = async move {
            let _ = begun.await;
            let _awake = preferences.awake.then(Awake::start);
            let mut chat = match chat {
                Some(chat) => chat,
                None => {
                    let reporting = Arc::clone(&writing);
                    let report = move |event| reporting.add(event);
                    let project = Arc::clone(&writing.project);
                    let user = preferences.user();
                    let services = connecting.connect(&writing).await;
                    let opened =
                        Chat::open(options, project, skills, services, &earlier, &user, report)
                            .await;
                    opened.map_err(|error| error.to_string())?
                }
            };
            let mut limits = Vec::new();
            if let Some(message) = &message {
                let mind = chat.mind();
                let said = |news: News| match news {
                    News::Text(text) => writing.add(Event::Text { text: text.into() }),
                    News::Usage(usage) => {
                        *lock(&writing.usage) = usage.clone();
                        if let Some(context) = usage.context {
                            let context = mind.view(context);
                            writing.add(Event::Context { context });
                        }
                    }
                };
                let answered = chat.send(message, said).await;
                answered.map_err(|error| error.to_string())?;
                noting(&writing, chat.usage());
                *lock(&writing.usage) = Usage::default();
                limits.clone_from(&chat.usage().limits);
                if !(preferences.compact
                    && chat
                        .usage()
                        .context
                        .is_some_and(|context| preferences.is_nearly_full(context)))
                {
                    return Ok((Some(chat), limits));
                }
            }
            writing.add(Event::Compacting);
            match chat.summarize().await {
                Ok(text) if !text.trim().is_empty() => {
                    noting(&writing, chat.usage());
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
        let running = self.start(Some(Arc::clone(&kept)), work)?;
        kept.closed.store(false, Ordering::Relaxed);
        // Not earlier: the user interface asks at once in which conversation the agent is answering.
        if let Some(entry) = asked {
            if let Entry::User { text, .. } = &entry {
                kept.project.documents.next_message(&kept.id, text);
            }
            kept.add(Event::Entry { entry });
        }
        let _ = begin.send(());
        tauri::async_runtime::spawn(async move {
            let outcome = end(running).await;
            if !matches!(outcome, Ok(Outcome::Done(_))) {
                let usage = lock(&kept.usage).clone();
                note(&kept, &usage);
            }
            match outcome {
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
                Err(text) => {
                    log::error!("The answer of the AI failed: {text}");
                    kept.add(Event::Entry {
                        entry: Entry::Error { text },
                    });
                }
            }
            kept.finish();
        });
        Ok(())
    }
}

/// Waits until a task ends.
async fn end<T>(running: JoinHandle<Result<T, String>>) -> Result<Outcome<T>, String> {
    match running.await {
        Ok(result) => result.map(Outcome::Done),
        Err(error) if error.is_cancelled() => Ok(Outcome::Cancelled),
        Err(_) => Err("Fuku gặp lỗi bên trong. Phần đã lưu vẫn còn.".into()),
    }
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
    /// What the answer has taken until now.
    usage: Mutex<Usage>,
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
            usage: Mutex::default(),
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
            other.run(forever).await
        });
        while !desk.busy() {
            tokio::task::yield_now().await;
        }
        assert!(desk.run(async { Ok(()) }).await.is_err());
        desk.cancel();
        assert_eq!(long.await.unwrap(), Ok(Outcome::Cancelled));
        assert_eq!(desk.run(async { Ok(1) }).await, Ok(Outcome::Done(1)));
        // Whoever hears of a task finds it.
        let running = desk.start(None, async { Ok(2) }).unwrap();
        assert!(desk.busy());
        assert_eq!(end(running).await, Ok(Outcome::Done(2)));
        assert!(!desk.busy());
    }

    #[test]
    fn titles_are_short() {
        assert_eq!(title("\n Viết SRS \nchi tiết"), "Viết SRS");
        assert_eq!(title(&"ă".repeat(99)).chars().count(), 61);
    }
}
