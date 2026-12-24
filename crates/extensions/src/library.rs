//! A folder that several projects share, such as the standards and templates of a company. The agent can only read it.

use std::{path::Path, sync::Arc};

use fuku_engine::{Answer, Tool};
use fuku_workspace::{Files, Result};
use serde_json::{Map, Value, json};

use crate::service::tool_name;

const LISTED: usize = 300;

pub(crate) fn tools(
    id: &str,
    title: &str,
    folder: &Path,
    private: &[String],
    tell: impl Fn(&str, bool) + Send + Sync + 'static,
) -> Result<Vec<Tool>> {
    let files = Files::open(folder)?;
    files.set_private(private);
    let (files, tell) = (Arc::new(files), Arc::new(tell));
    let schema = |fields: Value, needed: &[&str]| -> Map<String, Value> {
        let schema = json!({ "type": "object", "properties": fields, "required": needed });
        schema.as_object().cloned().unwrap_or_default()
    };
    let text = |about: &str| json!({ "type": "string", "description": about });
    let tool = |name: &str,
                about: &str,
                schema: Map<String, Value>,
                run: fn(&Files, &Value) -> (String, Result<Answer>)| {
        let (files, tell) = (Arc::clone(&files), Arc::clone(&tell));
        Tool::declared(
            tool_name(id, name),
            format!("[{title}] {about}"),
            schema,
            move |input| {
                let (what, result) = run(&files, &input);
                tell(&what, result.is_ok());
                result
            },
        )
    };
    let start = json!({ "type": "integer", "minimum": 1, "description": "Đọc từ đoạn này" });
    Ok(vec![
        tool(
            "list",
            "Liệt kê file trong thư viện dùng chung",
            schema(
                json!({ "folder": text("Thư mục con, để trống là tất cả") }),
                &[],
            ),
            |files, input| {
                let folder = input["folder"].as_str().unwrap_or_default();
                let text = files.describe(folder, LISTED);
                let answer = Answer {
                    text,
                    ..Answer::default()
                };
                ("xem danh sách".into(), Ok(answer))
            },
        ),
        tool(
            "search",
            "Tìm chữ trong mọi file của thư viện dùng chung",
            schema(json!({ "text": text("Chữ cần tìm") }), &["text"]),
            |files, input| {
                let wanted = input["text"].as_str().unwrap_or_default();
                let result = files.search(wanted).map(|(text, _)| Answer {
                    text,
                    ..Answer::default()
                });
                (format!("tìm “{wanted}”"), result)
            },
        ),
        tool(
            "read",
            "Đọc một file của thư viện dùng chung. Khi dẫn lại thì ghi tên file trong câu, không dùng [[...]]",
            schema(
                json!({ "path": text("Đường dẫn trong thư viện"), "start": start }),
                &["path"],
            ),
            |files, input| {
                let path = input["path"].as_str().unwrap_or_default();
                let start = input["start"].as_u64().unwrap_or(1) as usize;
                (path.into(), files.show(path, start))
            },
        ),
    ])
}
