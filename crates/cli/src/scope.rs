use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
};

use cssassay_core::{MAX_SOURCE_BYTES, MissingEvidence};

const MAX_TOTAL_BYTES: usize = 32 * 1024 * 1024;
const MAX_ENTRIES: usize = 10_000;
const MAX_DEPTH: usize = 32;

#[derive(Default)]
pub(crate) struct Discovered {
    pub files: BTreeMap<String, String>,
    pub gaps: Vec<MissingEvidence>,
}

pub(crate) fn read_paths(paths: &[PathBuf]) -> Discovered {
    let mut state = Walk {
        base: std::env::current_dir()
            .ok()
            .and_then(|path| path.canonicalize().ok()),
        visited: BTreeSet::new(),
        entries: 0,
        bytes: 0,
        result: Discovered::default(),
    };
    for path in paths {
        state.visit(path, 0, true);
    }
    state.result
}

struct Walk {
    base: Option<PathBuf>,
    visited: BTreeSet<PathBuf>,
    entries: usize,
    bytes: usize,
    result: Discovered,
}

impl Walk {
    fn visit(&mut self, path: &Path, depth: usize, explicit: bool) {
        if self.entries >= MAX_ENTRIES || depth > MAX_DEPTH {
            self.missing(path, "The filesystem scope exceeds the traversal limit.");
            return;
        }
        self.entries += 1;
        match fs::symlink_metadata(path) {
            Ok(metadata) if metadata.is_symlink() => self.missing(
                path,
                "This path is a symbolic link. Supply its source path explicitly.",
            ),
            Ok(metadata) if metadata.is_dir() => self.directory(path, depth),
            Ok(metadata) if metadata.is_file() && is_stylesheet(path) => self.stylesheet(path),
            Ok(_) if explicit || is_stylesheet(path) => {
                self.missing(
                    path,
                    "Supply a regular .css file or a directory of stylesheets.",
                );
            }
            Ok(_) => {}
            Err(error) => self.missing(path, format!("Cannot read the path ({:?}).", error.kind())),
        }
    }

    fn directory(&mut self, directory: &Path, depth: usize) {
        let entries = match fs::read_dir(directory) {
            Ok(entries) => entries,
            Err(error) => {
                self.missing(
                    directory,
                    format!("Cannot list the directory ({:?}).", error.kind()),
                );
                return;
            }
        };
        let remaining = MAX_ENTRIES.saturating_sub(self.entries);
        let mut paths = Vec::new();
        for entry in entries.take(remaining + 1) {
            match entry {
                Ok(entry) => paths.push(entry.path()),
                Err(error) => self.missing(
                    directory,
                    format!("Cannot inspect a directory entry ({:?}).", error.kind()),
                ),
            }
        }
        if paths.len() > remaining {
            self.missing(
                directory,
                "The directory exceeds the remaining traversal budget.",
            );
            return;
        }
        paths.sort_unstable();
        for path in paths {
            self.visit(&path, depth + 1, false);
        }
    }

    fn stylesheet(&mut self, path: &Path) {
        let canonical = match path.canonicalize() {
            Ok(path) => path,
            Err(error) => {
                self.missing(
                    path,
                    format!("Cannot resolve the stylesheet ({:?}).", error.kind()),
                );
                return;
            }
        };
        if !self.visited.insert(canonical.clone()) {
            return;
        }
        let label = self.label(&canonical);
        if canonical.to_str().is_none() {
            self.missing(path, "The stylesheet path cannot be represented as UTF-8.");
            return;
        }
        let mut bytes = Vec::new();
        if let Err(error) = read_bounded(path, &mut bytes) {
            self.missing(
                path,
                format!("Cannot read the stylesheet ({:?}).", error.kind()),
            );
        } else if bytes.len() > MAX_SOURCE_BYTES || self.bytes + bytes.len() > MAX_TOTAL_BYTES {
            self.missing(path, "The stylesheet exceeds the source byte budget.");
        } else {
            match String::from_utf8(bytes) {
                Ok(css) => {
                    self.bytes += css.len();
                    self.result.files.insert(label, css);
                }
                Err(_) => self.missing(path, "The stylesheet is not valid UTF-8."),
            }
        }
    }

    fn label(&self, path: &Path) -> String {
        let relative = self
            .base
            .as_ref()
            .and_then(|base| path.strip_prefix(base).ok())
            .unwrap_or(path);
        let normalized = relative.to_string_lossy();
        let normalized = if cfg!(windows) {
            normalized.replace('\\', "/")
        } else {
            normalized.into_owned()
        };
        if normalized.is_empty() {
            ".".into()
        } else {
            normalized
        }
    }

    fn missing(&mut self, path: &Path, reason: impl Into<String>) {
        self.result.gaps.push(MissingEvidence {
            path: self.label(path),
            location: None,
            reason: reason.into(),
        });
    }
}

fn read_bounded(path: &Path, bytes: &mut Vec<u8>) -> io::Result<()> {
    File::open(path)?
        .take((MAX_SOURCE_BYTES + 1) as u64)
        .read_to_end(bytes)?;
    Ok(())
}

fn is_stylesheet(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("css"))
}
