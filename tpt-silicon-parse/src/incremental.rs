use crate::ast::SourceFile;
use crate::diagnostics::Diagnostic;
use crate::parser;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

struct CacheEntry {
    hash: u64,
    file: SourceFile,
    diagnostics: Vec<Diagnostic>,
}

/// Caches parse results per file path, keyed by a hash of the source text.
/// Reparsing a file whose content hash is unchanged returns the cached AST
/// instead of re-running the lexer/parser, which is the common case for an
/// editor or `tpt-silicon-lint --watch` loop where most keystrokes touch one file
/// while the rest of a project's files are untouched.
#[derive(Default)]
pub struct IncrementalParser {
    cache: HashMap<PathBuf, CacheEntry>,
}

impl IncrementalParser {
    pub fn new() -> Self {
        IncrementalParser { cache: HashMap::new() }
    }

    /// Parses `source` for `path`, reusing the cached result if the content
    /// hash matches the last parse of this path. Returns `true` if the file
    /// was actually reparsed (as opposed to served from cache).
    pub fn update(&mut self, path: &Path, source: &str) -> bool {
        let hash = hash_source(source);
        if let Some(entry) = self.cache.get(path) {
            if entry.hash == hash {
                return false;
            }
        }
        let (file, diagnostics) = parser::parse(source);
        self.cache.insert(path.to_path_buf(), CacheEntry { hash, file, diagnostics });
        true
    }

    pub fn get(&self, path: &Path) -> Option<(&SourceFile, &[Diagnostic])> {
        self.cache.get(path).map(|e| (&e.file, e.diagnostics.as_slice()))
    }

    pub fn invalidate(&mut self, path: &Path) {
        self.cache.remove(path);
    }
}

fn hash_source(source: &str) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    source.hash(&mut hasher);
    hasher.finish()
}
