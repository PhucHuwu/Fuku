//! What the agent returns. Edits made by the user in the app change this same structure.
//! Descriptions are part of the prompt, which is in Vietnamese like the documents.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Anything not mentioned stays as it is in every new document.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(
    description = "Nhãn của file mẫu. Phần nào không nhắc tới thì được giữ nguyên trong mọi tài liệu mới"
)]
pub struct Labels {
    #[schemars(description = "Danh sách mọi trường")]
    pub fields: Vec<FieldLabel>,
    #[serde(default)]
    #[schemars(description = "Đoạn hoặc ô cần điền")]
    pub blocks: Vec<BlockLabel>,
    #[serde(default)]
    #[schemars(
        description = "Vùng gồm một hoặc nhiều đoạn liền nhau, tài liệu mới viết dài ngắn tùy ý"
    )]
    pub contents: Vec<ContentLabel>,
    #[serde(default)]
    #[schemars(
        description = "Phần lặp lại nhiều lần với cùng cấu trúc, ví dụ từng use case hoặc từng dòng của bảng"
    )]
    pub repeats: Vec<RepeatLabel>,
    #[serde(default)]
    #[schemars(
        description = "Nội dung chỉ có ở dự án cũ và không cần chỗ điền trong tài liệu mới"
    )]
    pub remove: Vec<RemoveLabel>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FieldLabel {
    #[schemars(
        regex(pattern = "^[a-z][a-z0-9_]*$"),
        description = "Chữ thường không dấu, số và dấu gạch dưới, ví dụ ten_du_an"
    )]
    pub name: String,
    #[schemars(description = "Tên hiển thị cho người dùng, tiếng Việt có dấu")]
    pub label: String,
    #[schemars(description = "Tài liệu mới cần viết gì vào đây, văn phong và cách đánh mã ra sao")]
    pub guide: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        description = "Chỉ dùng cho chuỗi riêng của dự án cũ xuất hiện nhiều nơi, ví dụ tên dự án hay mã tài liệu. Mọi chỗ có chuỗi này, kể cả đầu trang và chân trang, đều thành trường"
    )]
    pub everywhere: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct BlockLabel {
    pub id: String,
    #[schemars(
        description = "Nguyên văn nội dung gốc, trong đó phần cần điền được thay bằng {{ten_truong}}"
    )]
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ContentLabel {
    pub field: String,
    pub from: String,
    pub to: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RepeatLabel {
    #[schemars(
        regex(pattern = "^[a-z][a-z0-9_]*$"),
        description = "Tên của phần lặp, viết như tên trường. Khi cùng một danh sách xuất hiện ở nhiều nơi với cùng thứ tự, ví dụ bảng tổng hợp và phần chi tiết, hãy khai báo mỗi nơi một phần lặp nhưng dùng chung tên và chung tên trường"
    )]
    pub name: String,
    #[schemars(description = "Tên hiển thị của một lần lặp, ví dụ Use case")]
    pub label: String,
    #[schemars(description = "Mã đầu tiên của toàn bộ vùng lặp")]
    pub region_from: String,
    #[schemars(description = "Mã cuối cùng của toàn bộ vùng lặp")]
    pub region_to: String,
    #[schemars(description = "Mã đầu của một lần lặp được chọn làm mẫu")]
    pub example_from: String,
    #[schemars(description = "Mã cuối của lần lặp đó")]
    pub example_to: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RemoveLabel {
    pub from: String,
    pub to: String,
    #[schemars(description = "Lý do bỏ")]
    pub why: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// Must be fixed before the template can be used.
    Error,
    /// Needs a human look.
    Warning,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Issue {
    pub level: Level,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub message: String,
}

impl Issue {
    pub(crate) fn error(id: Option<&str>, message: impl Into<String>) -> Self {
        Self {
            level: Level::Error,
            id: id.map(Into::into),
            message: message.into(),
        }
    }

    pub(crate) fn warning(id: Option<&str>, message: impl Into<String>) -> Self {
        Self {
            level: Level::Warning,
            id: id.map(Into::into),
            message: message.into(),
        }
    }

    pub fn is_error(&self) -> bool {
        self.level == Level::Error
    }
}
