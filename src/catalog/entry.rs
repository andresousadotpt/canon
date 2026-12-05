use std::collections::BTreeMap;

use super::SNIPPETS;

#[derive(Debug, Clone)]
pub struct Entry {
    pub id: String,
    pub version: String,
    pub title: String,
    pub summary: String,
    pub tags: Vec<String>,
    pub related: Vec<String>,
    pub sources: Vec<String>,
    pub license: String,
    pub status: Option<String>,
    pub dir: EntryDir,
    pub kind: Kind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryDir {
    id: String,
    language: String,
}

impl EntryDir {
    pub(super) fn new(concept: &str, language: &str) -> Self {
        Self {
            id: format!("{concept}/{language}"),
            language: language.to_string(),
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn language(&self) -> &str {
        &self.language
    }

    pub fn path(&self) -> String {
        format!("{SNIPPETS}/{}", self.id)
    }

    pub fn file(&self, rel: &str) -> String {
        format!("{SNIPPETS}/{}/{rel}", self.id)
    }

    pub fn entry_yaml(&self) -> String {
        self.file("entry.yaml")
    }
}

#[derive(Debug, Clone)]
pub enum Kind {
    Snippet(Snippet),
}

#[derive(Debug, Clone)]
pub struct Snippet {
    pub language: String,
    pub purpose: String,
    pub description: String,
    pub signature: String,
    pub use_when: Vec<String>,
    pub avoid_when: Vec<String>,
    pub runtime: String,
    pub dependencies: BTreeMap<String, String>,
    pub code: SourceFile,
    pub example: String,
    pub tests: Vec<SourceFile>,
}

#[derive(Debug, Clone)]
pub struct SourceFile {
    pub path: String,
    pub text: String,
}
