use std::collections::BTreeMap;
use std::path::Path;

use crate::catalog::{self, Entry, Kind, LoadError};
use crate::report::{Problem, Report, Rule};

const NO_ATTRIBUTION_LICENSES: &[&str] = &["MIT-0", "0BSD"];

pub fn run(root: &Path) -> Result<Report, LoadError> {
    let catalog = catalog::load(root)?;
    let mut problems = catalog.problems;
    for entry in &catalog.entries {
        check_entry(entry, &mut problems);
    }
    check_duplicate_ids(&catalog.entries, &mut problems);
    Ok(Report::new(problems))
}

fn check_entry(entry: &Entry, problems: &mut Vec<Problem>) {
    let file = entry.dir.entry_yaml();
    let expected_id = entry.dir.id();
    let mut error = |rule, message: String| {
        problems.push(Problem::error(
            rule,
            Some(expected_id),
            Some(&file),
            message,
        ));
    };

    if entry.id != expected_id {
        error(
            Rule::IdMismatch,
            format!(
                "`id` must be `{expected_id}` (the folder path), got `{}`",
                entry.id
            ),
        );
    }
    if semver::Version::parse(&entry.version).is_err() {
        error(
            Rule::InvalidVersion,
            format!(
                "`version` must be semver (e.g. 1.2.0), got `{}`",
                entry.version
            ),
        );
    }
    if !NO_ATTRIBUTION_LICENSES.contains(&entry.license.as_str()) {
        let allowed = NO_ATTRIBUTION_LICENSES.join(", ");
        error(
            Rule::LicenseNotAllowed,
            format!(
                "license `{}` is not allowed; use one of {allowed}",
                entry.license
            ),
        );
    }

    let Kind::Snippet(snippet) = &entry.kind;
    if !is_runtime_range(&snippet.runtime) {
        let message = format!(
            "`runtime` must look like `python>=3.11` or `python>=3.11,<4`, got `{}`",
            snippet.runtime
        );
        error(Rule::InvalidRuntime, message);
    }
    for (name, version) in &snippet.dependencies {
        if !is_pinned(version) {
            let message = format!(
                "dependency `{name}` must be pinned to one exact version (e.g. 2.32.3), got `{version}`"
            );
            error(Rule::UnpinnedDependency, message);
        }
    }
}

fn check_duplicate_ids(entries: &[Entry], problems: &mut Vec<Problem>) {
    let mut by_id: BTreeMap<&str, Vec<&Entry>> = BTreeMap::new();
    for entry in entries {
        by_id.entry(&entry.id).or_default().push(entry);
    }
    for (id, same) in by_id.into_iter().filter(|(_, same)| same.len() > 1) {
        let dirs = same
            .iter()
            .map(|e| e.dir.path())
            .collect::<Vec<_>>()
            .join(", ");
        for entry in same {
            problems.push(Problem::error(
                Rule::DuplicateId,
                Some(entry.dir.id()),
                Some(&entry.dir.entry_yaml()),
                format!("id `{id}` is used by {dirs}"),
            ));
        }
    }
}

fn is_pinned(version: &str) -> bool {
    let is_version_char = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+' | '_');
    let has_wildcard = version
        .split(['.', '-', '+'])
        .any(|part| part.eq_ignore_ascii_case("x"));
    version.starts_with(|c: char| c.is_ascii_digit())
        && version.chars().all(is_version_char)
        && !has_wildcard
}

fn is_runtime_range(runtime: &str) -> bool {
    let is_version = |v: &str| {
        v.split('.')
            .all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    };
    let is_name = |n: &str| {
        n.starts_with(|c: char| c.is_ascii_lowercase())
            && n.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    };
    let Some((name, range)) = runtime.split_once(">=") else {
        return false;
    };
    match range.split_once(",<") {
        Some((low, high)) => is_name(name) && is_version(low) && is_version(high),
        None => is_name(name) && is_version(range),
    }
}
