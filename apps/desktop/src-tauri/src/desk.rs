//! What the app keeps while it runs.

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};

use fuku_engine::Options;
use fuku_workspace::{Chat, Conversation, Entry, Event, Message, Project, Skills};
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tokio::task::AbortHandle;

use crate::connection::Connection;

pub struct Desk {
    pub data: PathBuf,
    pub engines: PathBuf,
    pub skills: Arc<Skills>,
    projects: Mutex<HashMap<PathBuf, Arc<Project>>>,
    /// The one thing the AI is doing. Two at once would only use up the account faster.
    task: Mutex<Option<Task>>,
    /// The conversation whose agent is still there, so that the next message goes on where it was.
    live: Mutex<Option<Live>>,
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
            data,
            engines,
            projects: Mutex::default(),
            task: Mutex::default(),
            live: Mutex::default(),
        }
    }

    pub fn options(&self) -> Result<Options, String> {
        let connection = Connection::load(&self.data)?;
        let connection = connection.ok_or("Hãy kết nối tài khoản AI trước.")?;
        connection.options(&self.data, &self.engines)
    }

    pub fn project(&self, folder: PathBuf) -> Result<Arc<Project>, String> {
        let mut projects = lock(&self.projects);
        if let Some(project) = projects.get(&folder) {
            return Ok(Arc::clone(project));
        }
        let project = Project::open(&folder)?;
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
        lock(&self.live).take();
    }

    /// Adds the message to a conversation and lets the agent answer in the background.
    pub fn send(
        self: &Arc<Self>,
        app: AppHandle,
        folder: String,
        conversation: Option<String>,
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
        let live = live.filter(|live| conversation.as_ref() == Some(&live.record.id));
        let (record, chat) = match live {
            Some(Live { record, chat }) => (record, Some(chat)),
            None => {
                let conversation = match conversation {
                    Some(id) => project.conversations.load(&id)?,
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
            },
        });
        project.documents.next_turn();

        let id = record.id.clone();
        let desk = Arc::clone(self);
        let skills = Arc::clone(&self.skills);
        let (kept, writing) = (Arc::clone(&record), Arc::clone(&record));
        let work = async move {
            let mut chat = match chat {
                Some(chat) => chat,
                None => {
                    let reporting = Arc::clone(&writing);
                    let report = move |event| reporting.add(event);
                    let opened = Chat::open(options, project, skills, &earlier, report).await;
                    opened.map_err(|error| error.to_string())?
                }
            };
            let said = |text: &str| writing.add(Event::Text { text: text.into() });
            chat.send(&message, said)
                .await
                .map_err(|error| error.to_string())?;
            Ok(chat)
        };
        tauri::async_runtime::spawn(async move {
            match desk.run(Some(Arc::clone(&kept)), work).await {
                Ok(Outcome::Done(chat)) => {
                    let record = Arc::clone(&kept);
                    *lock(&desk.live) = Some(Live { record, chat });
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
        Ok(id)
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

fn title(text: &str) -> String {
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
    fn titles_are_short() {
        assert_eq!(title("\n Viết SRS \nchi tiết"), "Viết SRS");
        assert_eq!(title(&"ă".repeat(99)).chars().count(), 61);
    }
}
