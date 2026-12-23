//! Draws a file for a look at it: `cargo run -p fuku-diagram --example draw -- diagram.txt diagram.png`

use std::{env, error::Error, fs};

use fuku_diagram::UseCases;

fn main() -> Result<(), Box<dyn Error>> {
    let paths: Vec<String> = env::args().skip(1).collect();
    for pair in paths.chunks_exact(2) {
        let diagram = UseCases::parse(&fs::read_to_string(&pair[0])?)?;
        for problem in diagram.problems() {
            eprintln!("{problem}");
        }
        let picture = diagram.draw();
        println!("{}: {} × {}", pair[1], picture.width, picture.height);
        fs::write(&pair[1], picture.png(2.0)?)?;
    }
    Ok(())
}
