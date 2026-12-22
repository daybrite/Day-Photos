//! Append-only, content-addressed exchange. No mutable records or remote deletion.
//! A catalog entry is published only after day-sync verifies its immutable chunks.
use crate::{catalog, imaging};
use day_sync::{
    Space, Store,
    assets::{self, AssetRef, UploadJournal},
};
use std::{fs, path::Path};

const PROFILE: &str = "day-photos:immutable:1";
pub fn run(url: String, user: String, password: String) -> Option<()> {
    use day_webdav::{Authentication, Client, Endpoint};
    if !url.starts_with("https://") || user.is_empty() || password.is_empty() {
        return None;
    }
    let client = Client::builder(Endpoint::new(url.trim()).ok()?)
        .authentication(Authentication::Basic {
            username: user,
            password,
        })
        .build();
    let store = day_sync_webdav::WebDavStore::new(client);
    futures_lite::future::block_on(exchange(&catalog::root()?, &store))
}
async fn exchange(root: &Path, store: &dyn Store) -> Option<()> {
    let dir = ["day-photos-v1".to_owned()];
    store.ensure_directory(&dir).await.ok()?;
    let descriptor = "space.json";
    if store.get(&dir, descriptor).await.ok()?.is_none() {
        let data = serde_json::to_vec(&Space::new(PROFILE).ok()?).ok()?;
        let _ = store.create(&dir, descriptor, data).await;
    }
    let space: Space = serde_json::from_slice(&store.get(&dir, descriptor).await.ok()??).ok()?;
    space.validate().ok()?;
    if space.profile != PROFILE {
        return None;
    }
    let index = [dir[0].clone(), "photos".to_owned()];
    store.ensure_directory(&index).await.ok()?;
    let journal = UploadJournal::open(&root.join("receipts.sqlite")).ok()?;
    let mut local: std::collections::BTreeSet<_> = catalog::ids_in(root)?.into_iter().collect();
    for id in store.list(&index).await.ok()? {
        if !catalog::valid_id(&id) {
            return None;
        }
        if local.remove(&id) && root.join(&id).is_file() {
            continue;
        }
        let a: AssetRef = serde_json::from_slice(&store.get(&index, &id).await.ok()??).ok()?;
        a.validate().ok()?;
        if a.sha256 != id || a.file.is_some() || a.bytes > imaging::FILE_LIMIT as u64 {
            return None;
        }
        let staging = root.join(format!("{id}.partial"));
        let mut f = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&staging)
            .ok()?;
        assets::download(store, &space.id, &a, &mut f).await.ok()?;
        drop(f);
        let bytes = fs::read(&staging).ok()?;
        if catalog::digest(&bytes) != id || catalog::install(root, &bytes)? != id {
            return None;
        }
        fs::remove_file(staging).ok()?;
    }
    for id in local {
        let file = fs::File::open(root.join(&id)).ok()?;
        let a = assets::upload_with_journal(store, &space.id, file, Some(&journal))
            .await
            .ok()?;
        if a.sha256 != id {
            return None;
        }
        let bytes = serde_json::to_vec(&a).ok()?;
        let _ = store.create(&index, &id, bytes.clone()).await;
        if store.get(&index, &id).await.ok()?? != bytes {
            return None;
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn two_hosts_exchange_unique_originals() {
        exercise(&day_sync::MemoryStore::default());
    }
    #[test]
    fn loopback_webdav() {
        let server = day_webdav::testing::Server::start().unwrap();
        let client =
            day_webdav::Client::builder(day_webdav::Endpoint::loopback(&server.url()).unwrap())
                .build();
        exercise(&day_sync_webdav::WebDavStore::new(client))
    }
    fn exercise(remote: &dyn Store) {
        let left = tempfile::tempdir().unwrap();
        let right = tempfile::tempdir().unwrap();
        let a = imaging::jpeg(&imaging::sample(0, 120), 89).unwrap();
        let b = imaging::jpeg(&imaging::sample(1, 120), 89).unwrap();
        let aid = catalog::install(left.path(), &a).unwrap();
        catalog::install(left.path(), &a).unwrap();
        let bid = catalog::install(right.path(), &b).unwrap();

        for dir in [&left, &right, &left, &right] {
            futures_lite::future::block_on(exchange(dir.path(), remote)).unwrap();
        }
        for dir in [&left, &right] {
            assert_eq!(catalog::ids_in(dir.path()).unwrap().len(), 2);
            assert_eq!(fs::read(dir.path().join(&aid)).unwrap(), a);
            assert_eq!(fs::read(dir.path().join(&bid)).unwrap(), b);
        }
    }
}
