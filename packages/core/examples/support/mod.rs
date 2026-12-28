//! Comparable Library digests for the speed and qualification examples.
use rusqlite::Connection;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

fn hex(hash: Sha256) -> String {
    hash.finalize()[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub fn of(items: impl IntoIterator<Item = impl AsRef<str>>) -> Value {
    let mut hash = Sha256::new();
    let mut n = 0;
    for item in items {
        hash.update(item.as_ref().as_bytes());
        hash.update([0]);
        n += 1;
    }
    json!(format!("{n}:{}", hex(hash)))
}

pub fn rows(conn: &Connection, sql: &str) -> Value {
    let mut stmt = conn.prepare(sql).unwrap();
    let columns = stmt.column_count();
    let rows = stmt.query_map([], |r| {
        Ok((0..columns)
            .map(|i| format!("{:?}|", r.get_ref(i).unwrap()))
            .collect::<String>())
    });
    of(rows.unwrap().map(Result::unwrap))
}
