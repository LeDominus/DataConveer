use csv::{ReaderBuilder, StringRecord};
use std::fs::File;
use std::path::Path;

use crate::error::PipelineError;
use crate::schema::Schema;
use crate::value::DataType;

pub struct CsvSource {
    rdr: csv::Reader<File>,
    schema: Schema,
    chunk_size: usize,
}

impl CsvSource {
    pub fn open(
        path: &Path,
        chunk_size: usize,
        dtypes: &[DataType],
    ) -> Result<Self, PipelineError> {
        if chunk_size == 0 {
            return Err("chunk_size must be greater than zero".into());
        }

        let mut rdr = ReaderBuilder::new()
            .buffer_capacity(1 << 20)
            .has_headers(true)
            .from_path(path)?;
        let schema = Schema::from_headers(rdr.headers()?, dtypes)?;

        Ok(Self {
            rdr,
            schema,
            chunk_size,
        })
    }

    pub fn schema(&self) -> &Schema {
        &self.schema
    }

    pub fn chunk_size(&self) -> usize {
        self.chunk_size
    }

    pub fn next_chunk(&mut self) -> Result<Option<Vec<StringRecord>>, PipelineError> {
        let mut chunk = Vec::with_capacity(self.chunk_size);

        for record in self.rdr.records().take(self.chunk_size) {
            chunk.push(record?);
        }

        if chunk.is_empty() {
            Ok(None)
        } else {
            Ok(Some(chunk))
        }
    }
}
