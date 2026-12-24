//! A made-up project to try Fuku with. Its files do not always agree with each other, as in real projects.

use std::{fs, io, path::Path};

use crate::{Files, Look, Result, excel, word};

const FILES: [(&str, &str); 4] = [
    (
        "Biên bản họp khởi động.docx",
        include_str!("../sample/kickoff-minutes.md"),
    ),
    (
        "Danh sách yêu cầu ban đầu.xlsx",
        include_str!("../sample/first-requirements.md"),
    ),
    (
        "Trao đổi với lễ tân.txt",
        include_str!("../sample/reception.txt"),
    ),
    ("src/booking.ts", include_str!("../sample/booking.ts")),
];

/// Puts the files into a folder. Those that are there stay as they are, since the user may have worked with them.
pub fn write_sample(folder: &Path) -> Result<()> {
    let failed = |error: io::Error| format!("Không tạo được dự án mẫu: {error}");
    fs::create_dir_all(folder.join("src")).map_err(failed)?;
    let files = Files::open(folder)?;
    for (name, text) in FILES {
        let file = folder.join(name);
        if file.exists() {
            continue;
        }
        let data = match file.extension().and_then(|end| end.to_str()) {
            Some("docx") => word::write(text, &files, &Look::default())?,
            Some("xlsx") => excel::write(text, &files)?,
            _ => text.into(),
        };
        fs::write(file, data).map_err(failed)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sample_can_be_read_and_keeps_what_the_user_changed() {
        let home = tempfile::tempdir().unwrap();
        let folder = home.path().join("Dự án mẫu");
        write_sample(&folder).unwrap();
        let files = Files::open(&folder).unwrap();
        let words = |name: &str| {
            let reading = files.read(name).unwrap();
            let texts = reading.passages.iter().map(|one| one.text.as_str());
            texts.collect::<Vec<_>>().join("\n")
        };
        // Nothing of the Markdown is left in the files for Word and Excel.
        for (name, _) in &FILES[..2] {
            assert!(!words(name).contains("**"), "{name} looks finished");
        }
        assert!(words(FILES[0].0).contains("ít nhất 24 giờ"));
        assert!(words(FILES[1].0).contains("Bác sĩ báo nghỉ"));
        assert!(words(FILES[3].0).contains("CANCEL_BEFORE_HOURS = 12"));

        fs::write(folder.join(FILES[2].0), "Của tôi").unwrap();
        fs::remove_file(folder.join(FILES[1].0)).unwrap();
        write_sample(&folder).unwrap();
        assert_eq!(words(FILES[2].0), "Của tôi");
        assert!(folder.join(FILES[1].0).exists());
    }
}
