use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use rstest::rstest;
use serde_json::{Value, json};
use tempfile::TempDir;

const ENTRY_ID: &str = "http-retry-backoff/python";
const CODE_SHA256: &str = "50615a52f267b399fed6cc579e1a1fc3575ed7e4dece3c34f17454cfecee7b0f";
// A server that reaches the network (say, a broken remote check cloning example.com)
// fails here instead of hanging the suite.
const PROCESS_DEADLINE: Duration = Duration::from_secs(30);
const EXIT_POLL_INTERVAL: Duration = Duration::from_millis(20);

fn valid_fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/valid")
}

fn fixture_code() -> String {
    fs::read_to_string(valid_fixture().join("snippets/http-retry-backoff/python/code.py")).unwrap()
}

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=Canon Test",
            "-c",
            "user.email=test@example.com",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .stdout(Stdio::null())
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?} failed");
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

const CONFIG_CONCEPT: &str = "\
title: Load a JSON config file
summary: Read and parse a JSON config file.
purpose: Load settings from a JSON file at startup.
description: Reads the file once; callers retry on their own when it is missing.
signature: load_config(path) -> dict
tags: [json, config]
";

fn add_implementation(root: &Path, concept: &str, language: &str) {
    let dir = root.join("snippets").join(concept).join(language);
    copy_dir(
        &valid_fixture().join("snippets/http-retry-backoff/python"),
        &dir,
    );
    let entry_yaml = dir.join("entry.yaml");
    let text = fs::read_to_string(&entry_yaml).unwrap();
    let id = format!("id: {concept}/{language}");
    fs::write(
        &entry_yaml,
        text.replace("id: http-retry-backoff/python", &id),
    )
    .unwrap();
}

fn add_concept(root: &Path, concept: &str, concept_yaml: &str) {
    let dir = root.join("snippets").join(concept);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("concept.yaml"), concept_yaml).unwrap();
    add_implementation(root, concept, "python");
}

fn catalog_repo() -> TempDir {
    catalog_repo_with(|_| {})
}

fn catalog_repo_with(edit: impl FnOnce(&Path)) -> TempDir {
    let repo = TempDir::new().unwrap();
    copy_dir(&valid_fixture(), repo.path());
    edit(repo.path());
    git(repo.path(), &["init", "--quiet", "--initial-branch=main"]);
    git(repo.path(), &["add", "."]);
    git(repo.path(), &["commit", "--quiet", "-m", "catalog"]);
    repo
}

struct Setup {
    dir: TempDir,
    remote: String,
    env: Vec<(String, String)>,
}

impl Setup {
    fn new(repo: &TempDir) -> Self {
        Self {
            dir: TempDir::new().unwrap(),
            remote: repo.path().display().to_string(),
            env: Vec::new(),
        }
    }

    fn data_dir(&self) -> PathBuf {
        self.dir.path().join("data")
    }

    fn config_path(&self) -> PathBuf {
        self.dir.path().join("canon.toml")
    }

    fn write_config(&self, extra: &str) {
        self.write_config_with(&format!("allow_local_remote = true\n{extra}"));
    }

    fn write_config_with(&self, catalog_and_after: &str) {
        let config = format!(
            "listen = \"127.0.0.1:0\"\ndata_dir = {:?}\n\n[catalog]\nremote = {:?}\n{catalog_and_after}",
            self.data_dir().display().to_string(),
            self.remote,
        );
        fs::write(self.config_path(), config).unwrap();
    }

    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_canon"));
        command
            .arg("serve")
            .arg("--config")
            .arg(self.config_path())
            .envs(self.env.iter().map(|(k, v)| (k, v)));
        command
    }

    fn start(&self) -> Server {
        if !self.config_path().exists() {
            self.write_config("");
        }
        let mut child = self
            .command()
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let stderr = BufReader::new(child.stderr.take().unwrap());
        let (lines, received) = mpsc::channel();
        thread::spawn(move || {
            for line in stderr.lines().map_while(Result::ok) {
                if let Err(mpsc::SendError(line)) = lines.send(line) {
                    eprintln!("[canon serve] {line}");
                }
            }
        });
        let deadline = Instant::now() + PROCESS_DEADLINE;
        let mut seen = String::new();
        let base = loop {
            match received.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                Ok(line) => {
                    if let Some(url) = line.trim().strip_prefix("canon serve: listening on ") {
                        break url.to_string();
                    }
                    seen.push_str(&line);
                    seen.push('\n');
                }
                Err(RecvTimeoutError::Disconnected) => {
                    let status = child.wait().unwrap();
                    panic!("canon serve exited ({status}) before listening:\n{seen}");
                }
                Err(RecvTimeoutError::Timeout) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    panic!("canon serve was not listening after {PROCESS_DEADLINE:?}:\n{seen}");
                }
            }
        };
        Server { child, base }
    }

    fn run_to_exit(&self) -> (i32, String) {
        let mut child = self
            .command()
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stderr = child.stderr.take().unwrap();
        let reader = thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = stderr.read_to_end(&mut bytes);
            String::from_utf8_lossy(&bytes).into_owned()
        });
        let deadline = Instant::now() + PROCESS_DEADLINE;
        let status = loop {
            if let Some(status) = child.try_wait().unwrap() {
                break status;
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                panic!("canon serve had not exited after {PROCESS_DEADLINE:?}");
            }
            thread::sleep(EXIT_POLL_INTERVAL);
        };
        (status.code().unwrap(), reader.join().unwrap())
    }
}

struct Server {
    child: Child,
    base: String,
}

impl Server {
    fn agent() -> ureq::Agent {
        ureq::Agent::config_builder()
            .http_status_as_error(false)
            .build()
            .into()
    }

    fn get(&self, path_and_query: &str) -> (u16, Value) {
        let response = Self::agent()
            .get(format!("{}{path_and_query}", self.base))
            .call()
            .unwrap();
        Self::status_and_json(response)
    }

    fn post(&self, path: &str, body: &[u8]) -> (u16, Value) {
        let response = Self::agent()
            .post(format!("{}{path}", self.base))
            .send(body)
            .unwrap();
        Self::status_and_json(response)
    }

    fn status_and_json(mut response: ureq::http::Response<ureq::Body>) -> (u16, Value) {
        let status = response.status().as_u16();
        let text = response.body_mut().read_to_string().unwrap();
        let body = serde_json::from_str(&text)
            .unwrap_or_else(|e| panic!("response is not JSON ({e}): {text}"));
        (status, body)
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn get_serves_the_code_with_a_header_pin() {
    let repo = catalog_repo();
    let setup = Setup::new(&repo);
    let server = setup.start();

    let (status, body) = server.get(&format!("/api/get?id={ENTRY_ID}"));

    assert_eq!(status, 200, "{body}");
    let pin = format!("catalog: http-retry-backoff/python@1.0.0 sha256:{CODE_SHA256}");
    assert_eq!(body["id"], ENTRY_ID);
    assert_eq!(body["version"], "1.0.0");
    assert_eq!(body["pin"], pin);
    assert_eq!(body["code"], format!("# {pin}\n{}", fixture_code()));
}

#[test]
fn get_of_an_unknown_id_is_not_found() {
    let repo = catalog_repo();
    let setup = Setup::new(&repo);
    let server = setup.start();

    let (status, body) = server.get("/api/get?id=no-such-concept/python");

    assert_eq!(status, 404, "{body}");
    assert_eq!(body["error"], "no entry with that id");
}

#[test]
fn entry_in_a_language_without_a_known_comment_syntax_is_not_served() {
    let repo = catalog_repo_with(|root| {
        let snippets = root.join("snippets/http-retry-backoff");
        fs::rename(snippets.join("python"), snippets.join("cobol")).unwrap();
        let entry_yaml = snippets.join("cobol/entry.yaml");
        let text = fs::read_to_string(&entry_yaml).unwrap();
        fs::write(&entry_yaml, text.replace("/python", "/cobol")).unwrap();
    });
    let setup = Setup::new(&repo);
    let server = setup.start();

    let (status, body) = server.get("/api/get?id=http-retry-backoff/cobol");

    assert_eq!(status, 404, "{body}");
}

#[test]
fn index_is_rebuilt_from_the_existing_clone_without_the_remote() {
    let repo = catalog_repo();
    let setup = Setup::new(&repo);
    drop(setup.start());
    fs::remove_file(setup.data_dir().join("index.sqlite")).unwrap();
    drop(repo);

    let server = setup.start();
    let (status, body) = server.get(&format!("/api/get?id={ENTRY_ID}"));

    assert_eq!(status, 200, "{body}");
    assert_eq!(body["version"], "1.0.0");
}

#[cfg(unix)]
#[test]
fn clone_runs_no_git_hooks_from_the_operator_config() {
    use std::os::unix::fs::PermissionsExt;

    let repo = catalog_repo();
    let mut setup = Setup::new(&repo);
    let hooks = setup.dir.path().join("hooks");
    let marker = setup.dir.path().join("hook-ran");
    fs::create_dir(&hooks).unwrap();
    let hook = hooks.join("post-checkout");
    fs::write(
        &hook,
        format!("#!/bin/sh\ntouch {:?}\n", marker.display().to_string()),
    )
    .unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    let global = setup.dir.path().join("gitconfig");
    fs::write(
        &global,
        format!("[core]\n\thooksPath = {}\n", hooks.display()),
    )
    .unwrap();
    setup
        .env
        .push(("GIT_CONFIG_GLOBAL".into(), global.display().to_string()));

    let server = setup.start();
    let (status, _) = server.get(&format!("/api/get?id={ENTRY_ID}"));

    assert_eq!(status, 200);
    assert!(!marker.exists(), "the post-checkout hook ran");
}

#[rstest]
#[case::unknown_config_key(|s: &mut Setup| s.write_config("surprise = true\n"), "invalid config")]
#[case::zero_rate_limit(
    |s: &mut Setup| s.write_config("\n[limits]\nrequests_per_minute = 0\n"),
    "invalid config"
)]
#[case::local_remote_not_allowed(
    |s: &mut Setup| s.write_config_with(""),
    "local catalog remotes are disabled"
)]
#[case::file_url_not_allowed(
    |s: &mut Setup| {
        s.remote = format!("file://{}", s.remote);
        s.write_config_with("");
    },
    "local catalog remotes are disabled"
)]
#[case::git_protocol(
    |s: &mut Setup| {
        s.remote = "git://example.com/catalog.git".into();
        s.write_config("");
    },
    "catalog remote must use https, ssh or a local path"
)]
#[case::ext_transport(
    |s: &mut Setup| {
        s.remote = "ext::sh -c touch% /tmp/pwned".into();
        s.write_config("");
    },
    "catalog remote must use https, ssh or a local path"
)]
#[case::plain_http(
    |s: &mut Setup| {
        s.remote = "http://example.com/catalog.git".into();
        s.write_config("");
    },
    "catalog remote must use https, ssh or a local path"
)]
#[case::option_injection(
    |s: &mut Setup| {
        s.remote = "--upload-pack=touch /tmp/pwned".into();
        s.write_config("");
    },
    "catalog remote must use https, ssh or a local path"
)]
#[case::password_in_url(
    |s: &mut Setup| {
        s.remote = "https://user:hunter2@example.com/catalog.git".into();
        s.write_config("");
    },
    "credentials do not belong in the catalog remote"
)]
#[case::missing_remote(
    |s: &mut Setup| {
        s.remote = s.dir.path().join("missing").display().to_string();
        s.write_config("");
    },
    "git clone failed"
)]
fn serve_exits_with_code_2_when_it_cannot_start(
    #[case] configure: fn(&mut Setup),
    #[case] expected: &str,
) {
    let repo = catalog_repo();
    let mut setup = Setup::new(&repo);
    configure(&mut setup);

    let (code, stderr) = setup.run_to_exit();

    assert_eq!(code, 2, "{stderr}");
    assert!(stderr.contains(expected), "{stderr}");
}

#[test]
fn search_returns_matching_entries_with_their_summary_fields() {
    let repo = catalog_repo();
    let setup = Setup::new(&repo);
    let server = setup.start();

    let (status, body) = server.get("/api/search?q=transient%20failures");

    assert_eq!(status, 200, "{body}");
    assert_eq!(
        body["results"],
        json!([{
            "id": ENTRY_ID,
            "version": "1.0.0",
            "purpose": "Retry transient failures without overwhelming the remote service.",
            "use_when": ["The failure is transient, such as a timeout or a 503."],
            "avoid_when": ["The operation is not idempotent."],
            "signature": "retry(operation, attempts, base_delay) -> result",
        }])
    );
}

fn result_ids(body: &Value) -> Vec<&str> {
    body["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|hit| hit["id"].as_str().unwrap())
        .collect()
}

#[test]
fn search_ranks_the_closest_match_first() {
    let repo = catalog_repo_with(|root| add_concept(root, "json-config", CONFIG_CONCEPT));
    let setup = Setup::new(&repo);
    let server = setup.start();

    let (status, body) = server.get("/api/search?q=retry");

    assert_eq!(status, 200, "{body}");
    assert_eq!(result_ids(&body), [ENTRY_ID, "json-config/python"]);
}

#[rstest]
#[case::language("&language=typescript", &["http-retry-backoff/typescript"])]
#[case::one_tag("&tags=config", &["json-config/python"])]
#[case::every_tag_must_match("&tags=http,config", &[])]
#[case::limit("&limit=1", &[ENTRY_ID])]
fn search_filters_results(#[case] filter: &str, #[case] expected: &[&str]) {
    let repo = catalog_repo_with(|root| {
        add_implementation(root, "http-retry-backoff", "typescript");
        add_concept(root, "json-config", CONFIG_CONCEPT);
    });
    let setup = Setup::new(&repo);
    let server = setup.start();

    let (status, body) = server.get(&format!("/api/search?q=retry{filter}"));

    assert_eq!(status, 200, "{body}");
    assert_eq!(result_ids(&body), expected);
}

#[rstest]
#[case::unbalanced_quote("retry%22")]
#[case::column_filter("purpose:retry")]
#[case::prefix_star("retr*")]
#[case::near_group("NEAR(retry%20backoff)")]
#[case::boolean_operators("retry%20AND%20NOT")]
#[case::caret("%5Eretry")]
fn search_treats_fts5_syntax_as_plain_text(#[case] query: &str) {
    let repo = catalog_repo();
    let setup = Setup::new(&repo);
    let server = setup.start();

    let (status, body) = server.get(&format!("/api/search?q={query}"));

    assert_eq!(status, 200, "{body}");
}

#[test]
fn search_without_letters_or_digits_is_a_bad_request() {
    let repo = catalog_repo();
    let setup = Setup::new(&repo);
    let server = setup.start();

    let (status, body) = server.get("/api/search?q=%22*%3A%22");

    assert_eq!(status, 400, "{body}");
    assert_eq!(
        body["error"],
        "the query has no letters or digits to search for"
    );
}

#[test]
fn search_query_over_512_bytes_is_a_bad_request() {
    let repo = catalog_repo();
    let setup = Setup::new(&repo);
    let server = setup.start();

    let (status, body) = server.get(&format!("/api/search?q={}", "a".repeat(513)));

    assert_eq!(status, 400, "{body}");
    assert_eq!(body["error"], "the query is longer than 512 bytes");
}

#[test]
fn search_returns_at_most_50_results() {
    let repo = catalog_repo_with(|root| {
        for n in 0..51 {
            add_concept(root, &format!("json-config-{n}"), CONFIG_CONCEPT);
        }
    });
    let setup = Setup::new(&repo);
    let server = setup.start();

    let (status, body) = server.get("/api/search?q=json&limit=1000");

    assert_eq!(status, 200, "{body}");
    assert_eq!(result_ids(&body).len(), 50);
}

#[test]
fn request_body_over_64_kib_is_rejected() {
    let repo = catalog_repo();
    let setup = Setup::new(&repo);
    let server = setup.start();

    let (status, body) = server.post("/api/search", &vec![b'a'; 64 * 1024 + 1]);

    assert_eq!(status, 413, "{body}");
}

#[test]
fn client_over_its_rate_limit_is_told_to_slow_down() {
    let repo = catalog_repo();
    let setup = Setup::new(&repo);
    setup.write_config("\n[limits]\nrequests_per_minute = 1\nburst = 2\n");
    let server = setup.start();
    let get = format!("/api/get?id={ENTRY_ID}");

    let statuses = [server.get(&get).0, server.get(&get).0];
    let (status, body) = server.get(&get);

    assert_eq!(statuses, [200, 200]);
    assert_eq!(status, 429, "{body}");
    assert_eq!(body["error"], "too many requests; slow down");
}

#[test]
fn query_string_over_4096_bytes_is_rejected() {
    let repo = catalog_repo();
    let setup = Setup::new(&repo);
    let server = setup.start();

    let (status, body) = server.get(&format!("/api/get?id={}", "a".repeat(4097)));

    assert_eq!(status, 414, "{body}");
}

#[test]
fn serve_refuses_a_clone_of_a_different_remote() {
    let repo = catalog_repo();
    let other = catalog_repo();
    let mut setup = Setup::new(&repo);
    drop(setup.start());
    setup.remote = other.path().display().to_string();
    setup.write_config("");

    let (code, stderr) = setup.run_to_exit();

    assert_eq!(code, 2, "{stderr}");
    assert!(
        stderr.contains("was cloned from a different remote"),
        "{stderr}"
    );
}

#[test]
fn startup_errors_do_not_echo_remote_credentials() {
    let repo = catalog_repo();
    let mut setup = Setup::new(&repo);
    setup.remote = "https://user:hunter2@example.com/catalog.git".into();
    setup.write_config("");

    let (_, stderr) = setup.run_to_exit();

    assert!(!stderr.contains("hunter2"), "{stderr}");
}
