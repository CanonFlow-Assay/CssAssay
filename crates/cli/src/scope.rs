use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{self, Read},
    path::{Component, Path, PathBuf},
};

use cssassay_core::{MAX_SOURCE_BYTES, MissingEvidence};

const MAX_TOTAL_BYTES: usize = 32 * 1024 * 1024;
const MAX_ENTRIES: usize = 10_000;
const MAX_DEPTH: usize = 32;
const TRAVERSAL_LIMIT: &str = "The filesystem scope exceeds the traversal limit.";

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
        files: BTreeSet::new(),
        directories: BTreeMap::new(),
        depth_limited: BTreeSet::new(),
        rejected: BTreeSet::new(),
        entries: 0,
        bytes: 0,
        result: Discovered::default(),
    };
    // Preserve trailing separators for filesystem checks. Path equality ignores them.
    let roots: BTreeSet<_> = paths.iter().map(|path| path.as_os_str()).collect();
    for root in roots {
        state.visit(Path::new(root), 0, true);
    }
    // A cutoff belongs to one root. Children of canonical directories have the
    // same path keys as files and directories reached through another root.
    for path in std::mem::take(&mut state.depth_limited) {
        if !state.files.contains(&path)
            && !state.directories.contains_key(&path)
            && !state.rejected.contains(&path)
        {
            state.missing(&path, TRAVERSAL_LIMIT);
        }
    }
    state.result
}

struct Walk {
    base: Option<PathBuf>,
    files: BTreeSet<PathBuf>,
    directories: BTreeMap<PathBuf, usize>,
    depth_limited: BTreeSet<PathBuf>,
    rejected: BTreeSet<PathBuf>,
    entries: usize,
    bytes: usize,
    result: Discovered,
}

impl Walk {
    fn visit(&mut self, path: &Path, depth: usize, explicit: bool) {
        if depth > MAX_DEPTH {
            self.depth_limited.insert(path.to_owned());
            return;
        }
        if !explicit && self.entries >= MAX_ENTRIES {
            self.missing(path, TRAVERSAL_LIMIT);
            return;
        }
        let entry = inspect(path, explicit);
        // Overlapping roots can name files already observed at the entry limit.
        // A shallower directory visit can still reach previously unseen children.
        match &entry {
            Ok(Entry::Stylesheet(file, _)) if self.files.contains(file) => return,
            Ok(Entry::Directory(dir))
                if self.directories.get(dir).is_some_and(|seen| *seen <= depth) =>
            {
                return;
            }
            _ => {}
        }
        if self.entries >= MAX_ENTRIES {
            self.missing(path, TRAVERSAL_LIMIT);
            return;
        }
        self.entries += 1;
        match entry {
            Ok(Entry::Directory(directory)) => {
                self.directories.insert(directory.clone(), depth);
                self.directory(&directory, depth);
            }
            Ok(Entry::Stylesheet(file, stamp)) => {
                self.files.insert(file.clone());
                self.stylesheet(&file, &stamp);
            }
            Ok(Entry::Ignored) => {
                // Ignored entries have no record in files or directories.
                self.depth_limited.remove(path);
            }
            Err(reason) => {
                // Inspection reached the entry. Keep its actual rejection and match
                // the lexical path without resolving a rejected link to its target.
                let key = self.base.as_deref().unwrap_or(Path::new("")).join(path);
                self.rejected.insert(key);
                self.missing(path, reason);
            }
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

    fn stylesheet(&mut self, path: &Path, stamp: &FileStamp) {
        if path.to_str().is_none() {
            self.missing(path, "The stylesheet path cannot be represented as UTF-8.");
            return;
        }
        let mut bytes = Vec::new();
        let limit = MAX_SOURCE_BYTES.min(MAX_TOTAL_BYTES - self.bytes);
        if let Err(error) = read_bounded(path, stamp, limit, &mut bytes) {
            self.missing(
                path,
                format!("Cannot read the stylesheet ({:?}).", error.kind()),
            );
        } else if bytes.len() > limit {
            self.missing(path, "The stylesheet exceeds the source byte budget.");
        } else {
            match String::from_utf8(bytes) {
                Ok(css) => {
                    self.bytes += css.len();
                    self.result.files.insert(self.label(path), css);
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
        match relative.to_str() {
            Some("") => ".".into(),
            Some(text) if cfg!(windows) => text.replace('\\', "/"),
            Some(text) => text.into(),
            // Escape unrepresentable names so distinct gaps survive deduplication.
            None => format!("{relative:?}"),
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

enum Entry {
    Directory(PathBuf),
    Stylesheet(PathBuf, FileStamp),
    Ignored,
}

fn inspect(path: &Path, explicit: bool) -> Result<Entry, String> {
    let metadata = |part: &Path| {
        let meta = fs::symlink_metadata(part)
            .map_err(|error| format!("Cannot read the path ({:?}).", error.kind()))?;
        if meta.is_symlink() {
            return Err(
                "This path contains a symbolic link. Supply its source path explicitly.".to_owned(),
            );
        }
        Ok(meta)
    };
    if explicit {
        // symlink_metadata only inspects the last component. Check prefixes before
        // resolving '..', a trailing slash or '/.'. Descendants have checked parents.
        let mut prefix = PathBuf::new();
        for component in path.components() {
            prefix.push(component);
            if matches!(component, Component::Normal(_)) && prefix.as_os_str() != path.as_os_str() {
                metadata(&prefix)?;
            }
        }
    }
    let meta = metadata(path)?;
    let canonical = || {
        let resolved = path
            .canonicalize()
            .map_err(|error| format!("Cannot resolve the path ({:?}).", error.kind()))?;
        // Directory entries already have a canonical parent. Do not follow
        // a newly substituted parent link into a different directory.
        if !explicit && resolved != path {
            return Err("The path changed during traversal.".to_owned());
        }
        Ok(resolved)
    };
    if meta.is_dir() {
        canonical().map(Entry::Directory)
    } else if meta.is_file() && is_stylesheet(path) {
        let stamp = FileStamp::from(&meta);
        let file = canonical()?;
        stamp
            .verify(&metadata(path)?)
            .map_err(|error| error.to_string())?;
        Ok(Entry::Stylesheet(file, stamp))
    } else if explicit || is_stylesheet(path) {
        Err("Supply a regular .css file or a directory of stylesheets.".into())
    } else {
        Ok(Entry::Ignored)
    }
}

// Detect observed changes. Matching metadata does not guarantee a stable snapshot.
#[derive(PartialEq)]
struct FileStamp {
    len: u64,
    modified: Option<std::time::SystemTime>,
    #[cfg(unix)]
    identity: (u64, u64, i64, i64),
}

impl From<&fs::Metadata> for FileStamp {
    fn from(meta: &fs::Metadata) -> Self {
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;
        Self {
            len: meta.len(),
            modified: meta.modified().ok(),
            #[cfg(unix)]
            identity: (meta.dev(), meta.ino(), meta.ctime(), meta.ctime_nsec()),
        }
    }
}

impl FileStamp {
    fn verify(&self, meta: &fs::Metadata) -> io::Result<()> {
        if meta.is_file() && *self == Self::from(meta) {
            Ok(())
        } else {
            Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "The stylesheet changed during the scan.",
            ))
        }
    }
}

fn read_bounded(
    path: &Path,
    stamp: &FileStamp,
    limit: usize,
    bytes: &mut Vec<u8>,
) -> io::Result<()> {
    stamp.verify(&fs::symlink_metadata(path)?)?;
    let file = File::open(path)?;
    stamp.verify(&file.metadata()?)?;
    (&file).take((limit + 1) as u64).read_to_end(bytes)?;
    stamp.verify(&file.metadata()?)?;
    stamp.verify(&fs::symlink_metadata(path)?)
}

fn is_stylesheet(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("css"))
}

#[cfg(all(unix, test))]
#[test]
fn changes_after_inspection() -> Result<(), Box<dyn std::error::Error>> {
    use std::os::unix::fs::symlink;
    let dir = std::env::temp_dir().join(format!("cssassay-p3-{}", std::process::id()));
    fs::create_dir(&dir)?;
    let file = dir.join("input.css");
    let other = dir.join("other.css");
    let mut accepted = Vec::new();
    for mode in ["stable", "edit", "rename", "link"] {
        fs::write(&file, "a{}")?;
        fs::write(&other, "b{}")?;
        let Ok(Entry::Stylesheet(selected, stamp)) = inspect(&file, true) else {
            return Err("stable input failed inspection".into());
        };
        match mode {
            "edit" => fs::write(&file, "longer{}")?,
            "rename" => fs::rename(&other, &file)?,
            "link" => {
                fs::remove_file(&file)?;
                symlink(&other, &file)?;
            }
            _ => {}
        }
        let mut bytes = Vec::new();
        match read_bounded(&selected, &stamp, MAX_SOURCE_BYTES, &mut bytes) {
            Ok(()) => accepted.push((mode, bytes)),
            Err(error) if error.kind() == io::ErrorKind::InvalidData => assert!(bytes.is_empty()),
            Err(error) => return Err(error.into()),
        }
        fs::remove_file(&file)?;
    }
    let parent = dir.join("selected");
    fs::create_dir(&parent)?;
    let child = parent.canonicalize()?.join("input.css");
    fs::write(&child, "a{}")?;
    assert!(matches!(inspect(&child, false), Ok(Entry::Stylesheet(..))));
    fs::rename(&parent, dir.join("moved"))?;
    fs::write(&file, "b{}")?;
    symlink(dir.canonicalize()?, &parent)?;
    let replaced = inspect(&child, false);
    fs::remove_dir_all(&dir)?;
    assert!(replaced.is_err());
    assert_eq!(accepted, vec![("stable", b"a{}".to_vec())]);
    Ok(())
}
