//! A canvas is one viewport. Magnification changes its source rectangle, never
//! the bitmap allocation. Gestures use display points and the image uses pixels.
use day::prelude::*;
pub const FILL: i64 = 0;

use std::{
    cell::{Cell, RefCell},
    ops::ControlFlow,
    rc::Rc,
};

pub const MAX: f64 = 32.0;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub zoom: f64,
    offset: Point,
}
pub const FIT: Camera = Camera {
    zoom: 1.,
    offset: Point::ZERO,
};
// Interpolate scale logarithmically so 2×, 4× and 8× have the same
// perceived timing. Position follows scale to hold the tapped detail still.
fn zoom_step(from: Camera, to: Camera, t: f64) -> Camera {
    if t <= 0. {
        return from;
    }
    if t >= 1. {
        return to;
    }
    let eased = t * t * (3. - 2. * t);
    let zoom = from.zoom * (to.zoom / from.zoom).powf(eased);
    let progress = if from.zoom == to.zoom {
        eased
    } else {
        (zoom - from.zoom) / (to.zoom - from.zoom)
    };
    let mix = |a: f64, b: f64| a + (b - a) * progress;
    Camera {
        zoom,
        offset: Point::new(
            mix(from.offset.x, to.offset.x),
            mix(from.offset.y, to.offset.y),
        ),
    }
}

#[derive(Clone, Copy)]
struct Frame {
    view: Size,
    image: Size,
}
impl Frame {
    fn center(self) -> Point {
        Point::new(self.view.width / 2., self.view.height / 2.)
    }
    fn ratio(self, zoom: f64) -> f64 {
        (self.view.width / self.image.width).min(self.view.height / self.image.height) * zoom
    }
    fn double_tap_zoom(self, preference: i64) -> f64 {
        if preference != FILL {
            return preference as f64;
        }
        // The camera measures magnification relative to aspect fit.
        let width = self.view.width / self.image.width;
        let height = self.view.height / self.image.height;
        width.max(height) / width.min(height)
    }
    fn limited(self, mut camera: Camera) -> Camera {
        let k = self.ratio(camera.zoom);
        let x = ((self.image.width * k - self.view.width) / 2.).max(0.);
        let y = ((self.image.height * k - self.view.height) / 2.).max(0.);
        camera.offset.x = camera.offset.x.clamp(-x, x);
        camera.offset.y = camera.offset.y.clamp(-y, y);
        camera
    }
    fn magnify(self, base: Camera, value: f64, anchor: Point) -> Camera {
        let zoom = value.clamp(1., MAX);
        if zoom == 1. {
            return FIT;
        }
        let c = self.center();
        let k = zoom / base.zoom;
        let adjust = |p: f64, o: f64| p + (o - p) * k;
        self.limited(Camera {
            zoom,
            offset: Point::new(
                adjust(anchor.x - c.x, base.offset.x),
                adjust(anchor.y - c.y, base.offset.y),
            ),
        })
    }
    // Always place the complete uncropped bitmap first. Cropping happens
    // against the live canvas, even during a change of window chrome.
    fn placement(self, camera: Camera) -> Rect {
        let c = self.limited(camera);
        let scale = self.ratio(c.zoom);
        let w = self.image.width * scale;
        let h = self.image.height * scale;
        Rect::new(
            (self.view.width - w) / 2. + c.offset.x,
            (self.view.height - h) / 2. + c.offset.y,
            w,
            h,
        )
    }

    fn clipped(self, rect: Rect) -> (Rect, Rect) {
        let axis = |start: f64, extent: f64, points: f64, pixels: f64| {
            let left = start.max(0.);
            let visible = ((start + extent).min(points) - left).max(0.);
            let scale = pixels / extent;
            (left, visible, (left - start) * scale, visible * scale)
        };
        let (x, w, sx, sw) = axis(
            rect.origin.x,
            rect.size.width,
            self.view.width,
            self.image.width,
        );
        let (y, h, sy, sh) = axis(
            rect.origin.y,
            rect.size.height,
            self.view.height,
            self.image.height,
        );
        (Rect::new(sx, sy, sw, sh), Rect::new(x, y, w, h))
    }

    fn regions(self, camera: Camera) -> (Rect, Rect) {
        self.clipped(self.placement(camera))
    }

    // Each image keeps its own aspect ratio. Reveal the adjacent image from
    // the canvas edge immediately, interpolating its side margin back to the
    // normal fit margin as it takes over the viewport.
    fn sliding_regions(self, drag: f64, incoming: bool) -> Option<(Rect, Rect)> {
        let (mut src, mut dst) = self.regions(FIT);
        let width = self.view.width;
        let dx = drag.clamp(-width, width);
        let margin = dst.origin.x;
        let gap = 8.;
        let x = if incoming {
            let progress = dx.abs() / width;
            let inset = gap * (1. - progress) + margin * progress;
            if dx < 0. {
                width + dx + inset
            } else {
                dx - inset - dst.size.width
            }
        } else {
            margin + dx
        };
        // Clip the source too. Some native canvases can draw past the bounds
        // into the inspector when handed an offscreen destination rectangle.
        let left = x.max(0.);
        let right = (x + dst.size.width).min(width);
        if left >= right {
            return None;
        }
        let scale = src.size.width / dst.size.width;
        src.origin.x += (left - x) * scale;
        src.size.width = (right - left) * scale;
        dst.origin.x = left;
        dst.size.width = right - left;
        Some((src, dst))
    }
}

/// Start in window coordinates, so removing the navigation bar and
/// changing the canvas origin cannot move the picture on the first frame.
#[derive(Clone, Copy)]
struct Reframe {
    from: Rect,
    progress: f64,
}
impl Reframe {
    fn placement(self, to: Rect, top: f64) -> Rect {
        let t = self.progress;
        let mix = |a: f64, b: f64| a + (b - a) * (t * t * (3. - 2. * t));
        Rect::new(
            mix(self.from.origin.x, to.origin.x),
            mix(self.from.origin.y - top, to.origin.y),
            mix(self.from.size.width, to.size.width),
            mix(self.from.size.height, to.size.height),
        )
    }
}

/// Horizontal positions in points. Integrate from the release time, so a
/// skipped frame doesn't slow a flick. Only a near-rest release, a reversal
/// or an abandoned drag needs an eased settle.
#[derive(Clone, Copy)]
struct Motion {
    from: f64,
    to: f64,
    seconds: f64,
    initial_slope: Option<f64>,
}

impl Motion {
    // Scale the minimum speed with the actual canvas, including any inspector.
    // Half a screen takes at most 200 ms, even on an unfolded tablet.
    const MIN_WIDTHS_PER_SECOND: f64 = 2.5;

    fn new(from: f64, to: f64, velocity: f64) -> Self {
        let distance = to - from;
        let advancing = to != 0.;
        let minimum = to.abs() * Self::MIN_WIDTHS_PER_SECOND;
        let speed = velocity * distance.signum();
        if advancing && speed >= 30. && speed.is_finite() {
            return Self {
                from,
                to,
                seconds: distance.abs() / speed.max(minimum),
                initial_slope: None,
            };
        }
        // A stopped or reversed finger has no forward speed to carry.
        // Ease into place with the same time limit as the moving case.
        let seconds = if advancing {
            (distance.abs() / minimum).min(0.32)
        } else {
            0.18
        };
        let slope = if distance != 0. && velocity.is_finite() {
            (velocity * seconds / distance).clamp(0., 3.)
        } else {
            0.
        };
        Self {
            from,
            to,
            seconds,
            initial_slope: Some(slope),
        }
    }

    fn position(self, elapsed: f64) -> f64 {
        let t = (elapsed / self.seconds).clamp(0., 1.);
        let progress = match self.initial_slope {
            None => t,
            Some(slope) => t * t * (3. - 2. * t) + slope * t * (1. - t).powi(2),
        };
        self.from + (self.to - self.from) * progress
    }
}

fn swipe_target(
    width: f64,
    delta: Point,
    previous: Option<usize>,
    next: Option<usize>,
) -> Option<usize> {
    let distance = delta.x.abs();
    if distance < (width * 0.12).clamp(42., 88.) || distance < 1.5 * delta.y.abs() {
        return None;
    }
    if delta.x < 0. { next } else { previous }
}

// Android sends DragPhase::Began for the very same down event that
// recognized a double tap. Wait for deliberate movement before taking
// the camera away from the zoom, even if the finger rests until it ends.
#[derive(Clone, Copy)]
enum DragStart {
    Idle,
    DuringZoom,
    Active(Camera),
}
impl DragStart {
    fn begin(zooming: bool, camera: Camera) -> Self {
        if zooming {
            Self::DuringZoom
        } else {
            Self::Active(camera)
        }
    }

    fn advance(self, phase: DragPhase, delta: Point, camera: Camera) -> Self {
        match self {
            Self::DuringZoom if phase == DragPhase::Ended => Self::Idle,
            Self::DuringZoom if delta.x.hypot(delta.y) >= 8. => Self::Active(camera),
            _ => self,
        }
    }
}

pub struct Viewer<T: Clone + 'static> {
    frame: Signal<Option<Frame>>,
    pub camera: Signal<Camera>,
    zoom_animation: Signal<Option<(Camera, day::frame::FrameHandle)>>,
    pub bitmap: Signal<Option<day::Bitmap>>,
    neighbors: [Preview<T>; 2],
    pub failed: Signal<bool>,
}
pub type Preview<T> = Signal<Option<(T, day::Bitmap)>>;
impl<T: Clone> Copy for Viewer<T> {}
impl<T: Clone> Clone for Viewer<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T: Clone> Viewer<T> {
    pub fn new(initial: Option<day::Bitmap>, neighbors: [Preview<T>; 2]) -> Self {
        Self {
            frame: Signal::new(None),
            camera: Signal::new(FIT),
            zoom_animation: Signal::new(None),
            bitmap: Signal::new(initial),
            neighbors,
            failed: Signal::new(false),
        }
    }
    pub fn cancel_zoom(self) {
        // Dropping the frame handle leaves the camera at its displayed value.
        self.zoom_animation.set(None);
    }

    fn double_tap(self, point: Point, clock: day::frame::FrameClock, level: i64) {
        const SECONDS: f64 = 0.21;
        let Some(frame) = self.frame.get_untracked() else {
            return;
        };
        let from = frame.limited(self.camera.get_untracked());
        let target = self
            .zoom_animation
            .with_untracked(|active| active.as_ref().map_or(from, |(target, _)| *target));
        self.cancel_zoom();
        let to = if target.zoom > 1. {
            FIT
        } else {
            frame.magnify(from, frame.double_tap_zoom(level), point)
        };
        if day::reduce_motion() || from == to {
            self.camera.set(to);
            return;
        }
        let start = day::frame::now_secs();
        let handle = clock.subscribe(move |_| {
            let t = (day::frame::now_secs() - start) / SECONDS;
            self.camera.set(frame.limited(zoom_step(from, to, t)));
            if t >= 1. {
                self.cancel_zoom();
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        });
        self.zoom_animation.set(Some((to, handle)));
    }

    pub fn zoom_by(self, factor: f64) {
        self.cancel_zoom();
        if let Some(frame) = self.frame.get_untracked() {
            let base = frame.limited(self.camera.get_untracked());
            self.camera
                .set(frame.magnify(base, base.zoom * factor, frame.center()));
        }
    }
    /// A single interactive image, with pinch, drag and double tap.
    pub fn view(self) -> impl Piece {
        self.surface(
            Signal::new(false),
            Signal::new(false),
            (None, None),
            |_| {},
            || 0.,
            || FILL,
        )
    }
    pub fn surface(
        self,
        immersive: Signal<bool>,
        busy: Signal<bool>,
        adjacent: (Option<usize>, Option<usize>),
        select: impl Fn(usize) + Copy + 'static,
        top_in_window: fn() -> f64,
        level: fn() -> i64,
    ) -> impl Piece {
        let (previous, next) = adjacent;
        let clock = day::frame::FrameClock::current();
        let scope = day::reactive::Scope::current();
        let animation = Rc::new(RefCell::new(None));
        let stop = {
            let animation = animation.clone();
            move || {
                animation.borrow_mut().take();
            }
        };
        scope.on_cleanup(stop.clone());
        let stop_pinch = stop.clone();
        let stop_zoom = stop.clone();
        let origin = Cell::new(0.);
        let drag_start = Rc::new(Cell::new(DragStart::Idle));
        let cancel_drag = drag_start.clone();
        let slide = Signal::new(0.0);
        let reframe: Signal<Option<Reframe>> = Signal::new(None);
        let resize = RefCell::new(None);
        let toggle = move || {
            self.cancel_zoom();
            if !day::reduce_motion()
                && slide.get_untracked() == 0.
                && let Some(frame) = self.frame.get_untracked()
            {
                let top = top_in_window();
                let mut from = frame.placement(self.camera.get_untracked());
                if let Some(current) = reframe.get_untracked() {
                    from = current.placement(from, top);
                }
                from.origin.y += top;
                let start = day::frame::now_secs();
                reframe.set(Some(Reframe { from, progress: 0. }));
                *resize.borrow_mut() = Some(clock.subscribe(move |_| {
                    if !scope.is_alive() || reframe.get_untracked().is_none() {
                        return ControlFlow::Break(());
                    }
                    let progress = (day::frame::now_secs() - start) / 0.20;
                    if progress >= 1. {
                        reframe.set(None);
                        ControlFlow::Break(())
                    } else {
                        reframe.set(Some(Reframe { from, progress }));
                        ControlFlow::Continue(())
                    }
                }));
            }
            immersive.set(!immersive.get_untracked());
        };

        // Toolbar zoom and a failed page fetch can leave the same surface
        // mounted. Discard any partially completed slide in either case.
        let stop_external = stop.clone();
        day::reactive::watch(
            move || (self.camera.get().zoom > 1., busy.get()),
            move |&(zoomed, busy), old| {
                if zoomed || (!busy && old.is_some_and(|pair| pair.1)) {
                    stop_external();
                    slide.set(0.);
                }
            },
        );
        let pinch_start = Rc::new(Cell::new(None::<(Camera, Point)>));
        let pinching = pinch_start.clone();
        // Drags report a cumulative translation. Trackpads report individual
        // deltas. Once normalized they share every paging and release decision.
        let gesture = Rc::new(
            move |phase: DragPhase, translation: Point, velocity: Point| {
                if pinching.get().is_some() || busy.get_untracked() {
                    return;
                }
                let Some(frame) = self.frame.get_untracked() else {
                    return;
                };
                if phase == DragPhase::Began {
                    reframe.set(None);
                    animation.borrow_mut().take();
                    origin.set(slide.get_untracked());
                    drag_start.set(DragStart::begin(
                        self.zoom_animation.with_untracked(Option::is_some),
                        frame.limited(self.camera.get_untracked()),
                    ));
                }
                if let DragStart::DuringZoom = drag_start.get() {
                    let state = drag_start.get().advance(
                        phase,
                        translation,
                        frame.limited(self.camera.get_untracked()),
                    );
                    drag_start.set(state);
                    if let DragStart::Active(_) = state {
                        self.cancel_zoom();
                    }
                }
                let DragStart::Active(base) = drag_start.get() else {
                    return;
                };
                let mut delta = translation;
                let ended = phase == DragPhase::Ended;
                if ended {
                    drag_start.set(DragStart::Idle);
                }
                if base.zoom > 1. {
                    self.camera.set(frame.limited(Camera {
                        offset: Point::new(base.offset.x + delta.x, base.offset.y + delta.y),
                        ..base
                    }));
                    return;
                }
                let width = frame.view.width;
                delta.x += origin.get();
                let can_move = if delta.x < 0. { next } else { previous }.is_some();
                let dx = if can_move && delta.x.abs() > delta.y.abs() {
                    delta.x.clamp(-width, width)
                } else {
                    0.
                };
                slide.set(dx);
                if !ended || dx == 0. {
                    return;
                }
                let target = swipe_target(width, delta, previous, next);
                let to = if target.is_some() {
                    width.copysign(dx)
                } else {
                    0.
                };
                let finish = move || {
                    slide.set(to);
                    if let Some(index) = target {
                        select(index);
                    }
                };
                if dx == to || day::reduce_motion() {
                    finish();
                    return;
                }
                let motion = Motion::new(dx, to, velocity.x);
                let start = day::frame::now_secs();
                *animation.borrow_mut() = Some(clock.subscribe(move |_| {
                    if !scope.is_alive() || self.camera.get_untracked().zoom > 1. {
                        return ControlFlow::Break(());
                    }
                    let elapsed = day::frame::now_secs() - start;
                    if elapsed >= motion.seconds {
                        finish();
                        ControlFlow::Break(())
                    } else {
                        slide.set(motion.position(elapsed));
                        ControlFlow::Continue(())
                    }
                }));
            },
        );
        let touch = gesture.clone();
        let track = Rc::new(Cell::new(None::<Point>));
        let idle = RefCell::new(None);
        canvas(move |draw: &mut Draw, size: Size| {
            let Some(bitmap) = self.bitmap.get() else {
                return;
            };
            if size.width <= 0. || size.height <= 0. {
                return;
            }
            let frame = Frame {
                view: size,
                image: bitmap.info().pixels,
            };
            self.frame.set(Some(frame));
            let camera = self.camera.get();
            let dx = slide.get();
            if camera.zoom > 1. || dx == 0. {
                let mut rect = frame.placement(camera);
                if let Some(change) = reframe.get() {
                    rect = change.placement(rect, top_in_window());
                }
                let (source, dest) = frame.clipped(rect);
                draw.image_region(&bitmap, source, dest);
                return;
            }
            if let Some((source, dest)) = frame.sliding_regions(dx, false) {
                draw.image_region(&bitmap, source, dest);
            }
            let slot = self.neighbors[usize::from(dx < 0.)];
            if let Some((_, incoming)) = slot.get() {
                let other = Frame {
                    view: size,
                    image: incoming.info().pixels,
                };
                if let Some((source, dest)) = other.sliding_regions(dx, true) {
                    draw.image_region(&incoming, source, dest);
                }
            }
        })
        .on_pinch(move |event| {
            let Some(frame) = self.frame.get_untracked() else {
                return;
            };
            let anchor = event.location;
            let start = (frame.limited(self.camera.get_untracked()), anchor);
            if event.phase == DragPhase::Began {
                self.cancel_zoom();
                reframe.set(None);
                stop_pinch();
                cancel_drag.set(DragStart::Idle);
                slide.set(0.);
                pinch_start.set(Some(start));
            }
            let (base, anchor) = pinch_start.get().unwrap_or(start);
            if event.phase == DragPhase::Ended {
                pinch_start.set(None);
                return;
            }
            if event.scale.is_finite() && event.scale > 0. {
                self.camera
                    .set(frame.magnify(base, base.zoom * event.scale, anchor));
            }
        })
        .on_tap(toggle)
        .on_double_tap_at(move |point| {
            reframe.set(None);
            stop_zoom();
            slide.set(0.);
            self.double_tap(point, clock, level());
        })
        .on_drag(move |drag| {
            touch(drag.phase, drag.translation, drag.velocity);
        })
        .on_pan(move |pan| {
            if self.camera.get_untracked().zoom > 1. {
                self.cancel_zoom();
                if let Some(frame) = self.frame.get_untracked() {
                    let mut c = frame.limited(self.camera.get_untracked());
                    c.offset.x += pan.delta.x;
                    c.offset.y += pan.delta.y;
                    self.camera.set(frame.limited(c));
                }
                return;
            }
            if pan.phase == DragPhase::Began {
                idle.borrow_mut().take();
                track.set(Some(Point::ZERO));
            }
            let unphased = cfg!(any(feature = "dom", feature = "winui", feature = "xaml"));
            if unphased && pan.phase == DragPhase::Changed && track.get().is_none() {
                if pan.delta.x.abs() <= pan.delta.y.abs() {
                    return;
                }
                track.set(Some(Point::ZERO));
                gesture(DragPhase::Began, Point::ZERO, Point::ZERO);
            }
            // A Mac's inertial scroll tail sends Changed after Ended. Ignore
            // those samples so one finger release can only select one photo.
            let Some(mut delta) = track.get() else { return };
            delta.x += pan.delta.x;
            delta.y += pan.delta.y;
            track.set((pan.phase != DragPhase::Ended).then_some(delta));
            gesture(pan.phase, delta, pan.velocity);
            // Web and WinUI wheel streams supply no contact phases. Close
            // one continuous horizontal burst after a brief idle interval.
            if unphased && pan.phase == DragPhase::Changed {
                let end = gesture.clone();
                let track = track.clone();
                let last = day::frame::now_secs();
                *idle.borrow_mut() = Some(clock.subscribe(move |_| {
                    if !scope.is_alive() {
                        return ControlFlow::Break(());
                    }
                    if day::frame::now_secs() - last < 0.08 {
                        return ControlFlow::Continue(());
                    }
                    if let Some(delta) = track.take() {
                        end(DragPhase::Ended, delta, pan.velocity);
                    }
                    ControlFlow::Break(())
                }));
            }
        })
    }
}
mod source;
pub use source::*;
mod gallery;
pub use gallery::*;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn image_positions_skip_headers_and_round_trip() {
        let sections = SectionIndex::new(25000, vec![0, 1, 6, 120]);
        for i in 0..25000 {
            assert_eq!(sections.item(sections.position(i)), Some(i));
        }
        for (group, i) in [0, 2, 8, 123].into_iter().enumerate() {
            assert_eq!(sections.entry(i), Some(SectionEntry::Header(group)));
        }
    }
    #[test]
    fn android_second_tap_does_not_take_over_the_zoom() {
        let mid = Camera { zoom: 1.4, ..FIT };
        for (from, to) in [(FIT, mid), (mid, FIT)] {
            let down = DragStart::begin(true, from).advance(DragPhase::Began, Point::ZERO, from);
            let jitter = down.advance(DragPhase::Changed, Point::new(2., -1.), to);
            assert!(matches!(jitter, DragStart::DuringZoom));
            assert!(matches!(
                jitter.advance(DragPhase::Ended, Point::ZERO, to),
                DragStart::Idle
            ));
            let pan = down.advance(DragPhase::Changed, Point::new(11., 0.), to);
            assert!(matches!(pan, DragStart::Active(camera) if camera == to));
        }
        assert!(matches!(
            DragStart::begin(false, FIT),
            DragStart::Active(FIT)
        ));
    }

    #[test]
    fn double_tap_fill_covers_both_axes_with_minimal_cropping() {
        for (w, h) in [(400., 800.), (1200., 400.), (800., 600.), (802., 600.)] {
            let frame = Frame {
                view: Size::new(w, h),
                image: Size::new(1600., 1200.),
            };
            for anchor in [Point::ZERO, frame.center(), Point::new(w, h)] {
                let target = frame.magnify(FIT, frame.double_tap_zoom(FILL), anchor);
                let (src, dst) = frame.regions(target);
                assert!((dst.size.width - w).abs() < 1e-8 && (dst.size.height - h).abs() < 1e-8);
                assert!(
                    (src.size.width - 1600.).abs() < 1e-8 || (src.size.height - 1200.).abs() < 1e-8
                );
                assert!((src.size.width / src.size.height - w / h).abs() < 1e-8);
            }
        }
    }

    #[test]
    fn double_tap_round_trip_keeps_the_anchor_and_lands_exactly() {
        let frame = Frame {
            view: Size::new(800., 600.),
            image: Size::new(1600., 1200.),
        };
        let anchor = Point::new(520., 230.);
        for preference in [2, 4, 5, 8, 10] {
            let level = frame.double_tap_zoom(preference);
            assert_eq!(level, preference as f64);
            let end = frame.magnify(FIT, level, anchor);
            assert_eq!(zoom_step(FIT, end, 1.1), end);
            assert_eq!(zoom_step(end, FIT, 1.), FIT);
            assert_eq!(zoom_step(FIT, end, 0.5).zoom, level.sqrt());
            let mut last = 1.;
            for step in 1..=20 {
                let t = f64::from(step) / 20.;
                let cur = zoom_step(FIT, end, t);
                assert!(cur.zoom > last);
                last = cur.zoom;
                let expected = frame.magnify(FIT, cur.zoom, anchor);
                assert!((cur.offset.x - expected.offset.x).abs() < 1e-8);
                assert!((cur.offset.y - expected.offset.y).abs() < 1e-8);
                let reverse = zoom_step(end, FIT, 1. - t);
                assert!((cur.zoom - reverse.zoom).abs() < 1e-8);
            }
        }
    }

    #[test]
    fn reframing_keeps_the_first_frame_stationary_then_uses_the_whole_canvas() {
        let normal = Frame {
            view: Size::new(600., 420.),
            image: Size::new(2400., 1800.),
        };
        let full = Frame {
            view: Size::new(904., 620.),
            ..normal
        };
        let camera = Camera {
            zoom: 3.,
            offset: Point::new(-42., 40.),
        };
        let mut from = normal.placement(camera);
        from.origin.y += 134.;
        let to = full.placement(camera);
        let change = Reframe { from, progress: 0. };
        assert_eq!(change.placement(to, 0.), from);
        assert_eq!(change.placement(to, 134.), normal.placement(camera));
        let last = Reframe {
            progress: 1.,
            ..change
        }
        .placement(to, 0.);
        assert_eq!(last, to);
        let (src, dest) = full.clipped(last);
        assert_eq!(dest, Rect::new(0., 0., 904., 620.));
        assert!(src.origin.x >= 0. && src.origin.y >= 0.);
        assert!(src.origin.x + src.size.width <= full.image.width);
        assert!(src.origin.y + src.size.height <= full.image.height);
    }

    #[test]
    fn enlarged_images_cover_every_edge_in_portrait_and_landscape() {
        for view in [
            Size::new(834., 1210.),
            Size::new(720., 865.),
            Size::new(960., 640.),
        ] {
            let frame = Frame {
                view,
                image: Size::new(4000., 2800.),
            };
            for offset in [-9000., 0., 9000.] {
                let (_, dest) = frame.regions(Camera {
                    zoom: 4.,
                    offset: Point::new(offset, -offset),
                });
                assert_eq!(dest, Rect::new(0., 0., view.width, view.height));
            }
        }
    }

    #[test]
    fn release_preserves_speed_in_both_directions_across_dropped_frames() {
        for sign in [-1., 1.] {
            let motion = Motion::new(sign * 200., sign * 800., sign * 2400.);
            assert_eq!(motion.seconds, 0.25);
            for t in [0., 0.016, 0.12, 0.15, 0.24] {
                assert!((motion.position(t) - sign * (200. + 2400. * t)).abs() < 1e-8);
            }
            assert_eq!(motion.position(0.55), sign * 800.);
        }
    }

    #[test]
    fn slow_swipes_have_a_viewport_relative_floor() {
        for width in [360., 768., 1600.] {
            for sign in [-1., 1.] {
                let to = sign * width;
                let slow = Motion::new(to / 2., to, sign * 60.);
                assert_eq!(slow.seconds, 0.2);
                assert!(slow.position(0.1).abs() > width * 0.74);
                assert_eq!(slow.position(0.2), to);
                assert_eq!(Motion::new(to * 0.1, to, 0.).seconds, 0.32);
            }
        }
    }

    #[test]
    fn paused_reversed_and_aborted_drags_settle_without_overshoot() {
        for (to, velocity) in [
            (-800., 0.),
            (-800., 30.),
            (-800., -1.),
            (0., -100.),
            (0., 4000.),
        ] {
            let motion = Motion::new(-60., to, velocity);
            assert_eq!(motion.position(0.), -60.);
            let mut remaining = (to + 60.).abs();
            for step in 1..=40 {
                let distance = (to - motion.position(step as f64 / 100.)).abs();
                assert!(distance <= remaining);
                remaining = distance;
            }
            assert_eq!(remaining, 0.);
        }
    }

    #[test]
    fn slide_shows_the_correct_edges_and_finishes_at_fit() {
        let landscape = Frame {
            view: Size::new(800., 600.),
            image: Size::new(1600., 1200.),
        };
        // A leftward swipe exposes the right half of the original and
        // the left side of the next image, with a small gap between them.
        let (src, dst) = landscape.sliding_regions(-400., false).unwrap();
        assert_eq!(src, Rect::new(800., 0., 800., 1200.));
        assert_eq!(dst, Rect::new(0., 0., 400., 600.));
        let (src, dst) = landscape.sliding_regions(-400., true).unwrap();
        assert_eq!(src, Rect::new(0., 0., 792., 1200.));
        assert_eq!(dst, Rect::new(404., 0., 396., 600.));
        let (src, dst) = landscape.sliding_regions(400., true).unwrap();
        assert_eq!(src, Rect::new(808., 0., 792., 1200.));
        assert_eq!(dst, Rect::new(0., 0., 396., 600.));

        let portrait = Frame {
            image: Size::new(400., 1200.),
            ..landscape
        };
        assert!(portrait.sliding_regions(0., true).is_none());
        for direction in [-1., 1.] {
            // Even the letterboxed portrait appears early in the gesture.
            assert!(portrait.sliding_regions(40. * direction, true).is_some());
            assert_eq!(
                portrait.sliding_regions(850. * direction, true),
                Some(portrait.regions(FIT))
            );
            assert!(portrait.sliding_regions(850. * direction, false).is_none());
        }
    }

    #[test]
    fn swipes_require_intent_and_a_neighbor() {
        let target = |x, y| swipe_target(600., Point::new(x, y), Some(2), Some(4));
        assert_eq!(target(-130., 8.), Some(4));
        assert_eq!(target(130., -8.), Some(2));
        assert_eq!(target(26., 0.), None);
        assert_eq!(target(110., 100.), None);
        assert_eq!(target(-12., 170.), None);
        assert_eq!(swipe_target(375., Point::new(90., 0.), None, Some(1)), None);
        assert_eq!(
            swipe_target(1024., Point::new(-120., 0.), Some(1), None),
            None
        );
        assert_eq!(
            swipe_target(320., Point::new(-50., 0.), None, Some(1)),
            Some(1)
        );
    }

    #[test]
    fn anchor_limits_and_fit() {
        let f = Frame {
            view: Size::new(800., 600.),
            image: Size::new(4000., 3000.),
        };
        let p = Point::new(600., 150.);
        let c = f.magnify(FIT, 4., p);
        assert_eq!(c.offset, Point::new(-600., 450.));
        assert_eq!(f.magnify(c, 0.001, p), FIT);
        assert_eq!(f.magnify(c, 100., p).zoom, MAX);
        assert_eq!(
            f.limited(Camera {
                zoom: 2.,
                offset: Point::new(3000., -4000.)
            })
            .offset,
            Point::new(400., -300.)
        );
    }
}
