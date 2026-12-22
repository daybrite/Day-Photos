use super::*;
use crate::res::str as tr;
use imaging::Edit;

const MUTED: Ink = Ink::system(SystemColor::SecondaryText);

pub(super) fn gallery(s: Scene) -> impl Piece {
    let device = day_part_photo_library::AVAILABLE.then(|| {
        button(tr::device())
            .action(move || s.device())
            .a11y(move |a| a.selected(move || matches!(s.source.get(), Source::Device)))
            .id(day::id!(device))
    });
    column((
        row((
            when(
                move || !s.art.get().is_empty(),
                move || {
                    button(tr::art())
                        .action(move || s.show(Source::Art, 0))
                        .a11y(move |a| a.selected(move || s.source.get() == Source::Art))
                        .id(day::id!(art))
                },
            ),
            button(tr::library())
                .action(move || s.show(Source::Managed, 0))
                .a11y(move |a| a.selected(move || s.source.get() == Source::Managed))
                .id(day::id!(library)),
            device,
            button(tr::samples())
                .action(move || s.show(Source::Demo, 0))
                .a11y(move |a| a.selected(move || s.source.get() == Source::Demo))
                .id(day::id!(samples)),
        ))
        .spacing(Space::S)
        .enabled(move || !s.busy.get()),
        adaptive((
            row((
                label(move || {
                    match s.source.get() {
                        Source::Art => tr::art(),
                        Source::Demo => tr::samples(),
                        Source::Managed => tr::library(),
                        Source::Device => tr::device(),
                    }
                    .format()
                })
                .font(Font::Title2)
                .a11y(|a| a.role(Role::Heading(1)))
                .id(day::id!(heading)),
                when(
                    move || s.source.get() == Source::Art,
                    move || {
                        label(move || tr::art_count(s.total.get().to_string()).format())
                            .font(Font::Footnote)
                            .color(MUTED)
                            .id(day::id!(art_count))
                    },
                ),
                spacer(),
            ))
            .spacing(Space::S)
            .grow(Dimension::Width),
            when(
                move || s.source.get() == Source::Art,
                move || {
                    row((
                        details::fields(s),
                        label(tr::group_by()).font(Font::Footnote).secondary(),
                        details::grouping(s),
                    ))
                    .spacing(Space::S)
                },
            ),
        ))
        .grow(Dimension::Width)
        .spacing(Space::S)
        .enabled(move || !s.busy.get()),
        when(
            move || s.source.get() != Source::Art,
            move || {
                label(move || {
                    if s.busy.get() {
                        return tr::loading().format();
                    }
                    let msg = s.message.get();
                    if !msg.is_empty() {
                        return msg;
                    }
                    match s.source.get() {
                        Source::Demo => tr::sample_note(),
                        Source::Device => tr::device_note(),
                        Source::Managed if cfg!(target_arch = "wasm32") => tr::web_session(),
                        _ => tr::library_note(),
                    }
                    .format()
                })
                .font(Font::Footnote)
                .color(MUTED)
                .id(day::id!(status))
                .any()
            },
        )
        .grow(Dimension::Width),
        grid::grid(s),
    ))
    .spacing(Space::S)
    .padding(Space::M)
    .grow(Dimension::Both)
    .searchable(
        Search::new(s.query)
            .prompt(move || {
                match s.source.get() {
                    Source::Art => tr::art_search(),
                    Source::Device => tr::device_search(),
                    Source::Demo => tr::sample_search(),
                    _ => tr::local_search(),
                }
                .format()
            })
            .on_submit(move |_| {
                if grid::DESKTOP && s.total.get_untracked() > 0 {
                    s.selected.set(Some(0));
                    s.reveal(0);
                    s.grid_focus.set(true);
                }
            }),
    )
    .toolbar(move || {
        let mut items = vec![
            toolbar_button(day::id!(smaller_thumbnails), tr::smaller_thumbnails())
                .icon(crate::res::vectors::minus_magnifyingglass.symbol())
                .label_style(LabelStyle::IconOnly)
                .enabled(move || s.can_zoom(-1))
                .action(move || s.zoom_tiles(-1)),
            toolbar_button(day::id!(larger_thumbnails), tr::larger_thumbnails())
                .icon(crate::res::vectors::plus_magnifyingglass.symbol())
                .label_style(LabelStyle::IconOnly)
                .enabled(move || s.can_zoom(1))
                .action(move || s.zoom_tiles(1)),
        ];
        if matches!(s.source.get(), Source::Managed | Source::Demo) && s.total.get() > PAGE {
            items.extend([
                toolbar_button(day::id!(previous), tr::previous())
                    .icon(crate::res::vectors::chevron_backward.symbol())
                    .enabled(move || s.offset.get() > 0 && !s.busy.get())
                    .action(move || {
                        s.show(
                            s.source.get_untracked(),
                            s.offset.get_untracked().saturating_sub(PAGE),
                        )
                    }),
                toolbar_label(day::id!(counter), move || {
                    let n = s.total.get();
                    let i = s.offset.get();
                    tr::counter(tr::Counter {
                        first: (i + 1).min(n).to_string(),
                        last: (i + PAGE).min(n).to_string(),
                        total: n.to_string(),
                    })
                    .format()
                }),
                toolbar_button(day::id!(next), tr::next())
                    .icon(crate::res::vectors::chevron_forward.symbol())
                    .enabled(move || s.offset.get() + PAGE < s.total.get() && !s.busy.get())
                    .action(move || {
                        s.show(s.source.get_untracked(), s.offset.get_untracked() + PAGE)
                    }),
            ]);
        }
        items.push(
            toolbar_button(day::id!(import_files), tr::files())
                .icon(crate::res::vectors::folder.symbol())
                .enabled(move || !s.busy.get())
                .action(move || s.import()),
        );
        if !cfg!(target_arch = "wasm32") {
            items.push(
                toolbar_button(day::id!(sync), tr::sync())
                    .icon(crate::res::vectors::arrow_clockwise.symbol())
                    .enabled(move || !s.busy.get())
                    .action(move || s.path.set(vec![Page::Sync])),
            );
        }
        items.push(
            toolbar_button(day::id!(settings), tr::settings())
                .icon(crate::res::vectors::gearshape.symbol())
                .placement(ToolbarPlacement::Primary)
                .label_style(LabelStyle::IconOnly)
                .action(|| {
                    day::settings::open_at("general");
                }),
        );
        items
    })
}

#[derive(Clone, Copy)]
struct Controls {
    crop: Signal<usize>,
    filter: Signal<usize>,
    size: Signal<usize>,
    turns: Signal<u8>,
    status: Signal<String>,
    busy: Signal<bool>,
}
impl Controls {
    fn values(self) -> Edit {
        Edit {
            crop: self.crop.get(),
            size: self.size.get(),
            filter: self.filter.get(),
            turns: self.turns.get(),
        }
    }
    fn output(self, s: Scene, export: bool) {
        let Some(photo) = s.current.get_untracked() else {
            return;
        };
        let edit = self.values();
        self.busy.set(true);
        self.status.set(tr::busy().format());
        day::task(async move {
            let result = day::spawn_blocking(move || {
                let img = imaging::decode(&photo.bytes(false)?)?;
                let data = imaging::jpeg(&edit.render(img), 94)?;
                if export {
                    Some(data)
                } else {
                    catalog::add(data)?;
                    Some(Vec::new())
                }
            })
            .await;
            match result {
                Ok(Some(data)) if export => {
                    let _ = save_file(data).suggested_name("DayPhotos.jpg").await;
                    self.status.set(String::new());
                }
                Ok(Some(_)) => {
                    announce(&tr::saved().format());
                    if self.status.try_get().is_some() {
                        self.status.set(tr::saved().format());
                    }
                    if s.source.get_untracked() != Source::Art {
                        s.show(Source::Managed, 0);
                    }
                }
                _ => {
                    announce(&tr::failed().format());
                    self.status.set(tr::failed().format());
                }
            }
            if self.busy.try_get().is_some() {
                self.busy.set(false);
            }
        });
    }
}
pub(super) fn editor(s: Scene) -> impl Piece {
    let e = Controls {
        crop: Signal::new(0),
        filter: Signal::new(0),
        size: Signal::new(0),
        turns: Signal::new(0),
        status: Signal::new(String::new()),
        busy: Signal::new(false),
    };
    // A single editor holds one working preview. Full-size pixels are only
    // decoded on first display and for an explicit save or export.
    let cache = Arc::new(std::sync::OnceLock::new());
    let image = switch(
        move || e.values(),
        move |recipe| {
            let photo = s.current.get_untracked();
            let cache = cache.clone();
            let recipe = *recipe;
            let data = Signal::new(None);
            let status = Signal::new(tr::loading().format());
            day::task(async move {
                let out = day::spawn_blocking(move || {
                    let (width, height, img) = cache
                        .get_or_init(|| {
                            let image = match photo? {
                                Photo::Demo(i) => imaging::sample(i, 1200),
                                other => imaging::decode(&other.bytes(false)?)?,
                            };
                            let (w, h) = (image.width(), image.height());
                            let small = if w.max(h) > 1280 {
                                image.thumbnail(1280, 1280)
                            } else {
                                image
                            };
                            Some((w, h, small))
                        })
                        .as_ref()?;
                    let (w, h) = recipe.dimensions(*width, *height);
                    Some((w, h, imaging::jpeg(&recipe.render(img.clone()), 88)?))
                })
                .await;
                // A faster change of edit controls may already have disposed this view.
                if data.try_get().is_none() {
                    return;
                }
                if let Ok(Some((w, h, b))) = out {
                    data.set(Some(Arc::new(b)));
                    status.set(
                        tr::resolution(tr::Resolution {
                            width: w.to_string(),
                            height: h.to_string(),
                        })
                        .format(),
                    )
                } else {
                    status.set(tr::unavailable().format())
                }
            });
            column((
                async_image(data)
                    .content_mode(day::ContentMode::Fit)
                    .grow(Dimension::Both)
                    .a11y(|a| a.label(tr::preview()))
                    .id(day::id!(preview)),
                switch(
                    move || data.get().is_some(),
                    move |ready| {
                        let value = label(status).font(Font::Footnote).color(MUTED);
                        if *ready {
                            value.id(day::id!(dimensions)).any()
                        } else {
                            value.any()
                        }
                    },
                ),
            ))
            .spacing(Space::S)
            .grow(Dimension::Both)
        },
    )
    .grow(Dimension::Both);
    let fields = column((
        row((
            label(tr::crop()).a11y(|a| a.hidden()),
            spacer(),
            picker(
                e.crop,
                [
                    (0, tr::full()),
                    (1, tr::square()),
                    (2, tr::landscape()),
                    (3, tr::wide()),
                ],
            )
            .a11y(|a| a.label(tr::crop()))
            .id(day::id!(crop)),
        )),
        row((
            label(tr::filter()).a11y(|a| a.hidden()),
            spacer(),
            picker(
                e.filter,
                [
                    (0, tr::color()),
                    (1, tr::mono()),
                    (2, tr::pop()),
                    (3, tr::light()),
                ],
            )
            .a11y(|a| a.label(tr::filter()))
            .id(day::id!(filter)),
        )),
        row((
            label(tr::size()).a11y(|a| a.hidden()),
            spacer(),
            picker(
                e.size,
                [(0, tr::actual()), (1, tr::half()), (2, tr::quarter())],
            )
            .a11y(|a| a.label(tr::size()))
            .id(day::id!(size)),
        )),
        label(e.status)
            .font(Font::Footnote)
            .id(day::id!(edit_status)),
    ))
    .spacing(Space::S)
    .enabled(move || !e.busy.get());
    adaptive((image, fields.width(282.)))
        .spacing(Space::S)
        .padding(Space::M)
        .grow(Dimension::Both)
        .toolbar(
            [
                toolbar_button(day::id!(rotate), tr::rotate())
                    .icon(crate::res::vectors::arrow_clockwise.symbol())
                    .action(move || e.turns.update(|n| *n = (*n + 1) % 4)),
                toolbar_button(day::id!(reset), tr::reset())
                    .icon(crate::res::vectors::arrow_uturn_backward.symbol())
                    .action(move || {
                        e.crop.set(0);
                        e.size.set(0);
                        e.filter.set(0);
                        e.turns.set(0);
                        e.status.set(String::new())
                    }),
                toolbar_button(day::id!(export_jpeg), tr::export())
                    .icon(crate::res::vectors::square_and_arrow_up.symbol())
                    .action(move || e.output(s, true)),
                toolbar_button(day::id!(save_copy), tr::save())
                    .icon(crate::res::vectors::square_and_arrow_down.symbol())
                    .placement(ToolbarPlacement::Primary)
                    .action(move || e.output(s, false)),
            ]
            .map(|item| {
                item.enabled(move || !e.busy.get())
                    .label_style(LabelStyle::IconOnly)
            }),
        )
}
#[cfg(target_arch = "wasm32")]
pub(super) fn sync_page(_: Scene) -> impl Piece {
    label(tr::web_session())
}
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn sync_page(s: Scene) -> impl Piece {
    let url = Signal::new(String::new());
    let user = Signal::new(String::new());
    let password = Signal::new(String::new());
    let running = Signal::new(false);
    let status = Signal::new(String::new());
    scroll(
        column((
            label(tr::sync_info()).id(day::id!(sync_info)),
            text_field(url)
                .placeholder(tr::address())
                .a11y(|a| a.label(tr::address()))
                .id(day::id!(endpoint)),
            text_field(user)
                .placeholder(tr::username())
                .a11y(|a| a.label(tr::username()))
                .id(day::id!(username)),
            secure_field(password)
                .placeholder(tr::secret())
                .a11y(|a| a.label(tr::secret()))
                .id(day::id!(password)),
            button(tr::exchange())
                .enabled(move || !running.get())
                .action(move || {
                    let (addr, name, pw) = (
                        url.get_untracked(),
                        user.get_untracked(),
                        password.get_untracked(),
                    );
                    password.set(String::new());
                    running.set(true);
                    status.set(tr::syncing().format());
                    day::task(async move {
                        let ok = matches!(
                            day::spawn_blocking(move || crate::sync::run(addr, name, pw)).await,
                            Ok(Some(()))
                        );
                        running.set(false);
                        status.set(if ok { tr::synced() } else { tr::sync_error() }.format());
                        announce(&status.get_untracked());
                        s.show(Source::Managed, 0);
                    });
                })
                .id(day::id!(exchange)),
            label(status).id(day::id!(sync_status)),
        ))
        .spacing(Space::M)
        .padding(Space::L)
        .max_width(550.)
        .grow(Dimension::Width),
    )
}
