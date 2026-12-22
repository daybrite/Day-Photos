//! Authorization is requested only from the Device command. Observe the
//! active read-only result without changing the native photo library.
use super::*;
use day_part_photo_library::Authorization;
impl Scene {
    pub(super) fn device(self) {
        if self.busy.get_untracked() {
            return;
        }
        self.busy.set(true);
        self.message.set(String::new());
        day::task(async move {
            let authorized = Authorization::request().await;
            if authorized.readable()
                && let Ok(lib) = Library::open().await
            {
                self.library.set(Some(lib));
                self.show(Source::Device, 0);
            } else {
                self.lose_access();
            }
        });
    }
    fn lose_access(self) {
        self.images.get_untracked().clear();
        self.library.set(None);
        self.current.set(None);
        self.path.set(Vec::new());
        self.busy.set(false);
        self.show(Source::Managed, 0);
        self.message.set(res::str::no_access().format());
    }
    pub(super) fn observe_device(self) {
        let handle = day::task(async move {
            loop {
                day::sleep(1000).await;
                if self.source.get_untracked() != Source::Device || self.busy.get_untracked() {
                    continue;
                }
                let Some(lib) = self.library.get_untracked() else {
                    continue;
                };
                let ticket = self.generation.get_untracked();
                let changes = lib.changes().await;
                if self.source.get_untracked() != Source::Device
                    || ticket != self.generation.get_untracked()
                {
                    continue;
                }
                match changes {
                    Ok(Some(changes)) => {
                        let stale: std::collections::HashSet<_> =
                            changes.removed.into_iter().chain(changes.updated).collect();
                        self.images.get_untracked().invalidate(
                            |key| matches!(key, PhotoKey::Device(id, _) if stale.contains(id)),
                        );
                        self.library.set(Some(changes.snapshot));
                        self.load_page(Source::Device, 0, None);
                    }
                    Err(day_part_photo_library::Error::Permission) => self.lose_access(),
                    _ => {}
                }
            }
        });
        day::reactive::Scope::current().on_cleanup(move || handle.abort());
    }
    pub(super) async fn device_results(self, ticket: u64, query: String) {
        let Some(lib) = self.library.get_untracked() else {
            self.lose_access();
            return;
        };
        let result = day::spawn_blocking(move || {
            let indices = if query.is_empty() {
                (0..lib.len()).collect()
            } else {
                lib.matching(&query)
            };
            indices
                .into_iter()
                .map(|i| Photo::Device(lib.assets()[i].clone(), i))
                .collect::<Vec<_>>()
        })
        .await;
        if ticket != self.generation.get_untracked() {
            return;
        }
        self.busy.set(false);
        let Ok(photos) = result else {
            self.message.set(res::str::failed().format());
            return;
        };
        let previous = self
            .selected
            .get_untracked()
            .and_then(|i| self.photos.with_untracked(|v| v.get(i).cloned()));
        let selected = previous.and_then(|p| match p {
            Photo::Device(asset, _) => photos
                .iter()
                .position(|v| matches!(v,Photo::Device(a,_) if a.id==asset.id)),
            _ => None,
        });
        self.total.set(photos.len());
        self.offset.set(0);
        self.selected.set(selected);
        if !self.path.get_untracked().is_empty() {
            self.current.set(selected.map(|i| photos[i].clone()));
            if selected.is_none() {
                self.path.set(vec![]);
            }
        }
        self.sections.set(SectionIndex::new(photos.len(), vec![]));
        self.photos.set(Arc::new(photos));
        if let Some(i) = selected {
            self.reveal(i);
        }
    }
}
