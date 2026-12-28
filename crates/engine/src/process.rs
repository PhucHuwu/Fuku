use std::{
    future::pending,
    io,
    process::Stdio,
    sync::{Arc, Mutex},
    time::Duration,
};

#[cfg(unix)]
use process_wrap::tokio::ProcessGroup;
use process_wrap::tokio::{ChildWrapper, CommandWrap};
#[cfg(windows)]
use process_wrap::tokio::{CreationFlags, JobObject};
use serde_json::Value;
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader, Lines},
    process::{ChildStderr, ChildStdin, ChildStdout, Command},
    task::JoinHandle,
    time::{Instant, timeout, timeout_at},
};

use crate::{Engine, EngineError, Result};

const EXIT_TIMEOUT: Duration = Duration::from_secs(5);
/// How much of the engine's error output to keep.
const ERRORS_KEPT: usize = 4000;

/// A running engine that exchanges one JSON value per line. Dropping it stops the engine.
pub(crate) struct Process {
    engine: Engine,
    child: Box<dyn ChildWrapper>,
    input: Option<ChildStdin>,
    output: Lines<BufReader<ChildStdout>>,
    errors: Arc<Mutex<Vec<u8>>>,
    reading_errors: JoinHandle<()>,
    trouble: Option<Trouble>,
}

/// The engine cannot reach the model server and keeps trying.
struct Trouble {
    since: Instant,
    error: EngineError,
}

impl Trouble {
    /// Left alone, engines keep trying for minutes. The user should know sooner.
    fn give_up_at(&self) -> Instant {
        self.since
            + Duration::from_secs(match self.error {
                EngineError::Rejected | EngineError::NotSignedIn(_) => 0,
                // These often pass within a minute, and starting over would cost more.
                EngineError::LimitReached | EngineError::Unavailable => 90,
                _ => 15,
            })
    }
}

impl Process {
    pub fn start(engine: Engine, mut command: Command) -> Result<Self> {
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut command = CommandWrap::from(command);
        // Engines start helper processes, which must end together with the engine.
        #[cfg(unix)]
        command.wrap(ProcessGroup::leader());
        #[cfg(windows)]
        {
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command
                .wrap(CreationFlags(CREATE_NO_WINDOW))
                .wrap(JobObject);
        }
        // Its arguments can hold what the user has written.
        let mut child = command.spawn().map_err(|error| {
            log::error!("{engine:?} did not start: {error}");
            match error.kind() {
                io::ErrorKind::NotFound => EngineError::NotInstalled(engine),
                _ => EngineError::Failed {
                    engine,
                    detail: error.to_string(),
                },
            }
        })?;
        log::debug!("{engine:?} runs as process {:?}", child.id());
        let input = child.stdin().take();
        let output = child.stdout().take().expect("stdout is piped");
        let stderr = child.stderr().take().expect("stderr is piped");
        let errors = Arc::default();
        let reading_errors = tokio::spawn(keep_last(stderr, Arc::clone(&errors)));
        Ok(Self {
            engine,
            child,
            input,
            output: BufReader::new(output).lines(),
            errors,
            reading_errors,
            trouble: None,
        })
    }

    pub async fn send(&mut self, text: &str) {
        if let Some(input) = &mut self.input {
            // If the engine has already exited, reading its output reports why.
            let _ = input.write_all(format!("{text}\n").as_bytes()).await;
            let _ = input.flush().await;
        }
    }

    pub fn end_input(&mut self) {
        self.input = None;
    }

    /// The engine says that a call to the model server failed and that it will try again.
    pub fn retrying(&mut self, error: EngineError) {
        let since = self
            .trouble
            .as_ref()
            .map_or_else(Instant::now, |trouble| trouble.since);
        log::warn!("{:?} tries again after: {error}", self.engine);
        self.trouble = Some(Trouble { since, error });
    }

    /// The model server answered.
    pub fn answered(&mut self) {
        self.trouble = None;
    }

    /// Waits for the next event. After an error the process is of no more use.
    pub async fn next(&mut self) -> Result<Value> {
        // Anything that is not JSON is meant for a person at a terminal.
        self.find(|line| serde_json::from_str(line).ok()).await
    }

    /// Waits for a line that `read` understands.
    pub async fn find<T>(&mut self, read: impl Fn(&str) -> Option<T>) -> Result<T> {
        loop {
            let line = match &self.trouble {
                Some(trouble) => timeout_at(trouble.give_up_at(), self.output.next_line())
                    .await
                    .map_err(|_| trouble.error.clone())?,
                None => self.output.next_line().await,
            };
            let Ok(Some(line)) = line else { break };
            if let Some(found) = read(&line) {
                return Ok(found);
            }
        }
        let words = self.last_words().await;
        log::error!("{:?} ended by itself. Its last words: {words}", self.engine);
        Err(EngineError::explain(self.engine, &words))
    }

    /// Everything a program writes until it exits by itself.
    pub async fn read_all(mut self) -> String {
        self.end_input();
        let mut text = String::new();
        while let Ok(Some(line)) = self.output.next_line().await {
            text += &line;
            text.push('\n');
        }
        text
    }

    /// Waits for a program that has nothing to say but whether it worked. Fails with what it wrote about that.
    pub async fn finish(mut self) -> Result<(), String> {
        self.end_input();
        let reading = async {
            while let Ok(Some(_)) = self.output.next_line().await {}
            pending().await
        };
        // It may leave others running, and those can also keep its output open. Only its own end counts.
        let end = tokio::select! {
            end = self.child.inner_mut().wait() => end,
            end = reading => end,
        };
        match end {
            Ok(status) if status.success() => Ok(()),
            _ => Err(self.last_words().await),
        }
    }

    async fn last_words(&mut self) -> String {
        let _ = timeout(EXIT_TIMEOUT, &mut self.reading_errors).await;
        let errors = self
            .errors
            .lock()
            .expect("no code panics while holding this lock");
        String::from_utf8_lossy(&errors).trim().into()
    }

    /// Lets the engine exit by itself, and stops it if that takes too long.
    pub async fn close(mut self) {
        self.end_input();
        if timeout(EXIT_TIMEOUT, self.child.wait()).await.is_err() {
            self.stop().await;
        }
    }

    /// Stops the engine at once, and waits until it is gone.
    pub async fn stop(mut self) {
        let _ = self.child.start_kill();
        let _ = timeout(EXIT_TIMEOUT, self.child.wait()).await;
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.child.start_kill();
    }
}

async fn keep_last(mut stderr: ChildStderr, errors: Arc<Mutex<Vec<u8>>>) {
    let mut chunk = [0; 1024];
    while let Ok(length @ 1..) = stderr.read(&mut chunk).await {
        let mut errors = errors
            .lock()
            .expect("no code panics while holding this lock");
        errors.extend_from_slice(&chunk[..length]);
        let extra = errors.len().saturating_sub(ERRORS_KEPT);
        errors.drain(..extra);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn what_an_installer_leaves_running_is_not_waited_for() {
        let (shell, script) = if cfg!(windows) {
            (["cmd", "/C"], "start /b ping -n 60 127.0.0.1")
        } else {
            (["sh", "-c"], "sleep 60 &")
        };
        let mut command = Command::new(shell[0]);
        command.args([shell[1], script]);
        let process = Process::start(Engine::Claude, command).unwrap();
        let end = timeout(Duration::from_secs(20), process.finish()).await;
        assert_eq!(end, Ok(Ok(())));
    }
}
