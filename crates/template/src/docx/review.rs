//! Puts comments and tracked changes into a finished Word file, so that people can answer, accept and reject them there.

mod changes;
mod notes;
mod tokens;

use std::collections::{HashMap, HashSet};

use crate::{
    model::Result,
    ooxml::{
        dom::{Dom, Node},
        package::Package,
    },
};

/// Something that is said about words of a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    /// The words. Empty when it is about the whole file.
    pub quote: String,
    pub by: String,
    pub text: String,
}

/// Who has changed the file, and when: `2027-01-02T03:04:05Z`.
#[derive(Clone, Copy, Debug)]
pub struct Signed<'a> {
    pub by: &'a str,
    pub at: &'a str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reviewed {
    pub data: Vec<u8>,
    /// How many paragraphs and rows are different.
    pub changes: usize,
    /// How many notes are about words that the file does not have. They stand at its start.
    pub loose: usize,
}

/// Word keeps track of what is changed from here on. What it was before is that of an older file, if there is one.
pub fn write(data: &[u8], old: Option<&[u8]>, notes: &[Note], signed: Signed) -> Result<Reviewed> {
    let mut package = Package::open(data)?;
    let main = package.main_part()?;
    let root = package.root(&main)?;
    let changes = match old {
        Some(old) => changes::track(&mut package, &main, root, old, signed)?,
        None => 0,
    };
    let loose = notes::put(&mut package, &main, root, notes, signed.at)?;
    keep_track(&mut package, &main)?;
    Ok(Reviewed {
        data: package.save(),
        changes,
        loose,
    })
}

/// What stands before `trackRevisions` in the settings. Word only accepts them in this order.
const BEFORE: &str = "writeProtection view zoom removePersonalInformation removeDateAndTime doNotDisplayPageBoundaries displayBackgroundShape printPostScriptOverText printFractionalCharacterWidth printFormsData embedTrueTypeFonts embedSystemFonts saveSubsetFonts saveFormsData mirrorMargins alignBordersAndEdges bordersDoNotSurroundHeader bordersDoNotSurroundFooter gutterAtTop hideSpellingErrors hideGrammaticalErrors activeWritingStyle proofState formsDesign attachedTemplate linkStyles stylePaneFormatFilter stylePaneSortMethod documentType mailMerge revisionView";
const WORD: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const SETTINGS: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml";

/// What the next person changes is marked as well.
fn keep_track(package: &mut Package, main: &str) -> Result<()> {
    let part = match package.related(main, "settings") {
        Some(part) => part,
        None => {
            let empty = format!(r#"<w:settings xmlns:w="{WORD}"/>"#);
            let name = beside(main, "settings.xml");
            let name = package.add_part(&name, SETTINGS, empty.into_bytes());
            package.relate(main, "settings", &name);
            name
        }
    };
    let root = package.root(&part)?;
    let dom = &mut package.dom;
    for old in dom.children_named(root, "trackRevisions") {
        dom.detach(old);
    }
    let track = dom.create_named("w:trackRevisions");
    let before: HashSet<&str> = BEFORE.split(' ').collect();
    let children = dom.children(root).into_iter();
    match children.rev().find(|&one| before.contains(dom.name(one))) {
        Some(last) => dom.insert_after(track, last),
        None => dom.prepend(root, track),
    }
    Ok(())
}

/// The name of a part in the folder of another one.
fn beside(part: &str, name: &str) -> String {
    match part.rsplit_once('/') {
        Some((folder, _)) => format!("{folder}/{name}"),
        None => name.into(),
    }
}

/// Numbers that nothing in the file has yet.
struct Numbers(u32);

impl Numbers {
    fn after(dom: &Dom, root: Node) -> Self {
        let all = dom.descend(root, |_| false).into_iter();
        let all = all.filter_map(|one| dom.attr(one, "id")?.parse::<u32>().ok());
        Self(all.max().unwrap_or(0))
    }

    fn next(&mut self) -> String {
        self.0 += 1;
        self.0.to_string()
    }
}

/// Parts of the body that Word writes itself, such as a table of contents, and ends of sections. They only count as they
/// are in the newer file.
fn written_by_word(dom: &Dom, blocks: &[Node]) -> HashSet<Node> {
    let mut found = HashSet::new();
    // For each field that is open, whether it is a table of contents.
    let mut open: Vec<bool> = Vec::new();
    for &block in blocks {
        let mut own = open.contains(&true);
        for one in dom.find(block, &["fldChar", "instrText"]) {
            match (dom.name(one), dom.attr(one, "fldCharType")) {
                ("fldChar", Some("begin")) => open.push(false),
                ("fldChar", Some("end")) => drop(open.pop()),
                ("instrText", _) if dom.text(one).trim_start().starts_with("TOC") => {
                    if let Some(last) = open.last_mut() {
                        *last = true;
                    }
                    own = true;
                }
                _ => {}
            }
        }
        let section = dom.path(block, &["pPr", "sectPr"]).is_some();
        if own || section || !matches!(dom.name(block), "p" | "tbl") {
            found.insert(block);
        }
    }
    found
}

/// What the pictures of a file are, by the ids of their relationships.
type Pictures = HashMap<String, (String, Vec<u8>)>;

fn pictures(package: &Package, main: &str) -> Pictures {
    let all = package.relationships(main).into_iter();
    let all = all.filter(|one| one.kind == "image" && !one.is_link);
    all.filter_map(|one| {
        let data = package.bytes(&one.target).ok()?.to_vec();
        Some((one.id, (one.target, data)))
    })
    .collect()
}
