use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Rule {
    MissingFile,
    MissingField,
    MissingTests,
    ExampleNotATest,
    InvalidYaml,
    InvalidName,
    UnknownKind,
    IdMismatch,
    DuplicateId,
    InvalidVersion,
    InvalidRuntime,
    UnpinnedDependency,
    LicenseNotAllowed,
    PathEscape,
    Symlink,
    SpecialFile,
    FileTooLarge,
    UnreadableFile,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Problem {
    pub entry: Option<String>,
    pub file: Option<String>,
    pub rule: Rule,
    pub message: String,
    pub severity: Severity,
}

impl Problem {
    pub fn error(
        rule: Rule,
        entry: Option<&str>,
        file: Option<&str>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            entry: entry.map(str::to_string),
            file: file.map(str::to_string),
            rule,
            message: message.into(),
            severity: Severity::Error,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Report {
    ok: bool,
    problems: Vec<Problem>,
}

impl Report {
    #[must_use]
    pub fn new(mut problems: Vec<Problem>) -> Self {
        problems.sort();
        problems.dedup();
        let ok = !problems.iter().any(|p| p.severity == Severity::Error);
        Self { ok, problems }
    }

    #[must_use]
    pub fn has_errors(&self) -> bool {
        !self.ok
    }

    pub fn to_json(&self) -> serde_json::Result<String> {
        serde_json::to_string_pretty(self)
    }
}
