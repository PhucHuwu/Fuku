//! Tries Fuku's engines, skills and template extraction from a terminal, without the app.

mod chat;
mod output;

use std::{
    env,
    error::Error,
    path::{Path, PathBuf},
    process::ExitCode,
};

use clap::{Parser, Subcommand, ValueEnum};
use fuku_engine::{
    Engine, EngineError, ModelLimits, Options, Protocol, Provider, check_connection, find_engine,
};
use fuku_labelling::{Progress, label};
use fuku_template::{Data, Labels, Template, check_labels, render};
use fuku_workspace::{Access, Latex};

/// Holds the key of the user's own model server, so that it never shows up in the history of the terminal.
const KEY: &str = "FUKU_API_KEY";

type Outcome<T = ()> = Result<T, Box<dyn Error>>;

#[derive(Parser)]
#[command(
    name = "fuku",
    about = "Bản thử nghiệm của Fuku: trò chuyện để viết tài liệu, tạo template từ tài liệu mẫu"
)]
struct Arguments {
    /// Nơi chứa các engine đi kèm
    #[arg(long, global = true, default_value = "engines")]
    engines: PathBuf,
    #[command(subcommand)]
    action: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Kiểm tra máy này có những engine nào
    Engines,
    /// Đăng nhập tài khoản cho Codex hoặc OpenCode
    Login { engine: Name },
    /// Hỏi thử một câu để kiểm tra kết nối (tốn một lượt dùng rất nhỏ)
    Test {
        #[command(flatten)]
        model: Model,
    },
    /// Trò chuyện về một thư mục dự án, như trong ứng dụng
    Chat {
        /// Nội dung file AI đọc trong thư mục này được gửi tới provider bạn chọn
        folder: PathBuf,
        /// Các tin nhắn, gửi lần lượt
        #[arg(required = true)]
        messages: Vec<String>,
        #[command(flatten)]
        model: Model,
        /// Viết tài liệu dạng văn bản bằng LaTeX và xuất ra PDF
        #[arg(long)]
        professional: bool,
        /// AI được làm gì mà không cần hỏi: propose, ask, auto hoặc full. Ở đây không ai đồng ý thay bạn
        #[arg(long, default_value = "auto", value_parser = access)]
        access: Access,
        /// Một thứ trong Marketplace không cần đăng nhập, ví dụ service/deepwiki. Dùng được nhiều lần
        #[arg(long)]
        with: Vec<String>,
        /// Nơi lưu các file Word, Excel và PDF
        #[arg(long, default_value = "output")]
        output: PathBuf,
    },
    /// Xuất lại các tài liệu của một dự án ra file, không dùng AI
    Export {
        folder: PathBuf,
        /// Bỏ các chú thích nguồn, để gửi khách hoặc để ký
        #[arg(long)]
        without_sources: bool,
        /// Nơi lưu các file Word, Excel và PDF
        #[arg(long, default_value = "output")]
        output: PathBuf,
    },
    /// Nhờ AI gán nhãn một file mẫu rồi dựng template
    Template {
        /// File mẫu .docx hoặc .xlsx. Nội dung file được gửi tới provider bạn chọn
        file: PathBuf,
        #[command(flatten)]
        model: Model,
        #[arg(long, default_value = "output")]
        output: PathBuf,
    },
    /// Dựng lại template sau khi sửa tay file nhãn
    Check {
        file: PathBuf,
        labels: PathBuf,
        #[arg(long, default_value = "output")]
        output: PathBuf,
    },
    /// Điền nội dung vào template
    Fill {
        /// Thư mục kết quả của lệnh template
        folder: PathBuf,
        /// Nội dung cần điền, cùng dạng với file data.json trong thư mục đó
        data: PathBuf,
        /// File kết quả
        target: PathBuf,
    },
}

fn access(name: &str) -> Result<Access, String> {
    serde_json::from_value(name.into()).map_err(|error| error.to_string())
}

#[derive(Clone, Copy, ValueEnum)]
enum Name {
    Claude,
    Codex,
    Opencode,
}

impl From<Name> for Engine {
    fn from(name: Name) -> Self {
        match name {
            Name::Claude => Self::Claude,
            Name::Codex => Self::Codex,
            Name::Opencode => Self::OpenCode,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum Api {
    OpenaiChat,
    OpenaiResponses,
    Anthropic,
}

#[derive(clap::Args)]
struct Model {
    #[arg(long, value_enum, default_value = "claude")]
    engine: Name,
    /// Base URL của provider riêng. API key đặt trong biến môi trường FUKU_API_KEY
    #[arg(long, requires = "model", requires = "api")]
    url: Option<String>,
    /// Tên model của provider riêng
    #[arg(long, requires = "url")]
    model: Option<String>,
    /// Chuẩn API của provider riêng
    #[arg(long, value_enum, requires = "url")]
    api: Option<Api>,
    /// Dùng model miễn phí của OpenCode, không cần tài khoản. Ghi tên model, hoặc để trống để OpenCode chọn
    #[arg(long, conflicts_with = "url", conflicts_with = "engine", num_args = 0..=1)]
    free: Option<Option<String>>,
}

impl Model {
    fn options(&self, engines: &Path) -> Outcome<Options> {
        let Some(model) = &self.free else {
            return options(self.engine.into(), self.provider()?, engines);
        };
        Ok(Options {
            model: model.clone(),
            free: true,
            ..options(Engine::OpenCode, None, engines)?
        })
    }

    fn provider(&self) -> Outcome<Option<Provider>> {
        let (Some(url), Some(model), Some(api)) = (&self.url, &self.model, self.api) else {
            return Ok(None);
        };
        let api_key = env::var(KEY).map_err(|_| format!("Chưa đặt biến môi trường {KEY}."))?;
        Ok(Some(Provider {
            protocol: match api {
                Api::OpenaiChat => Protocol::OpenAiChat,
                Api::OpenaiResponses => Protocol::OpenAiResponses,
                Api::Anthropic => Protocol::Anthropic,
            },
            base_url: url.clone(),
            api_key,
            model: model.clone(),
            limits: ModelLimits::default(),
        }))
    }
}

fn main() -> ExitCode {
    match run(Arguments::parse()) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run(arguments: Arguments) -> Outcome<ExitCode> {
    let engines = &arguments.engines;
    match arguments.action {
        Action::Engines => {
            for engine in [Engine::Claude, Engine::Codex, Engine::OpenCode] {
                match find_engine(engine, engines) {
                    Some(program) => println!("{engine}: {}", program.display()),
                    None => println!("{engine}: chưa có"),
                }
            }
        }
        Action::Login { engine } => return login(options(engine.into(), None, engines)?),
        Action::Test { model } => {
            let options = model.options(engines)?;
            runtime()?.block_on(check_connection(options))?;
            println!("Kết nối tốt.");
        }
        Action::Chat {
            folder,
            messages,
            model,
            professional,
            access,
            with,
            output,
        } => {
            let options = model.options(engines)?;
            let data = data_folder()?;
            let skills = data.join("skills");
            let latex = Latex::new(engines, data.join("latex"));
            runtime()?.block_on(chat::run(
                options,
                &folder,
                skills,
                latex,
                professional,
                access,
                &with,
                messages,
                &output,
            ))?;
        }
        Action::Export {
            folder,
            without_sources,
            output,
        } => {
            let latex = Latex::new(engines, data_folder()?.join("latex"));
            chat::export(&folder, latex, !without_sources, &output)?;
        }
        Action::Template {
            file,
            model,
            output,
        } => {
            let sample = read(&file)?;
            let options = model.options(engines)?;
            let name = file.file_name().unwrap_or_default().to_string_lossy();
            println!("Đang gửi nội dung \"{name}\" cho {}…", options.engine);
            let work = label(options, &name, sample.clone(), show);
            let labelled = runtime()?.block_on(work)?;
            println!("AI đã lưu nhãn {} lần.", labelled.attempts);
            return output::write(&output, &file, &sample, &labelled.labels, &labelled.result);
        }
        Action::Check {
            file,
            labels,
            output,
        } => {
            let sample = read(&file)?;
            let labels: Labels = parse(&labels)?;
            let result = check_labels(&sample, &labels)?;
            return output::write(&output, &file, &sample, &labels, &result);
        }
        Action::Fill {
            folder,
            data,
            target,
        } => {
            let template = Template {
                file: read(&output::template_in(&folder)?)?,
                manifest: parse(&folder.join(output::MANIFEST))?,
            };
            let data: Data = parse(&data)?;
            output::create(&target, &render(&template, &data)?)?;
            println!("Đã tạo {}", target.display());
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn show(progress: Progress) {
    match progress {
        Progress::Reading { page, pages } => println!("  Đọc trang {page}/{pages}"),
        Progress::Checked {
            attempt,
            errors,
            warnings,
        } => println!("  Kiểm tra lần {attempt}: {errors} lỗi, {warnings} cảnh báo"),
    }
}

fn options(engine: Engine, provider: Option<Provider>, engines: &Path) -> Outcome<Options> {
    let program = find_engine(engine, engines).ok_or(EngineError::NotInstalled(engine))?;
    let folder = data_folder()?;
    Ok(Options {
        model: None,
        effort: None,
        engine,
        program: std::path::absolute(program)?,
        work_dir: folder.join("work"),
        state_dir: folder.join("engines"),
        provider,
        free: false,
    })
}

/// Where Fuku keeps its own files, apart from the user's documents.
fn data_folder() -> Outcome<PathBuf> {
    if let Some(folder) = env::var_os("LOCALAPPDATA") {
        return Ok(PathBuf::from(folder).join("Fuku"));
    }
    let home = env::home_dir().ok_or("Không tìm thấy thư mục của người dùng.")?;
    Ok(home.join(".local").join("share").join("fuku"))
}

fn login(options: Options) -> Outcome<ExitCode> {
    let Some(mut command) = options.sign_in()? else {
        println!(
            "Fuku dùng tài khoản bạn đã đăng nhập trong Claude Code. Hãy mở Claude Code và đăng nhập ở đó, rồi chạy: fuku test"
        );
        return Ok(ExitCode::SUCCESS);
    };
    let status = command.status()?;
    Ok(if status.success() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn runtime() -> std::io::Result<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
}

fn read(file: &Path) -> Outcome<Vec<u8>> {
    std::fs::read(file)
        .map_err(|error| format!("Không đọc được {}: {error}", file.display()).into())
}

fn parse<T: serde::de::DeserializeOwned>(file: &Path) -> Outcome<T> {
    serde_json::from_slice(&read(file)?)
        .map_err(|error| format!("{} chưa đúng định dạng: {error}", file.display()).into())
}
