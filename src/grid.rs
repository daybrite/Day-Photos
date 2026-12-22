//! Connect the current result snapshot to the reusable image grid.
use super::*;
use crate::res::str as tr;
use day::Key;

// HarmonyOS builds for `aarch64-unknown-linux-ohos`, so `target_os = "linux"` alone would
// give its phones and tablets the desktop's click-to-select grid.
pub(super) const DESKTOP: bool = cfg!(any(
    target_os = "macos",
    target_os = "windows",
    all(target_os = "linux", not(target_env = "ohos"))
));
const SIZES: [f64; 9] = [52., 68., 86., 104., 126., 160., 208., 272., 360.];
const CLICK_SELECT: bool = DESKTOP || cfg!(target_arch = "wasm32");

pub(super) fn install_menu(s: Scene) {
    if !DESKTOP {
        return;
    }
    app_menu(move || {
        vec![
            sub_menu(
                tr::view_menu(),
                vec![
                    menu_item(tr::larger_thumbnails())
                        .key("+")
                        .enabled(move || s.path.get().is_empty() && s.can_zoom(1))
                        .action(move || s.zoom_tiles(1)),
                    menu_item(tr::smaller_thumbnails())
                        .key("-")
                        .enabled(move || s.path.get().is_empty() && s.can_zoom(-1))
                        .action(move || s.zoom_tiles(-1)),
                    menu_item(tr::reset_thumbnails())
                        .key("0")
                        .enabled(move || s.path.get().is_empty() && s.thumbnail_size.get() != 126.)
                        .action(move || s.zoom_tiles(0)),
                ],
            )
            .bar_role(MenuBarRole::View),
        ]
    });
}

impl Scene {
    pub(super) fn can_zoom(self, direction: isize) -> bool {
        let size = self.thumbnail_size.get();
        if direction > 0 {
            size < SIZES[SIZES.len() - 1]
        } else {
            size > SIZES[0]
        }
    }
    pub(super) fn zoom_tiles(self, direction: isize) {
        let size = self.thumbnail_size.get_untracked();
        let at = SIZES.partition_point(|v| *v < size);
        let next = if direction == 0 {
            126.
        } else {
            SIZES[at.saturating_add_signed(direction).min(SIZES.len() - 1)]
        };
        self.thumbnail_size.set_if_changed(next);
        if let Some(i) = self.selected.get_untracked() {
            let pos = self.sections.get_untracked().position(i);
            if self.visible.with_untracked(|v| v.visible.contains(&pos)) {
                self.reveal(i);
            }
        }
    }
    fn reorder(self, from: usize, to: usize) {
        if self.source.get_untracked() != Source::Managed || self.busy.get_untracked() || from == to
        {
            return;
        }
        let mut photos = self.photos.get_untracked().as_ref().clone();
        if from >= photos.len() || to >= photos.len() {
            return;
        }
        let item = photos.remove(from);
        photos.insert(to, item);
        let Some(ids) = photos
            .iter()
            .map(|photo| match photo {
                Photo::Managed(id) => Some(id.clone()),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()
        else {
            return;
        };
        let ticket = self.generation.get_untracked();
        self.busy.set(true);
        day::task(async move {
            let saved = day::spawn_blocking(move || catalog::reorder(ids)).await;
            if self.generation.get_untracked() != ticket {
                return;
            }
            self.busy.set(false);
            if matches!(saved, Ok(Some(()))) {
                self.photos.set(Arc::new(photos));
                self.selected.set(Some(to));
                self.reveal(to);
            } else {
                self.message.set(tr::failed().format());
            }
        });
    }
}

impl Scene {
    pub(super) fn reveal(self, index: usize) {
        self.jump.set(Some(CollectionTarget::new(
            self.sections.get_untracked().position(index),
        )));
    }
    fn open(self, index: usize) {
        if let Some(photo) = self
            .photos
            .with_untracked(|items| items.get(index).cloned())
        {
            self.selected.set(Some(index));
            self.current.set(Some(photo));
            self.path.set(vec![Page::View]);
        }
    }
    fn grid_key(self, ev: &day::KeyEvent) {
        if !self.path.get_untracked().is_empty() {
            return;
        }
        let count = self.photos.with_untracked(|items| items.len());
        if count == 0 {
            return;
        }
        let viewport = self.visible.get_untracked();

        // Viewport notifications can arrive after the next key press. The
        // highlight stays authoritative while the gallery is scrolling.
        let at = self
            .selected
            .get_untracked()
            .filter(|i| *i < count)
            .unwrap_or_else(|| {
                viewport
                    .visible
                    .iter()
                    .find_map(|&pos| self.sections.get_untracked().item(pos))
                    .unwrap_or(0)
                    .min(count - 1)
            });
        match ev.key {
            Key::Enter | Key::Character(' ') if !ev.is_repeat() => self.open(at),
            Key::Escape => self.selected.set(None),
            Key::Tab => self.grid_focus.set(false),
            key => self
                .navigation
                .set(Some((self.sections.get_untracked().position(at), key))),
        }
    }
}

fn tile(
    s: Scene,
    photos: Arc<Vec<Photo>>,
    item: SectionSlot<PhotoKey>,
    image: AnyPiece,
) -> AnyPiece {
    let offset = s.offset.get_untracked();
    let cell = image
        .on_tap(move || {
            if CLICK_SELECT {
                s.selected.set(Some(item.get().index()));
                s.grid_focus.set(true);
            } else {
                s.open(item.get().index());
            }
        })
        .a11y(move |a| {
            a.role(Role::Button)
                .label(move || match &photos[item.get().index()] {
                    Photo::Art(work) => work.caption(),
                    _ => tr::tile((offset + item.get().index() + 1).to_string()).format(),
                })
                .selected(move || s.selected.get() == Some(item.get().index()))
        })
        .id_of(move || day::id!(photo, offset + item.get().index()));
    if CLICK_SELECT {
        cell.on_double_tap(move || s.open(item.get().index())).any()
    } else {
        cell.any()
    }
}
pub(super) fn grid(s: Scene) -> impl Piece {
    let content = switch(
        move || (s.photos.get(), s.groups.get()),
        move |(photos, groups)| {
            if photos.is_empty() {
                return column((
                    spacer(),
                    label(move || {
                        (if s.busy.get() {
                            tr::loading()
                        } else if s.source.get() == Source::Art {
                            tr::no_art()
                        } else if !s.query.get().trim().is_empty() {
                            tr::no_matches()
                        } else if matches!(s.source.get(), Source::Device) {
                            tr::empty_device()
                        } else {
                            tr::empty()
                        })
                        .format()
                    })
                    .align(TextAlign::Center)
                    .id(day::id!(empty)),
                    spacer(),
                ))
                .spacing(Space::M)
                .grow(Dimension::Both)
                .any();
            }

            let photos = photos.clone();
            let groups = groups.clone();
            let mut gallery =
                day_piece_image_browser::image_gallery(photos.clone(), s.images.get_untracked())
                    .thumbnail_size(s.thumbnail_size)
                    .selection(s.selected)
                    .viewport(s.visible)
                    .navigation(s.jump, s.navigation)
                    .unavailable(|| label(tr::unavailable()).font(Font::Caption).any())
                    .sections(s.sections.get_untracked(), move |item| {
                        let text = groups.clone();
                        let counts = groups.clone();
                        row((
                            label(move || {
                                let group = &text[item.get().index()];
                                if group.title.is_empty() {
                                    tr::unknown_group().format()
                                } else {
                                    group.title.clone()
                                }
                            })
                            .font(Font::Headline)
                            .grow(Dimension::Width)
                            .a11y(|a| a.role(Role::Heading(2)))
                            .id_of(move || day::id!(group_title, item.get().index())),
                            label(move || {
                                tr::art_count(counts[item.get().index()].count.to_string()).format()
                            })
                            .font(Font::Footnote)
                            .secondary(),
                        ))
                        .spacing(Space::S)
                        .padding(Space::S)
                        .grow(Dimension::Both)
                        .background(Ink::system(SystemColor::Background))
                        .id_of(move || day::id!(group_header, item.get().index()))
                        .any()
                    });
            if s.source.get_untracked() == Source::Managed {
                gallery = gallery.on_reorder(move |a, b| s.reorder(a, b));
            }
            let gallery = gallery
                .cells(move |item, image| tile(s, photos.clone(), item, image))
                .grow(Dimension::Both)
                .id(day::id!(gallery));
            gallery.any()
        },
    )
    .grow(Dimension::Both);
    // A scroll view can surrender first responder when its content changes.
    // Keep the keyboard target mounted across source and search changes.
    if DESKTOP {
        let keys = canvas(|_: &mut Draw, _: Size| {})
            .grow(Dimension::Both)
            .keyboard()
            .on_key(move |event| s.grid_key(event))
            .focused(s.grid_focus)
            .a11y(|a| a.label(tr::gallery_keys()))
            .id(day::id!(grid_keys));
        zstack((keys, content)).grow(Dimension::Both).any()
    } else {
        content.any()
    }
}
