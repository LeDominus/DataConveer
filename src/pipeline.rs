use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use csv::StringRecord;
use rayon::iter::{IntoParallelRefIterator, ParallelIterator};

use crate::error::PipelineError;
use crate::reader_impl::CsvSource;
use crate::storage::{cleanup_chunks, merge_chunks, write_chunk};
use crate::value::DataType;

#[derive(Debug, Clone)]
pub struct PipelineConfig {
    pub input: PathBuf,
    pub output: PathBuf,
    pub temp_dir: PathBuf,
    pub chunk_size: usize,
    pub value_column: String,
    pub dtypes: Vec<DataType>,
    pub keep_temp: bool,
}
#[derive(Default, Debug)]
pub struct StageTimings {
    pub read: Duration,
    pub process: Duration,
    pub write: Duration,
    pub merge: Duration,
    pub cleanup: Duration,
}

#[derive(Debug)]
pub struct PipelineStats {
    pub chunks: usize,
    pub rows: usize,
    pub elapsed: Duration,
    pub stages: StageTimings,
}

// Если нужно убрать\добавить колонку - меняю цифру + вставляю\убираю название
const TRANSFORM_COLS_NAMES: [&str; 2] = ["Value_squared", "Value_log10"];

fn transform_row(row: &StringRecord, col_index: usize) -> Result<StringRecord, PipelineError> {
    let value = row
        .get(col_index)
        .ok_or_else(|| format!("row has no column {col_index}"))?
        .trim()
        .parse::<f64>()?;

    // TODO: подумать над тем, как добавлять пользовательские операции
    let squared = (value * value).to_string();
    let log = value.log10().to_string();

    Ok(row
        .iter()
        .chain(std::iter::once(squared.as_str()))
        .chain(std::iter::once(log.as_str()))
        .collect())
}

pub fn processed_par(
    data: &[StringRecord],
    col_index: usize,
) -> Result<Vec<StringRecord>, PipelineError> {
    data.par_iter()
        .map(|row| transform_row(row, col_index))
        .collect()
}

pub fn run(cfg: &PipelineConfig) -> Result<PipelineStats, PipelineError> {
    let started = Instant::now();
    fs::create_dir_all(&cfg.temp_dir)?;

    let mut source = CsvSource::open(&cfg.input, cfg.chunk_size, &cfg.dtypes)?;
    let value_idx = source.schema().index_of_or_err(&cfg.value_column)?;
    let mut out_headers = source.schema().to_headers();

    for col_name in TRANSFORM_COLS_NAMES.iter() {
        out_headers.push_field(col_name);
    }

    let mut chunk_files: Vec<PathBuf> = Vec::new();
    let mut rows = 0usize;

    let mut timings = StageTimings::default();
    loop {
        let t = Instant::now();
        let Some(chunk) = source.next_chunk()? else {
            break;
        };
        timings.read += t.elapsed();

        rows += chunk.len();

        let t = Instant::now();
        let processed_chunk = processed_par(&chunk, value_idx)?;
        timings.process += t.elapsed();

        let path = cfg
            .temp_dir
            .join(format!("chunk_{:06}.csv", chunk_files.len()));

        let t = Instant::now();
        write_chunk(&path, &out_headers, &processed_chunk)?;
        timings.write += t.elapsed();

        chunk_files.push(path);
    }

    let t = Instant::now();
    merge_chunks(&chunk_files, &out_headers, &cfg.output)?;
    timings.merge = t.elapsed();

    let t = Instant::now();
    if !cfg.keep_temp {
        cleanup_chunks(&chunk_files);
    }
    timings.cleanup = t.elapsed();

    Ok(PipelineStats {
        chunks: chunk_files.len(),
        rows,
        elapsed: started.elapsed(),
        stages: StageTimings {
            read: timings.read,
            process: timings.process,
            write: timings.write,
            merge: timings.merge,
            cleanup: timings.cleanup,
        },
    })
}
