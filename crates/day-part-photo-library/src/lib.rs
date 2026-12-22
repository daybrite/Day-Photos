//! Read-only native photo sessions. Asset identities stay local to this device.
//! Snapshots share immutable records and may be searched and read independently.
use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};

#[cfg(target_vendor = "apple")]
#[path = "apple.rs"]
mod native;
#[cfg(target_os = "android")]
#[path = "android.rs"]
mod native;
#[cfg(not(any(target_vendor = "apple", target_os = "android")))]
mod native {
    use super::*;
    pub fn authorization(_: bool) -> Authorization {
        Authorization::Unavailable
    }
    pub fn snapshot() -> Result<String, Error> {
        Err(Error::Unsupported)
    }
    pub fn revision() -> u64 {
        0
    }
    pub fn preview(_: &str, _: u32, _: &Request) -> Result<Vec<u8>, Error> {
        Err(Error::Unsupported)
    }
    pub fn cancel(_: u64) {}
}
pub const AVAILABLE: bool = cfg!(any(target_vendor = "apple", target_os = "android"));
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Authorization {
    Unavailable,
    Undetermined,
    Denied,
    Limited,
    Full,
}
impl Authorization {
    pub fn current() -> Self {
        native::authorization(false)
    }
    pub fn readable(self) -> bool {
        matches!(self, Self::Full | Self::Limited)
    }
    /// Only call after a user action. Opening or refreshing a session never prompts.
    pub async fn request() -> Self {
        #[cfg(target_os = "android")]
        {
            use day_part_permissions::{Permission, request_many_future};
            let sdk = day_platform_android::sdk_int();
            let mut permissions = vec![Permission::Raw(if sdk >= 33 {
                "android.permission.READ_MEDIA_IMAGES"
            } else {
                "android.permission.READ_EXTERNAL_STORAGE"
            })];
            if sdk >= 34 {
                permissions.push(day_part_permissions::android::READ_MEDIA_VISUAL_USER_SELECTED);
            }
            let _ = request_many_future(&permissions).await;
        }
        day_async::spawn_blocking(|| native::authorization(true))
            .await
            .unwrap_or(Self::Unavailable)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Unsupported,
    Permission,
    Missing,
    Unavailable,
    Decode,
    Cancelled,
    InvalidSize,
    Worker,
}
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct AssetId(Arc<str>);
impl std::fmt::Debug for AssetId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("AssetId(<local>)")
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Metadata {
    pub width: u32,
    pub height: u32,
    pub date: String,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub id: AssetId,
    pub metadata: Metadata,
    pub revision: u64,
}
#[derive(Clone)]
struct Request {
    serial: u64,
    cancelled: Arc<AtomicBool>,
}
impl Request {
    fn new() -> Self {
        static SERIAL: AtomicU64 = AtomicU64::new(1);
        Self {
            serial: SERIAL.fetch_add(1, Ordering::Relaxed),
            cancelled: Arc::default(),
        }
    }
    fn check(&self) -> Result<(), Error> {
        if self.cancelled.load(Ordering::Acquire) {
            Err(Error::Cancelled)
        } else {
            Ok(())
        }
    }
}
struct Pending(Option<Request>);
impl Drop for Pending {
    fn drop(&mut self) {
        if let Some(job) = self.0.take() {
            job.cancelled.store(true, Ordering::Release);
            native::cancel(job.serial);
        }
    }
}
impl Asset {
    /// Dropping the future cancels queued work, signals the native request
    /// and prevents delivery even on decoders that cannot interrupt a read.
    pub async fn preview(&self, side: u32) -> Result<Vec<u8>, Error> {
        let asset = self.clone();
        let job = Request::new();
        let mut guard = Pending(Some(job.clone()));
        let result = day_async::spawn_blocking(move || asset.read(side, &job))
            .await
            .map_err(|_| Error::Worker)?;
        guard.0 = None;
        result
    }
    /// For synchronous editors which already run on a blocking worker.
    pub fn preview_blocking(&self, side: u32) -> Result<Vec<u8>, Error> {
        self.read(side, &Request::new())
    }
    fn read(&self, side: u32, job: &Request) -> Result<Vec<u8>, Error> {
        job.check()?;
        if !(1..=4096).contains(&side) {
            return Err(Error::InvalidSize);
        }
        if !Authorization::current().readable() {
            return Err(Error::Permission);
        }
        let data = native::preview(&self.id.0, side, job)?;
        job.check()?;
        if data.is_empty() {
            Err(Error::Decode)
        } else {
            Ok(data)
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Library {
    assets: Arc<[Asset]>,
    stamp: u64,
    access: Authorization,
}
#[derive(Debug)]
pub struct Changes {
    pub snapshot: Library,
    pub inserted: Vec<AssetId>,
    pub removed: Vec<AssetId>,
    pub updated: Vec<AssetId>,
}
impl Library {
    pub async fn open() -> Result<Self, Error> {
        day_async::spawn_blocking(Self::open_blocking)
            .await
            .map_err(|_| Error::Worker)?
    }
    pub fn open_blocking() -> Result<Self, Error> {
        let access = Authorization::current();
        if !AVAILABLE {
            return Err(Error::Unsupported);
        }
        if !access.readable() {
            return Err(Error::Permission);
        }
        let stamp = native::revision();
        let data = native::snapshot()?;
        let assets = data.lines().map(parse).collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            assets: assets.into(),
            access,
            stamp,
        })
    }
    pub fn assets(&self) -> &[Asset] {
        &self.assets
    }
    pub fn len(&self) -> usize {
        self.assets.len()
    }
    pub fn is_empty(&self) -> bool {
        self.assets.is_empty()
    }
    pub fn get(&self, index: usize) -> Option<&Asset> {
        self.assets.get(index)
    }
    pub fn matching(&self, query: &str) -> Vec<usize> {
        let words: Vec<_> = query.split_whitespace().collect();
        self.assets
            .iter()
            .enumerate()
            .filter_map(|(i, asset)| {
                let m = &asset.metadata;
                let key = format!("{} {}×{} {}", m.date, m.width, m.height, i + 1);
                words.iter().all(|word| key.contains(word)).then_some(i)
            })
            .collect()
    }
    /// Native observers coalesce changes. A cheap stamp check avoids polling
    /// the library itself. Always compare authorization, even on revocation.
    pub async fn changes(&self) -> Result<Option<Changes>, Error> {
        if self.stamp == native::revision() && self.access == Authorization::current() {
            return Ok(None);
        }
        let previous = self.clone();
        day_async::spawn_blocking(move || Ok(Some(previous.diff(Self::open_blocking()?))))
            .await
            .map_err(|_| Error::Worker)?
    }
    fn diff(&self, next: Self) -> Changes {
        let mut old: HashMap<_, _> = self.assets.iter().map(|a| (a.id.clone(), a)).collect();
        let mut inserted = Vec::new();
        let mut updated = Vec::new();
        for a in next.assets.iter() {
            match old.remove(&a.id) {
                None => inserted.push(a.id.clone()),
                Some(before) if before != a => updated.push(a.id.clone()),
                _ => (),
            }
        }
        Changes {
            snapshot: next,
            inserted,
            removed: old.into_keys().collect(),
            updated,
        }
    }
}
// Native-only protocol. Local identifiers never cross the sync or export boundary.
fn parse(row: &str) -> Result<Asset, Error> {
    let mut fields = row.split('\t');
    let mut field = || fields.next().ok_or(Error::Decode);
    let id = field()?;
    if id.is_empty() {
        return Err(Error::Decode);
    }
    Ok(Asset {
        id: AssetId(id.into()),
        revision: field()?.parse().map_err(|_| Error::Decode)?,
        metadata: Metadata {
            width: field()?.parse().map_err(|_| Error::Decode)?,
            height: field()?.parse().map_err(|_| Error::Decode)?,
            date: field()?.to_owned(),
        },
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(keys: &[(&str, u64)]) -> Library {
        Library {
            assets: keys
                .iter()
                .map(|(key, v)| parse(&format!("{key}\t{v}\t2048\t1024\t2026-01-01")).unwrap())
                .collect(),
            stamp: 1,
            access: Authorization::Full,
        }
    }
    #[test]
    fn independent_snapshots() {
        let a = fixture(&[("abc", 1), ("b", 1), ("c", 1)]);
        let b = fixture(&[("c", 1), ("abc", 2), ("d", 1)]);
        let delta = a.diff(b.clone());
        assert_eq!(a.assets[0].id, b.assets[1].id);
        assert_eq!(delta.updated, [a.assets[0].id.clone()]);
        assert_eq!(delta.removed, [a.assets[1].id.clone()]);
        assert_eq!(delta.inserted, [b.assets[2].id.clone()]);
        assert_eq!(a.matching("2026 2048"), [0, 1, 2]);
        assert!(!format!("{:?}", a.assets[0].id).contains("abc"));
    }
    #[test]
    fn cancellation_is_local() {
        let job = Request::new();
        drop(Pending(Some(job.clone())));
        assert_eq!(job.check(), Err(Error::Cancelled));
        assert_eq!(Request::new().check(), Ok(()));
    }
}
