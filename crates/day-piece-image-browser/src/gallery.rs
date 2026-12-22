//! An image source and one selection drive both the grid and the pager.
use super::*;
use std::sync::Arc;
pub struct ImageGallery<S: ImageSource> {
    items: Arc<Vec<S>>,
    loader: ImageLoader<S>,
    sections: SectionIndex,
    minimum: Signal<f64>,
    selected: Signal<Option<usize>>,
    viewport: Signal<CollectionViewport>,
    target: Signal<Option<CollectionTarget>>,
    hover: Signal<Option<usize>>,
    reorder: Option<Rc<dyn Fn(usize, usize)>>,
    commands: Signal<Option<(usize, day::Key)>>,
    header: Rc<dyn Fn(SectionSlot<S::Key>) -> AnyPiece>,
    unavailable: Rc<dyn Fn() -> AnyPiece>,
}
pub fn image_gallery<S: ImageSource>(
    items: Arc<Vec<S>>,
    loader: ImageLoader<S>,
) -> ImageGallery<S> {
    ImageGallery {
        sections: SectionIndex::new(items.len(), vec![]),
        items,
        loader,
        minimum: Signal::new(126.),
        selected: Signal::new(None),
        viewport: Signal::new(CollectionViewport::default()),
        target: Signal::new(None),
        hover: Signal::new(None),
        reorder: None,
        commands: Signal::new(None),
        header: Rc::new(|_| spacer().any()),
        unavailable: Rc::new(|| spacer().any()),
    }
}
impl<S: ImageSource> ImageGallery<S> {
    pub fn thumbnail_size(mut self, size: Signal<f64>) -> Self {
        self.minimum = size;
        self
    }
    pub fn selection(mut self, selection: Signal<Option<usize>>) -> Self {
        self.selected = selection;
        self
    }
    pub fn sections(
        mut self,
        map: SectionIndex,
        header: impl Fn(SectionSlot<S::Key>) -> AnyPiece + 'static,
    ) -> Self {
        self.sections = map;
        self.header = Rc::new(header);
        self
    }
    pub fn unavailable(mut self, placeholder: impl Fn() -> AnyPiece + 'static) -> Self {
        self.unavailable = Rc::new(placeholder);
        self
    }
    pub fn viewport(mut self, viewport: Signal<CollectionViewport>) -> Self {
        self.viewport = viewport;
        self
    }
    pub fn navigation(
        mut self,
        target: Signal<Option<CollectionTarget>>,
        commands: Signal<Option<(usize, day::Key)>>,
    ) -> Self {
        self.target = target;
        self.commands = commands;
        self
    }
    pub fn on_reorder(mut self, action: impl Fn(usize, usize) + 'static) -> Self {
        self.reorder = Some(Rc::new(action));
        self
    }
    /// The owner supplies activation gestures, generated labels and IDs.
    pub fn cells(
        self,
        decorate: impl Fn(SectionSlot<S::Key>, AnyPiece) -> AnyPiece + 'static,
    ) -> impl Piece {
        let map = self.sections.clone();
        let layout = map.clone();
        let positions = map.clone();
        let navigate = map.clone();
        let keys = self.items.clone();
        let header = self.header;
        let selected = self.selected;
        let hover = self.hover;
        let minimum = self.minimum;
        let viewport = self.viewport;
        // Observe one viewport per gallery, rather than registering a
        // viewport dependency on every individual cell.
        let priorities = self.loader.clone();
        let entries = self.items.clone();
        let display = map.clone();
        day::reactive::bind(
            move || viewport.get(),
            move |view| {
                if priorities.is_idle() {
                    return;
                }
                let visible: std::collections::HashSet<_> = view.visible.iter().copied().collect();
                for &pos in &view.realized {
                    if let Some(entry) = display.item(pos).and_then(|i| entries.get(i)) {
                        let priority = if visible.contains(&pos) {
                            Priority::Visible
                        } else {
                            Priority::Prefetch
                        };
                        priorities.prioritize(entry, ImageRequest::Thumbnail(256), priority);
                    }
                }
            },
        );
        let gallery = sectioned_collection(
            map.clone(),
            move |i| keys[i].key(),
            move |slot| {
                let data = Signal::new(None::<day::Bitmap>);
                let failed = Signal::new(false);
                let active = Rc::new(RefCell::new(None::<Subscription>));
                let cleanup = active.clone();
                day::reactive::Scope::current().on_cleanup(move || {
                    cleanup.borrow_mut().take();
                });
                let loader = self.loader.clone();
                let items = self.items.clone();
                let index = positions.clone();
                day::reactive::bind(
                    move || slot.get(),
                    move |entry| {
                        active.borrow_mut().take();
                        let i = entry.index();
                        data.set(None);
                        failed.set_if_changed(false);
                        let priority = if viewport.with_untracked(|v| {
                            v.visible.is_empty() || v.visible.contains(&index.position(i))
                        }) {
                            Priority::Visible
                        } else {
                            Priority::Prefetch
                        };
                        *active.borrow_mut() = Some(loader.request(
                            items[i].clone(),
                            ImageRequest::Thumbnail(256),
                            priority,
                            move |image| {
                                if slot.get().index() == i {
                                    failed.set_if_changed(image.is_none());
                                    data.set(image);
                                }
                            },
                        ));
                    },
                );
                let unavailable = self.unavailable.clone();
                let positions = positions.clone();
                let image = switch(
                    move || failed.get(),
                    move |bad| {
                        if *bad {
                            return unavailable();
                        }
                        let positions = positions.clone();
                        canvas(move |d: &mut Draw, size: Size| {
                            if let Some(image) = data.get() {
                                let p = image.info().pixels;
                                let side = p.width.min(p.height);
                                if p.width == p.height {
                                    d.image(&image, Rect::from_size(size));
                                } else {
                                    d.image_region(
                                        &image,
                                        Rect::new(
                                            (p.width - side) / 2.,
                                            (p.height - side) / 2.,
                                            side,
                                            side,
                                        ),
                                        Rect::from_size(size),
                                    );
                                }
                            }
                            // Keep unselected tiles to a single bitmap draw.
                            // Avoid a transparent full-size background surface
                            // per tile, especially on high-density displays.
                            let i = slot.get().index();
                            let highlight = hover.get() == Some(positions.position(i));
                            if highlight || selected.get() == Some(i) {
                                d.stroke(
                                    Shape::RoundedRect(Rect::from_size(size), 6.),
                                    SystemColor::Accent.with_alpha(if highlight {
                                        0.65
                                    } else {
                                        1.
                                    }),
                                    8.,
                                );
                            }
                        })
                        .corner_radius(6.)
                        .a11y(|a| a.decorative())
                        .grow(Dimension::Both)
                        .any()
                    },
                )
                .grow(Dimension::Both)
                .padding(3.);
                decorate(slot, image.any())
            },
            move |slot| header(slot),
        )
        .layout_by(move || {
            layout.layout(
                |_| {
                    grid_layout()
                        .columns(Columns::adaptive(minimum.get()))
                        .spacing(1.)
                },
                38.,
                true,
                24.,
            )
        })
        .animate_layout(215)
        .overscan(if cfg!(target_os = "macos") { 0.8 } else { 0.45 })
        .viewport(viewport)
        .scroll_to_item(self.target)
        .keyboard_navigation(self.commands, move |pos| selected.set(navigate.item(pos)));
        if let Some(action) = self.reorder {
            gallery.reorder_hover(hover).on_reorder(move |from, to| {
                if let (Some(a), Some(b)) = (map.item(from), map.item(to)) {
                    action(a, b);
                }
            })
        } else {
            gallery
        }
    }
}
