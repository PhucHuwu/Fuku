//! Draws diagrams from a few lines of text. The text says what is in a diagram, and the places are worked out here,
//! so a picture always agrees with its text and looks the same in the app and in Word.

mod canvas;
mod chart;
mod context;
mod days;
mod flowchart;
mod flows;
mod functions;
mod gantt;
mod graph;
mod grid;
mod lines;
mod mindmap;
mod palette;
mod sequence;
mod states;
mod tables;
mod text;
mod use_case;
mod wireframe;

use resvg::{
    tiny_skia::{Color, Pixmap, Transform},
    usvg::{Options, Resolvers, Tree},
};

pub use chart::Chart;
pub use context::Context;
pub use flowchart::{Flowchart, Step};
pub use flows::{Flows, Moving};
pub use functions::Functions;
pub use gantt::Gantt;
pub use grid::Grid;
pub use lines::same;
pub use mindmap::Mindmap;
pub use sequence::Sequence;
pub use states::States;
pub use tables::{Sort, Tables};
pub use text::Font;
pub use use_case::{Actor, Case, Relation, UseCases};
pub use wireframe::{Part, Sort as PartSort, Wireframe};

/// Messages for the user or the agent, in Vietnamese.
pub type Result<T, E = String> = std::result::Result<T, E>;

/// Everything that can be drawn.
#[derive(Clone, Debug, PartialEq)]
pub enum Diagram {
    UseCases(UseCases),
    Flowchart(Flowchart),
    States(States),
    Context(Context),
    Functions(Functions),
    Flows(Flows),
    Sequence(Sequence),
    Tables(Tables),
    Wireframe(Wireframe),
    Chart(Chart),
    Gantt(Gantt),
    Mindmap(Mindmap),
    Grid(Grid),
}

/// Beyond this, letters become too small on a page of paper.
const WIDEST: f32 = 950.0;
const TALLEST: f32 = 1350.0;

/// What every diagram can do.
pub trait Drawn {
    /// What can be drawn but is most likely a mistake.
    fn problems(&self) -> Vec<String>;
    /// The diagram in words, for people who cannot see it.
    fn describe(&self) -> String;
    fn draw(&self) -> Picture;
}

/// The names under which diagrams are written in a document.
pub const KINDS: [&str; 16] = [
    "usecase",
    "flowchart",
    "states",
    "context",
    "functions",
    "dataflow",
    "sequence",
    "entities",
    "classes",
    "screens",
    "deployment",
    "wireframe",
    "chart",
    "gantt",
    "mindmap",
    "grid",
];

/// What people call a diagram of this kind.
pub fn title(kind: &str) -> &'static str {
    match kind {
        "flowchart" => "Flowchart",
        "states" => "State diagram",
        "context" => "Context diagram",
        "functions" => "Functional decomposition diagram",
        "dataflow" => "Data flow diagram (DFD)",
        "sequence" => "Sequence diagram",
        "entities" => "ERD",
        "classes" => "Class diagram",
        "screens" => "Screen flow",
        "deployment" => "Deployment diagram",
        "wireframe" => "Wireframe",
        "chart" => "Biểu đồ số liệu",
        "gantt" => "Gantt chart",
        "mindmap" => "Mind map",
        "grid" => "Ma trận",
        _ => "Use case diagram",
    }
}

impl Diagram {
    /// `kind` is one of `KINDS`.
    pub fn parse(kind: &str, text: &str) -> Result<Self> {
        let found = match kind {
            "usecase" => UseCases::parse(text).map(Self::UseCases),
            "flowchart" => Flowchart::parse(text).map(Self::Flowchart),
            "states" => States::parse(text).map(Self::States),
            "context" => Context::parse(text).map(Self::Context),
            "functions" => Functions::parse(text).map(Self::Functions),
            "dataflow" => Flows::parse(Moving::Data, text).map(Self::Flows),
            "screens" => Flows::parse(Moving::People, text).map(Self::Flows),
            "sequence" => Sequence::parse(text).map(Self::Sequence),
            "entities" => Tables::parse(Sort::Entities, text).map(Self::Tables),
            "classes" => Tables::parse(Sort::Classes, text).map(Self::Tables),
            "deployment" => Tables::parse(Sort::Deployment, text).map(Self::Tables),
            "wireframe" => Wireframe::parse(text).map(Self::Wireframe),
            "chart" => Chart::parse(text).map(Self::Chart),
            "gantt" => Gantt::parse(text).map(Self::Gantt),
            "mindmap" => Mindmap::parse(text).map(Self::Mindmap),
            "grid" => Grid::parse(text).map(Self::Grid),
            _ => return Err(format!("Fuku không vẽ được loại sơ đồ \"{kind}\".")),
        };
        found.map_err(|problem| format!("{} chưa vẽ được. {problem}", title(kind)))
    }

    fn own(&self) -> &dyn Drawn {
        match self {
            Self::UseCases(diagram) => diagram,
            Self::Flowchart(diagram) => diagram,
            Self::States(diagram) => diagram,
            Self::Context(diagram) => diagram,
            Self::Functions(diagram) => diagram,
            Self::Flows(diagram) => diagram,
            Self::Sequence(diagram) => diagram,
            Self::Tables(diagram) => diagram,
            Self::Wireframe(diagram) => diagram,
            Self::Chart(diagram) => diagram,
            Self::Gantt(diagram) => diagram,
            Self::Mindmap(diagram) => diagram,
            Self::Grid(diagram) => diagram,
        }
    }

    pub fn problems(&self) -> Vec<String> {
        let mut problems = self.own().problems();
        let picture = self.draw();
        if picture.width > WIDEST || picture.height > TALLEST {
            problems.push(
                "Sơ đồ lớn hơn một trang giấy nhiều nên chữ in ra sẽ rất nhỏ. Nên tách thành nhiều sơ đồ"
                    .into(),
            );
        }
        problems
    }

    pub fn describe(&self) -> String {
        self.own().describe()
    }

    pub fn draw(&self) -> Picture {
        self.own().draw()
    }
}

macro_rules! drawn {
    ($($name:ident),*) => {
        $(impl Drawn for $name {
            fn problems(&self) -> Vec<String> {
                Self::problems(self)
            }
            fn describe(&self) -> String {
                Self::describe(self)
            }
            fn draw(&self) -> Picture {
                Self::draw(self)
            }
        })*
    };
}
drawn!(UseCases, Flowchart, States);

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
        // The last pixels are only covered in part, which would show as a grey line.
        pixmap.fill(Color::WHITE);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_are_white_up_to_their_edges() {
        let picture = Diagram::parse("context", "Hệ thống: X\nA -> Hệ thống: b")
            .unwrap()
            .draw();
        for scale in [1.0, 1.37, 2.9] {
            let pixels = Pixmap::decode_png(&picture.png(scale).unwrap()).unwrap();
            let last = pixels.pixels().last().unwrap();
            assert_eq!((last.alpha(), last.red()), (255, 255));
        }
    }
}
