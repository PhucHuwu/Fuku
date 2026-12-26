//! Finds the fonts of a Word file on this computer, since LaTeX needs their files.

use std::{
    collections::HashMap,
    env, fs,
    io::{Read as _, Seek as _, SeekFrom},
    path::{Path, PathBuf},
    sync::OnceLock,
};

/// How deep the folders of fonts lie in each other.
const DEEPEST: usize = 4;
/// Tables with the names in a font are a few hundred kilobytes at most.
const LARGEST: usize = 4 << 20;
/// Fonts whose letters are as wide as those of another one, or that at least look like them.
const LIKE: [(&str, &[&str]); 12] = [
    ("times new roman", &["Liberation Serif", "Tinos"]),
    ("arial", &["Liberation Sans", "Arimo", "Helvetica"]),
    ("calibri", &["Carlito"]),
    ("calibri light", &["Calibri", "Carlito"]),
    ("cambria", &["Caladea"]),
    ("courier new", &["Liberation Mono", "Cousine"]),
    ("consolas", &["Courier New", "Liberation Mono"]),
    ("helvetica", &["Arial", "Liberation Sans"]),
    ("aptos", &["Calibri", "Carlito"]),
    ("segoe ui", &["Tahoma", "DejaVu Sans"]),
    ("tahoma", &["Verdana", "DejaVu Sans"]),
    ("verdana", &["DejaVu Sans"]),
];
/// Parts of the names of fonts with serifs.
const SERIFS: [&str; 12] = [
    "times",
    "serif",
    "roman",
    "georgia",
    "garamond",
    "cambria",
    "book",
    "palatino",
    "century",
    "constantia",
    "baskerville",
    "song",
];

/// How high letters reach and how far down, as parts of their size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Metric {
    pub up: f32,
    pub down: f32,
}

/// Of Times New Roman, which the fonts that come with Fuku are made after.
pub(super) const USUAL: Metric = Metric {
    up: 0.933,
    down: 0.216,
};

/// A font in a file, which can hold several.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Face {
    pub file: PathBuf,
    pub index: usize,
    metric: Metric,
}

/// The faces with the name of one font: regular, bold, italic, and bold and italic.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Family {
    pub faces: [Option<Face>; 4],
}

impl Family {
    pub fn metric(&self) -> Metric {
        let first = self.faces.iter().flatten().next();
        first.map_or(USUAL, |face| face.metric)
    }
}

/// Everything that is installed, by the names of the fonts in small letters.
pub(super) struct Fonts(HashMap<String, Family>);

impl Fonts {
    /// Of this computer. They are looked for once.
    pub fn installed() -> &'static Self {
        static FONTS: OnceLock<Fonts> = OnceLock::new();
        FONTS.get_or_init(|| Self::in_folders(&folders()))
    }

    fn in_folders(folders: &[PathBuf]) -> Self {
        let mut fonts = Self(HashMap::new());
        for folder in folders {
            fonts.search(folder, DEEPEST);
        }
        fonts
    }

    fn search(&mut self, folder: &Path, depth: usize) {
        let entries = fs::read_dir(folder).into_iter().flatten().flatten();
        let mut paths: Vec<PathBuf> = entries.map(|entry| entry.path()).collect();
        paths.sort();
        for path in paths {
            if path.is_dir() {
                if depth > 0 {
                    self.search(&path, depth - 1);
                }
                continue;
            }
            let end = path.extension().and_then(|end| end.to_str());
            let end = end.unwrap_or_default().to_ascii_lowercase();
            if matches!(&end[..], "ttf" | "otf" | "ttc" | "otc") {
                self.add(&path);
            }
        }
    }

    fn add(&mut self, path: &Path) {
        for (index, found) in read(path).unwrap_or_default().into_iter().enumerate() {
            let Some(Named {
                family,
                kind,
                metric,
            }) = found
            else {
                continue;
            };
            let faces = &mut self.0.entry(family.to_lowercase()).or_default().faces;
            // The first folder counts, such as that of the system.
            faces[kind].get_or_insert(Face {
                file: path.into(),
                index,
                metric,
            });
        }
    }

    /// The font with this name, or one that looks like it.
    pub fn find(&self, name: &str) -> Option<&Family> {
        let known = |name: &str| {
            let family = self.0.get(&name.to_lowercase())?;
            family.faces[0].is_some().then_some(family)
        };
        let wanted = name.trim().to_lowercase();
        let like = LIKE.iter().find(|(own, _)| *own == wanted);
        let like = like.map_or(&[][..], |(_, like)| *like);
        let serif = SERIFS.iter().any(|part| wanted.contains(part));
        let usual = if serif {
            ["Times New Roman", "Liberation Serif"]
        } else {
            ["Arial", "Liberation Sans"]
        };
        known(&wanted)
            .or_else(|| like.iter().find_map(|name| known(name)))
            .or_else(|| usual.iter().find_map(|name| known(name)))
    }
}

/// Where systems and Office keep their fonts.
fn folders() -> Vec<PathBuf> {
    let in_folder = |name: &str, below: &str| Some(PathBuf::from(env::var_os(name)?).join(below));
    if cfg!(windows) {
        let all = [
            in_folder("WINDIR", "Fonts"),
            in_folder("LOCALAPPDATA", r"Microsoft\Windows\Fonts"),
            in_folder("LOCALAPPDATA", r"Microsoft\FontCache\4\CloudFonts"),
        ];
        return all.into_iter().flatten().collect();
    }
    let own =
        ["Library/Fonts", ".local/share/fonts", ".fonts"].map(|below| in_folder("HOME", below));
    let system = [
        "/System/Library/Fonts",
        "/Library/Fonts",
        "/Applications/Microsoft Word.app/Contents/Resources/DFonts",
        "/usr/share/fonts",
        "/usr/local/share/fonts",
    ];
    let system = system.into_iter().map(PathBuf::from);
    system.chain(own.into_iter().flatten()).collect()
}

/// What a font says about itself.
struct Named {
    family: String,
    /// The place among the faces of a family.
    kind: usize,
    metric: Metric,
}

struct Reader(fs::File);

impl Reader {
    fn bytes(&mut self, at: usize, length: usize) -> Option<Vec<u8>> {
        self.0.seek(SeekFrom::Start(at as u64)).ok()?;
        let mut data = vec![0; length.min(LARGEST)];
        self.0.read_exact(&mut data).ok()?;
        Some(data)
    }
}

fn short(data: &[u8], at: usize) -> Option<u16> {
    let bytes = data.get(at..at + 2)?;
    Some(u16::from_be_bytes(bytes.try_into().ok()?))
}

fn signed(data: &[u8], at: usize) -> Option<f32> {
    let bytes = data.get(at..at + 2)?;
    Some(i16::from_be_bytes(bytes.try_into().ok()?).into())
}

fn long(data: &[u8], at: usize) -> Option<usize> {
    let bytes = data.get(at..at + 4)?;
    Some(u32::from_be_bytes(bytes.try_into().ok()?) as usize)
}

/// The fonts in a file. Only the parts with their names are read, because the files are large and there are many.
fn read(path: &Path) -> Option<Vec<Option<Named>>> {
    let mut file = Reader(fs::File::open(path).ok()?);
    let start = file.bytes(0, 12)?;
    let places = if start.starts_with(b"ttcf") {
        let count = long(&start, 8)?.min(64);
        let list = file.bytes(12, count * 4)?;
        (0..count).filter_map(|one| long(&list, one * 4)).collect()
    } else {
        vec![0]
    };
    let fonts = places.into_iter().map(|place| face(&mut file, place));
    Some(fonts.collect())
}

fn face(file: &mut Reader, start: usize) -> Option<Named> {
    let count = usize::from(short(&file.bytes(start, 12)?, 4)?);
    let list = file.bytes(start + 12, count * 16)?;
    let mut table = |name: &[u8]| {
        let mut entries = list.chunks_exact(16);
        let entry = entries.find(|entry| entry.starts_with(name))?;
        file.bytes(long(entry, 8)?, long(entry, 12)?)
    };
    let (head, across) = (table(b"head")?, table(b"hhea")?);
    let units = f32::from(short(&head, 18).filter(|units| *units > 0)?);
    let [up, down, gap] = [4, 6, 8].map(|at| signed(&across, at).map(|part| part / units));
    let style = short(&head, 44)?;
    let family = name(&table(b"name")?)?;
    Some(Named {
        family,
        kind: usize::from(style & 0b11),
        metric: Metric {
            up: up? + gap?.max(0.0),
            down: down?.abs(),
        },
    })
}

/// The name of the font that Word shows.
fn name(table: &[u8]) -> Option<String> {
    const FAMILY: u16 = 1;
    const ENGLISH: u16 = 0x409;
    let (count, texts) = (short(table, 2)?, short(table, 4)?);
    let mut best: Option<(bool, String)> = None;
    for record in 0..usize::from(count) {
        let at = 6 + record * 12;
        let part = |offset: usize| short(table, at + offset);
        if part(6)? != FAMILY {
            continue;
        }
        let (platform, language) = (part(0)?, part(4)?);
        let from = usize::from(texts) + usize::from(part(10)?);
        let Some(text) = table.get(from..from + usize::from(part(8)?)) else {
            continue;
        };
        let text = if platform == 1 {
            text.iter().map(|byte| char::from(*byte)).collect()
        } else {
            let units = text
                .chunks_exact(2)
                .map(|pair| u16::from_be_bytes([pair[0], pair[1]]));
            String::from_utf16_lossy(&units.collect::<Vec<_>>())
        };
        let english = platform == 3 && language == ENGLISH;
        if best.as_ref().is_none_or(|(known, _)| english && !known) {
            best = Some((english, text));
        }
    }
    best.map(|(_, name)| name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fonts_are_found_by_their_names() {
        let own = Path::new(env!("CARGO_MANIFEST_DIR")).join("../diagram/fonts");
        let fonts = Fonts::in_folders(&[own]);
        assert!(!fonts.0.is_empty());
        for family in fonts.0.values() {
            let metric = family.metric();
            assert!((0.7..1.4).contains(&metric.up), "{metric:?}");
            assert!((0.1..0.6).contains(&metric.down), "{metric:?}");
        }
        assert_eq!(fonts.find("No such font"), None);
    }

    #[test]
    fn broken_files_are_left_out() {
        let folder = tempfile::tempdir().unwrap();
        for (name, data) in [("a.ttf", &b"ttcf"[..]), ("b.otf", &[0; 40]), ("c.ttc", b"")] {
            fs::write(folder.path().join(name), data).unwrap();
        }
        assert!(Fonts::in_folders(&[folder.path().into()]).0.is_empty());
    }
}
