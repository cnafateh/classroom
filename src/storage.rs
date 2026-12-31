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
    #[serde(skip)]
    pub password_hash: Option<String>,
}

pub fn open(path: &Path) -> Result<Connection> {
    let mut db = Connection::open(path)?;
    db.busy_timeout(Duration::from_secs(3))?;
    db.execute_batch("PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")?;
    let tx = db.transaction()?;
    let version: i64 = tx.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if version > 2 {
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
    if version < 2 {
        tx.execute_batch(
            "ALTER TABLE teachers ADD COLUMN is_admin INTEGER NOT NULL DEFAULT 0 CHECK (is_admin IN (0, 1));
            ALTER TABLE classes ADD COLUMN password_hash TEXT;
            PRAGMA user_version = 2;",
        )?;
    }
    tx.commit()?;
    Ok(db)
}

pub fn add_teacher(db: &Connection, username: &str, hash: &str) -> Result<()> {
    add_staff(db, username, hash, false)
}

pub fn add_staff(db: &Connection, username: &str, hash: &str, admin: bool) -> Result<()> {
    db.execute(
        "INSERT INTO teachers (username, password_hash, is_admin) VALUES (?1, ?2, ?3)",
        params![username, hash, admin],
    )?;
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Staff {
    pub id: i64,
    pub admin: bool,
}

pub fn teacher(db: &Connection, username: &str) -> Result<Option<(Staff, String)>> {
    db.query_row(
        "SELECT id, is_admin, password_hash FROM teachers WHERE username = ?1",
        [username],
        |row| {
            Ok((
                Staff {
                    id: row.get(0)?,
                    admin: row.get(1)?,
                },
                row.get(2)?,
            ))
        },
    )
    .optional()
}

fn read_class(row: &rusqlite::Row<'_>) -> Result<Class> {
    Ok(Class {
        id: row.get(0)?,
        teacher: row.get(1)?,
        slug: row.get(2)?,
        title: row.get(3)?,
        password_hash: row.get(4)?,
    })
}

pub fn class(db: &Connection, slug: &str) -> Result<Option<Class>> {
    db.query_row(
        "SELECT id, teacher_id, slug, title, password_hash FROM classes WHERE slug = ?1",
        [slug],
        read_class,
    )
    .optional()
}

pub fn classes(db: &Connection, teacher: i64) -> Result<Vec<Class>> {
    db.prepare(
        "SELECT id, teacher_id, slug, title, password_hash FROM classes WHERE teacher_id = ?1 ORDER BY id DESC",
    )?
    .query_map([teacher], read_class)?
    .collect()
}

pub fn create(db: &Connection, teacher: i64, slug: String, title: String) -> Result<Class> {
    create_class(db, teacher, slug, title, None)
}

pub fn create_class(
    db: &Connection,
    teacher: i64,
    slug: String,
    title: String,
    password_hash: Option<String>,
) -> Result<Class> {
    let id = db.query_row(
        "INSERT INTO classes (teacher_id, slug, title, password_hash) VALUES (?1, ?2, ?3, ?4) RETURNING id",
        params![teacher, slug, title, password_hash],
        |row| row.get(0),
    )?;
    Ok(Class {
        id,
        teacher,
        slug,
        title,
        password_hash,
    })
}

#[derive(Serialize)]
pub struct TeacherSummary {
    pub id: i64,
    pub username: String,
}

pub fn teachers(db: &Connection) -> Result<Vec<TeacherSummary>> {
    db.prepare("SELECT id, username FROM teachers WHERE is_admin = 0 ORDER BY username")?
        .query_map([], |row| {
            Ok(TeacherSummary {
                id: row.get(0)?,
                username: row.get(1)?,
            })
        })?
        .collect()
}

pub fn is_teacher(db: &Connection, id: i64) -> Result<bool> {
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM teachers WHERE id = ?1 AND is_admin = 0)",
        [id],
        |row| row.get(0),
    )
}

pub fn class_count(db: &Connection, teacher: i64) -> Result<i64> {
    db.query_row(
        "SELECT COUNT(*) FROM classes WHERE teacher_id = ?1",
        [teacher],
        |row| row.get(0),
    )
}

pub fn all_classes(db: &Connection) -> Result<Vec<Class>> {
    db.prepare("SELECT id, teacher_id, slug, title, password_hash FROM classes ORDER BY id DESC")?
        .query_map([], read_class)?
        .collect()
}

pub fn update_class(db: &Connection, class: &Class) -> Result<()> {
    db.execute(
        "UPDATE classes SET teacher_id = ?1, title = ?2, password_hash = ?3 WHERE id = ?4",
        params![class.teacher, class.title, class.password_hash, class.id],
    )?;
    Ok(())
}
