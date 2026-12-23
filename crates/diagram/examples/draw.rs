//! Draws files for a look at them: `cargo run -p fuku-diagram --example draw -- flowchart one.txt one.png two.txt two.png`

use std::{env, error::Error, fs, time::Instant};

use fuku_diagram::Diagram;

fn main() -> Result<(), Box<dyn Error>> {
    let mut paths = env::args().skip(1);
    let kind = paths.next().unwrap_or_default();
    let paths: Vec<String> = paths.collect();
    for pair in paths.chunks_exact(2) {
        let diagram = Diagram::parse(&kind, &fs::read_to_string(&pair[0])?)?;
        for problem in diagram.problems() {
            eprintln!("{problem}");
        }
        let start = Instant::now();
        let picture = diagram.draw();
        println!(
            "{}: {} × {}, {} ms",
            pair[1],
            picture.width,
            picture.height,
            start.elapsed().as_millis()
        );
        fs::write(&pair[1], picture.png(2.0)?)?;
    }
    Ok(())
}
