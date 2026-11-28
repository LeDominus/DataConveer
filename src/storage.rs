use crate::error::PipelineError;
use csv::{ReaderBuilder, StringRecord, Writer};
use std::fs;
use std::path::{Path, PathBuf};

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

pub fn merge_chunks(
    chunks: &[PathBuf],
    headers: &StringRecord,
    output: &Path,
) -> Result<(), PipelineError> {
    let tmp_output = PathBuf::from(format!("{}.tmp", output.display()));

    {
        let mut wtr = Writer::from_path(&tmp_output)?;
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

    fs::rename(&tmp_output, output)?;
    Ok(())
}

pub fn cleanup_chunks(chunks: &[PathBuf]) {
    for path in chunks {
        if let Err(e) = fs::remove_file(path) {
            eprint!("Warning: cannot remove {}: {e}", path.display());
        }
    }
}
