use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, Metadata};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use crate::report::{Problem, Rule};

pub const MAX_FILE_BYTES: u64 = 256 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum ReadError {
    #[error("file was not accepted by the catalog walk")]
    NotAccepted,
    #[error("path resolves outside the catalog")]
    OutsideCatalog,
    #[error("file changed while the catalog was being read")]
    Changed,
    #[error("file is larger than {MAX_FILE_BYTES} bytes")]
    TooLarge,
    #[error(transparent)]
    Io(#[from] io::Error),
}

// SECURITY: catalog content is untrusted. The walk never follows symlinks and
// rejects special and oversized files; `read` opens only files the walk accepted.
pub struct Tree {
    root: PathBuf,
    dirs: BTreeSet<String>,
    files: BTreeMap<String, Metadata>,
}

impl Tree {
    pub fn walk(root: &Path, top: &str, problems: &mut Vec<Problem>) -> io::Result<Self> {
        let mut tree = Self {
            root: fs::canonicalize(root)?,
            dirs: BTreeSet::new(),
            files: BTreeMap::new(),
        };
        let mut pending = Vec::new();
        if let Err(e) = tree.visit(top.to_string(), &mut pending, problems)
            && e.kind() != io::ErrorKind::NotFound
        {
            return Err(e);
        }
        while let Some(dir) = pending.pop() {
            for item in fs::read_dir(tree.root.join(&dir))? {
                let item = item?;
                let Some(name) = item.file_name().to_str().map(str::to_string) else {
                    let shown = format!("{dir}/{}", item.file_name().to_string_lossy());
                    problems.push(walk_problem(
                        Rule::InvalidName,
                        &shown,
                        "file names must be valid UTF-8",
                    ));
                    continue;
                };
                tree.visit(format!("{dir}/{name}"), &mut pending, problems)?;
            }
            tree.dirs.insert(dir);
        }
        Ok(tree)
    }

    fn visit(
        &mut self,
        rel: String,
        pending: &mut Vec<String>,
        problems: &mut Vec<Problem>,
    ) -> io::Result<()> {
        let meta = fs::symlink_metadata(self.root.join(&rel))?;
        if meta.is_symlink() {
            problems.push(walk_problem(
                Rule::Symlink,
                &rel,
                "symlinks are not allowed in a catalog",
            ));
        } else if meta.is_dir() {
            pending.push(rel);
        } else if !meta.is_file() {
            problems.push(walk_problem(
                Rule::SpecialFile,
                &rel,
                "only regular files and folders are allowed",
            ));
        } else if meta.len() > MAX_FILE_BYTES {
            let message = format!(
                "file is {} bytes; the limit is {MAX_FILE_BYTES}",
                meta.len()
            );
            problems.push(walk_problem(Rule::FileTooLarge, &rel, message));
        } else {
            self.files.insert(rel, meta);
        }
        Ok(())
    }

    pub fn is_dir(&self, rel: &str) -> bool {
        self.dirs.contains(rel)
    }

    pub fn contains(&self, rel: &str) -> bool {
        self.files.contains_key(rel)
    }

    pub fn size(&self, rel: &str) -> Option<u64> {
        self.files.get(rel).map(Metadata::len)
    }

    pub fn read(&self, rel: &str) -> Result<Vec<u8>, ReadError> {
        let walked = self.files.get(rel).ok_or(ReadError::NotAccepted)?;
        let path = self.root.join(rel);
        if !fs::canonicalize(&path)?.starts_with(&self.root) {
            return Err(ReadError::OutsideCatalog);
        }
        let file = File::open(&path)?;
        if !same_file(walked, &file.metadata()?) {
            return Err(ReadError::Changed);
        }
        let mut bytes = Vec::new();
        file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_FILE_BYTES {
            return Err(ReadError::TooLarge);
        }
        Ok(bytes)
    }

    pub fn subdirs<'a>(&'a self, dir: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.dirs.iter().filter_map(move |path| {
            let name = path.strip_prefix(dir)?.strip_prefix('/')?;
            (!name.contains('/')).then_some(name)
        })
    }

    pub fn files_under<'a>(&'a self, dir: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.files
            .keys()
            .filter(move |path| {
                path.strip_prefix(dir)
                    .is_some_and(|rest| rest.starts_with('/'))
            })
            .map(String::as_str)
    }
}

fn walk_problem(rule: Rule, rel: &str, message: impl Into<String>) -> Problem {
    let parts: Vec<&str> = rel.split('/').skip(1).collect();
    let entry = match parts.as_slice() {
        [concept, language, _, ..] => Some(format!("{concept}/{language}")),
        [concept, ..] => Some((*concept).to_string()),
        [] => None,
    };
    Problem::error(rule, entry.as_deref(), Some(rel), message)
}

#[cfg(unix)]
fn same_file(walked: &Metadata, opened: &Metadata) -> bool {
    use std::os::unix::fs::MetadataExt;
    opened.is_file() && walked.dev() == opened.dev() && walked.ino() == opened.ino()
}

#[cfg(not(unix))]
fn same_file(walked: &Metadata, opened: &Metadata) -> bool {
    opened.is_file() && walked.len() == opened.len()
}
