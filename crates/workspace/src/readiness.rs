//! What to look at before a document leaves the team. It brings together what the other checks find, with the places.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
    fs,
    path::PathBuf,
    sync::LazyLock,
};

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::{
    Citation, Now, OWN, Project, Result, Stand,
    checks::{
        ID, Line, VAGUE, absent, compare, defined, repeated, short, specification, undefined,
    },
    documents::SLIDES,
};

const ACCEPTED: &str = "accepted.json";
/// How many of a kind the agent reads at once.
const MOST_TOLD: usize = 30;

/// What a check looks for, in the order in which the user sees them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Matter {
    /// Nobody has answered it.
    Question,
    /// Notes beside the document.
    Comment,
    Conflict,
    /// A source says something else now.
    Outdated,
    /// It was written for what a requirement said before.
    Stale,
    /// Words that only hold a place, such as TBD.
    Leftover,
    /// Ids that nothing describes.
    Lost,
    Repeated,
    /// Rows with an empty cell.
    Empty,
    Diagram,
    /// The agent has assumed it.
    Assumed,
    /// Requirements without a test.
    Untested,
    /// Tests without a requirement.
    Loose,
    Unclear,
    Term,
    /// Parts that a specification should have.
    Absent,
    Slide,
}

impl Matter {
    /// Whether a reader outside of the team would stumble over it. The others are a matter of quality.
    fn serious(self) -> bool {
        self < Self::Assumed
    }

    fn name(self) -> &'static str {
        match self {
            Self::Question => "Open questions",
            Self::Comment => "Comments beside the document",
            Self::Conflict => "Contradictions that nobody has decided",
            Self::Outdated => "Sources that have changed since",
            Self::Stale => "Written for an older version of a requirement",
            Self::Leftover => "Placeholders",
            Self::Lost => "IDs that no document describes",
            Self::Repeated => "IDs used more than once",
            Self::Empty => "Table rows with empty cells",
            Self::Diagram => "Diagrams to correct",
            Self::Assumed => "Assumptions that nobody has confirmed",
            Self::Untested => "Requirements without a test",
            Self::Loose => "Tests without a requirement",
            Self::Unclear => "Unclear requirements and vague words",
            Self::Term => "Words that differ from the terms of the project",
            Self::Absent => "Parts that an SRS should have",
            Self::Slide => "Slides that are hard to follow",
        }
    }
}

/// One thing to look at.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Finding {
    pub text: String,
    /// The chapter.
    pub place: String,
    /// The heading or the row that it is about, when that has an id.
    pub id: String,
    /// Words that stand there. Without these and an id, there is no place to show.
    pub quote: String,
    /// The user has said that it can stay.
    pub accepted: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Checked {
    pub matter: Matter,
    pub serious: bool,
    /// Whether there was anything to compare with. Without tests in the project, nobody can say which are missing.
    pub possible: bool,
    pub findings: Vec<Finding>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
struct Accepted {
    matter: Matter,
    text: String,
}

/// A line with the chapter that it stands in.
struct Placed<'a> {
    chapter: &'a str,
    line: &'a Line,
}

impl Placed<'_> {
    /// The words of a row stand in cells of their own, so only those of one cell can be found.
    fn finding(&self, text: String) -> Finding {
        let cells = self.line.text.split(" | ").map(str::trim);
        let longest = cells.max_by_key(|cell| cell.chars().count());
        Finding {
            text,
            place: self.chapter.into(),
            id: defined(self.line).unwrap_or_default().into(),
            quote: longest.unwrap_or_default().into(),
            accepted: false,
        }
    }
}

fn placed(lines: &[Line]) -> Vec<Placed<'_>> {
    let mut chapter = "";
    let place = |line| {
        let line: &Line = line;
        if line.heading() {
            chapter = &line.text;
        }
        Placed { chapter, line }
    };
    lines.iter().map(place).collect()
}

/// Words that the writer wanted to replace.
fn leftover(text: &str) -> Option<&str> {
    static LEFT: LazyLock<Regex> = LazyLock::new(|| {
        let marks = r"\b(?:TBD|TBC|TODO|FIXME)\b|\?{3,}|(?i:lorem ipsum)";
        let blanks = r"[\[<](?i:điền|insert|your)\b[^\]>\n]{0,80}[\]>]";
        Regex::new(&format!("{marks}|{blanks}")).unwrap()
    });
    LEFT.find(text).map(|found| found.as_str())
}

/// Each id at the first place that mentions it.
fn mentioned<'a>(ids: impl IntoIterator<Item = &'a String>, all: &[Placed]) -> Vec<Finding> {
    let find = |id: &&String| {
        let mentions = |line: &Line| ID.find_iter(&line.text).any(|found| found.as_str() == *id);
        let place = all.iter().find(|one| mentions(one.line))?;
        Some(Finding {
            text: (*id).clone(),
            quote: (*id).clone(),
            ..place.finding(String::new())
        })
    };
    ids.into_iter().filter_map(|id| find(&id)).collect()
}

impl Project {
    fn accepted_file(&self) -> PathBuf {
        self.files.root().join(OWN).join(ACCEPTED)
    }

    /// What the user has accepted in each document.
    fn accepted(&self) -> BTreeMap<String, BTreeSet<Accepted>> {
        let data = fs::read(self.accepted_file()).ok();
        let kept = data.and_then(|data| serde_json::from_slice(&data).ok());
        kept.unwrap_or_default()
    }

    fn write_accepted(&self, all: &BTreeMap<String, BTreeSet<Accepted>>) -> Result<()> {
        let data = serde_json::to_vec(all).map_err(|error| error.to_string())?;
        fs::write(self.accepted_file(), data)
            .map_err(|error| format!("Không ghi được điều bạn đã chấp nhận: {error}"))
    }

    /// Everything that was looked at in the newest version of a document, also what is in order.
    pub fn readiness(&self, name: &str) -> Result<Vec<Checked>> {
        let lines = self.lines_without_sources(name, None)?;
        let document = self.documents.load(name, None)?;
        let all = placed(&lines);
        let mut found: Vec<Checked> = Vec::new();
        let mut add = |matter: Matter, possible: bool, findings: Vec<Finding>| {
            found.push(Checked {
                matter,
                serious: matter.serious(),
                possible,
                findings,
            });
        };

        let points = self.open_points(name)?.into_iter();
        let (assumed, asked): (Vec<_>, Vec<_>) = points.partition(|point| point.remark);
        for (matter, points) in [(Matter::Question, asked), (Matter::Assumed, assumed)] {
            let points = points.into_iter().map(|point| Finding {
                quote: point.text.clone(),
                // The row stands behind the chapter.
                place: point.place.split(" · ").next().unwrap_or_default().into(),
                text: point.text,
                ..Finding::default()
            });
            add(matter, true, points.collect());
        }
        let comments = self.documents.comments(name).into_iter();
        let comments = comments.map(|comment| Finding {
            text: comment.text,
            quote: comment.quote,
            ..Finding::default()
        });
        add(Matter::Comment, true, comments.collect());

        let cited: BTreeSet<String> = Citation::all(&document.text).map(|one| one.path).collect();
        let conflicts = self.conflicts();
        let open = conflicts.iter().filter(|one| {
            let mut sides = one.recorded.conflict.sides.iter();
            one.recorded.stand == Stand::Open
                && sides.any(|side| side.source == name || cited.contains(&side.source))
        });
        let open = open.map(|one| {
            let conflict = &one.recorded.conflict;
            let says: BTreeSet<&str> = conflict.sides.iter().map(|side| &side.says[..]).collect();
            let says: Vec<&str> = says.into_iter().collect();
            let own = conflict.sides.iter().find(|side| side.source == name);
            Finding {
                text: format!("{} ({})", conflict.about, says.join(" / ")),
                quote: own.map(|side| side.quote.clone()).unwrap_or_default(),
                ..Finding::default()
            }
        });
        add(Matter::Conflict, !conflicts.is_empty(), open.collect());

        let outdated = self.documents.outdated(name, &self.files)?.into_iter();
        // One that has only moved still says the same.
        let changed = outdated.filter_map(|one| {
            let place = &one.source.place;
            let text = match &one.now {
                Now::Moved { .. } => return None,
                Now::Missing => format!("Không còn đọc được {}", place.path),
                Now::Changed { text } => format!(
                    "{}: trước là \"{}\", nay là \"{}\"",
                    place.path,
                    short(&one.source.text),
                    short(text)
                ),
            };
            Some(Finding {
                text,
                ..Finding::default()
            })
        });
        add(Matter::Outdated, !cited.is_empty(), changed.collect());

        let left = all.iter().filter_map(|one| {
            let words = leftover(&one.line.text)?;
            Some(Finding {
                quote: words.into(),
                ..one.finding(short(&one.line.text))
            })
        });
        add(Matter::Leftover, true, left.collect());

        let terms = self.terms();
        let banned = terms.iter().any(|term| !term.avoid.is_empty());
        let wrong = self.wrong_words(&lines).into_iter().map(|text| Finding {
            quote: text.split('"').nth(1).unwrap_or_default().into(),
            text,
            ..Finding::default()
        });
        add(Matter::Term, banned, wrong.collect());

        // Slides only repeat what other documents say.
        if name.ends_with(SLIDES) {
            let remarks = self.proofread(name).into_iter().map(|text| Finding {
                text,
                ..Finding::default()
            });
            add(Matter::Slide, true, remarks.collect());
        } else {
            self.check_content(name, &lines, &all, &mut add);
            let problems = compare(&document.diagrams(), &lines);
            let problems = problems.into_iter().map(|text| Finding {
                text,
                ..Finding::default()
            });
            add(Matter::Diagram, true, problems.collect());
            if specification(name) {
                let missing = absent(&document.diagrams(), &lines);
                let missing = missing.into_iter().map(|text| Finding {
                    // How the agent writes a diagram does not matter to the user.
                    text: text.split(" (khối ").next().unwrap_or_default().into(),
                    ..Finding::default()
                });
                add(Matter::Absent, true, missing.collect());
            }
        }

        let accepted = self.accepted().remove(name).unwrap_or_default();
        for Checked {
            matter, findings, ..
        } in &mut found
        {
            let mut known = BTreeSet::new();
            findings.retain(|one| known.insert((one.text.clone(), one.place.clone())));
            for one in findings {
                one.accepted = accepted.contains(&Accepted {
                    matter: *matter,
                    text: one.text.clone(),
                });
            }
        }
        found.sort_by_key(|one| one.matter);
        Ok(found)
    }

    /// Ids, rows, requirements and tests.
    fn check_content(
        &self,
        name: &str,
        lines: &[Line],
        all: &[Placed],
        add: &mut impl FnMut(Matter, bool, Vec<Finding>),
    ) {
        let tracing = self.tracing();
        let known: BTreeSet<&str> = tracing.items.iter().map(|one| &one.about.id[..]).collect();
        // Another document may describe what this one only mentions.
        let mut lost: BTreeSet<String> = undefined(lines).into_iter().collect();
        lost.retain(|id| !known.contains(&id[..]));
        let loose = tracing
            .loose
            .iter()
            .filter(|one| one.about.document == name);
        lost.extend(loose.clone().flat_map(|one| one.missing.clone()));
        add(Matter::Lost, true, mentioned(&lost, all));
        add(Matter::Repeated, true, mentioned(&repeated(lines), all));
        let empty = all.iter().filter(|one| one.line.lacks_something());
        let empty = empty.map(|one| one.finding(short(&one.line.text)));
        add(Matter::Empty, true, empty.collect());

        let of = |id: &str, name: &str| format!("{id} {name}").trim().to_string();
        let here = |id: &str, text: String| Finding {
            text,
            id: id.into(),
            ..Finding::default()
        };
        // A document with tests is checked against the requirements that it is about.
        let mut about: BTreeSet<&str> = BTreeSet::new();
        let (mut stale, mut tests) = (Vec::new(), false);
        for item in &tracing.items {
            for link in item.links.iter().filter(|link| link.from.document == name) {
                if link.test {
                    tests = true;
                    about.insert(&item.about.document);
                }
                if link.since.is_some() {
                    let text =
                        format!("{} viết theo {} trước khi đổi", link.from.id, item.about.id);
                    stale.push(here(&link.from.id, text));
                }
            }
        }
        let own = tracing.items.iter().any(|one| one.about.document == name);
        tests |= loose.clone().any(|one| one.test);
        if own || tests {
            add(Matter::Stale, true, stale);
            let wanted = tracing.items.iter().filter(|item| {
                let document = &item.about.document[..];
                item.testable
                    && (document == name || about.contains(document))
                    && !item.links.iter().any(|link| link.test)
            });
            let untested = wanted.map(|item| {
                let text = of(&item.about.id, &item.about.name);
                if item.about.document == name {
                    here(&item.about.id, text)
                } else {
                    here("", format!("{text} ({})", item.about.document))
                }
            });
            let possible = tracing.tests > 0;
            let untested = if possible { untested.collect() } else { vec![] };
            add(Matter::Untested, possible, untested);
        }
        if tests {
            let lost = loose.filter(|one| one.test && one.missing.is_empty());
            let lost = lost.map(|one| here(&one.about.id, of(&one.about.id, &one.about.name)));
            add(Matter::Loose, true, lost.collect());
        }

        let weak = self.weak_requirements(name).into_iter().map(|text| {
            let id = text.split(": ").next().unwrap_or_default().to_string();
            here(&id, text)
        });
        let mut weak: Vec<Finding> = weak.collect();
        let told: BTreeSet<String> = weak.iter().map(|one| one.id.clone()).collect();
        for one in all {
            let text = one.line.text.to_lowercase();
            let word = VAGUE.iter().find(|word| text.contains(*word));
            let known = defined(one.line).is_some_and(|id| told.contains(id));
            if let Some(word) = word.filter(|_| !known) {
                weak.push(one.finding(format!("\"{word}\": {}", short(&one.line.text))));
            }
        }
        add(Matter::Unclear, true, weak);
    }

    /// The user says that these can stay, or that they can not after all.
    pub fn accept_findings(
        &self,
        name: &str,
        matter: Matter,
        texts: Vec<String>,
        accepted: bool,
    ) -> Result<()> {
        let now = self.readiness(name)?;
        let mut all = self.accepted();
        let mut mine = all.remove(name).unwrap_or_default();
        for text in texts {
            let one = Accepted { matter, text };
            if accepted {
                mine.insert(one);
            } else {
                mine.remove(&one);
            }
        }
        // What was corrected is new when it comes back.
        mine.retain(|known| {
            let same = |one: &&Checked| one.matter == known.matter;
            let found = now.iter().filter(same).flat_map(|one| &one.findings);
            found.into_iter().any(|one| one.text == known.text)
        });
        if !mine.is_empty() {
            all.insert(name.into(), mine);
        }
        self.write_accepted(&all)
    }

    /// What was accepted stays with the document.
    pub(crate) fn rename_in_accepted(&self, name: &str, new: &str) -> Result<()> {
        let mut all = self.accepted();
        let Some(mine) = all.remove(name) else {
            return Ok(());
        };
        all.insert(new.into(), mine);
        self.write_accepted(&all)
    }

    /// The same for the agent.
    pub(crate) fn describe_readiness(&self, name: &str) -> Result<String> {
        let mut told = String::new();
        let mut fine = Vec::new();
        let mut skipped = Vec::new();
        for one in self.readiness(name)? {
            let open: Vec<&Finding> = one.findings.iter().filter(|one| !one.accepted).collect();
            let title = one.matter.name();
            if !one.possible {
                skipped.push(title);
                continue;
            }
            if open.is_empty() {
                fine.push(title);
                continue;
            }
            let weight = if one.serious {
                "to settle before"
            } else {
                "worth a look"
            };
            let _ = writeln!(told, "{title} ({}, {weight}):", open.len());
            for finding in open.iter().take(MOST_TOLD) {
                let place = if finding.place.is_empty() {
                    String::new()
                } else {
                    format!(" [{}]", finding.place)
                };
                let _ = writeln!(told, "- {}{place}", finding.text);
            }
            if open.len() > MOST_TOLD {
                let _ = writeln!(told, "- and {} more", open.len() - MOST_TOLD);
            }
        }
        if told.is_empty() {
            told.push_str("Nothing is left to do.\n");
        }
        let _ = writeln!(told, "In order: {}", fine.join("; "));
        if !skipped.is_empty() {
            let _ = writeln!(
                told,
                "Could not be checked, as the project has nothing to compare with: {}",
                skipped.join("; ")
            );
        }
        Ok(told)
    }
}

#[cfg(test)]
mod tests {
    use std::{
        sync::Arc,
        time::{Duration, SystemTime},
    };

    use super::*;
    use crate::{Comment, Conflict, Side, Term};

    fn project(documents: &[(&str, &str)]) -> (tempfile::TempDir, Arc<Project>) {
        let folder = tempfile::tempdir().unwrap();
        let project = Project::open(folder.path(), None).unwrap();
        for (name, text) in documents {
            let saved = project.documents.save(name, text, &project.files);
            saved.unwrap();
        }
        (folder, project)
    }

    fn open(project: &Project, name: &str, matter: Matter) -> Vec<String> {
        let all = project.readiness(name).unwrap();
        let found = all.into_iter().filter(|one| one.matter == matter);
        let findings = found.flat_map(|one| one.findings);
        let open = findings.filter(|one| !one.accepted);
        open.map(|one| one.text).collect()
    }

    const SRS: &str = "# Yêu cầu\n\n| Mã | Yêu cầu |\n|---|---|\n\
        | FR01 | Khi khách bấm Đặt lịch, hệ thống phải gửi mã OTP tới số điện thoại đã nhập |\n\
        | FR02 | Khi khách bấm Hủy lịch, hệ thống phải hỏi lại một lần rồi mới hủy |\n\
        | FR03 | |\n\n# Ghi chú\n\nGiờ mở cửa: TBD. Theo FR09, lịch giữ 20 phút (Giả định, cần xác nhận).\n\n\
        # Điểm cần xác nhận\n\n- Ai được duyệt lịch?\n";

    #[test]
    fn everything_that_is_left_is_found_with_its_place() {
        let (_folder, project) = project(&[("Yêu cầu.docx", SRS)]);
        let found = |matter| open(&project, "Yêu cầu.docx", matter);
        assert_eq!(found(Matter::Question), ["Ai được duyệt lịch?"]);
        assert_eq!(found(Matter::Assumed).len(), 1);
        assert_eq!(found(Matter::Leftover).len(), 1);
        assert_eq!(found(Matter::Lost), ["FR09"]);
        assert_eq!(found(Matter::Empty).len(), 1);
        let all = project.readiness("Yêu cầu.docx").unwrap();
        let of = |matter| all.iter().find(|one| one.matter == matter).unwrap();
        let lost = &of(Matter::Lost).findings[0];
        assert_eq!((&lost.place[..], &lost.quote[..]), ("Ghi chú", "FR09"));
        assert_eq!(of(Matter::Empty).findings[0].id, "FR03");
        // Nothing to compare with is not the same as nothing wrong.
        for matter in [
            Matter::Untested,
            Matter::Conflict,
            Matter::Term,
            Matter::Outdated,
        ] {
            assert!(!of(matter).possible, "{matter:?}");
        }
        assert!(all.is_sorted_by_key(|one| one.matter));
    }

    #[test]
    fn tests_and_requirements_are_checked_from_both_sides() {
        let tests = "# Đặt lịch\n\n| Mã | Yêu cầu | Các bước | Kết quả |\n|---|---|---|---|\n\
            | TC_01 | FR01 | Bấm Đặt lịch | Có OTP |\n| TC_02 | Chung | Mở trang | Trang hiện |\n";
        let (folder, project) = project(&[("Yêu cầu.docx", SRS), ("Test.xlsx", tests)]);
        let untested = open(&project, "Yêu cầu.docx", Matter::Untested);
        assert_eq!(untested.len(), 2, "{untested:?}");
        assert!(untested[0].starts_with("FR02"), "{untested:?}");
        let untested = open(&project, "Test.xlsx", Matter::Untested);
        assert!(untested[0].ends_with("(Yêu cầu.docx)"), "{untested:?}");
        let loose = open(&project, "Test.xlsx", Matter::Loose);
        assert!(
            loose.len() == 1 && loose[0].starts_with("TC_02"),
            "{loose:?}"
        );
        // FR01 is described elsewhere.
        assert!(open(&project, "Test.xlsx", Matter::Lost).is_empty());
        assert!(open(&project, "Test.xlsx", Matter::Stale).is_empty());
        // The next version comes some minutes later.
        for (name, minutes) in [("Yêu cầu.docx", 20), ("Test.xlsx", 10)] {
            let path = folder.path().join(".fuku/documents").join(name);
            let time = SystemTime::now() - Duration::from_secs(minutes * 60);
            let file = fs::File::options().write(true).open(path.join("0001.md"));
            file.unwrap().set_modified(time).unwrap();
        }
        let changed = SRS.replace("mã OTP", "email");
        project.documents.next_turn();
        let saved = project
            .documents
            .save("Yêu cầu.docx", &changed, &project.files);
        saved.unwrap();
        let stale = open(&project, "Test.xlsx", Matter::Stale);
        assert_eq!(stale, ["TC_01 viết theo FR01 trước khi đổi"]);
    }

    #[test]
    fn comments_conflicts_and_terms_count() {
        let (folder, project) = project(&[(
            "Ghi chú.docx",
            "# Lịch\n\nGiữ lịch 20 phút cho mỗi booking.\n",
        )]);
        fs::write(folder.path().join("a.txt"), "Giữ lịch 30 phút.\n").unwrap();
        let note = Comment {
            quote: "20 phút".into(),
            text: "Hỏi lại khách".into(),
            by: None,
            correction: None,
        };
        project.comment("Ghi chú.docx", vec![note]).unwrap();
        let term = Term {
            name: "lịch hẹn".into(),
            avoid: vec!["booking".into()],
            ..Term::default()
        };
        project.save_terms(vec![term]).unwrap();
        let side = |source: &str, quote: &str, says: &str| Side {
            source: source.into(),
            quote: quote.into(),
            says: says.into(),
        };
        let conflict = Conflict {
            about: "Thời gian giữ lịch".into(),
            sides: vec![
                side("a.txt", "Giữ lịch 30 phút", "30 phút"),
                side("Ghi chú.docx", "Giữ lịch 20 phút", "20 phút"),
            ],
            effect: String::new(),
            proposal: String::new(),
            serious: false,
        };
        project.add_conflicts(vec![conflict]).unwrap();
        let found = |matter| open(&project, "Ghi chú.docx", matter);
        assert_eq!(found(Matter::Comment), ["Hỏi lại khách"]);
        assert_eq!(
            found(Matter::Conflict),
            ["Thời gian giữ lịch (20 phút / 30 phút)"]
        );
        assert_eq!(found(Matter::Term).len(), 1);
    }

    #[test]
    fn what_the_user_accepts_stays_accepted_until_it_is_gone() {
        let (_folder, project) = project(&[("Yêu cầu.docx", SRS)]);
        let (name, lost) = ("Yêu cầu.docx", || vec!["FR09".to_string()]);
        project
            .accept_findings(name, Matter::Lost, lost(), true)
            .unwrap();
        assert!(open(&project, name, Matter::Lost).is_empty());
        assert!(!project.describe_readiness(name).unwrap().contains("- FR09"));
        project.rename_document(name, "SRS mới.docx").unwrap();
        let name = "SRS mới.docx";
        assert!(open(&project, name, Matter::Lost).is_empty());
        project
            .accept_findings(name, Matter::Lost, lost(), false)
            .unwrap();
        assert_eq!(open(&project, name, Matter::Lost), ["FR09"]);
        // Only what was really found can be accepted.
        let other = vec!["FR77".to_string()];
        project
            .accept_findings(name, Matter::Lost, other, true)
            .unwrap();
        assert!(project.accepted().is_empty());
    }

    #[test]
    fn words_that_hold_a_place_are_known() {
        for text in [
            "Giờ mở cửa: TBD",
            "Giá ??? đồng",
            "[Điền tên khách hàng]",
            "TODO",
        ] {
            assert!(leftover(text).is_some(), "{text}");
        }
        for text in ["Bấm [Nhập lại]", "Ai duyệt??", "Danh sách todo"] {
            assert_eq!(leftover(text), None);
        }
    }
}
