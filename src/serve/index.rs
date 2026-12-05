use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags, OptionalExtension, params};

use crate::catalog::{self, Kind, LoadError};

use super::pin;

const SCHEMA: &str = "
CREATE TABLE entries (
    id TEXT PRIMARY KEY,
    version TEXT NOT NULL,
    language TEXT NOT NULL,
    code TEXT NOT NULL
);
";

#[derive(Debug, thiserror::Error)]
pub enum IndexError {
    #[error(transparent)]
    Load(#[from] LoadError),
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("index database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
}

pub struct Indexed {
    pub entries: usize,
    pub skipped: Vec<String>,
}

pub struct CodeRecord {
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
        {
            let mut insert = tx.prepare(
                "INSERT OR IGNORE INTO entries (id, version, language, code) VALUES (?1, ?2, ?3, ?4)",
            )?;
            for entry in &catalog.entries {
                let Kind::Snippet(snippet) = &entry.kind;
                if pin::comment_prefix(&snippet.language).is_none() {
                    indexed.skipped.push(entry.id.clone());
                    continue;
                }
                indexed.entries += insert.execute(params![
                    entry.id,
                    entry.version,
                    snippet.language,
                    snippet.code.text
                ])?;
            }
        }
        tx.commit()?;
        drop(conn);
        fs::rename(&partial, &self.path)?;
        Ok(indexed)
    }

    pub fn code(&self, id: &str) -> Result<Option<CodeRecord>, IndexError> {
        let conn = self.open()?;
        let record = conn
            .query_row(
                "SELECT version, language, code FROM entries WHERE id = ?1",
                params![id],
                |row| {
                    Ok(CodeRecord {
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
