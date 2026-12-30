//! Local fallback for Antigravity CLI. Read only generation metadata, never step payloads.
use crate::usage::Reading;
use rusqlite::{Connection, OpenFlags};
use std::path::Path;

fn varint(buf: &mut &[u8]) -> Option<u64> {
    let mut n = 0;
    for shift in (0..64).step_by(7) {
        let (&b, rest) = buf.split_first()?;
        *buf = rest;
        if shift == 63 && b > 1 {
            return None;
        }
        n |= ((b & 127) as u64) << shift;
        if b < 128 {
            return Some(n);
        }
    }
    None
}
enum Field<'a> {
    Number(u64),
    Bytes(&'a [u8]),
}
fn field(mut b: &[u8], n: u64) -> Option<Field<'_>> {
    while !b.is_empty() {
        let tag = varint(&mut b)?;
        let value = match tag & 7 {
            0 => Field::Number(varint(&mut b)?),
            2 => {
                let len = usize::try_from(varint(&mut b)?).ok()?;
                let (v, rest) = b.split_at_checked(len)?;
                b = rest;
                Field::Bytes(v)
            }
            1 => {
                b = b.get(8..)?;
                continue;
            }
            5 => {
                b = b.get(4..)?;
                continue;
            }
            _ => return None,
        };
        if tag >> 3 == n {
            return Some(value);
        }
    }
    None
}
fn bytes(b: &[u8], n: u64) -> Option<&[u8]> {
    if let Field::Bytes(v) = field(b, n)? {
        Some(v)
    } else {
        None
    }
}
fn num(b: &[u8], n: u64) -> Option<u64> {
    if let Field::Number(v) = field(b, n)? {
        Some(v)
    } else {
        None
    }
}
fn usage(b: &[u8]) -> Option<u64> {
    let stats = bytes(bytes(b, 1)?, 4)?;
    // Input, output and cache read. Reasoning is already included in output.
    let total = [2, 3, 5]
        .into_iter()
        .filter_map(|k| num(stats, k))
        .try_fold(0u64, u64::checked_add)?;
    (total > 0).then_some(total)
}
pub fn read(path: &Path, start: i64) -> Option<Reading> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).ok()?;
    conn.busy_timeout(std::time::Duration::from_millis(100))
        .ok()?;
    // Match generation rows with planner response steps in chronological order.
    let mut stmt=conn.prepare("WITH replies AS (SELECT row_number() OVER (ORDER BY idx)-1 AS gen, metadata FROM steps WHERE step_type=15)
        SELECT replies.metadata,g.data FROM replies JOIN gen_metadata g ON g.idx=replies.gen").ok()?;
    let mut rows = stmt.query([]).ok()?;
    let mut r = Reading::default();
    while let Some(row) = rows.next().ok()? {
        let Ok(meta) = row.get_ref(0).ok()?.as_blob() else {
            continue;
        };
        let Ok(data) = row.get_ref(1).ok()?.as_blob() else {
            continue;
        };
        if let Some(t) = bytes(meta, 1).and_then(|b| num(b, 1))
            && let Some(n) = usage(data)
            && (1_600_000_000..=crate::usage::now() as u64 + 60).contains(&t)
        {
            r.add(t as i64, n, start);
        }
    }
    Some(r)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn metadata() {
        assert_eq!(usage(&[10, 8, 34, 6, 16, 42, 24, 3, 40, 10]), Some(55));
        assert_eq!(usage(&[10, 8, 34, 6, 16, 42, 24]), None);
        assert!(varint(&mut &[255u8; 11][..]).is_none());
    }
}
