use crate::error::PipelineError;
use csv::{StringRecord, Writer, WriterBuilder};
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
    let dir = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let tmp = NamedTempFile::new_in(dir)?;
    let mut dst = &tmp;

    {
        let mut wtr = Writer::from_writer(&mut dst);
        wtr.write_record(headers)?;
        wtr.flush()?;
    }

    for path in chunks {
        io::copy(&mut File::open(path)?, &mut dst)?;
    }

    tmp.persist(output).map_err(|e| e.error)?;
    Ok(())
}

pub fn write_chunk(path: &Path, rows: &[StringRecord]) -> Result<(), PipelineError> {
    let file = File::create(path)?;
    let mut wtr = WriterBuilder::new()
        .buffer_capacity(1 << 20)
        .from_writer(file);

    for row in rows {
        wtr.write_record(row)?;
    }
    wtr.flush()?;
    Ok(())
}

pub fn write_chunk_bytes(path: &Path, segments: &[Vec<u8>]) -> Result<(), PipelineError> {
    let mut file = File::create(path)?;
    for seg in segments {
        file.write_all(seg)?;
    }
    Ok(())
}

pub fn cleanup_chunks(chunks: &[PathBuf]) {
    for path in chunks {
        if let Err(e) = fs::remove_file(path) {
            eprint!("Warning: cannot remove {}: {e}", path.display());
        }
    }
}
