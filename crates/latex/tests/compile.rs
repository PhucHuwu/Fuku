//! Makes real PDF files. Download the compiler first with `node engines/install.mjs tectonic latex`, then run
//! `cargo test -p fuku-latex -- --ignored`.

use std::{path::Path, sync::LazyLock};

use fuku_latex::{Latex, Outside, Pdf, Problem, Source, prepare};

static LATEX: LazyLock<Latex> = LazyLock::new(|| {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    // Names of users often have letters that are not in every character set.
    Latex::new(
        &root.join("engines"),
        root.join("target/latex cache – Nguyễn"),
    )
});

const PICTURE: &[u8] = include_bytes!("picture.png");

struct Outer;

impl Outside for Outer {
    fn citation(&mut self, _: &str) -> Option<String> {
        Some("\\fukucite{1}{12-15}{dòng 12–15}".into())
    }
    fn picture(&mut self, _: &str) -> Result<(String, Vec<u8>), String> {
        Ok(("png".into(), PICTURE.into()))
    }
    fn diagram(&mut self, _: &str, _: &str) -> Result<(Vec<u8>, f32), String> {
        Ok((PICTURE.into(), 900.0))
    }
}

fn compile(text: &str) -> Result<Pdf, Vec<Problem>> {
    LATEX.compile(&prepare(text, &mut Outer)?, "")
}

/// Compiles text that has not been checked.
fn unchecked(text: &str) -> Problem {
    let source = Source {
        text: text.into(),
        ..Source::default()
    };
    LATEX.compile(&source, "").unwrap_err().remove(0)
}

#[test]
#[ignore = "needs the compiler"]
fn documents_can_use_what_the_agent_is_told() {
    let text = include_str!("everything.tex");
    let end = "\\begin{sources}\n\\fukusource{1}{12-15}{a/b\\_c.txt}\n\\end{sources}\n";
    let source = prepare(text, &mut Outer).unwrap_or_else(|problems| panic!("{problems:#?}"));
    let pdf = LATEX
        .compile(&source, end)
        .unwrap_or_else(|problems| panic!("{problems:#?}"));
    assert_eq!(pdf.remarks, []);
    assert!(pdf.data.starts_with(b"%PDF"));
    if let Some(file) = std::env::var_os("KEEP") {
        std::fs::write(file, pdf.data).unwrap();
    }
}

#[test]
#[ignore = "needs the compiler"]
fn problems_are_found_in_the_text() {
    let problem = compile("Một\n\n$\\frac{1}{2$\n").unwrap_err().remove(0);
    assert_eq!(problem.line, Some(3), "{problem}");
    let pdf = compile("Một 🙂 \\ref{không có}\n\n\\mbox{\\rule{500pt}{2pt}}\n\nHết").unwrap();
    assert_eq!(pdf.remarks.len(), 3, "{:?}", pdf.remarks);
    let lines: Vec<_> = pdf.remarks.iter().map(|remark| remark.line).collect();
    assert_eq!(lines, [Some(1), Some(3), Some(1)]);
}

#[test]
#[ignore = "needs the compiler"]
fn the_style_keeps_drawings_from_reading_files() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("secret.txt");
    std::fs::write(&file, "1 2\n3 4\n").unwrap();
    let file = file.to_str().unwrap().replace('\\', "/");
    for text in [
        format!("\\begin{{tikzpicture}}\\draw plot file {{{file}}};\\end{{tikzpicture}}"),
        format!(
            "\\begin{{tikzpicture}}\\begin{{axis}}\\addplot table {{{file}}};\\end{{axis}}\\end{{tikzpicture}}"
        ),
        format!(
            "\\begin{{tikzpicture}}\\begin{{axis}}\\addplot file {{{file}}};\\end{{axis}}\\end{{tikzpicture}}"
        ),
        format!(
            "\\begin{{tikzpicture}}\\begin{{axis}}[xticklabels from table={{{file}}}{{1}}]\\addplot coordinates {{(1,2)}};\\end{{axis}}\\end{{tikzpicture}}"
        ),
    ] {
        let problem = unchecked(&text);
        assert!(
            problem.text.contains("cannot be read from files"),
            "{problem} in {text}"
        );
    }
}

#[test]
#[ignore = "needs the compiler"]
fn damaged_files_of_latex_are_made_again() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let cache = tempfile::tempdir().unwrap();
    let latex = Latex::new(&root.join("engines"), cache.path().into());
    let source = prepare("Một", &mut Outer).unwrap();
    latex.compile(&source, "").unwrap();
    let formats = cache.path().join("formats");
    let file = std::fs::read_dir(&formats).unwrap().next().unwrap();
    let file = file.unwrap().path();
    let good = std::fs::read(&file).unwrap();
    // Without the checksums, as in the versions before there were any, and with them.
    std::fs::write(cache.path().join("formats.txt"), "").unwrap();
    for end in [good.len() / 2, 0] {
        std::fs::write(&file, &good[..end]).unwrap();
        latex.compile(&source, "").unwrap();
        assert_eq!(std::fs::read(&file).unwrap().len(), good.len());
        assert_eq!(std::fs::read_dir(&formats).unwrap().count(), 1);
    }
    // A mistake in the document does not cost that time.
    let wrong = Source {
        text: "\\nothing".into(),
        ..Source::default()
    };
    let start = std::time::Instant::now();
    assert!(latex.compile(&wrong, "").is_err());
    assert!(start.elapsed().as_secs() < 5);
}
