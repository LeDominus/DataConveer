use crate::error::PipelineError;
use csv::{ReaderBuilder, StringRecord, Writer};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::{fs, io};

static COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone)]
pub struct TempPath {
    path: PathBuf,
    armed: bool,
}

impl Drop for TempPath {
    fn drop(&mut self) {
        if self.armed {
            let _ = fs::remove_file(&self.path);
        }
    }
}

pub struct NamedTempFile {
    file: File,
    path: TempPath,
}

pub struct PersistError {
    pub error: io::Error,
    pub file: NamedTempFile,
}

impl NamedTempFile {
    pub fn new_in(dir: &Path) -> io::Result<Self> {
        for _ in 0..100 {
            let n = COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = dir.join(format!(".tmp-{}-{}", std::process::id(), n));

            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => {
                    return Ok(Self {
                        file,
                        path: TempPath { path, armed: true },
                    });
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "no free temp name",
        ))
    }

    pub fn path(&self) -> &Path {
        &self.path.path
    }

    pub fn persist(mut self, to: &Path) -> Result<(), PersistError> {
        match fs::rename(self.path(), to) {
            Ok(()) => {
                self.path.armed = false;
                Ok(())
            }
            Err(error) => Err(PersistError { error, file: self }),
        }
    }
}

pub fn write_chunk(
    path: &Path,
    headers: &StringRecord,
    rows: &[StringRecord],
) -> Result<(), PipelineError> {
    let mut wtr = Writer::from_path(path)?;
    wtr.write_record(headers)?;

    for row in rows {
        wtr.write_record(row)?;
    }
    wtr.flush()?;
    Ok(())
}

impl Write for NamedTempFile {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.file.write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        (&self.file).flush()
    }
}

impl Write for &NamedTempFile {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        (&self.file).write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        (&self.file).flush()
    }
}

pub fn merge_chunks(
    chunks: &[PathBuf],
    headers: &StringRecord,
    output: &Path,
) -> Result<(), PipelineError> {
    let dir = output.parent().unwrap_or(Path::new("."));
    // let tmp_output = PathBuf::from(format!("{}.tmp", output.display()));
    let tmp = NamedTempFile::new_in(dir)?;

    {
        let mut wtr = Writer::from_writer(&tmp);
        wtr.write_record(headers)?;

        for chunk_path in chunks {
            let mut rdr = ReaderBuilder::new()
                .has_headers(true)
                .from_path(chunk_path)?;

            for record in rdr.records() {
                wtr.write_record(&record?)?;
            }
        }

        wtr.flush()?;
    }

    tmp.persist(output).map_err(|e| e.error)?;
    Ok(())
}

pub fn cleanup_chunks(chunks: &[PathBuf]) {
    for path in chunks {
        if let Err(e) = fs::remove_file(path) {
            eprint!("Warning: cannot remove {}: {e}", path.display());
        }
    }
}
