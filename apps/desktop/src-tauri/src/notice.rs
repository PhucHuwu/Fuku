//! Tells the user through the system what the AI has done, while they work somewhere else.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::{ActionPerformed, NotificationExt};

/// Leads the user interface to a conversation.
const GO: &str = "go";
const PLACE: &str = "place";
const LONGEST: usize = 200;

/// A conversation in a project.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    folder: PathBuf,
    conversation: String,
}

/// Brings the window to the front.
pub fn front(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// A click on a notification leads to what it is about.
pub fn listen(app: &AppHandle) -> Result<(), tauri_plugin_notification::Error> {
    let handle = app.clone();
    app.notification().on_action(move |clicked| {
        front(&handle);
        if let Some(place) = place(clicked) {
            let _ = handle.emit(GO, place);
        }
    })
}

fn place(clicked: &ActionPerformed) -> Option<Place> {
    let place = clicked.notification()?.extra().get(PLACE)?;
    serde_json::from_value(place.clone()).ok()
}

pub fn show(app: &AppHandle, title: &str, text: &str, place: &Place) -> Result<(), String> {
    let notice = app.notification().builder();
    let notice = notice.title(shorten(title)).body(shorten(text));
    let shown = notice.extra(PLACE, place).show();
    shown.map_err(|error| format!("Không hiện được thông báo: {error}"))
}

/// The system shows only a few lines.
fn shorten(text: &str) -> String {
    let mut words: String = text.chars().take(LONGEST).collect();
    if words.len() < text.len() {
        words.push('…');
    }
    words
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_click_tells_which_conversation() {
        let clicked = |extra| {
            let notification = json!({ "id": 1, "title": "SRS", "extra": extra });
            let clicked =
                json!({ "actionId": "tap", "inputValue": null, "notification": notification });
            place(&serde_json::from_value(clicked).unwrap())
        };
        let known = Place {
            folder: "/dự án".into(),
            conversation: "a1".into(),
        };
        assert_eq!(clicked(json!({ PLACE: known })), Some(known));
        assert_eq!(clicked(json!({})), None);
    }

    #[test]
    fn long_texts_are_cut() {
        assert_eq!(shorten("Đã viết"), "Đã viết");
        assert_eq!(shorten(&"ờ".repeat(300)).chars().count(), LONGEST + 1);
    }
}
