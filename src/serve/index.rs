use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags, OptionalExtension, Transaction, params};
use serde::Serialize;

use crate::catalog::{self, Entry, Kind, LoadError, Snippet};

use super::pin;

const SCHEMA: &str = "
CREATE TABLE entries (
    id TEXT PRIMARY KEY,
    version TEXT NOT NULL,
    language TEXT NOT NULL,
    purpose TEXT NOT NULL,
    signature TEXT NOT NULL,
    use_when TEXT NOT NULL,
    avoid_when TEXT NOT NULL,
    code TEXT NOT NULL
);
CREATE TABLE entry_tags (
    entry_id TEXT NOT NULL REFERENCES entries(id),
    tag TEXT NOT NULL,
    PRIMARY KEY (entry_id, tag)
);
CREATE VIRTUAL TABLE entries_fts USING fts5(
    id, title, summary, purpose, description, use_when, signature, tags,
    tokenize = 'porter unicode61'
);
";

const SEARCH: &str = "
SELECT e.id, e.version, e.purpose, e.use_when, e.avoid_when, e.signature
FROM entries_fts JOIN entries AS e ON e.rowid = entries_fts.rowid
WHERE entries_fts MATCH ?1
  AND (?2 IS NULL OR e.language = ?2)
  AND NOT EXISTS (
    SELECT 1 FROM json_each(?3) AS wanted
    WHERE wanted.value NOT IN (SELECT tag FROM entry_tags WHERE entry_id = e.id)
  )
ORDER BY bm25(entries_fts), e.id
LIMIT ?4
";

#[derive(Debug, thiserror::Error)]
pub enum IndexError {
    #[error(transparent)]
    Load(#[from] LoadError),
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("index database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("index data is malformed: {0}")]
    Json(#[from] serde_json::Error),
}

pub struct Indexed {
    pub entries: usize,
    pub skipped: Vec<String>,
}

pub struct SearchQuery<'a> {
    pub words: &'a [String],
    pub language: Option<&'a str>,
    pub tags: &'a [String],
    pub limit: usize,
}

#[derive(Serialize)]
pub struct SearchHit {
    pub id: String,
    pub version: String,
    pub purpose: String,
    pub use_when: Vec<String>,
    pub avoid_when: Vec<String>,
    pub signature: String,
}

pub struct EntryCode {
    pub version: String,
    pub language: String,
    pub code: String,
}

#[derive(Clone)]
pub struct Index {
    path: PathBuf,
}

impl Index {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn rebuild(&self, clone: &Path) -> Result<Indexed, IndexError> {
        let catalog = catalog::load(clone)?;
        let partial = self.path.with_extension("partial");
        if partial.exists() {
            fs::remove_file(&partial)?;
        }
        let mut conn = Connection::open(&partial)?;
        conn.execute_batch(SCHEMA)?;
        let tx = conn.transaction()?;
        let mut indexed = Indexed {
            entries: 0,
            skipped: Vec::new(),
        };
        for entry in &catalog.entries {
            let Kind::Snippet(snippet) = &entry.kind;
            if pin::comment_prefix(&snippet.language).is_none() {
                indexed.skipped.push(entry.id.clone());
                continue;
            }
            if insert_entry(&tx, entry, snippet)? {
                indexed.entries += 1;
            }
        }
        tx.commit()?;
        drop(conn);
        fs::rename(&partial, &self.path)?;
        Ok(indexed)
    }

    pub fn search(&self, query: &SearchQuery) -> Result<Vec<SearchHit>, IndexError> {
        let conn = self.open()?;
        let mut statement = conn.prepare(SEARCH)?;
        let limit = i64::try_from(query.limit).unwrap_or(i64::MAX);
        let rows = statement.query_map(
            params![
                match_expression(query.words),
                query.language,
                serde_json::to_string(query.tags)?,
                limit
            ],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                ))
            },
        )?;
        let mut hits = Vec::new();
        for row in rows {
            let (id, version, purpose, use_when, avoid_when, signature) = row?;
            hits.push(SearchHit {
                id,
                version,
                purpose,
                use_when: serde_json::from_str(&use_when)?,
                avoid_when: serde_json::from_str(&avoid_when)?,
                signature,
            });
        }
        Ok(hits)
    }

    pub fn code(&self, id: &str) -> Result<Option<EntryCode>, IndexError> {
        let conn = self.open()?;
        let record = conn
            .query_row(
                "SELECT version, language, code FROM entries WHERE id = ?1",
                params![id],
                |row| {
                    Ok(EntryCode {
                        version: row.get(0)?,
                        language: row.get(1)?,
                        code: row.get(2)?,
                    })
                },
            )
            .optional()?;
        Ok(record)
    }

    fn open(&self) -> Result<Connection, IndexError> {
        Ok(Connection::open_with_flags(
            &self.path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?)
    }
}

fn insert_entry(tx: &Transaction, entry: &Entry, snippet: &Snippet) -> Result<bool, IndexError> {
    let inserted = tx.execute(
        "INSERT OR IGNORE INTO entries
            (id, version, language, purpose, signature, use_when, avoid_when, code)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            entry.id,
            entry.version,
            snippet.language,
            snippet.purpose,
            snippet.signature,
            serde_json::to_string(&snippet.use_when)?,
            serde_json::to_string(&snippet.avoid_when)?,
            snippet.code.text,
        ],
    )?;
    if inserted == 0 {
        return Ok(false);
    }
    let rowid = tx.last_insert_rowid();
    tx.execute(
        "INSERT INTO entries_fts
            (rowid, id, title, summary, purpose, description, use_when, signature, tags)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            rowid,
            entry.id,
            entry.title,
            entry.summary,
            snippet.purpose,
            snippet.description,
            snippet.use_when.join("\n"),
            snippet.signature,
            entry.tags.join(" "),
        ],
    )?;
    for tag in &entry.tags {
        tx.execute(
            "INSERT OR IGNORE INTO entry_tags (entry_id, tag) VALUES (?1, ?2)",
            params![entry.id, tag],
        )?;
    }
    Ok(true)
}

// SECURITY: user input never reaches FTS5 query syntax. Words are reduced to
// letters and digits and each one is quoted, so operators, column filters,
// `NEAR` and `*` in a query are matched as plain text or dropped.
fn match_expression(words: &[String]) -> String {
    words
        .iter()
        .map(|word| format!("\"{}\"", word.replace('"', "\"\"")))
        .collect::<Vec<_>>()
        .join(" OR ")
}

pub fn query_words(query: &str) -> Vec<String> {
    query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_string)
        .collect()
}
