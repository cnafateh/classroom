use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, Result, params};
use serde::Serialize;

#[derive(Clone, Serialize)]
pub struct Class {
    #[serde(skip)]
    pub id: i64,
    #[serde(skip)]
    pub teacher: i64,
    pub slug: String,
    pub title: String,
}

pub fn open(path: &Path) -> Result<Connection> {
    let mut db = Connection::open(path)?;
    db.busy_timeout(Duration::from_secs(3))?;
    db.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")?;
    let tx = db.transaction()?;
    let version: i64 = tx.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if version > 1 {
        return Err(rusqlite::Error::InvalidQuery);
    }
    if version == 0 {
        tx.execute_batch(
            "CREATE TABLE teachers (
                id INTEGER PRIMARY KEY,
                username TEXT NOT NULL UNIQUE,
                password_hash TEXT NOT NULL
            ) STRICT;
            CREATE TABLE classes (
                id INTEGER PRIMARY KEY,
                teacher_id INTEGER NOT NULL REFERENCES teachers(id),
                slug TEXT NOT NULL UNIQUE,
                title TEXT NOT NULL
            ) STRICT;
            CREATE INDEX classes_teacher ON classes(teacher_id);
            PRAGMA user_version = 1;",
        )?;
    }
    tx.commit()?;
    Ok(db)
}

pub fn add_teacher(db: &Connection, username: &str, hash: &str) -> Result<()> {
    db.execute(
        "INSERT INTO teachers (username, password_hash) VALUES (?1, ?2)",
        params![username, hash],
    )?;
    Ok(())
}

pub fn teacher(db: &Connection, username: &str) -> Result<Option<(i64, String)>> {
    db.query_row(
        "SELECT id, password_hash FROM teachers WHERE username = ?1",
        [username],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .optional()
}

fn read_class(row: &rusqlite::Row<'_>) -> Result<Class> {
    Ok(Class {
        id: row.get(0)?,
        teacher: row.get(1)?,
        slug: row.get(2)?,
        title: row.get(3)?,
    })
}

pub fn class(db: &Connection, slug: &str) -> Result<Option<Class>> {
    db.query_row(
        "SELECT id, teacher_id, slug, title FROM classes WHERE slug = ?1",
        [slug],
        read_class,
    )
    .optional()
}

pub fn classes(db: &Connection, teacher: i64) -> Result<Vec<Class>> {
    db.prepare(
        "SELECT id, teacher_id, slug, title FROM classes WHERE teacher_id = ?1 ORDER BY id DESC",
    )?
    .query_map([teacher], read_class)?
    .collect()
}

pub fn create(db: &Connection, teacher: i64, slug: String, title: String) -> Result<Class> {
    let id = db.query_row(
        "INSERT INTO classes (teacher_id, slug, title) VALUES (?1, ?2, ?3) RETURNING id",
        params![teacher, slug, title],
        |row| row.get(0),
    )?;
    Ok(Class {
        id,
        teacher,
        slug,
        title,
    })
}
