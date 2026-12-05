mod entry;
mod tree;
mod yaml;

use std::collections::BTreeMap;
use std::io;
use std::path::Path;

use serde::Deserialize;
use serde::de::DeserializeOwned;

pub use entry::{Entry, EntryDir, Kind, Snippet, SourceFile};

use crate::report::{Problem, Rule};
use tree::Tree;

const SNIPPETS: &str = "snippets";
const MAX_YAML_BYTES: u64 = 64 * 1024;

pub struct Catalog {
    pub entries: Vec<Entry>,
    pub problems: Vec<Problem>,
}

#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    #[error(transparent)]
    Io(#[from] io::Error),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ConceptFile {
    title: Option<String>,
    summary: Option<String>,
    purpose: Option<String>,
    description: Option<String>,
    signature: Option<String>,
    use_when: Option<Vec<String>>,
    avoid_when: Option<Vec<String>>,
    tags: Option<Vec<String>>,
    related: Option<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EntryFile {
    id: Option<String>,
    kind: Option<String>,
    version: Option<String>,
    status: Option<String>,
    runtime: Option<String>,
    license: Option<String>,
    code: Option<String>,
    example: Option<String>,
    dependencies: Option<BTreeMap<String, String>>,
    sources: Option<Vec<String>>,
}

struct Concept {
    title: String,
    summary: String,
    purpose: String,
    description: String,
    signature: String,
    use_when: Vec<String>,
    avoid_when: Vec<String>,
    tags: Vec<String>,
    related: Vec<String>,
}

pub fn load(root: &Path) -> Result<Catalog, LoadError> {
    let mut problems = Vec::new();
    let mut entries = Vec::new();
    let tree = Tree::walk(root, SNIPPETS, &mut problems)?;
    if !tree.is_dir(SNIPPETS) {
        problems.push(Problem::error(
            Rule::MissingFile,
            None,
            Some(SNIPPETS),
            "the catalog has no `snippets/` folder",
        ));
        return Ok(Catalog { entries, problems });
    }
    for concept in tree.subdirs(SNIPPETS) {
        let dir = format!("{SNIPPETS}/{concept}");
        if !is_slug_or_report(concept, concept, &dir, &mut problems) {
            continue;
        }
        let Some(fields) = load_concept(&tree, concept, &mut problems) else {
            continue;
        };
        for language in tree.subdirs(&dir) {
            let entry_dir = EntryDir::new(concept, language);
            if is_slug_or_report(language, concept, &entry_dir.path(), &mut problems) {
                entries.extend(load_entry(&tree, entry_dir, &fields, &mut problems));
            }
        }
    }
    Ok(Catalog { entries, problems })
}

fn load_concept(tree: &Tree, concept: &str, problems: &mut Vec<Problem>) -> Option<Concept> {
    let file = format!("{SNIPPETS}/{concept}/concept.yaml");
    let mut reporter = Reporter {
        entry_name: concept,
        problems,
    };
    let parsed: ConceptFile = reporter.parse(tree, &file)?;
    let title = reporter.require(&file, "title", parsed.title);
    let summary = reporter.require(&file, "summary", parsed.summary);
    let purpose = reporter.require(&file, "purpose", parsed.purpose);
    let description = reporter.require(&file, "description", parsed.description);
    let signature = reporter.require(&file, "signature", parsed.signature);
    Some(Concept {
        title: title?,
        summary: summary?,
        purpose: purpose?,
        description: description?,
        signature: signature?,
        use_when: parsed.use_when.unwrap_or_default(),
        avoid_when: parsed.avoid_when.unwrap_or_default(),
        tags: parsed.tags.unwrap_or_default(),
        related: parsed.related.unwrap_or_default(),
    })
}

fn load_entry(
    tree: &Tree,
    dir: EntryDir,
    concept: &Concept,
    problems: &mut Vec<Problem>,
) -> Option<Entry> {
    let file = dir.entry_yaml();
    let mut reporter = Reporter {
        entry_name: dir.id(),
        problems,
    };
    let parsed: EntryFile = reporter.parse(tree, &file)?;

    let id = reporter.require(&file, "id", parsed.id);
    let kind = reporter.require(&file, "kind", parsed.kind);
    let version = reporter.require(&file, "version", parsed.version);
    let runtime = reporter.require(&file, "runtime", parsed.runtime);
    let license = reporter.require(&file, "license", parsed.license);
    let code = reporter
        .require(&file, "code", parsed.code)
        .and_then(|path| reporter.resolve_entry_file(tree, &dir, &path))
        .and_then(|path| reporter.read_source(tree, path));
    let example = reporter
        .require(&file, "example", parsed.example)
        .and_then(|path| reporter.resolve_entry_file(tree, &dir, &path));
    if parsed.dependencies.is_none() {
        reporter.error(
            Rule::MissingField,
            &file,
            "`dependencies` is required (use `{}` when there are none)",
        );
    }

    let tests_dir = dir.file("tests");
    let test_paths: Vec<String> = tree.files_under(&tests_dir).map(str::to_string).collect();
    if test_paths.is_empty() {
        reporter.error(
            Rule::MissingTests,
            &tests_dir,
            "at least one test file is required under `tests/`",
        );
    }
    let tests: Option<Vec<SourceFile>> = test_paths
        .into_iter()
        .map(|path| reporter.read_source(tree, path))
        .collect();
    if let Some(example) = &example
        && !example.starts_with(&format!("{tests_dir}/"))
    {
        reporter.error(
            Rule::ExampleNotATest,
            &file,
            format!("`example` must be a test file under `tests/`, got `{example}`"),
        );
    }
    if let Some(kind) = kind.as_deref()
        && kind != "snippet"
    {
        reporter.error(
            Rule::UnknownKind,
            &file,
            format!("unknown kind `{kind}`; v1 supports only `snippet`"),
        );
        return None;
    }

    Some(Entry {
        id: id?,
        version: version?,
        title: concept.title.clone(),
        summary: concept.summary.clone(),
        tags: concept.tags.clone(),
        related: concept.related.clone(),
        sources: parsed.sources.unwrap_or_default(),
        license: license?,
        status: parsed.status,
        kind: Kind::Snippet(Snippet {
            language: dir.language().to_string(),
            purpose: concept.purpose.clone(),
            description: concept.description.clone(),
            signature: concept.signature.clone(),
            use_when: concept.use_when.clone(),
            avoid_when: concept.avoid_when.clone(),
            runtime: runtime?,
            dependencies: parsed.dependencies?,
            code: code?,
            example: example?,
            tests: tests?,
        }),
        dir,
    })
}

fn is_slug_or_report(name: &str, entry: &str, dir: &str, problems: &mut Vec<Problem>) -> bool {
    let is_slug = name.split('-').all(|part| {
        !part.is_empty()
            && part
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    });
    if !is_slug {
        let message =
            format!("folder name `{name}` must be a lowercase slug such as `http-retry-backoff`");
        problems.push(Problem::error(
            Rule::InvalidName,
            Some(entry),
            Some(dir),
            message,
        ));
    }
    is_slug
}

struct Reporter<'a> {
    entry_name: &'a str,
    problems: &'a mut Vec<Problem>,
}

impl Reporter<'_> {
    fn error(&mut self, rule: Rule, file: &str, message: impl Into<String>) {
        self.problems.push(Problem::error(
            rule,
            Some(self.entry_name),
            Some(file),
            message,
        ));
    }

    fn parse<T: DeserializeOwned>(&mut self, tree: &Tree, file: &str) -> Option<T> {
        let Some(size) = tree.size(file) else {
            self.error(Rule::MissingFile, file, format!("`{file}` is missing"));
            return None;
        };
        if size > MAX_YAML_BYTES {
            self.error(
                Rule::FileTooLarge,
                file,
                format!("YAML file is {size} bytes; the limit is {MAX_YAML_BYTES}"),
            );
            return None;
        }
        let parsed =
            read_text(tree, file).and_then(|text| yaml::from_str(&text).map_err(|e| e.to_string()));
        parsed
            .inspect_err(|message| self.error(Rule::InvalidYaml, file, message))
            .ok()
    }

    fn read_source(&mut self, tree: &Tree, path: String) -> Option<SourceFile> {
        match read_text(tree, &path) {
            Ok(text) => Some(SourceFile { path, text }),
            Err(message) => {
                self.error(Rule::UnreadableFile, &path, message);
                None
            }
        }
    }

    fn require(&mut self, file: &str, field: &str, value: Option<String>) -> Option<String> {
        let value = value.filter(|v| !v.trim().is_empty());
        if value.is_none() {
            self.error(Rule::MissingField, file, format!("`{field}` is required"));
        }
        value
    }

    // SECURITY: paths come from untrusted `entry.yaml`; they are checked
    // before being joined so they can't leave the entry folder.
    fn resolve_entry_file(&mut self, tree: &Tree, dir: &EntryDir, path: &str) -> Option<String> {
        let is_plain = path.split('/').all(|part| {
            !part.is_empty() && part != "." && part != ".." && !part.contains(['\\', ':'])
        });
        if !is_plain {
            let message = format!("`{path}` must be a plain relative path inside the entry folder");
            self.error(Rule::PathEscape, &dir.entry_yaml(), message);
            return None;
        }
        let rel = dir.file(path);
        if !tree.contains(&rel) {
            self.error(
                Rule::MissingFile,
                &rel,
                format!("`{path}` is named in `entry.yaml` but missing"),
            );
            return None;
        }
        Some(rel)
    }
}

fn read_text(tree: &Tree, file: &str) -> Result<String, String> {
    let bytes = tree.read(file).map_err(|e| e.to_string())?;
    String::from_utf8(bytes).map_err(|_| "file is not valid UTF-8".to_string())
}
