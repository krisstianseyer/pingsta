use crate::models::{PingTotals, Sample};
use rusqlite::{params, Connection};
use std::path::Path;
use std::sync::Mutex;

pub struct Store {
    conn: Mutex<Connection>,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self, String> {
        let conn = Connection::open(path).map_err(|err| format!("Could not open history database: {err}"))?;
        conn.pragma_update(None, "journal_mode", "WAL")
            .map_err(|err| format!("Could not enable WAL: {err}"))?;
        conn.pragma_update(None, "synchronous", "NORMAL")
            .map_err(|err| format!("Could not configure SQLite: {err}"))?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS samples (
                target_id TEXT NOT NULL,
                ts INTEGER NOT NULL,
                ms REAL,
                resolved_ip TEXT,
                message TEXT
            );
            CREATE INDEX IF NOT EXISTS idx_samples_target_ts ON samples(target_id, ts DESC);",
        )
        .map_err(|err| format!("Could not create history table: {err}"))?;
        let _ = conn.execute("ALTER TABLE samples ADD COLUMN message TEXT", []);
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn insert(
        &self,
        target_id: &str,
        ts: i64,
        ms: Option<f64>,
        resolved_ip: Option<&str>,
        message: Option<&str>,
    ) {
        if let Ok(conn) = self.conn.lock() {
            let _ = conn.execute(
                "INSERT INTO samples (target_id, ts, ms, resolved_ip, message) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![target_id, ts, ms, resolved_ip, message],
            );
        }
    }

    pub fn trim(&self, cutoff: i64) {
        if let Ok(conn) = self.conn.lock() {
            let _ = conn.execute("DELETE FROM samples WHERE ts < ?1", params![cutoff]);
        }
    }

    pub fn samples(&self, target_id: &str, limit: u32) -> Vec<Sample> {
        let Ok(conn) = self.conn.lock() else {
            return Vec::new();
        };
        let Ok(mut statement) = conn.prepare(
            "SELECT ts, ms FROM samples WHERE target_id = ?1 ORDER BY ts DESC LIMIT ?2",
        ) else {
            return Vec::new();
        };
        let rows = match statement.query_map(params![target_id, limit], |row| {
            Ok(Sample {
                t: row.get(0)?,
                ms: row.get(1)?,
            })
        }) {
            Ok(rows) => rows,
            Err(_) => return Vec::new(),
        };
        let mut samples: Vec<Sample> = rows.filter_map(|row| row.ok()).collect();
        samples.reverse();
        samples
    }

    pub fn last_resolved_ip(&self, target_id: &str) -> Option<String> {
        let conn = self.conn.lock().ok()?;
        let mut statement = conn
            .prepare("SELECT resolved_ip FROM samples WHERE target_id = ?1 ORDER BY ts DESC LIMIT 1")
            .ok()?;
        statement
            .query_row(params![target_id], |row| row.get::<_, Option<String>>(0))
            .ok()
            .flatten()
    }

    pub fn last_message(&self, target_id: &str) -> Option<String> {
        let conn = self.conn.lock().ok()?;
        let mut statement = conn
            .prepare("SELECT message FROM samples WHERE target_id = ?1 ORDER BY ts DESC LIMIT 1")
            .ok()?;
        statement
            .query_row(params![target_id], |row| row.get::<_, Option<String>>(0))
            .ok()
            .flatten()
    }

    pub fn successes(&self, target_id: &str, limit: u32) -> Vec<f64> {
        let Ok(conn) = self.conn.lock() else {
            return Vec::new();
        };
        let Ok(mut statement) = conn.prepare(
            "SELECT ms FROM samples WHERE target_id = ?1 AND ms IS NOT NULL ORDER BY ts DESC LIMIT ?2",
        ) else {
            return Vec::new();
        };
        let rows = match statement.query_map(params![target_id, limit], |row| row.get::<_, f64>(0)) {
            Ok(rows) => rows,
            Err(_) => return Vec::new(),
        };
        rows.filter_map(|row| row.ok()).collect()
    }

    pub fn totals(&self, target_id: &str, green_ms: u64) -> PingTotals {
        let Ok(conn) = self.conn.lock() else {
            return PingTotals {
                sent: 0,
                ok: 0,
                failed: 0,
                slow: 0,
            };
        };
        conn.query_row(
            "SELECT
                COUNT(*),
                COALESCE(SUM(CASE WHEN ms IS NOT NULL THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN ms IS NULL THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN ms IS NOT NULL AND ms > ?2 THEN 1 ELSE 0 END), 0)
             FROM samples WHERE target_id = ?1",
            params![target_id, green_ms as f64],
            |row| {
                Ok(PingTotals {
                    sent: row.get::<_, i64>(0)? as u32,
                    ok: row.get::<_, i64>(1)? as u32,
                    failed: row.get::<_, i64>(2)? as u32,
                    slow: row.get::<_, i64>(3)? as u32,
                })
            },
        )
        .unwrap_or(PingTotals {
            sent: 0,
            ok: 0,
            failed: 0,
            slow: 0,
        })
    }

    pub fn clear(&self) {
        if let Ok(conn) = self.conn.lock() {
            let _ = conn.execute("DELETE FROM samples", []);
        }
    }

    pub fn remove_targets(&self, ids: &[String]) {
        if ids.is_empty() {
            return;
        }
        let Ok(conn) = self.conn.lock() else {
            return;
        };
        let placeholders = ids.iter().map(|_| "?").collect::<Vec<_>>().join(",");
        let sql = format!("DELETE FROM samples WHERE target_id IN ({placeholders})");
        let mut statement = match conn.prepare(&sql) {
            Ok(statement) => statement,
            Err(_) => return,
        };
        let values: Vec<&str> = ids.iter().map(|id| id.as_str()).collect();
        let _ = statement.execute(rusqlite::params_from_iter(values));
    }
}
