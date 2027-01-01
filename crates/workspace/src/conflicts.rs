//! Places of the project that contradict each other. The agent finds them, Fuku makes sure that the quotes are real,
//! and the user decides what is right.

use std::{collections::HashSet, fmt::Write as _, fs};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{
    Files, OWN, Project, Result,
    comments::{Reader, seen},
    conversation::now,
    files::whereabouts,
    spelled::{Spelled, letters},
};

const CONFLICTS: &str = "conflicts.json";
const MOST_AT_ONCE: usize = 20;
const MOST_SIDES: usize = 6;
/// More than any project has. Settled ones are dropped first.
const MOST: usize = 500;

/// What one source says about something.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Side {
    /// Path of a file of the project or name of a document in Fuku
    pub source: String,
    /// The words that say it, copied word for word, short but enough to find them, without line numbers and [[sources]]
    pub quote: String,
    /// What this source says about the matter, in a few words in the language of the user, for example "10 ngày"
    pub says: String,
}

/// Something that sources say differently.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Conflict {
    /// What it is about, in a few words in the language of the user, for example "Thời gian học sinh giữ sách"
    pub about: String,
    /// Every place that says something about it, at least two that differ. The newest or most binding one first, then the one that differs from it most
    pub sides: Vec<Side>,
    /// Why it matters, one sentence in the language of the user
    #[serde(default)]
    pub effect: String,
    /// Which one is probably right and why, or who can decide it, one sentence in the language of the user
    #[serde(default)]
    pub proposal: String,
    /// Whether it has to be decided before the others. At most about a third of all, because a mark on everything says nothing
    #[serde(default)]
    pub serious: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stand {
    #[default]
    Open,
    /// The user has decided what is right.
    Settled,
    /// The user says that it is none.
    Dismissed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Recorded {
    pub id: u64,
    #[serde(flatten)]
    pub conflict: Conflict,
    #[serde(default)]
    pub stand: Stand,
    /// What the user has decided, in their words.
    #[serde(default)]
    pub decision: String,
    /// Seconds since 1970, when it was found or decided.
    pub time: u64,
}

/// Where the words of a side stand now.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Spot {
    /// Whether the source is a document in Fuku.
    pub document: bool,
    /// Passages of a file.
    pub range: Option<(usize, usize)>,
    /// The page, the sheet or the line, for the reader.
    pub place: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Disputed {
    #[serde(flatten)]
    pub recorded: Recorded,
    /// One for each side. Nothing when the words are not there any more.
    pub spots: Vec<Option<Spot>>,
}

/// What the user has decided about one of them.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Settling {
    pub id: u64,
    pub stand: Stand,
    pub decision: String,
}

/// Finds words in a file. They can go over several passages, as code does.
fn in_file(files: &Files, path: &str, quote: &str) -> Option<Spot> {
    let reading = files.read(path).ok()?;
    if reading.picture {
        return None;
    }
    let lines: Vec<String> = reading.passages.iter().map(|one| one.line()).collect();
    let single = lines.iter().position(|line| holds(line, quote));
    let (first, last) = match single {
        Some(at) => (at, at),
        None => {
            let text = lines.join("\n");
            let place = place_of(&text, quote)?;
            let line = |at: usize| text[..at].matches('\n').count();
            // A passage can have lines of its own.
            let ends = lines.iter().scan(0, |end, line| {
                *end += line.matches('\n').count() + 1;
                Some(*end)
            });
            let ends: Vec<usize> = ends.collect();
            let passage = |at: usize| ends.partition_point(|end| *end <= line(at));
            (passage(place.start), passage(place.end - 1))
        }
    };
    let (first, last) = (first + 1, last + 1);
    Some(Spot {
        document: false,
        range: Some((first, last)),
        place: whereabouts(Some(&reading), first, last),
    })
}

fn holds(text: &str, quote: &str) -> bool {
    place_of(text, quote).is_some()
}

fn place_of(text: &str, quote: &str) -> Option<std::ops::Range<usize>> {
    let spelled = Spelled::new(text);
    let place = spelled.all(quote).into_iter().next();
    place.map(|place| spelled.range(place))
}

/// The same place told by the same words, whoever found it.
fn key(Conflict { sides, .. }: &Conflict) -> Vec<(String, String)> {
    let mut all: Vec<_> = sides
        .iter()
        .map(|side| (side.source.clone(), letters(&side.quote)))
        .collect();
    all.sort();
    all
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Project {
    fn recorded(&self) -> Vec<Recorded> {
        let data = fs::read(self.files.root().join(OWN).join(CONFLICTS));
        let kept = data
            .ok()
            .and_then(|data| serde_json::from_slice(&data).ok());
        kept.unwrap_or_default()
    }

    fn write_conflicts(&self, all: &[Recorded]) -> Result<()> {
        let data = serde_json::to_vec(all).map_err(|error| error.to_string())?;
        fs::write(self.files.root().join(OWN).join(CONFLICTS), data)
            .map_err(|error| format!("Không ghi được danh sách mâu thuẫn: {error}"))
    }

    fn spot(&self, side: &Side) -> Option<Spot> {
        if !self.documents.newest().contains_key(&side.source) {
            return in_file(&self.files, &side.source, &side.quote);
        }
        let document = self.documents.load(&side.source, None).ok()?;
        let text = seen(&document);
        Reader::new(&text, document.latex()).quote(&side.quote)?;
        Some(Spot {
            document: true,
            range: None,
            place: String::new(),
        })
    }

    /// All that were found, those that matter most first.
    pub fn conflicts(&self) -> Vec<Disputed> {
        let mut all = self.recorded();
        all.sort_by_key(|one| (!one.conflict.serious, one.id));
        let show = |recorded: Recorded| Disputed {
            spots: recorded
                .conflict
                .sides
                .iter()
                .map(|side| self.spot(side))
                .collect(),
            recorded,
        };
        all.into_iter().map(show).collect()
    }

    pub fn settle_conflicts(&self, settled: &[Settling]) -> Result<()> {
        let mut all = self.recorded();
        for Settling {
            id,
            stand,
            decision,
        } in settled
        {
            if let Some(one) = all.iter_mut().find(|one| one.id == *id) {
                (one.stand, one.decision, one.time) = (*stand, decision.trim().into(), now());
            }
        }
        self.write_conflicts(&all)
    }

    /// They go on to know a document by its new name.
    pub(crate) fn rename_in_conflicts(&self, name: &str, new: &str) -> Result<()> {
        let mut all = self.recorded();
        let sides = all.iter_mut().flat_map(|one| &mut one.conflict.sides);
        let mut found = false;
        for side in sides.filter(|side| side.source == name) {
            side.source = new.into();
            found = true;
        }
        if found {
            self.write_conflicts(&all)
        } else {
            Ok(())
        }
    }

    /// Keeps what the agent has found, unless a quote is made up. Returns how many are kept, and an answer for the agent.
    pub(crate) fn add_conflicts(&self, found: Vec<Conflict>) -> Result<(usize, String)> {
        if found.is_empty() || found.len() > MOST_AT_ONCE {
            return Err(format!(
                "Save 1 to {MOST_AT_ONCE} contradictions at a time."
            ));
        }
        let mut all = self.recorded();
        let (mut kept, mut decided, mut problems) = (0, 0, String::new());
        for mut conflict in found {
            conflict.about = one_line(&conflict.about);
            for side in &mut conflict.sides {
                side.source = side.source.trim().into();
                side.quote = side.quote.trim().into();
                side.says = one_line(&side.says);
            }
            let wrong = self.wrong_with(&conflict);
            if !wrong.is_empty() {
                let _ = write!(problems, "\n- \"{}\": {}", conflict.about, wrong.join(" "));
                continue;
            }
            let known = all
                .iter_mut()
                .find(|one| key(&one.conflict) == key(&conflict));
            match known {
                Some(one) if one.stand != Stand::Open => decided += 1,
                Some(one) => {
                    one.conflict = conflict;
                    kept += 1;
                }
                None => {
                    all.push(Recorded {
                        id: all.iter().map(|one| one.id).max().unwrap_or(0) + 1,
                        conflict,
                        stand: Stand::Open,
                        decision: String::new(),
                        time: now(),
                    });
                    kept += 1;
                }
            }
        }
        while all.len() > MOST {
            let old = all.iter().position(|one| one.stand != Stand::Open);
            all.remove(old.unwrap_or(0));
        }
        if kept > 0 {
            self.write_conflicts(&all)?;
        }
        let mut answer = format!(
            "{kept} contradictions are on the page \"Mâu thuẫn\" (\"Contradictions\" in the English interface), where the user sees both quotes and decides."
        );
        if decided > 0 {
            let _ = write!(
                answer,
                " The user has already decided about {decided} others, so they stay as they are."
            );
        }
        if !problems.is_empty() {
            let _ = write!(
                answer,
                "\nNOT saved. Read the places again, correct them and save only these again:{problems}"
            );
        }
        Ok((kept, answer))
    }

    fn wrong_with(&self, conflict: &Conflict) -> Vec<String> {
        let mut wrong = Vec::new();
        let sides = &conflict.sides;
        if conflict.about.is_empty() || sides.iter().any(|side| side.says.is_empty()) {
            wrong.push("Say what it is about and what each source says.".into());
        }
        let places: HashSet<_> = key(conflict).into_iter().collect();
        if places.len() < 2 || places.len() != sides.len() || sides.len() > MOST_SIDES {
            wrong.push(format!("It needs 2 to {MOST_SIDES} different places."));
        }
        let first = sides.first().map(|side| letters(&side.says));
        if sides.iter().all(|side| Some(letters(&side.says)) == first) {
            wrong.push("All places say the same, so this is no contradiction.".into());
        }
        for side in sides {
            let known = self.documents.newest().contains_key(&side.source);
            if !known && let Err(problem) = self.files.read(&side.source) {
                wrong.push(format!("{}: {problem}", side.source));
            } else if self.spot(side).is_none() {
                wrong.push(format!(
                    "These words are not in {}, copy them word for word: {}",
                    side.source, side.quote
                ));
            }
        }
        wrong
    }

    /// What is known already, for the agent.
    pub(crate) fn describe_conflicts(&self) -> String {
        let mut text = String::new();
        for Disputed { recorded, spots } in self.conflicts() {
            let Recorded {
                conflict,
                stand,
                decision,
                ..
            } = recorded;
            let state = match stand {
                Stand::Open if spots.contains(&None) => {
                    "waits for the user, but a source has changed since. Look whether it still exists".into()
                }
                Stand::Open => "waits for the user".to_string(),
                Stand::Settled => format!("the user has decided: {}", one_line(&decision)),
                Stand::Dismissed => "the user says that this is no contradiction".into(),
            };
            let _ = writeln!(text, "- {} ({state})", conflict.about);
            for (side, spot) in conflict.sides.iter().zip(spots) {
                let gone = if spot.is_none() {
                    " (not there any more)"
                } else {
                    ""
                };
                let _ = writeln!(
                    text,
                    "  {}{gone}: {} – \"{}\"",
                    side.source,
                    side.says,
                    one_line(&side.quote)
                );
            }
        }
        if text.is_empty() {
            text = "No contradictions have been recorded yet.".into();
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn side(source: &str, quote: &str, says: &str) -> Side {
        Side {
            source: source.into(),
            quote: quote.into(),
            says: says.into(),
        }
    }

    fn conflict(about: &str, sides: &[Side]) -> Conflict {
        Conflict {
            about: about.into(),
            sides: sides.to_vec(),
            effect: String::new(),
            proposal: String::new(),
            serious: false,
        }
    }

    fn write(folder: &Path, name: &str, text: &str) {
        fs::write(folder.join(name), text).unwrap();
    }

    #[test]
    fn only_words_that_are_there_are_kept() {
        let folder = tempfile::tempdir().unwrap();
        write(
            folder.path(),
            "hop.txt",
            "1. Mượn\n- Giữ sách **14 ngày**.\n",
        );
        write(
            folder.path(),
            "loans.ts",
            "export const LIMITS = {\n  student: { days: 14 },\n  teacher: { days: 60 },\n};\n",
        );
        let project = Project::open(folder.path(), None).unwrap();
        let text = "# SRS\n\n## Quy tắc\n\n1. Học sinh giữ sách `10 ngày` [[hop.txt:2]].\n";
        project
            .documents
            .save("SRS.docx", text, &project.files)
            .unwrap();
        let days = [
            side("SRS.docx", "1. Học sinh giữ sách 10 ngày", "10 ngày"),
            side("hop.txt", "- giữ sách 14 ngày", "14 ngày"),
            side(
                "loans.ts",
                "student: { days: 14 },\n  teacher: { days: 60 }",
                "14 ngày",
            ),
        ];
        let made_up = [
            days[0].clone(),
            side("hop.txt", "giữ sách 15 ngày", "15 ngày"),
        ];
        let missing = [days[0].clone(), side("khong-co.txt", "x", "x")];
        let same = [days[1].clone(), days[2].clone()];
        let found = [&days[..], &made_up, &missing, &same, &days[..1]];
        let found = found.map(|sides| conflict("Giữ sách", sides)).to_vec();
        let (kept, answer) = project.add_conflicts(found).unwrap();
        assert_eq!(kept, 1);
        assert!(
            answer.contains("word for word: giữ sách 15 ngày"),
            "{answer}"
        );
        assert!(answer.contains("khong-co.txt: "), "{answer}");
        assert!(
            answer.contains("say the same") && answer.contains("2 to 6 different"),
            "{answer}"
        );
        assert!(project.add_conflicts(Vec::new()).is_err());

        let [shown] = &project.conflicts()[..] else {
            panic!("one is kept")
        };
        let spots: Vec<_> = shown
            .spots
            .iter()
            .flatten()
            .map(|spot| (spot.document, spot.range, &spot.place[..]))
            .collect();
        assert_eq!(
            spots,
            [
                (true, None, ""),
                (false, Some((2, 2)), "dòng 2"),
                (false, Some((2, 3)), "dòng 2–3")
            ]
        );
    }

    #[test]
    fn what_the_user_has_decided_stays() {
        let folder = tempfile::tempdir().unwrap();
        write(folder.path(), "a.txt", "Hủy trước 24 giờ.");
        write(folder.path(), "b.txt", "Hủy trước 12 giờ.");
        let project = Project::open(folder.path(), None).unwrap();
        project
            .documents
            .save("SRS.docx", "Hủy trước 6 giờ.", &project.files)
            .unwrap();
        let sides = [
            side("a.txt", "Hủy trước 24 giờ", "24"),
            side("b.txt", "Hủy trước 12 giờ", "12"),
        ];
        let third = [sides[0].clone(), side("SRS.docx", "Hủy trước 6 giờ", "6")];
        let mut serious = conflict("SRS và a", &third);
        serious.serious = true;
        assert!(project.describe_conflicts().contains("No contradictions"));
        project
            .add_conflicts(vec![conflict("Hạn hủy", &sides), serious])
            .unwrap();
        let named = || {
            project
                .conflicts()
                .iter()
                .map(|one| one.recorded.conflict.about.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(named(), ["SRS và a", "Hạn hủy"]);

        // Found again, in another order: better words for an open one, nothing for one that is decided.
        let turned = [sides[1].clone(), sides[0].clone()];
        project
            .add_conflicts(vec![conflict("Hạn hủy lịch", &turned)])
            .unwrap();
        assert_eq!(named(), ["SRS và a", "Hạn hủy lịch"]);
        let settled = Settling {
            id: 1,
            stand: Stand::Settled,
            decision: " 12 giờ ".into(),
        };
        project.settle_conflicts(&[settled]).unwrap();
        let (kept, answer) = project
            .add_conflicts(vec![conflict("Lại nữa", &sides)])
            .unwrap();
        assert!(
            kept == 0 && answer.contains("already decided about 1"),
            "{answer}"
        );
        assert!(
            project
                .describe_conflicts()
                .contains("Hạn hủy lịch (the user has decided: 12 giờ)")
        );

        project.rename_document("SRS.docx", "Đặc tả.docx").unwrap();
        assert!(project.conflicts()[0].spots.iter().all(Option::is_some));
        project
            .documents
            .save("Đặc tả.docx", "Hủy trước 24 giờ.", &project.files)
            .unwrap();
        assert_eq!(project.conflicts()[0].spots[1], None);
        let told = project.describe_conflicts();
        assert!(
            told.contains("a source has changed")
                && told.contains("Đặc tả.docx (not there any more): 6"),
            "{told}"
        );
    }
}
