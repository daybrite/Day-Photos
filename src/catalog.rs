//! Immutable managed copies. The database never stores device-library locators.
use crate::imaging;
use sha2::{Digest, Sha256};
pub fn format_name(data: &[u8]) -> &'static str {
    image::guess_format(data)
        .map(|f| f.to_mime_type())
        .unwrap_or_default()
}
pub fn digest(data: &[u8]) -> String {
    Sha256::digest(data)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
pub fn valid_id(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

#[cfg(not(target_arch = "wasm32"))]
mod disk {
    use super::*;
    use day_persistence::{Sqlite, SqliteConnection, SqliteConnectionExt, SqliteDriver, Value};
    use std::{
        fs,
        io::Write,
        path::{Path, PathBuf},
    };
    pub fn root() -> Option<PathBuf> {
        let dir = day_part_filesystem::data_dir().ok()?.join("photos-v1");
        fs::create_dir_all(&dir).ok()?;
        Some(dir)
    }
    fn db(dir: &Path) -> Option<impl SqliteConnection> {
        let mut db = Sqlite::at(dir.join("catalog.sqlite")).open().ok()?;
        db.execute_batch(
            "PRAGMA busy_timeout=5000; CREATE TABLE IF NOT EXISTS photos (
            seq INTEGER PRIMARY KEY, hash TEXT UNIQUE NOT NULL, width INTEGER, height INTEGER);
            CREATE TABLE IF NOT EXISTS file_info (
                hash TEXT PRIMARY KEY, name TEXT NOT NULL, terms TEXT NOT NULL);",
        )
        .ok()?;
        Some(db)
    }
    /// Assign the existing visible sequence numbers in the requested order.
    /// A filtered move leaves hidden records and other pages in their slots.
    /// Hashes, filenames and the set exchanged with peers are unchanged.
    pub fn reorder(ids: Vec<String>) -> Option<()> {
        reorder_in(&root()?, &ids)
    }
    fn reorder_in(dir: &Path, ids: &[String]) -> Option<()> {
        let mut db = db(dir)?;
        db.execute_batch("BEGIN IMMEDIATE").ok()?;
        // Closing this connection without COMMIT rolls back every partial change.
        let mut positions = Vec::with_capacity(ids.len());
        for id in ids {
            let seq = db
                .query_as::<(i64,)>(
                    "SELECT seq FROM photos WHERE hash=?",
                    &[Value::Text(id.clone())],
                )
                .ok()?
                .first()?
                .0;
            if seq <= 0 {
                return None;
            }
            db.execute("UPDATE photos SET seq=-seq WHERE seq=?", &[Value::Int(seq)])
                .ok()?;
            positions.push(seq);
        }
        positions.sort_unstable();
        for (id, seq) in ids.iter().zip(positions.into_iter().rev()) {
            db.execute(
                "UPDATE photos SET seq=? WHERE hash=?",
                &[Value::Int(seq), Value::Text(id.clone())],
            )
            .ok()?;
        }
        db.execute_batch("COMMIT").ok()
    }
    #[test]
    fn filtered_order_survives_reopen_and_stale_moves_roll_back() {
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path();
        let ids: Vec<_> = (1..=5).map(|i| format!("{i:064x}")).collect();
        for hash in &ids {
            db(dir)
                .unwrap()
                .execute(
                    "INSERT INTO photos(hash) VALUES(?)",
                    &[Value::Text(hash.clone())],
                )
                .unwrap();
        }
        reorder_in(dir, &[ids[0].clone(), ids[4].clone(), ids[2].clone()]).unwrap();
        let expected = [0, 3, 4, 1, 2].map(|i| ids[i].clone());
        assert_eq!(page_in(dir, 0, "").unwrap().1, expected);
        assert!(reorder_in(dir, &[ids[1].clone(), ids[1].clone()]).is_none());
        assert_eq!(ids_in(dir).unwrap(), expected);
    }
    pub fn ids_in(dir: &Path) -> Option<Vec<String>> {
        Some(
            db(dir)?
                .query_as::<(String,)>("SELECT hash FROM photos ORDER BY seq DESC", &[])
                .ok()?
                .into_iter()
                .map(|(s,)| s)
                .filter(|id| valid_id(id))
                .collect(),
        )
    }
    pub fn name(id: &str) -> Option<String> {
        db(&root()?)?
            .query_as::<(String,)>(
                "SELECT name FROM file_info WHERE hash=?",
                &[Value::Text(id.into())],
            )
            .ok()?
            .pop()
            .map(|row| row.0)
    }
    pub fn page(offset: usize, query: &str) -> Option<(usize, Vec<String>)> {
        page_in(&root()?, offset, query)
    }
    fn page_in(dir: &Path, offset: usize, query: &str) -> Option<(usize, Vec<String>)> {
        let mut db = db(dir)?;
        let mut params: Vec<_> = query
            .split_whitespace()
            .take(32)
            .map(|word| Value::Text(word.into()))
            .collect();
        let mut from = " FROM photos p".to_owned();
        if !params.is_empty() {
            from.push_str(" LEFT JOIN file_info f ON f.hash=p.hash WHERE ");
            let clause = "instr(p.hash || ' ' || coalesce(p.width,0) || '×' || coalesce(p.height,0) || ' ' || coalesce(f.terms,''),?)>0";
            from.push_str(&vec![clause; params.len()].join(" AND "));
        }
        let total = usize::try_from(
            db.query_as::<(i64,)>(&format!("SELECT count(*){from}"), &params)
                .ok()?
                .first()?
                .0,
        )
        .ok()?;
        params.extend([
            Value::Int(crate::PAGE as i64),
            Value::Int(offset.try_into().ok()?),
        ]);
        let ids = db
            .query_as::<(String,)>(
                &format!("SELECT p.hash{from} ORDER BY p.seq DESC LIMIT ? OFFSET ?"),
                &params,
            )
            .ok()?
            .into_iter()
            .map(|(id,)| valid_id(&id).then_some(id))
            .collect::<Option<_>>()?;
        Some((total, ids))
    }

    #[test]
    fn large_catalog() {
        let tmp = tempfile::tempdir().unwrap();
        // Synthetic metadata only. No generated photo files.
        db(tmp.path()).unwrap().execute_batch("WITH RECURSIVE rows(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM rows WHERE i<100000) INSERT INTO photos(hash) SELECT printf('%064x', i) FROM rows;").unwrap();
        let start = std::time::Instant::now();
        for offset in (0..100000).step_by(997) {
            let (total, ids) = page_in(tmp.path(), offset, "").unwrap();
            assert_eq!(total, 100000);
            assert_eq!(ids.len(), crate::PAGE.min(total - offset));
            assert_eq!(ids[0], format!("{:064x}", total - offset));
        }
        assert_eq!(page_in(tmp.path(), 99999, "").unwrap().1.len(), 1);
        eprintln!(
            "102 page queries over 100,000 synthetic records: {:?}",
            start.elapsed()
        );
    }
    fn write(dir: &Path, key: &str, bytes: &[u8]) -> Option<()> {
        let dest = dir.join(key);
        if dest.is_file() && fs::read(&dest).ok()?.as_slice() == bytes {
            return Some(());
        }
        let mut tmp = tempfile::NamedTempFile::new_in(dir).ok()?;
        tmp.write_all(bytes).ok()?;
        tmp.as_file().sync_all().ok()?;
        tmp.persist(dest).ok()?;
        Some(())
    }
    pub fn install(dir: &Path, data: &[u8]) -> Option<String> {
        install_named(dir, data, "")
    }
    fn install_named(dir: &Path, data: &[u8], name: &str) -> Option<String> {
        let img = imaging::decode(data)?;
        let id = digest(data);
        write(dir, &id, data)?;
        write(dir, &format!("{id}.thumb"), &imaging::thumb(&img)?)?;
        db(dir)?
            .execute(
                "INSERT OR IGNORE INTO photos(hash,width,height) VALUES(?,?,?)",
                &[
                    Value::Text(id.clone()),
                    Value::Int(img.width().into()),
                    Value::Int(img.height().into()),
                ],
            )
            .ok()?;
        let terms =
            crate::museum::folded(&format!("{} {} {}", name, data.len(), format_name(data)));
        db(dir)?.execute("INSERT INTO file_info(hash,name,terms) VALUES(?,?,?) ON CONFLICT(hash) DO UPDATE SET name=excluded.name,terms=excluded.terms WHERE file_info.name=''", &[Value::Text(id.clone()),Value::Text(name.into()),Value::Text(terms)]).ok()?;
        Some(id)
    }
    #[test]
    fn metadata_filters_before_paging() {
        let tmp = tempfile::tempdir().unwrap();
        let bytes = imaging::jpeg(&imaging::sample(0, 320), 90).unwrap();
        let id = install_named(tmp.path(), &bytes, "Étude.jpg").unwrap();
        install(tmp.path(), &bytes).unwrap();
        assert_eq!(
            page_in(tmp.path(), 0, "etude 320 240 jpeg").unwrap(),
            (1, vec![id])
        );
        assert_eq!(page_in(tmp.path(), 0, "%").unwrap().0, 0);
    }
    pub fn add_named(data: Vec<u8>, name: String) -> Option<String> {
        install_named(&root()?, &data, &name)
    }
    pub fn add(data: Vec<u8>) -> Option<String> {
        install(&root()?, &data)
    }
    pub fn read(id: &str, small: bool) -> Option<Vec<u8>> {
        if !valid_id(id) {
            return None;
        }
        let dir = root()?;
        if small && let Ok(bytes) = fs::read(dir.join(format!("{id}.thumb"))) {
            return Some(bytes);
        }
        let bytes = fs::read(dir.join(id)).ok()?;
        if digest(&bytes) != id {
            return None;
        }
        if small {
            imaging::thumb(&imaging::decode(&bytes)?)
        } else {
            Some(bytes)
        }
    }
}
#[cfg(not(target_arch = "wasm32"))]
pub use disk::*;

#[cfg(target_arch = "wasm32")]
mod web {
    use super::*;
    use std::cell::RefCell;
    struct Entry {
        id: String,
        data: Vec<u8>,
        thumb: Vec<u8>,
        name: String,
        terms: String,
    }
    thread_local! {static FILES:RefCell<Vec<Entry>>=const{RefCell::new(Vec::new())};}
    pub fn name(id: &str) -> Option<String> {
        FILES.with_borrow(|files| files.iter().find(|v| v.id == id).map(|v| v.name.clone()))
    }
    pub fn reorder(ids: Vec<String>) -> Option<()> {
        FILES.with_borrow_mut(|files| {
            let mut slots = files
                .iter()
                .enumerate()
                .filter_map(|(i, f)| ids.contains(&f.id).then_some(i))
                .collect::<Vec<_>>();
            if slots.len() != ids.len() {
                return None;
            }
            slots.reverse();
            for (slot, id) in slots.into_iter().zip(ids) {
                let current = files.iter().position(|f| f.id == id)?;
                files.swap(current, slot);
            }
            Some(())
        })
    }
    pub fn page(offset: usize, query: &str) -> Option<(usize, Vec<String>)> {
        Some(FILES.with_borrow(|files| {
            let rows = files
                .iter()
                .rev()
                .filter(|f| query.split_whitespace().all(|w| f.terms.contains(w)));
            (
                rows.clone().count(),
                rows.skip(offset)
                    .take(crate::PAGE)
                    .map(|f| f.id.clone())
                    .collect(),
            )
        }))
    }
    pub fn add(data: Vec<u8>) -> Option<String> {
        add_named(data, String::new())
    }
    pub fn add_named(data: Vec<u8>, name: String) -> Option<String> {
        let img = imaging::decode(&data)?;
        let thumb = imaging::thumb(&img)?;
        let id = digest(&data);
        let terms = crate::museum::folded(&format!(
            "{} {} {}×{} {} {}",
            name,
            id,
            img.width(),
            img.height(),
            data.len(),
            format_name(&data)
        ));
        FILES.with_borrow_mut(|files| {
            if !files.iter().any(|v| v.id == id) {
                if files.iter().map(|f| f.data.len()).sum::<usize>() + data.len()
                    > 128 * 1024 * 1024
                {
                    return None;
                }
                files.push(Entry {
                    id: id.clone(),
                    data,
                    thumb,
                    name,
                    terms,
                });
            }
            Some(id)
        })
    }
    pub fn read(id: &str, small: bool) -> Option<Vec<u8>> {
        if !valid_id(id) {
            return None;
        }
        FILES.with_borrow(|files| {
            files.iter().find(|v| v.id == id).map(|v| {
                if small {
                    v.thumb.clone()
                } else {
                    v.data.clone()
                }
            })
        })
    }
}
#[cfg(target_arch = "wasm32")]
pub use web::*;
