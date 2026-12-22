//! Day Photos. Provider previews are separate from managed originals.
use day::prelude::*;
use day_part_photo_library::Library;
use std::sync::Arc;
mod catalog;
mod chrome;
mod details;
mod device;
mod grid;
mod imaging;
mod museum;
mod pages;
mod preferences;
mod probe;
#[cfg(not(target_arch = "wasm32"))]
mod sync;
mod viewer;
day::resources!();
day::day_start!(options: res::window_options(), root);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    View,
    Editor,
    Sync,
}
impl Route for Page {
    fn key(&self) -> String {
        match self {
            Self::View => "view",
            Self::Editor => "editor",
            Self::Sync => "sync",
        }
        .into()
    }
    fn from_key(s: &str) -> Option<Self> {
        match s {
            "view" => Some(Self::View),
            "editor" => Some(Self::Editor),
            "sync" => Some(Self::Sync),
            _ => None,
        }
    }
    fn title(&self) -> String {
        match self {
            Self::View => res::str::view(),
            Self::Editor => res::str::edit(),
            Self::Sync => res::str::sync_title(),
        }
        .format()
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    Art,
    Managed,
    Device,
    Demo,
}
#[derive(Clone, Debug, PartialEq, Eq)]
enum Photo {
    Art(Arc<museum::Work>),
    Managed(String),
    Device(day_part_photo_library::Asset, usize),
    Demo(usize),
}
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
enum PhotoKey {
    Art(String),
    Managed(String),
    Device(day_part_photo_library::AssetId, u64),
    Demo(usize),
}
impl day_piece_image_browser::ImageSource for Photo {
    type Key = PhotoKey;
    fn key(&self) -> PhotoKey {
        match self {
            Self::Art(w) => PhotoKey::Art(w.id.clone()),
            Self::Managed(hash) => PhotoKey::Managed(hash.clone()),
            Self::Device(asset, _) => PhotoKey::Device(asset.id.clone(), asset.revision),
            Self::Demo(i) => PhotoKey::Demo(*i),
        }
    }
    async fn load(&self, request: day_piece_image_browser::ImageRequest) -> Option<Vec<u8>> {
        use day_piece_image_browser::ImageRequest::*;
        if let Self::Device(asset, _) = self {
            return asset
                .preview(match request {
                    Thumbnail(side) | Preview(side) => side,
                    FullResolution => 2048,
                })
                .await
                .ok();
        }
        let photo = self.clone();
        day::spawn_blocking(move || match request {
            Thumbnail(_) => photo.bytes(true),
            FullResolution => photo.bytes(false),
            Preview(side) => {
                if let Self::Demo(i) = photo {
                    return imaging::jpeg(&imaging::sample(i, side), 86);
                }
                let bytes = photo.bytes(false)?;
                day::subsample_image(&bytes, side).ok().or_else(|| {
                    let image = imaging::decode(&bytes)?.thumbnail(side, side);
                    imaging::jpeg(&image, 86)
                })
            }
        })
        .await
        .ok()
        .flatten()
    }
}
impl Photo {
    fn bytes(&self, small: bool) -> Option<Vec<u8>> {
        match self {
            Self::Art(work) => work.bytes(small),
            Self::Managed(id) => catalog::read(id, small),
            Self::Device(asset, _) => asset.preview_blocking(if small { 256 } else { 2048 }).ok(),
            Self::Demo(i) => {
                imaging::jpeg(&imaging::sample(*i, if small { 256 } else { 1200 }), 90)
            }
        }
    }
}

const PAGE: usize = 24;
#[derive(Clone, Copy)]
struct Scene {
    immersive: Signal<bool>,
    art: Signal<Arc<Vec<Arc<museum::Work>>>>,
    query: Signal<String>,
    field: Signal<details::Field>,
    grouping: Signal<details::Field>,
    sections: Signal<SectionIndex>,
    library: Signal<Option<Library>>,
    images: Signal<day_piece_image_browser::ImageLoader<Photo>>,
    navigation: Signal<Option<(usize, day::Key)>>,
    groups: Signal<Arc<Vec<museum::Group>>>,
    thumbnail_size: Signal<f64>,

    path: Signal<Vec<Page>>,
    source: Signal<Source>,
    offset: Signal<usize>,
    total: Signal<usize>,
    photos: Signal<Arc<Vec<Photo>>>,

    selected: Signal<Option<usize>>,
    jump: Signal<Option<CollectionTarget>>,
    visible: Signal<CollectionViewport>,
    grid_focus: Signal<bool>,
    current: Signal<Option<Photo>>,
    busy: Signal<bool>,
    message: Signal<String>,
    generation: Signal<u64>,
}
impl Scene {
    fn show(self, source: Source, offset: usize) {
        if source != self.source.get_untracked() && !self.query.get_untracked().is_empty() {
            self.query.set(String::new());
        }
        self.source.set(source);
        self.offset.set(offset);
        self.selected.set(None);
        self.jump.set(None);
        self.sections.set(Default::default());
        self.groups.set(Arc::default());
        if source != Source::Device && self.library.get_untracked().is_some() {
            self.library.set(None);
            self.images.get_untracked().clear();
        }
        self.photos.set(Arc::default());
        if grid::DESKTOP && self.query.get_untracked().is_empty() {
            self.grid_focus.set(true);
        }
        self.load_page(source, offset, None);
    }

    // Only the managed catalog uses database pages. Leave the old
    // page visible until a viewer step across its boundary can be committed.
    fn load_page(self, source: Source, offset: usize, target: Option<usize>) {
        self.message.set(String::new());
        let ticket = self.generation.get_untracked() + 1;
        self.generation.set(ticket);
        if source == Source::Art {
            self.filter_art();
            self.busy.set(false);
            return;
        }
        self.busy.set(true);
        day::task(async move {
            if ticket == 1
                && let Ok(Some(art)) = day::spawn_blocking(museum::load).await
            {
                self.art.set(Arc::new(art));
                if self.generation.get_untracked() == ticket {
                    self.show(Source::Art, 0);
                }
                return;
            }
            if self.generation.get_untracked() != ticket {
                return;
            }
            let query = museum::folded(&self.query.get_untracked());
            let matches = if source == Source::Demo {
                Some(
                    (0..12)
                        .filter(|i| {
                            let terms = format!("{} 1200×900 image/jpeg", i + 1);
                            query.split_whitespace().all(|word| terms.contains(word))
                        })
                        .collect::<Vec<_>>(),
                )
            } else if source == Source::Device {
                self.device_results(ticket, query).await;
                return;
            } else {
                None
            };
            let ids = if source == Source::Managed {
                day::spawn_blocking(move || catalog::page(offset, &query))
                    .await
                    .ok()
                    .flatten()
            } else {
                Some((0, vec![]))
            };
            if self.generation.get_untracked() != ticket {
                return;
            }
            self.busy.set(false);
            if target.is_some() && self.path.get_untracked() != [Page::View] {
                return;
            }
            let Some((count, ids)) = ids else {
                self.total.set(0);
                self.message.set(res::str::failed().format());
                return;
            };
            let n = match source {
                Source::Art => return,
                Source::Managed => count,
                Source::Device => return,
                Source::Demo => matches.as_ref().map_or(12, Vec::len),
            };
            self.total.set(n);
            if offset >= n && offset != 0 {
                self.show(source, 0);
                return;
            }
            if ticket == 1 && source == Source::Managed && n == 0 {
                self.show(Source::Demo, 0);
                return;
            }
            let start = offset;
            self.offset.set(start);
            self.sections
                .set(SectionIndex::new(n.saturating_sub(start).min(PAGE), vec![]));
            self.photos.set(Arc::new(
                (start..(start + PAGE).min(n))
                    .map(|i| match source {
                        Source::Art => unreachable!(),
                        Source::Managed => Photo::Managed(ids[i - start].clone()),
                        Source::Device => unreachable!(),
                        Source::Demo => Photo::Demo(matches.as_ref().map_or(i, |v| v[i])),
                    })
                    .collect(),
            ));
            if let Some(index) = target {
                self.select_photo(index);
            }
        });
    }
    fn import(self) {
        if self.busy.get_untracked() {
            return;
        }
        self.busy.set(true);
        self.message.set(String::new());
        day::task(async move {
            let files = open_files().await;
            let count = files.len();
            let mut added = 0;
            for file in files {
                let name = file.file_name().unwrap_or_default();
                if let Ok(bytes) = file.read_limited(imaging::FILE_LIMIT).await
                    && let Ok(Some(_)) =
                        day::spawn_blocking(move || catalog::add_named(bytes, name)).await
                {
                    added += 1
                }
            }
            self.busy.set(false);
            if count > 0 {
                self.show(Source::Managed, 0);
                self.message.set(
                    res::str::imported(res::str::Imported {
                        count: added.to_string(),
                        skipped: (count - added).to_string(),
                    })
                    .format(),
                );
                announce(&self.message.get_untracked());
            }
        });
    }
}

pub fn root() -> impl Piece {
    preferences::install();
    probe::run();
    let s = Scene {
        immersive: Signal::new(false),
        art: Signal::new(Arc::new(vec![])),
        query: Signal::new(String::new()),
        field: Signal::new(details::Field::All),
        grouping: Signal::new(details::Field::All),
        sections: Signal::new(Default::default()),
        groups: Signal::new(Arc::default()),
        thumbnail_size: Signal::new(126.),
        library: Signal::new(None),
        navigation: Signal::new(None),
        images: Signal::new(day_piece_image_browser::ImageLoader::new(
            if cfg!(target_os = "macos") {
                128 << 20
            } else {
                48 << 20
            },
            4,
        )),
        path: Signal::new(Vec::new()),
        source: Signal::new(Source::Managed),
        offset: Signal::new(0),
        total: Signal::new(0),
        photos: Signal::new(Arc::default()),

        selected: Signal::new(None),
        jump: Signal::new(None),
        visible: Signal::new(CollectionViewport::default()),
        grid_focus: Signal::new(grid::DESKTOP),
        current: Signal::new(None),
        busy: Signal::new(false),
        message: Signal::new(String::new()),
        generation: Signal::new(0),
    };
    day::reactive::bind(
        move || (s.query.get(), s.field.get(), s.grouping.get()),
        move |_| match s.source.get_untracked() {
            Source::Art => s.filter_art(),
            source if s.generation.get_untracked() > 0 => s.show(source, 0),
            _ => (),
        },
    );
    day::reactive::bind(
        move || s.path.get().is_empty(),
        move |root| {
            if *root {
                if grid::DESKTOP {
                    s.grid_focus.set(true);
                }
                if let Some(index) = s.selected.get_untracked() {
                    s.reveal(index);
                }
            }
        },
    );
    if day_part_photo_library::AVAILABLE {
        s.observe_device();
    }
    grid::install_menu(s);
    s.show(Source::Managed, 0);
    #[cfg(debug_assertions)]
    probe::collection(s);
    nav_stack(s.path, pages::gallery(s))
        .title(res::str::app_title())
        .on_back(move |_| {
            if s.immersive.get_untracked() {
                s.immersive.set(false);
                BackResponse::Handled
            } else {
                BackResponse::Proceed
            }
        })
        .destination(move |page: &Page| match page {
            Page::View => viewer::view(s).any(),
            Page::Editor => pages::editor(s).any(),
            Page::Sync => pages::sync_page(s).any(),
        })
        .id(day::id!(nav))
}
