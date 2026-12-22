//! UI-thread request coordination. Sources do I/O asynchronously. Only the
//! decoded bitmap and its byte cost live in the LRU, never a catalog snapshot.
use super::*;
use std::{collections::HashMap, hash::Hash, sync::Arc};

#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq)]
pub enum ImageRequest {
    Thumbnail(u32),
    Preview(u32),
    FullResolution,
}
pub trait ImageSource: Clone + 'static {
    /// Include a content revision if the asset can be edited in place.
    type Key: Clone + Eq + Hash + 'static;
    fn key(&self) -> Self::Key;
    fn load(&self, request: ImageRequest) -> impl Future<Output = Option<Vec<u8>>>;
}
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    Prefetch,
    Neighbor,
    Visible,
    Current,
}
type CacheKey<S> = (<S as ImageSource>::Key, ImageRequest);
type Completion = Box<dyn FnOnce(Option<day::Bitmap>)>;
struct Work<S> {
    source: S,
    priority: Priority,
    order: u64,
    clients: Vec<(u64, Completion)>,
    running: bool,
    task: Option<day::TaskHandle>,
}
struct Cache<K, V> {
    entries: HashMap<K, (V, usize, u64)>,
    limit: usize,
    used: usize,
    tick: u64,
}
impl<K: Eq + Hash + Clone, V: Clone> Cache<K, V> {
    fn new(limit: usize) -> Self {
        Self {
            entries: HashMap::new(),
            limit,
            used: 0,
            tick: 0,
        }
    }
    fn get(&mut self, k: &K) -> Option<V> {
        let (v, _, t) = self.entries.get_mut(k)?;
        self.tick += 1;
        *t = self.tick;
        Some(v.clone())
    }
    fn insert(&mut self, key: K, value: V, cost: usize) {
        if let Some((_, old, _)) = self.entries.remove(&key) {
            self.used -= old;
        }
        if cost > self.limit {
            return;
        }
        while self.used > self.limit - cost {
            let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, v)| v.2)
                .map(|(k, _)| k.clone())
            else {
                break;
            };
            if let Some((_, bytes, _)) = self.entries.remove(&oldest) {
                self.used -= bytes;
            }
        }
        self.tick += 1;
        self.used += cost;
        self.entries.insert(key, (value, cost, self.tick));
    }
}
struct State<S: ImageSource> {
    cache: Cache<CacheKey<S>, day::Bitmap>,
    pending: HashMap<CacheKey<S>, Work<S>>,
    next: u64,
    parallel: usize,
}
pub struct ImageLoader<S: ImageSource>(Rc<RefCell<State<S>>>);
impl<S: ImageSource> Clone for ImageLoader<S> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}
/// Each consumer has its own cancellation handle. Only the last cancellation
/// aborts a shared read and releases the worker slot.
pub struct Subscription(Option<Box<dyn FnOnce()>>);
impl Drop for Subscription {
    fn drop(&mut self) {
        if let Some(cancel) = self.0.take() {
            cancel();
        }
    }
}
impl<S: ImageSource> ImageLoader<S> {
    pub fn new(bytes: usize, parallel: usize) -> Self {
        Self(Rc::new(RefCell::new(State {
            cache: Cache::new(bytes),
            pending: HashMap::new(),
            next: 0,
            parallel: parallel.max(1),
        })))
    }
    /// Evict decoded images and cancel every outstanding subscription.
    /// Use when the user leaves a protected library or revokes access.
    pub fn clear(&self) {
        self.invalidate(|_| true);
    }
    /// Retire all resolutions of edited or removed assets. Leave active
    /// subscribers for unrelated, unchanged images intact.
    pub fn invalidate(&self, matches: impl Fn(&S::Key) -> bool) {
        let mut state = self.0.borrow_mut();
        state.cache.entries.retain(|(key, _), _| !matches(key));
        state.cache.used = state.cache.entries.values().map(|entry| entry.1).sum();
        let jobs: Vec<_> = state
            .pending
            .extract_if(|(key, _), _| matches(key))
            .collect();
        drop(state);
        for task in jobs.into_iter().filter_map(|(_, job)| job.task) {
            task.abort();
        }
        self.pump();
    }
    fn cached(&self, source: &S, request: ImageRequest) -> Option<day::Bitmap> {
        self.0.borrow_mut().cache.get(&(source.key(), request))
    }
    pub fn is_idle(&self) -> bool {
        self.0.borrow().pending.is_empty()
    }
    /// Update a pending thumbnail without restarting an in-flight decode.
    pub fn prioritize(&self, source: &S, request: ImageRequest, priority: Priority) {
        if let Some(job) = self
            .0
            .borrow_mut()
            .pending
            .get_mut(&(source.key(), request))
        {
            job.priority = priority;
        }
    }
    pub fn request(
        &self,
        source: S,
        request: ImageRequest,
        priority: Priority,
        done: impl FnOnce(Option<day::Bitmap>) + 'static,
    ) -> Subscription {
        let key = (source.key(), request);
        let mut state = self.0.borrow_mut();
        if let Some(bitmap) = state.cache.get(&key) {
            drop(state);
            done(Some(bitmap));
            return Subscription(None);
        }
        state.next += 1;
        let id = state.next;
        let job = state.pending.entry(key.clone()).or_insert_with(|| Work {
            source,
            priority,
            order: id,
            clients: Vec::new(),
            running: false,
            task: None,
        });
        job.priority = priority.max(job.priority);
        job.clients.push((id, Box::new(done)));
        drop(state);
        self.pump();
        let this = self.clone();
        Subscription(Some(Box::new(move || {
            let mut state = this.0.borrow_mut();
            let Some(job) = state.pending.get_mut(&key) else {
                return;
            };
            job.clients.retain(|c| c.0 != id);
            if !job.clients.is_empty() {
                return;
            }
            let task = state.pending.remove(&key).and_then(|j| j.task);
            drop(state);
            if let Some(handle) = task {
                handle.abort();
                this.pump();
            }
        })))
    }
    fn pump(&self) {
        loop {
            let mut state = self.0.borrow_mut();
            if state.pending.values().filter(|j| j.running).count() >= state.parallel {
                return;
            }
            let Some((key, job)) = state
                .pending
                .iter_mut()
                .filter(|(_, j)| !j.running)
                .max_by_key(|(_, j)| (j.priority, std::cmp::Reverse(j.order)))
            else {
                return;
            };
            job.running = true;
            let key = key.clone();
            let source = job.source.clone();
            let order = job.order;
            drop(state);
            let this = self.clone();
            let k = key.clone();
            let task = day::task(async move {
                let bytes = source.load(k.1).await;
                let bitmap = if let Some(bytes) = bytes {
                    day::decode_image(Arc::new(bytes)).await.ok()
                } else {
                    None
                };
                let clients = {
                    let mut state = this.0.borrow_mut();
                    if !state.pending.get(&k).is_some_and(|j| j.order == order) {
                        return;
                    }
                    let Some(job) = state.pending.remove(&k) else {
                        return;
                    };
                    if let Some(image) = &bitmap {
                        let size = image.info().pixels;
                        let bytes = (size.width * size.height * 4.).ceil() as usize;
                        state.cache.insert(k, image.clone(), bytes.max(1));
                    }
                    job.clients
                };
                for (_, complete) in clients {
                    complete(bitmap.clone());
                }
                this.pump();
            });
            if let Some(job) = self.0.borrow_mut().pending.get_mut(&key)
                && job.order == order
            {
                job.task = Some(task);
            }
        }
    }
}

pub fn image_viewer<S: ImageSource>(loader: &ImageLoader<S>, photo: S) -> Viewer<S> {
    image_pager(loader, photo, [None, None], 896)
}

/// Start a new page with a cached neighbor if possible. In-flight work
/// belongs to the page scope, while decoded images survive navigation.
pub fn image_pager<S: ImageSource>(
    loader: &ImageLoader<S>,
    photo: S,
    adjacent: [Option<S>; 2],
    side: u32,
) -> Viewer<S> {
    let slots = [Signal::new(None), Signal::new(None)];
    let viewer = Viewer::new(loader.cached(&photo, ImageRequest::Preview(side)), slots);
    let scope = day::reactive::Scope::current();
    let main = loader.request(
        photo,
        ImageRequest::FullResolution,
        Priority::Current,
        move |result| {
            if let Some(bitmap) = result {
                viewer.bitmap.set(Some(bitmap));
            } else {
                viewer.failed.set(true);
            }
        },
    );
    scope.on_cleanup(move || drop(main));
    for (photo, slot) in adjacent.into_iter().zip(slots) {
        if let Some(photo) = photo {
            viewer.prefetch(loader, photo, slot, side);
        }
    }
    viewer
}
impl<S: ImageSource> Viewer<S> {
    /// Supply a neighbor resolved asynchronously (for instance across a database page).
    pub fn neighbor(self, loader: &ImageLoader<S>, photo: S, next: bool, side: u32) {
        self.prefetch(loader, photo, self.neighbors[usize::from(next)], side);
    }
    fn prefetch(self, loader: &ImageLoader<S>, photo: S, slot: Preview<S>, side: u32) {
        let subscription = loader.request(
            photo.clone(),
            ImageRequest::Preview(side),
            Priority::Neighbor,
            move |image| {
                slot.set(image.map(|bitmap| (photo, bitmap)));
            },
        );
        day::reactive::Scope::current().on_cleanup(move || drop(subscription));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cache_accounts_for_replacement_recency_and_oversized_images() {
        let mut lru = Cache::new(10);
        lru.insert(1, "a", 5);
        lru.insert(2, "b", 4);
        assert_eq!(lru.get(&1), Some("a"));
        lru.insert(3, "c", 5);
        assert_eq!(lru.get(&2), None);
        lru.insert(1, "replacement", 2);
        assert_eq!(lru.used, 7);
        lru.insert(4, "huge", 11);
        assert_eq!(lru.used, 7);
        assert_eq!(lru.get(&4), None);
    }
}

#[cfg(test)]
mod scheduler_tests {
    use super::*;
    #[derive(Clone)]
    struct Waiting(u8, Rc<RefCell<Vec<u8>>>);
    impl ImageSource for Waiting {
        type Key = u8;
        fn key(&self) -> u8 {
            self.0
        }
        async fn load(&self, _: ImageRequest) -> Option<Vec<u8>> {
            self.1.borrow_mut().push(self.0);
            std::future::pending().await
        }
    }
    #[test]
    fn shared_work_survives_one_cancellation_and_promotes_visible_cells() {
        let loader = ImageLoader::new(16, 1);
        let started = Rc::new(RefCell::new(Vec::new()));
        let read = |id| {
            loader.request(
                Waiting(id, started.clone()),
                ImageRequest::Thumbnail(32),
                Priority::Prefetch,
                |_| panic!("cancelled request completed"),
            )
        };
        let first = read(1);
        let duplicate = read(1);
        let _offscreen = read(2);
        let visible = read(3);
        loader.prioritize(
            &Waiting(3, started.clone()),
            ImageRequest::Thumbnail(32),
            Priority::Visible,
        );
        drop(first);
        assert_eq!(*started.borrow(), [1]);
        drop(duplicate);
        assert_eq!(*started.borrow(), [1, 3]);
        loader.invalidate(|key| *key == 3);
        assert_eq!(*started.borrow(), [1, 3, 2]);
        drop(visible);
        loader.clear();
        assert!(loader.is_idle());
    }
}
