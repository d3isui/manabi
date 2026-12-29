//! Progress storage in a single SQLite file.

use crate::error::Result;
use crate::srs::{CardState, Phase};
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;

pub struct Store {
    conn: Connection,
}

#[derive(Debug, Clone)]
pub struct CardRow {
    pub id: String,
    pub item: String,
    pub facet: String,
    pub state: CardState,
}

const SCHEMA_VERSION: i64 = 2;

impl Store {
    pub fn open(path: &Path) -> Result<Store> {
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        Store::init(conn)
    }

    pub fn open_in_memory() -> Result<Store> {
        Store::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Store> {
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version < 1 {
            conn.execute_batch(
                "BEGIN;
                 CREATE TABLE cards (
                     id          TEXT PRIMARY KEY,
                     pack        TEXT NOT NULL,
                     item        TEXT NOT NULL,
                     facet       TEXT NOT NULL,
                     phase       INTEGER NOT NULL,
                     step        INTEGER NOT NULL,
                     interval    REAL NOT NULL,
                     ease        REAL NOT NULL,
                     due         INTEGER NOT NULL,
                     reps        INTEGER NOT NULL,
                     lapses      INTEGER NOT NULL,
                     created     INTEGER NOT NULL,
                     last_review INTEGER
                 );
                 CREATE INDEX cards_pack_due ON cards (pack, due);
                 CREATE TABLE reviews (
                     id       INTEGER PRIMARY KEY,
                     pack     TEXT NOT NULL,
                     card     TEXT NOT NULL,
                     ts       INTEGER NOT NULL,
                     grade    INTEGER NOT NULL,
                     phase    INTEGER NOT NULL,
                     interval REAL NOT NULL
                 );
                 CREATE INDEX reviews_pack_ts ON reviews (pack, ts);
                 CREATE TABLE lessons (
                     pack      TEXT NOT NULL,
                     lesson    TEXT NOT NULL,
                     completed INTEGER NOT NULL,
                     PRIMARY KEY (pack, lesson)
                 );
                 CREATE TABLE settings (
                     key   TEXT PRIMARY KEY,
                     value TEXT NOT NULL
                 );
                 COMMIT;",
            )?;
        }
        if version < 2 {
            conn.execute_batch(
                "CREATE TABLE exams (
                     id      INTEGER PRIMARY KEY,
                     pack    TEXT NOT NULL,
                     ts      INTEGER NOT NULL,
                     summary TEXT NOT NULL
                 );",
            )?;
        }
        if version < SCHEMA_VERSION {
            conn.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        }
        Ok(Store { conn })
    }

    fn row_to_card(r: &rusqlite::Row<'_>) -> rusqlite::Result<CardRow> {
        Ok(CardRow {
            id: r.get(0)?,
            item: r.get(1)?,
            facet: r.get(2)?,
            state: CardState {
                phase: Phase::from_i64(r.get(3)?),
                step: r.get(4)?,
                interval: r.get(5)?,
                ease: r.get(6)?,
                due: r.get(7)?,
                reps: r.get(8)?,
                lapses: r.get(9)?,
            },
        })
    }

    const CARD_COLS: &'static str =
        "id, item, facet, phase, step, interval, ease, due, reps, lapses";

    pub fn cards(&self, pack: &str) -> Result<Vec<CardRow>> {
        let mut stmt = self
            .conn
            .prepare(&format!("SELECT {} FROM cards WHERE pack = ?1", Self::CARD_COLS))?;
        let rows = stmt.query_map([pack], Self::row_to_card)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// Cards due at `now`, short-step cards first, then the most overdue.
    pub fn due_cards(&self, pack: &str, now: i64, limit: usize) -> Result<Vec<CardRow>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {} FROM cards WHERE pack = ?1 AND due <= ?2
             ORDER BY (phase = 1), due LIMIT ?3",
            Self::CARD_COLS
        ))?;
        let rows = stmt.query_map(params![pack, now, limit as i64], Self::row_to_card)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn card(&self, id: &str) -> Result<Option<CardRow>> {
        Ok(self
            .conn
            .query_row(
                &format!("SELECT {} FROM cards WHERE id = ?1", Self::CARD_COLS),
                [id],
                Self::row_to_card,
            )
            .optional()?)
    }

    /// Insert a card unless it already exists. Returns true when it was added.
    pub fn add_card(
        &self,
        id: &str,
        pack: &str,
        item: &str,
        facet: &str,
        s: &CardState,
        now: i64,
    ) -> Result<bool> {
        let n = self.conn.execute(
            "INSERT OR IGNORE INTO cards
             (id, pack, item, facet, phase, step, interval, ease, due, reps, lapses, created)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                id,
                pack,
                item,
                facet,
                s.phase.to_i64(),
                s.step,
                s.interval,
                s.ease,
                s.due,
                s.reps,
                s.lapses,
                now
            ],
        )?;
        Ok(n > 0)
    }

    pub fn save_review(
        &self,
        pack: &str,
        id: &str,
        before: Phase,
        s: &CardState,
        grade: i64,
        now: i64,
    ) -> Result<()> {
        self.conn.execute(
            "UPDATE cards SET phase = ?2, step = ?3, interval = ?4, ease = ?5, due = ?6,
                              reps = ?7, lapses = ?8, last_review = ?9
             WHERE id = ?1",
            params![
                id,
                s.phase.to_i64(),
                s.step,
                s.interval,
                s.ease,
                s.due,
                s.reps,
                s.lapses,
                now
            ],
        )?;
        self.conn.execute(
            "INSERT INTO reviews (pack, card, ts, grade, phase, interval)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![pack, id, now, grade, before.to_i64(), s.interval],
        )?;
        Ok(())
    }

    /// (timestamp, grade) of every review since `since`.
    pub fn reviews_since(&self, pack: &str, since: i64) -> Result<Vec<(i64, i64)>> {
        let mut stmt = self
            .conn
            .prepare("SELECT ts, grade FROM reviews WHERE pack = ?1 AND ts >= ?2 ORDER BY ts")?;
        let rows = stmt.query_map(params![pack, since], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// Timestamps of everything that counts as study activity, for streaks.
    pub fn activity_times(&self, pack: &str) -> Result<Vec<i64>> {
        let mut stmt = self.conn.prepare(
            "SELECT ts FROM reviews WHERE pack = ?1
             UNION ALL SELECT completed FROM lessons WHERE pack = ?1",
        )?;
        let rows = stmt.query_map([pack], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn completed_lessons(&self, pack: &str) -> Result<Vec<(String, i64)>> {
        let mut stmt = self
            .conn
            .prepare("SELECT lesson, completed FROM lessons WHERE pack = ?1")?;
        let rows = stmt.query_map([pack], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn complete_lesson(&self, pack: &str, lesson: &str, now: i64) -> Result<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO lessons (pack, lesson, completed) VALUES (?1, ?2, ?3)",
            params![pack, lesson, now],
        )?;
        Ok(())
    }

    pub fn settings(&self) -> Result<Vec<(String, String)>> {
        let mut stmt = self.conn.prepare("SELECT key, value FROM settings")?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn reset_pack(&self, pack: &str) -> Result<()> {
        self.conn.execute("DELETE FROM cards WHERE pack = ?1", [pack])?;
        self.conn.execute("DELETE FROM reviews WHERE pack = ?1", [pack])?;
        self.conn.execute("DELETE FROM lessons WHERE pack = ?1", [pack])?;
        self.conn.execute("DELETE FROM exams WHERE pack = ?1", [pack])?;
        Ok(())
    }

    pub fn add_exam(&self, pack: &str, ts: i64, summary: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO exams (pack, ts, summary) VALUES (?1, ?2, ?3)",
            params![pack, ts, summary],
        )?;
        Ok(())
    }

    /// Stored exam summaries, newest first.
    pub fn exams(&self, pack: &str) -> Result<Vec<String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT summary FROM exams WHERE pack = ?1 ORDER BY ts DESC, id DESC LIMIT 30")?;
        let rows = stmt.query_map([pack], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// Every item of a pack that has at least one card.
    pub fn items_with_cards(&self, pack: &str) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare("SELECT DISTINCT item FROM cards WHERE pack = ?1")?;
        let rows = stmt.query_map([pack], |r| r.get(0))?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    /// Move an item's cards and review history to a new item id.
    pub fn rename_item(&self, pack: &str, old: &str, new: &str) -> Result<()> {
        let from = format!("{pack}|{old}|");
        let to = format!("{pack}|{new}|");
        // If the new id already has a card for a facet, the newer card wins.
        self.conn.execute(
            "UPDATE OR IGNORE cards SET id = ?2 || facet, item = ?3 WHERE pack = ?1 AND item = ?4",
            params![pack, to, new, old],
        )?;
        self.conn.execute("DELETE FROM cards WHERE pack = ?1 AND item = ?2", params![pack, old])?;
        self.conn.execute(
            "UPDATE reviews SET card = ?3 || substr(card, length(?2) + 1)
             WHERE pack = ?1 AND substr(card, 1, length(?2)) = ?2",
            params![pack, from, to],
        )?;
        Ok(())
    }

    /// Run several writes as one transaction.
    pub fn transaction<T>(&self, f: impl FnOnce(&Store) -> Result<T>) -> Result<T> {
        self.conn.execute_batch("BEGIN")?;
        match f(self) {
            Ok(v) => {
                self.conn.execute_batch("COMMIT")?;
                Ok(v)
            }
            Err(e) => {
                let _ = self.conn.execute_batch("ROLLBACK");
                Err(e)
            }
        }
    }
}
