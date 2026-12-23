//! Lets an agent do one step of a document. Whatever it saves is kept, so a step can be repeated or continued later.

use std::sync::{Arc, Mutex, PoisonError};

use fuku_engine::{EngineError, Options, Session, Tool};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use thiserror::Error;

use crate::{
    pack::Pack,
    project::{Entry, Group, Outline, Planned, Project, Question, Target},
    prompt,
    source::Source,
    store::{Store, StoreError},
};

/// Longer sources are read in several calls, because engines cut long results.
const PAGE: usize = 20_000;
/// How often the agent is sent back when it stops without saving something usable.
const REMINDERS: usize = 2;
/// Limits what one section can cost when the agent never gets it right.
const MAX_ATTEMPTS: usize = 8;

/// A step of the work.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "step", rename_all = "lowercase")]
pub enum Job {
    /// Read the sources and find out what is unclear. Goes on to the outline when nothing is.
    Questions,
    Outline,
    /// Write all sections that do not exist yet.
    Write,
    /// Write one section again, following the user's wish.
    Rewrite {
        section: String,
        wish: String,
    },
}

/// What is going on, to be shown to the user.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Event {
    Reading {
        name: String,
        page: usize,
        pages: usize,
    },
    Asked {
        count: usize,
    },
    Outlined {
        count: usize,
    },
    Writing {
        section: String,
        title: String,
        done: usize,
        total: usize,
    },
    Saved {
        section: String,
    },
}

/// A failure whose message can be shown to the user as is.
#[derive(Debug, Error)]
pub enum AuthorError {
    #[error(transparent)]
    Engine(#[from] EngineError),
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("Hãy thêm ít nhất một tài liệu nguồn.")]
    NoSources,
    #[error("Hãy lập và duyệt danh sách chức năng trước khi viết.")]
    NoOutline,
    #[error("Mục này không còn trong tài liệu.")]
    NoSection,
    #[error(
        "AI đã dừng mà chưa làm xong \"{0}\". Phần đã viết vẫn được giữ. Hãy thử lại hoặc chọn model khác."
    )]
    NothingSaved(String),
}

#[derive(Deserialize, JsonSchema)]
struct ReadSource {
    #[schemars(description = "Mã tài liệu nguồn, ví dụ TL1")]
    source: String,
    #[schemars(description = "Trang chữ cần đọc, bắt đầu từ 1")]
    page: usize,
}

#[derive(Deserialize, JsonSchema)]
struct SaveQuestions {
    questions: Vec<NewQuestion>,
}

#[derive(Deserialize, JsonSchema)]
struct NewQuestion {
    #[schemars(description = "Câu hỏi, một câu")]
    text: String,
    #[schemars(description = "Vì sao cần hỏi, một câu ngắn, có nhắc nguồn nói gì")]
    why: String,
    #[schemars(description = "2–4 phương án trả lời ngắn, có thể rỗng")]
    options: Vec<String>,
}

#[derive(Deserialize, JsonSchema)]
struct SaveOutline {
    groups: Vec<NewGroup>,
}

#[derive(Deserialize, JsonSchema)]
struct NewGroup {
    #[schemars(description = "Tên nhóm chức năng, ví dụ Quản lý lịch khám")]
    title: String,
    items: Vec<NewItem>,
}

#[derive(Deserialize, JsonSchema)]
struct NewItem {
    #[serde(default)]
    #[schemars(
        description = "Mã của use case đã có trong dàn ý cũ. Use case mới thì để chuỗi rỗng"
    )]
    id: String,
    #[schemars(description = "Tên use case, bắt đầu bằng động từ, không kèm mã")]
    title: String,
    #[schemars(description = "Một câu: ai làm gì")]
    summary: String,
    #[schemars(description = "Mã các đoạn nguồn, ví dụ [\"TL1.3\", \"TL1.4\"]")]
    sources: Vec<String>,
}

#[derive(Deserialize, JsonSchema)]
struct SaveSection {
    #[schemars(description = "Mã của mục đang viết")]
    section: String,
    #[schemars(description = "Nội dung: tên trường → chữ, tên bảng → danh sách các dòng")]
    content: Map<String, Value>,
    #[schemars(description = "Mã các đoạn nguồn đã dùng")]
    sources: Vec<String>,
    #[schemars(description = "Những điều đã giả định, mỗi điều một câu ngắn")]
    assumptions: Vec<String>,
}

/// What the tools and the conversation know about the current request.
#[derive(Default)]
struct Progress {
    /// The section being written.
    target: Option<Target>,
    saved: bool,
    attempts: usize,
    problems: Option<String>,
}

type Report = Arc<dyn Fn(Event) + Send + Sync>;

struct Work {
    store: Arc<Store>,
    project: String,
    pack: &'static Pack,
    report: Report,
    progress: Arc<Mutex<Progress>>,
}

/// Does one step. To cancel, drop the future.
pub async fn run(
    options: Options,
    store: Arc<Store>,
    project: &str,
    pack: &'static Pack,
    job: Job,
    report: impl Fn(Event) + Send + Sync + 'static,
) -> Result<(), AuthorError> {
    let work = Work {
        store,
        project: project.into(),
        pack,
        report: Arc::new(report),
        progress: Arc::default(),
    };
    let project = work.store.load(project)?;
    if project.sources.is_empty() {
        return Err(AuthorError::NoSources);
    }
    match job {
        Job::Questions => {
            let request = prompt::questions(&project, pack, &sizes(&project));
            let mut session = Session::open(
                options,
                vec![work.read(&project), work.questions(), work.outline()],
            )
            .await?;
            work.ask(&mut session, &request, "save_questions", "Câu hỏi")
                .await?;
            let project = work.store.load(&work.project)?;
            if project.questions.iter().flatten().next().is_none() && project.outline.is_none() {
                let request = prompt::outline(&project, pack, &sizes(&project));
                work.ask(
                    &mut session,
                    &request,
                    "save_outline",
                    "Danh sách chức năng",
                )
                .await?;
            }
            session.close().await;
        }
        Job::Outline => {
            let request = prompt::outline(&project, pack, &sizes(&project));
            let mut session =
                Session::open(options, vec![work.read(&project), work.outline()]).await?;
            work.ask(
                &mut session,
                &request,
                "save_outline",
                "Danh sách chức năng",
            )
            .await?;
            session.close().await;
        }
        Job::Write => {
            if project.planned().next().is_none() {
                return Err(AuthorError::NoOutline);
            }
            work.write(options, &project, None).await?;
        }
        Job::Rewrite { section, wish } => {
            work.write(options, &project, Some((section, wish))).await?
        }
    }
    Ok(())
}

impl Work {
    async fn write(
        &self,
        options: Options,
        project: &Project,
        wish: Option<(String, String)>,
    ) -> Result<(), AuthorError> {
        let targets = project.targets(self.pack);
        let total = targets.len();
        let wanted: Vec<Target> = match &wish {
            Some((id, _)) => targets
                .into_iter()
                .filter(|target| target.id == *id)
                .collect(),
            None => {
                let missing = |target: &Target| !project.sections.contains_key(&target.id);
                targets.into_iter().filter(missing).collect()
            }
        };
        if wish.is_some() && wanted.is_empty() {
            return Err(AuthorError::NoSection);
        }
        let mut session = None;
        let mut done = total - wanted.len();
        for target in wanted {
            // The user may have changed or removed something in the meantime.
            let project = self.store.load(&self.project)?;
            let Some(target) = project.target(self.pack, &target.id) else {
                continue;
            };
            (self.report)(Event::Writing {
                section: target.id.clone(),
                title: target.title.clone(),
                done,
                total,
            });
            self.lock().target = Some(target.clone());
            let mut request = prompt::section(
                &project,
                &target,
                wish.as_ref().map(|(_, wish)| wish.as_str()),
            );
            let session = match &mut session {
                Some(session) => session,
                none => {
                    request = prompt::writing(&project, self.pack, &sizes(&project)) + &request;
                    let tools = vec![self.read(&project), self.section()];
                    none.insert(Session::open(options.clone(), tools).await?)
                }
            };
            self.ask(session, &request, "save_section", &target.title)
                .await?;
            done += 1;
        }
        if let Some(session) = session {
            session.close().await;
        }
        Ok(())
    }

    /// Sends a request and makes sure that its result was saved.
    async fn ask(
        &self,
        session: &mut Session,
        request: &str,
        tool: &str,
        what: &str,
    ) -> Result<(), AuthorError> {
        {
            let mut progress = self.lock();
            (progress.saved, progress.attempts, progress.problems) = (false, 0, None);
        }
        let mut request = request.to_string();
        for _ in 0..=REMINDERS {
            let answer = session.ask(&request).await;
            let progress = self.lock();
            if progress.saved && answer.is_ok() {
                return Ok(());
            }
            answer?;
            if progress.attempts >= MAX_ATTEMPTS {
                break;
            }
            request = prompt::again(tool, progress.problems.as_deref());
        }
        Err(AuthorError::NothingSaved(what.into()))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Progress> {
        self.progress.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn read(&self, project: &Project) -> Tool {
        let sources: Vec<(Source, Vec<String>)> = project
            .all_sources()
            .into_iter()
            .map(|source| (pages(&source), source))
            .map(|(pages, source)| (source, pages))
            .collect();
        let report = Arc::clone(&self.report);
        Tool::new(
            "read_source",
            "Đọc một trang chữ của tài liệu nguồn. Mỗi đoạn bắt đầu bằng mã của nó",
            move |ReadSource { source, page }| {
                let known = || {
                    sources
                        .iter()
                        .map(|(source, _)| source.id.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                };
                let (source, pages) = sources
                    .iter()
                    .find(|(known, _)| known.id == source)
                    .ok_or_else(|| {
                        format!("Không có tài liệu {source}. Các tài liệu: {}.", known())
                    })?;
                let count = pages.len();
                let text = page
                    .checked_sub(1)
                    .and_then(|index| pages.get(index))
                    .ok_or(format!("{} có các trang từ 1 đến {count}.", source.id))?;
                report(Event::Reading {
                    name: source.name.clone(),
                    page,
                    pages: count,
                });
                Ok(format!(
                    "{} \"{}\", trang {page}/{count}\n{text}",
                    source.id, source.name
                ))
            },
        )
    }

    fn questions(&self) -> Tool {
        self.tool(
            "save_questions",
            "Lưu các câu hỏi cho người dùng. Gửi danh sách rỗng nếu không có gì cần hỏi",
            |project, _, SaveQuestions { questions }, _| {
                if questions.len() > prompt::MAX_QUESTIONS {
                    return Err(format!(
                        "Chỉ được hỏi tối đa {} câu. Hãy giữ các câu quan trọng nhất.",
                        prompt::MAX_QUESTIONS
                    ));
                }
                let count = questions.len();
                let numbered =
                    questions
                        .into_iter()
                        .enumerate()
                        .map(|(index, question)| Question {
                            id: (index + 1).to_string(),
                            text: question.text,
                            why: question.why,
                            options: question.options,
                            answer: String::new(),
                        });
                project.questions = Some(numbered.collect());
                Ok(Event::Asked { count })
            },
        )
    }

    fn outline(&self) -> Tool {
        self.tool(
            "save_outline",
            "Lưu danh sách nhóm chức năng và use case",
            |project, pack, SaveOutline { groups }, _| {
                let groups: Vec<Group> = groups
                    .into_iter()
                    .map(|group| Group {
                        title: group.title,
                        items: group
                            .items
                            .into_iter()
                            .map(|item| Planned {
                                id: item.id.trim().into(),
                                title: item.title,
                                summary: item.summary,
                                sources: item.sources,
                            })
                            .collect(),
                    })
                    .collect();
                let outline = Outline { groups };
                let items = || outline.groups.iter().flat_map(|group| &group.items);
                let count = items().count();
                if count == 0 {
                    return Err("Danh sách đang rỗng.".into());
                }
                let unknown = project.unknown_sources(items().flat_map(|item| &item.sources));
                if !unknown.is_empty() {
                    return Err(format!("Không có đoạn nào mang mã {}.", unknown.join(", ")));
                }
                project.set_outline(outline, &pack.spec.units.prefix)?;
                Ok(Event::Outlined { count })
            },
        )
    }

    fn section(&self) -> Tool {
        self.tool(
            "save_section",
            "Lưu nội dung của mục đang viết. Trả về lỗi nếu có gì chưa đúng",
            |project, _, input: SaveSection, target| {
                let target = target.ok_or("Chưa có mục nào cần viết.")?;
                if input.section != target.id {
                    return Err(format!("Mục đang viết là {}, không phải {}.", target.id, input.section));
                }
                let content: Entry = serde_json::from_value(Value::Object(input.content))
                    .map_err(|_| "Trong content, mỗi trường phải là chuỗi chữ và mỗi bảng phải là danh sách các dòng gồm các chuỗi chữ.")?;
                project.save_section(target, content, input.sources, input.assumptions, true)?;
                Ok(Event::Saved { section: target.id.clone() })
            },
        )
    }

    /// A tool that changes the project, or tells the agent why it cannot.
    fn tool<Input: JsonSchema + serde::de::DeserializeOwned + 'static>(
        &self,
        name: &'static str,
        description: &'static str,
        change: impl Fn(&mut Project, &Pack, Input, Option<&Target>) -> Result<Event, String>
        + Send
        + Sync
        + 'static,
    ) -> Tool {
        let (store, project, pack) = (Arc::clone(&self.store), self.project.clone(), self.pack);
        let (report, progress) = (Arc::clone(&self.report), Arc::clone(&self.progress));
        Tool::new(name, description, move |input: Input| {
            let mut progress = progress.lock().unwrap_or_else(PoisonError::into_inner);
            if progress.attempts >= MAX_ATTEMPTS {
                return Err("Đã hết số lần lưu. Hãy dừng ở đây.".into());
            }
            progress.attempts += 1;
            let result = store.update(&project, |project| {
                change(project, pack, input, progress.target.as_ref())
            });
            match result {
                Ok(event) => {
                    (progress.saved, progress.problems) = (true, None);
                    drop(progress);
                    report(event);
                    Ok("Đã lưu.".into())
                }
                Err(error) => {
                    let problems = error.to_string();
                    progress.problems = Some(problems.clone());
                    Err(problems)
                }
            }
        })
    }
}

/// All sources, with the number of pages each has for the agent.
fn sizes(project: &Project) -> Vec<(Source, usize)> {
    let sources = project.all_sources().into_iter();
    sources
        .map(|source| (pages(&source).len(), source))
        .map(|(pages, source)| (source, pages))
        .collect()
}

fn pages(source: &Source) -> Vec<String> {
    let mut pages = vec![String::new()];
    let mut length = 0;
    for passage in &source.passages {
        let line = prompt::passage_line(passage);
        let size = line.chars().count();
        if length + size > PAGE && length > 0 {
            pages.push(String::new());
            length = 0;
        }
        length += size;
        pages
            .last_mut()
            .expect("there is always a page")
            .push_str(&line);
    }
    pages
}
