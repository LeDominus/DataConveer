use std::path::{Path, PathBuf};

use crate::storage::cleanup_chunks;

#[derive(Debug, Clone)]
pub struct ChunkFiles {
    pub paths: Vec<PathBuf>,
    pub keep: bool,
}

impl ChunkFiles {
    pub fn new(keep: bool) -> Self {
        Self {
            paths: Vec::new(),
            keep,
        }
    }

    pub fn register(&mut self, path: PathBuf) -> &Path {
        self.paths.push(path);
        self.paths.last().unwrap()
    }
}

impl Drop for ChunkFiles {
    fn drop(&mut self) {
        if !self.keep {
            cleanup_chunks(&self.paths);
        }
    }
}
