//! Draws diagrams from a few lines of text. The text says what is in a diagram, and the places are worked out here,
//! so a picture always agrees with its text and looks the same in the app and in Word.

mod canvas;
mod text;
mod use_case;

use resvg::{
    tiny_skia::{Pixmap, Transform},
    usvg::{Options, Resolvers, Tree},
};

pub use use_case::{Actor, Case, Relation, UseCases};

/// Messages for the user or the agent, in Vietnamese.
pub type Result<T, E = String> = std::result::Result<T, E>;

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
