//! Connect the image browser to catalog lookup, navigation and host chrome.
use super::*;
use crate::preferences::{CAPTIONS, DOUBLE_TAP};
use crate::res::str as tr;
use day_piece_image_browser::{FIT, MAX, Viewer};
use std::cell::Cell;

const PREVIEW_SIDE: u32 = 896;
impl Scene {
    fn adjacent(self) -> (Option<usize>, Option<usize>) {
        let index = self
            .selected
            .get_untracked()
            .map(|i| i + self.offset.get_untracked());
        let previous = index.and_then(|i| i.checked_sub(1));
        let next = index
            .map(|i| i + 1)
            .filter(|i| *i < self.total.get_untracked());
        (previous, next)
    }

    fn loaded_photo(self, index: usize) -> Option<(usize, Photo)> {
        let i = index.checked_sub(self.offset.get_untracked())?;
        self.photos
            .with_untracked(|photos| photos.get(i).cloned())
            .map(|photo| (i, photo))
    }

    fn pager(self, photo: Photo) -> Viewer<Photo> {
        let (previous, next) = self.adjacent();
        let loader = self.images.get_untracked();
        let slots =
            [previous, next].map(|index| index.and_then(|i| self.loaded_photo(i).map(|(_, p)| p)));
        let missing = [slots[0].is_none(), slots[1].is_none()];
        let viewer = day_piece_image_browser::image_pager(&loader, photo, slots, PREVIEW_SIDE);
        if self.source.get_untracked() == Source::Managed {
            for (side, index) in [previous, next].into_iter().enumerate() {
                if let Some(i) = index
                    && missing[side]
                {
                    let scope = day::reactive::Scope::current();
                    let query = museum::folded(&self.query.get_untracked());
                    day::task(async move {
                        let hit = day::spawn_blocking(move || {
                            catalog::page(i, &query)?.1.into_iter().next()
                        })
                        .await;
                        if let Ok(Some(id)) = hit
                            && scope.is_alive()
                        {
                            scope.enter(|| {
                                viewer.neighbor(
                                    &self.images.get_untracked(),
                                    Photo::Managed(id),
                                    side == 1,
                                    PREVIEW_SIDE,
                                )
                            });
                        }
                    });
                }
            }
        }
        viewer
    }

    // All viewer inputs use the same absolute position in the filtered results.
    pub(super) fn select_photo(self, index: usize) {
        if self.busy.get_untracked() || index >= self.total.get_untracked() {
            return;
        }
        if let Some((i, photo)) = self.loaded_photo(index) {
            self.selected.set(Some(i));
            self.current.set(Some(photo));
        } else if self.source.get_untracked() != Source::Art {
            self.load_page(
                self.source.get_untracked(),
                index / PAGE * PAGE,
                Some(index),
            );
        }
    }
}

fn photo_surface(v: Viewer<Photo>, s: Scene) -> impl Piece {
    let (previous, next) = s.adjacent();
    let immersive = s.immersive;
    let surface = v
        .surface(
            immersive,
            s.busy,
            (previous, next),
            move |index| s.select_photo(index),
            crate::chrome::canvas_top,
            || DOUBLE_TAP.get(),
        )
        .a11y(move |a| {
            a.role(Role::Image)
                .label(move || match s.current.get() {
                    Some(Photo::Art(work)) => work.caption(),
                    _ => tr::preview().format(),
                })
                .value(move || tr::zoom_level(format!("{:.1}", v.camera.get().zoom)).format())
                .hint(tr::zoom_gesture())
        })
        .id(day::id!(zoom_canvas))
        .grow(Dimension::Both);
    if grid::DESKTOP {
        surface
            .keyboard()
            .on_key(move |ev| {
                use day::Key;
                match ev.key {
                    Key::ArrowLeft | Key::ArrowUp => {
                        if let Some(i) = previous {
                            s.select_photo(i);
                        }
                    }
                    Key::ArrowRight | Key::ArrowDown => {
                        if let Some(i) = next {
                            s.select_photo(i);
                        }
                    }
                    Key::Escape if immersive.get_untracked() => immersive.set(false),
                    Key::Escape => s.path.set(vec![]),
                    _ => {}
                }
            })
            .focused(Signal::new(true))
            .any()
    } else {
        surface.any()
    }
}

const INSPECTOR_WIDTH: f64 = 304.;

pub(super) fn view(s: Scene) -> impl Piece {
    let show_info = Signal::new(false);
    let immersive = s.immersive;
    let resume_info = Cell::new(false);

    #[cfg(target_os = "android")]
    let window_state = day::current_window().map(|w| w.state());
    day::reactive::watch(
        move || immersive.get(),
        move |open, _| {
            if *open {
                resume_info.set(show_info.get_untracked());
                show_info.set(false);
            } else {
                show_info.set(resume_info.get());
            }
            crate::chrome::set_hidden(*open);
            #[cfg(target_os = "android")]
            if let Some(state) = window_state {
                state.set(if *open {
                    day::WindowState::Fullscreen
                } else {
                    day::WindowState::Normal
                });
            }
        },
    );
    day::reactive::Scope::current().on_cleanup(move || {
        if immersive.get_untracked() {
            crate::chrome::set_hidden(false);
            #[cfg(target_os = "android")]
            if let Some(state) = window_state {
                state.set(day::WindowState::Normal);
            }
            immersive.set(false);
        }
    });
    let content = switch(
        move || s.current.get(),
        move |photo| {
            let Some(photo) = photo.clone() else {
                return spacer().any();
            };
            let v = s.pager(photo.clone());
            let (previous, next) = s.adjacent();
            let info = match &photo {
                Photo::Art(a) => {
                    let a = Arc::clone(a);
                    Some(when(
                        move || !immersive.get() && CAPTIONS.get(),
                        move || {
                            column((
                                label(a.caption())
                                    .font(Font::Headline)
                                    .align(TextAlign::Center)
                                    .id(day::id!(art_title)),
                                label(a.museum.clone())
                                    .font(Font::Footnote)
                                    .color(Ink::system(SystemColor::SecondaryText))
                                    .id(day::id!(museum)),
                            ))
                            .spacing(Space::XS)
                            .padding(Space::S)
                        },
                    ))
                }
                _ => None,
            };
            let surface = photo_surface(v, s);
            column((
                info,
                surface,
                when(
                    move || !immersive.get(),
                    move || {
                        switch(
                            move || v.bitmap.get().is_some(),
                            move |ready| {
                                if *ready {
                                    label(move || {
                                        tr::zoom_level(format!("{:.1}", v.camera.get().zoom))
                                            .format()
                                    })
                                    .font(Font::Footnote)
                                    .id(day::id!(viewer_ready))
                                    .any()
                                } else {
                                    label(move || {
                                        if v.failed.get() {
                                            tr::unavailable().format()
                                        } else {
                                            tr::loading().format()
                                        }
                                    })
                                    .font(Font::Footnote)
                                    .any()
                                }
                            },
                        )
                        .padding(Space::S)
                    },
                ),
            ))
            .grow(Dimension::Both)
            .spacing(0.)
            .toolbar(move || {
                if immersive.get() {
                    return vec![];
                }
                [
                    toolbar_button(day::id!(previous_photo), tr::previous())
                        .icon(crate::res::vectors::chevron_backward.symbol())
                        .enabled(previous.is_some())
                        .action(move || {
                            if let Some(i) = previous {
                                s.select_photo(i);
                            }
                        }),
                    toolbar_button(day::id!(next_photo), tr::next())
                        .icon(crate::res::vectors::chevron_forward.symbol())
                        .enabled(next.is_some())
                        .action(move || {
                            if let Some(i) = next {
                                s.select_photo(i);
                            }
                        }),
                    toolbar_button(day::id!(zoom_out), tr::zoom_out())
                        .icon(crate::res::vectors::minus_magnifyingglass.symbol())
                        .action(move || v.zoom_by(0.5))
                        .enabled(move || v.camera.get().zoom > 1.),
                    toolbar_button(day::id!(fit), tr::fit())
                        .icon(crate::res::vectors::zoom__1_magnifyingglass.symbol())
                        .action(move || {
                            v.cancel_zoom();
                            v.camera.set(FIT);
                        }),
                    toolbar_button(day::id!(zoom_in), tr::zoom_in())
                        .icon(crate::res::vectors::plus_magnifyingglass.symbol())
                        .action(move || v.zoom_by(2.))
                        .enabled(move || v.camera.get().zoom < MAX),
                    toolbar_button(day::id!(edit_photo), tr::edit_action())
                        .icon(crate::res::vectors::pencil.symbol())
                        .action(move || s.path.set(vec![Page::View, Page::Editor])),
                    toolbar_toggle(day::id!(photo_info), tr::details(), show_info)
                        .placement(ToolbarPlacement::Primary)
                        .icon(crate::res::vectors::info_circle.symbol()),
                ]
                .map(|item| item.label_style(LabelStyle::IconOnly))
                .to_vec()
            })
            .any()
        },
    )
    .grow(Dimension::Both);
    let viewer = inspector(show_info, content, move || details::panel(s, show_info))
        .width(INSPECTOR_WIDTH)
        .half_sheet()
        .sheet_done(tr::inspector_done())
        .grow(Dimension::Both)
        .background(move || {
            if immersive.get() {
                Ink::from(Color::BLACK)
            } else {
                Ink::system(SystemColor::Background)
            }
        })
        .status_bar_hidden(move || immersive.get());
    #[cfg(target_os = "ios")]
    let viewer = viewer.padding(move || {
        if immersive.get() {
            crate::chrome::photo_edges()
        } else {
            Insets::ZERO
        }
    });
    viewer
}

#[cfg(all(test, target_vendor = "apple"))]
mod tests {
    use super::*;
    #[cfg(target_vendor = "apple")]
    #[test]
    fn native_preview_preserves_the_entire_landscape() {
        let source = imaging::jpeg(&imaging::sample(0, 1200), 90).unwrap();
        let preview = day::subsample_image(&source, PREVIEW_SIDE).unwrap();
        let img = imaging::decode(&preview).unwrap();
        assert_eq!((img.width(), img.height()), (896, 672));
    }
}
