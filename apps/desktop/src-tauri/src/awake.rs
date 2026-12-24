//! Keeps the computer from going to sleep while the AI works.

/// Ends when it is dropped. The screen may still turn off.
pub struct Awake {
    #[cfg(not(target_os = "linux"))]
    _end: std::sync::mpsc::Sender<()>,
}

impl Awake {
    #[cfg(not(target_os = "linux"))]
    pub fn start() -> Self {
        let (end, ended) = std::sync::mpsc::channel::<()>();
        // Windows ties the wish to the thread that made it, and tasks move between threads.
        std::thread::spawn(move || {
            let _awake = keepawake::Builder::default()
                .idle(true)
                .reason("AI is writing")
                .app_name("Fuku")
                .app_reverse_domain("io.github.phuchuwu.fuku")
                .create();
            // The other end is never used, only dropped.
            let _ = ended.recv();
        });
        Self { _end: end }
    }

    /// On Linux, which is only for development, nothing happens.
    #[cfg(target_os = "linux")]
    pub fn start() -> Self {
        Self {}
    }
}
