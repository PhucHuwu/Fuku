//! Writes the results into a new folder. Existing files are never overwritten.

use std::{
    fmt::Write as _,
    fs::{self, File},
    io::Write as _,
    path::{Path, PathBuf},
    process::ExitCode,
};

use fuku_template::{CheckResult, Issue, Labels};
use serde::Serialize;

use crate::Outcome;

pub const MANIFEST: &str = "manifest.json";
const TEMPLATE: &str = "template";

pub fn write(
    output: &Path,
    sample_file: &Path,
    sample: &[u8],
    labels: &Labels,
    result: &CheckResult,
) -> Outcome<ExitCode> {
    let name = sample_file
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy();
    let folder = new_folder(output, &name)?;
    let extension = sample_file
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase();
    // Templates are plain documents even when the sample was one for Office, such as .dotx.
    let extension = if extension.starts_with('d') {
        "docx"
    } else {
        "xlsx"
    };
    save(&folder.join("labels.json"), labels)?;
    if let Some(success) = &result.success {
        create(
            &folder.join(format!("{TEMPLATE}.{extension}")),
            &success.template.file,
        )?;
        save(&folder.join(MANIFEST), &success.template.manifest)?;
        save(&folder.join("data.json"), &success.data)?;
        create(
            &folder.join(format!("refilled.{extension}")),
            &success.refilled,
        )?;
        create(&folder.join(format!("sample.{extension}")), sample)?;
    }
    create(&folder.join("report.md"), report(&name, result).as_bytes())?;

    let errors = result.errors().count();
    let warnings = result.issues.len() - errors;
    println!("Kết quả ở {}", folder.display());
    if result.success.is_some() {
        println!(
            "Đạt tự kiểm, còn {warnings} cảnh báo. Hãy mở template, rồi so refilled với sample."
        );
        Ok(ExitCode::SUCCESS)
    } else {
        println!(
            "Chưa đạt: {errors} lỗi, {warnings} cảnh báo. Xem report.md, sửa labels.json rồi chạy: fuku check"
        );
        Ok(ExitCode::FAILURE)
    }
}

pub fn new_folder(output: &Path, name: &str) -> Outcome<PathBuf> {
    fs::create_dir_all(output)?;
    let names = (1..).map(|number| match number {
        1 => name.to_string(),
        _ => format!("{name} ({number})"),
    });
    for name in names {
        let folder = output.join(name);
        match fs::create_dir(&folder) {
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
            other => return Ok(other.map(|()| folder)?),
        }
    }
    unreachable!("there are more numbers than folders")
}

/// Creates a file, but only if there is none yet.
pub fn create(file: &Path, content: &[u8]) -> Outcome {
    let mut target = File::create_new(file)
        .map_err(|error| format!("Không tạo được {}: {error}", file.display()))?;
    Ok(target.write_all(content)?)
}

fn save(file: &Path, content: &impl Serialize) -> Outcome {
    create(file, &serde_json::to_vec_pretty(content)?)
}

pub fn template_in(folder: &Path) -> Outcome<PathBuf> {
    let files = ["docx", "xlsx"].map(|extension| folder.join(format!("{TEMPLATE}.{extension}")));
    let file = files.into_iter().find(|file| file.is_file());
    file.ok_or_else(|| format!("Không có template trong {}.", folder.display()).into())
}

fn report(name: &str, result: &CheckResult) -> String {
    let mut out = format!("# {name}\n\n");
    out.push_str(if result.success.is_some() {
        "**Đạt tự kiểm.** Điền lại nội dung cũ thì giống bản gốc.\n"
    } else {
        "**Chưa đạt tự kiểm.**\n"
    });
    let (errors, warnings): (Vec<&Issue>, Vec<&Issue>) =
        result.issues.iter().partition(|issue| issue.is_error());
    for (title, issues) in [("Lỗi", errors), ("Cảnh báo", warnings)] {
        if !issues.is_empty() {
            let _ = writeln!(out, "\n## {title}\n");
            for issue in issues {
                let _ = writeln!(out, "- {}", issue.message);
            }
        }
    }
    if !result.counts.is_empty() {
        out.push_str("\n## Phần lặp\n\n");
        for (name, count) in &result.counts {
            let _ = writeln!(out, "- {name}: {count} lần");
        }
    }
    out.push_str("\n## Chữ giữ nguyên trong mọi tài liệu mới\n\n");
    for kept in &result.kept {
        let _ = writeln!(out, "- `{}` {}", kept.id, kept.text.replace('\n', " / "));
    }
    out
}
