//! Draws diagrams from a few lines of text. The text says what is in a diagram, and the places are worked out here,
//! so a picture always agrees with its text and looks the same in the app and in Word.

mod canvas;
mod flowchart;
mod states;
mod text;
mod use_case;

use resvg::{
    tiny_skia::{Pixmap, Transform},
    usvg::{Options, Resolvers, Tree},
};

pub use flowchart::{Flowchart, Step};
pub use states::{States, same};
pub use use_case::{Actor, Case, Relation, UseCases};

/// Messages for the user or the agent, in Vietnamese.
pub type Result<T, E = String> = std::result::Result<T, E>;

/// Everything that can be drawn.
#[derive(Clone, Debug, PartialEq)]
pub enum Diagram {
    UseCases(UseCases),
    Flowchart(Flowchart),
    States(States),
}

/// The names under which diagrams are written in a document.
pub const KINDS: [&str; 3] = ["usecase", "flowchart", "states"];

impl Diagram {
    /// What people call a diagram of this kind.
    pub fn title(kind: &str) -> &'static str {
        match kind {
            "flowchart" => "Lưu đồ",
            "states" => "Sơ đồ trạng thái",
            _ => "Sơ đồ use case",
        }
    }

    /// `kind` is one of `KINDS`.
    pub fn parse(kind: &str, text: &str) -> Result<Self> {
        let found = match kind {
            "usecase" => UseCases::parse(text).map(Self::UseCases),
            "flowchart" => Flowchart::parse(text).map(Self::Flowchart),
            "states" => States::parse(text).map(Self::States),
            _ => return Err(format!("Fuku không vẽ được loại sơ đồ \"{kind}\".")),
        };
        found.map_err(|problem| format!("{} chưa vẽ được. {problem}", Self::title(kind)))
    }

    /// What can be drawn but is most likely a mistake.
    pub fn problems(&self) -> Vec<String> {
        match self {
            Self::UseCases(diagram) => diagram.problems(),
            Self::Flowchart(diagram) => diagram.problems(),
            Self::States(diagram) => diagram.problems(),
        }
    }

    /// The diagram in words, for people who cannot see it.
    pub fn describe(&self) -> String {
        match self {
            Self::UseCases(diagram) => diagram.describe(),
            Self::Flowchart(diagram) => diagram.describe(),
            Self::States(diagram) => diagram.describe(),
        }
    }

    pub fn draw(&self) -> Picture {
        match self {
            Self::UseCases(diagram) => diagram.draw(),
            Self::Flowchart(diagram) => diagram.draw(),
            Self::States(diagram) => diagram.draw(),
        }
    }
}

/// A finished drawing. Its text is made of outlines, so it needs no fonts where it is shown.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub svg: String,
    pub width: f32,
    pub height: f32,
}

impl Picture {
    /// `scale` 1 has as many pixels as the drawing has units.
    pub fn png(&self, scale: f32) -> Result<Vec<u8>> {
        let failed = |error: String| format!("Không tạo được ảnh sơ đồ: {error}");
        let tree = Tree::from_str(&self.svg, &Options::default(), &Resolvers::default())
            .map_err(|error| failed(error.to_string()))?;
        let pixels = |length: f32| (length * scale).ceil() as u32;
        let mut pixmap = Pixmap::new(pixels(self.width), pixels(self.height))
            .ok_or_else(|| failed("kích thước không hợp lệ".into()))?;
        resvg::render(
            &tree,
            Transform::from_scale(scale, scale),
            &mut pixmap.as_mut(),
        );
        pixmap
            .encode_png()
            .map_err(|error| failed(error.to_string()))
    }
}
