//! What the app keeps while it runs.

use std::{
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError},
};

use fuku_documents::Store;
use fuku_engine::Options;
use tokio::task::AbortHandle;

use crate::connection::Connection;

pub struct Desk {
    pub data: PathBuf,
    pub engines: PathBuf,
    pub store: Arc<Store>,
    /// The one thing the AI is doing. Two at once would only use up the account faster.
    task: Mutex<Option<Task>>,
}

struct Task {
    /// The project it is for, or nothing for signing in and checking the connection.
    project: Option<String>,
    handle: AbortHandle,
}

impl Desk {
    pub fn new(data: PathBuf, engines: PathBuf) -> Self {
        Self {
            store: Arc::new(Store::new(data.join("projects"))),
            data,
            engines,
            task: Mutex::new(None),
        }
    }

    pub fn options(&self) -> Result<Options, String> {
        let connection = Connection::load(&self.data)?;
        let connection = connection.ok_or("Hãy kết nối tài khoản AI trước.")?;
        connection.options(&self.data, &self.engines)
    }

    /// Runs something that can be cancelled. Only one at a time.
    pub async fn run<T: Send + 'static>(
        &self,
        project: Option<String>,
        work: impl Future<Output = Result<T, String>> + Send + 'static,
    ) -> Result<Outcome<T>, String> {
        let running = {
            let mut task = self.lock();
            if task.as_ref().is_some_and(|task| !task.handle.is_finished()) {
                return Err("AI đang làm việc khác. Hãy chờ hoặc dừng việc đó trước.".into());
            }
            let running = tokio::spawn(work);
            let handle = running.abort_handle();
            *task = Some(Task { project, handle });
            running
        };
        match running.await {
            Ok(result) => result.map(Outcome::Done),
            Err(error) if error.is_cancelled() => Ok(Outcome::Cancelled),
            Err(_) => Err("Fuku gặp lỗi bên trong. Phần đã lưu vẫn còn.".into()),
        }
    }

    pub fn cancel(&self) {
        if let Some(task) = self.lock().as_ref() {
            task.handle.abort();
        }
    }

    pub fn running_project(&self) -> Option<String> {
        let task = self.lock();
        let task = task.as_ref().filter(|task| !task.handle.is_finished())?;
        task.project.clone()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<Task>> {
        self.task.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Debug, PartialEq)]
pub enum Outcome<T> {
    Done(T),
    Cancelled,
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
            other.run(Some("p".into()), forever).await
        });
        while desk.running_project().is_none() {
            tokio::task::yield_now().await;
        }
        assert!(desk.run(None, async { Ok(()) }).await.is_err());
        desk.cancel();
        assert_eq!(long.await.unwrap(), Ok(Outcome::Cancelled));
        assert_eq!(desk.running_project(), None);
        assert_eq!(desk.run(None, async { Ok(1) }).await, Ok(Outcome::Done(1)));
    }
}
