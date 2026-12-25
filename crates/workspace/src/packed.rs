//! Word, PowerPoint and zip files are all one file with others inside.

use std::io::{self, Cursor, Write as _};

use zip::{ZipWriter, write::SimpleFileOptions};

/// Puts files with their names into one.
pub(crate) fn packed<N: AsRef<str>, D: AsRef<[u8]>>(files: &[(N, D)]) -> io::Result<Vec<u8>> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in files {
        zip.start_file(name.as_ref(), SimpleFileOptions::default())?;
        zip.write_all(data.as_ref())?;
    }
    Ok(zip.finish()?.into_inner())
}
