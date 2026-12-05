#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test helpers fail loudly on broken setup"
)]

use std::fs;
use std::path::{Path, PathBuf};

use assert_cmd::Command;
use rstest::rstest;
use serde_json::{Value, json};
use tempfile::TempDir;

const ENTRY: &str = "snippets/http-retry-backoff/python";
const ENTRY_YAML: &str = "snippets/http-retry-backoff/python/entry.yaml";
const CONCEPT_YAML: &str = "snippets/http-retry-backoff/concept.yaml";

fn valid_fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/valid")
}

fn validate(root: &Path) -> (i32, Value) {
    let output = Command::cargo_bin("canon")
        .unwrap()
        .arg("validate")
        .arg(root)
        .output()
        .unwrap();
    let report = serde_json::from_slice(&output.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout is not JSON ({e}): {}\nstderr: {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    });
    (output.status.code().unwrap(), report)
}

fn broken_catalog(break_it: impl FnOnce(&Path)) -> TempDir {
    let dir = TempDir::new().unwrap();
    copy_dir(&valid_fixture(), dir.path());
    break_it(dir.path());
    dir
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for item in fs::read_dir(from).unwrap() {
        let item = item.unwrap();
        let target = to.join(item.file_name());
        if item.file_type().unwrap().is_dir() {
            copy_dir(&item.path(), &target);
        } else {
            fs::copy(item.path(), target).unwrap();
        }
    }
}

fn edit(root: &Path, file: &str, from: &str, to: &str) {
    let path = root.join(file);
    let text = fs::read_to_string(&path).unwrap();
    assert!(text.contains(from), "{from:?} not in {file}");
    fs::write(path, text.replace(from, to)).unwrap();
}

fn rules_and_files(report: &Value) -> Vec<(String, String)> {
    let mut found: Vec<_> = report["problems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p["rule"].as_str().unwrap().to_string(),
                p["file"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    found.sort();
    found
}

fn pairs(expected: &[(&str, &str)]) -> Vec<(String, String)> {
    expected
        .iter()
        .map(|(rule, file)| ((*rule).to_string(), (*file).to_string()))
        .collect()
}

#[test]
fn valid_catalog_passes_with_no_problems() {
    let (code, report) = validate(&valid_fixture());

    assert_eq!(report, json!({ "ok": true, "problems": [] }));
    assert_eq!(code, 0);
}

#[test]
fn problem_names_entry_file_rule_message_and_severity() {
    let catalog = broken_catalog(|root| fs::remove_file(root.join(ENTRY).join("code.py")).unwrap());

    let (code, report) = validate(catalog.path());

    assert_eq!(
        report,
        json!({
            "ok": false,
            "problems": [{
                "entry": "http-retry-backoff/python",
                "file": "snippets/http-retry-backoff/python/code.py",
                "rule": "missing-file",
                "message": "`code.py` is named in `entry.yaml` but missing",
                "severity": "error",
            }],
        })
    );
    assert_eq!(code, 1);
}

#[test]
fn catalog_without_snippets_folder_is_rejected() {
    let catalog = broken_catalog(|root| fs::remove_dir_all(root.join("snippets")).unwrap());

    let (code, report) = validate(catalog.path());

    assert_eq!(
        rules_and_files(&report),
        pairs(&[("missing-file", "snippets")])
    );
    assert_eq!(code, 1);
}

#[test]
fn unreadable_catalog_exits_with_2_and_no_report() {
    let missing = TempDir::new().unwrap().path().join("nope");

    let output = Command::cargo_bin("canon")
        .unwrap()
        .arg("validate")
        .arg(&missing)
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(2));
    assert_eq!(output.stdout, [] as [u8; 0]);
}

#[test]
fn entry_without_tests_is_rejected() {
    let catalog =
        broken_catalog(|root| fs::remove_dir_all(root.join(ENTRY).join("tests")).unwrap());

    let (_, report) = validate(catalog.path());

    assert_eq!(
        rules_and_files(&report),
        pairs(&[
            (
                "missing-file",
                "snippets/http-retry-backoff/python/tests/test_example.py"
            ),
            ("missing-tests", "snippets/http-retry-backoff/python/tests"),
        ])
    );
}

#[test]
fn example_outside_tests_is_rejected() {
    let catalog = broken_catalog(|root| {
        edit(
            root,
            ENTRY_YAML,
            "example: tests/test_example.py",
            "example: code.py",
        );
    });

    let (_, report) = validate(catalog.path());

    assert_eq!(
        rules_and_files(&report),
        pairs(&[("example-not-a-test", ENTRY_YAML)])
    );
}

#[rstest]
#[case::id("id: http-retry-backoff/python\n")]
#[case::kind("kind: snippet\n")]
#[case::version("version: 1.0.0\n")]
#[case::runtime("runtime: python>=3.11\n")]
#[case::license("license: MIT-0\n")]
#[case::code("code: code.py\n")]
#[case::example("example: tests/test_example.py\n")]
#[case::dependencies("dependencies: {}\n")]
fn entry_missing_a_required_field_is_rejected(#[case] line: &str) {
    let catalog = broken_catalog(|root| edit(root, ENTRY_YAML, line, ""));

    let (code, report) = validate(catalog.path());

    assert_eq!(
        rules_and_files(&report),
        pairs(&[("missing-field", ENTRY_YAML)])
    );
    assert_eq!(code, 1);
}

#[test]
fn concept_missing_a_required_field_is_rejected() {
    let catalog = broken_catalog(|root| {
        edit(
            root,
            CONCEPT_YAML,
            "signature: retry(operation, attempts, base_delay) -> result\n",
            "",
        );
    });

    let (_, report) = validate(catalog.path());

    assert_eq!(
        rules_and_files(&report),
        pairs(&[("missing-field", CONCEPT_YAML)])
    );
}

#[test]
fn missing_concept_yaml_is_rejected() {
    let catalog = broken_catalog(|root| fs::remove_file(root.join(CONCEPT_YAML)).unwrap());

    let (code, report) = validate(catalog.path());

    assert_eq!(
        rules_and_files(&report),
        pairs(&[("missing-file", CONCEPT_YAML)])
    );
    assert_eq!(code, 1);
}

#[rstest]
#[case::code("code.py")]
#[case::test_file("tests/test_example.py")]
fn code_or_test_that_is_not_utf8_is_rejected(#[case] file: &str) {
    let catalog =
        broken_catalog(|root| fs::write(root.join(ENTRY).join(file), b"x = '\xff'\n\xfe").unwrap());

    let (code, report) = validate(catalog.path());

    assert_eq!(
        rules_and_files(&report),
        pairs(&[("unreadable-file", &format!("{ENTRY}/{file}"))])
    );
    assert_eq!(code, 1);
}

#[test]
fn unknown_field_is_rejected() {
    let catalog = broken_catalog(|root| {
        edit(
            root,
            ENTRY_YAML,
            "license: MIT-0",
            "license: MIT-0\nlicence: MIT-0",
        );
    });

    let (_, report) = validate(catalog.path());

    assert_eq!(
        rules_and_files(&report),
        pairs(&[("invalid-yaml", ENTRY_YAML)])
    );
}

#[test]
fn kind_other_than_snippet_is_rejected() {
    let catalog = broken_catalog(|root| edit(root, ENTRY_YAML, "kind: snippet", "kind: template"));

    let (_, report) = validate(catalog.path());

    assert_eq!(
        rules_and_files(&report),
        pairs(&[("unknown-kind", ENTRY_YAML)])
    );
}

#[rstest]
#[case::uppercase_language(ENTRY, "snippets/http-retry-backoff/Python")]
#[case::underscore_and_space_in_concept(
    "snippets/http-retry-backoff",
    "snippets/http_retry backoff"
)]
fn folder_name_that_is_not_a_slug_is_rejected(#[case] from: &str, #[case] to: &str) {
    let catalog = broken_catalog(|root| fs::rename(root.join(from), root.join(to)).unwrap());

    let (_, report) = validate(catalog.path());

    assert_eq!(rules_and_files(&report), pairs(&[("invalid-name", to)]));
}

#[cfg(unix)]
#[test]
fn symlinked_snippets_folder_is_rejected_without_walking_it() {
    let outside = TempDir::new().unwrap();
    let catalog = broken_catalog(|root| {
        fs::rename(root.join("snippets"), outside.path().join("snippets")).unwrap();
        std::os::unix::fs::symlink(outside.path().join("snippets"), root.join("snippets")).unwrap();
    });

    let (_, report) = validate(catalog.path());

    assert_eq!(
        rules_and_files(&report),
        pairs(&[("missing-file", "snippets"), ("symlink", "snippets")])
    );
}

#[cfg(unix)]
#[test]
fn symlinked_file_is_rejected() {
    let outside = TempDir::new().unwrap();
    fs::write(outside.path().join("secret.txt"), "secret").unwrap();
    let catalog = broken_catalog(|root| {
        std::os::unix::fs::symlink(
            outside.path().join("secret.txt"),
            root.join(ENTRY).join("tests/leak.py"),
        )
        .unwrap();
    });

    let (_, report) = validate(catalog.path());

    assert_eq!(
        rules_and_files(&report),
        pairs(&[(
            "symlink",
            "snippets/http-retry-backoff/python/tests/leak.py"
        )])
    );
}

#[cfg(unix)]
#[test]
fn symlinked_folder_is_rejected_without_walking_it() {
    let outside = TempDir::new().unwrap();
    fs::write(outside.path().join("big.py"), vec![b'#'; 300 * 1024]).unwrap();
    let catalog = broken_catalog(|root| {
        std::os::unix::fs::symlink(outside.path(), root.join(ENTRY).join("tests/data")).unwrap();
    });

    let (_, report) = validate(catalog.path());

    assert_eq!(
        rules_and_files(&report),
        pairs(&[("symlink", "snippets/http-retry-backoff/python/tests/data")])
    );
}

#[cfg(unix)]
#[test]
fn symlinked_entry_yaml_is_never_read() {
    let outside = TempDir::new().unwrap();
    let catalog = broken_catalog(|root| {
        let target = outside.path().join("entry.yaml");
        fs::rename(root.join(ENTRY_YAML), &target).unwrap();
        std::os::unix::fs::symlink(&target, root.join(ENTRY_YAML)).unwrap();
    });

    let (_, report) = validate(catalog.path());

    assert_eq!(
        rules_and_files(&report),
        pairs(&[("missing-file", ENTRY_YAML), ("symlink", ENTRY_YAML)])
    );
}

#[rstest]
#[case::parent_dirs("../../../../../../etc/passwd")]
#[case::absolute("/etc/passwd")]
#[case::parent_in_the_middle("tests/../../python/code.py")]
#[case::windows_drive("C:\\\\code.py")]
#[case::dot_prefix("./code.py")]
fn path_leaving_the_entry_folder_is_rejected(#[case] path: &str) {
    let catalog = broken_catalog(|root| {
        edit(
            root,
            ENTRY_YAML,
            "code: code.py",
            &format!("code: \"{path}\""),
        );
    });

    let (_, report) = validate(catalog.path());

    assert_eq!(
        rules_and_files(&report),
        pairs(&[("path-escape", ENTRY_YAML)])
    );
}

#[test]
fn file_over_the_size_limit_is_rejected() {
    let catalog = broken_catalog(|root| {
        fs::write(
            root.join(ENTRY).join("tests/big.py"),
            vec![b'#'; 256 * 1024 + 1],
        )
        .unwrap();
    });

    let (_, report) = validate(catalog.path());

    assert_eq!(
        rules_and_files(&report),
        pairs(&[(
            "file-too-large",
            "snippets/http-retry-backoff/python/tests/big.py"
        )])
    );
}

#[test]
fn yaml_over_its_lower_size_limit_is_rejected() {
    let catalog = broken_catalog(|root| {
        let padding = format!("# {}\n", "x".repeat(64 * 1024));
        let path = root.join(ENTRY_YAML);
        let text = fs::read_to_string(&path).unwrap() + &padding;
        fs::write(path, text).unwrap();
    });

    let (_, report) = validate(catalog.path());

    assert_eq!(
        rules_and_files(&report),
        pairs(&[("file-too-large", ENTRY_YAML)])
    );
}

#[cfg(unix)]
#[test]
fn named_pipe_is_rejected() {
    let catalog = broken_catalog(|root| {
        let status = std::process::Command::new("mkfifo")
            .arg(root.join(ENTRY).join("tests/pipe"))
            .status()
            .unwrap();
        assert!(status.success());
    });

    let (_, report) = validate(catalog.path());

    assert_eq!(
        rules_and_files(&report),
        pairs(&[(
            "special-file",
            "snippets/http-retry-backoff/python/tests/pipe"
        )])
    );
}

#[rstest]
#[case::alias("sources: []", "sources: &list []\nstatus: *list")]
#[case::duplicate_key("status: stable", "status: stable\nstatus: draft")]
#[case::second_document("sources: []", "sources: []\n---\nid: other")]
#[case::top_level_list("id: http-retry-backoff/python", "- id: http-retry-backoff/python")]
fn unsafe_or_ambiguous_yaml_is_rejected(#[case] from: &str, #[case] to: &str) {
    let catalog = broken_catalog(|root| edit(root, ENTRY_YAML, from, to));

    let (code, report) = validate(catalog.path());

    assert!(
        rules_and_files(&report).contains(&("invalid-yaml".to_string(), ENTRY_YAML.to_string())),
        "{report:#}"
    );
    assert_eq!(code, 1);
}

#[test]
fn yaml_nested_past_the_limit_is_rejected_before_the_schema_check() {
    let deep = format!("sources: {}{}", "[".repeat(40), "]".repeat(40));
    let catalog = broken_catalog(|root| edit(root, ENTRY_YAML, "sources: []", &deep));

    let (_, report) = validate(catalog.path());

    let message = report["problems"][0]["message"].as_str().unwrap();
    assert!(
        message.starts_with("YAML is nested deeper than 32 levels"),
        "{report:#}"
    );
}

#[test]
fn yaml_nested_up_to_the_size_limit_does_not_crash() {
    let deep = format!("sources: {}{}", "[".repeat(30_000), "]".repeat(30_000));
    let catalog = broken_catalog(|root| edit(root, ENTRY_YAML, "sources: []", &deep));

    let (code, _) = validate(catalog.path());

    assert_eq!(code, 1);
}

#[test]
fn yaml_that_is_not_utf8_is_rejected() {
    let catalog =
        broken_catalog(|root| fs::write(root.join(ENTRY_YAML), b"id: \xff\xfe\n").unwrap());

    let (_, report) = validate(catalog.path());

    assert_eq!(
        rules_and_files(&report),
        pairs(&[("invalid-yaml", ENTRY_YAML)])
    );
}
