pub fn run() {
    #[cfg(all(target_vendor = "apple", debug_assertions))]
    if std::env::var_os("DAY_PHOTOS_PROBE").is_some() {
        day::task(async {
            use day_part_photo_library::{Authorization, Library};
            let access = Authorization::current();
            if access == Authorization::Undetermined {
                // Only the opt-in debug probe may prompt outside Device.
                Authorization::request().await;
            }
            let _ = day::spawn_blocking(|| {
            use std::time::Instant;
            let start = Instant::now();
            let lib = match Library::open_blocking() {
                Ok(lib) => lib,
                Err(error) => {
                    eprintln!("PhotoKit probe: access unavailable ({error:?}, {:?})", Authorization::current());
                    return;
                }
            };
            eprintln!(
                "PhotoKit probe: {} images, fetch {} ms",
                lib.len(),
                start.elapsed().as_millis()
            );
            let n = lib.len().min(256);
            let mut results = Vec::new();
            let mut total = 0usize;
            for i in 0..n {
                let t = Instant::now();
                if let Ok(bytes) = lib.assets()[i * lib.len() / n].preview_blocking(256) {
                    total += bytes.len();
                    results.push(t.elapsed().as_millis());
                }
            }
            results.sort_unstable();
            eprintln!(
                "PhotoKit probe: {}/{} local previews, {} bytes, median {:?} ms, p95 {:?} ms, elapsed {} ms",
                results.len(),
                n,
                total,
                results.get(results.len() / 2),
                results.get(results.len() * 95 / 100),
                start.elapsed().as_millis()
            );
            }).await;
        });
    }
}

/// Opt-in debug run against the installed art catalog. Never opens Device or
/// Library. Timings include UI scheduling, not completion of image decoding.
#[cfg(debug_assertions)]
pub(super) fn collection(scene: super::Scene) {
    use std::time::Instant;
    if std::env::var_os("DAY_PHOTOS_COLLECTION_PROBE").is_none() {
        return;
    }
    day::task(async move {
        for _ in 0..300 {
            day::sleep(100).await;
            if scene.source.get_untracked() == super::Source::Art
                && !scene.visible.get_untracked().visible.is_empty()
            {
                break;
            }
        }
        let n = scene.photos.with_untracked(|items| items.len());
        if n == 0 || scene.source.get_untracked() != super::Source::Art {
            eprintln!("Collection probe failed to load Art");
            return;
        }
        #[cfg(all(target_os = "macos", feature = "appkit"))]
        if std::env::var_os("DAY_PHOTOS_ZOOM_PROBE").is_some() {
            zoom(scene, n).await;
            return;
        }
        let mut peak = 0;
        let mut timings = Vec::new();
        for i in (0..32)
            .map(|step| (step * 7919) % n)
            .chain([n / 2, n - 1, 0])
        {
            if scene.source.get_untracked() != super::Source::Art
                || scene.photos.with_untracked(|items| items.len()) != n
            {
                return;
            }
            let start = Instant::now();
            scene.reveal(i);
            for _ in 0..200 {
                day::sleep(10).await;
                if scene.visible.with_untracked(|v| v.visible.contains(&i)) {
                    break;
                }
            }
            let elapsed = start.elapsed().as_millis();
            day::sleep(120).await;
            let view = scene.visible.get_untracked();
            if !view.visible.contains(&i)
                || !view.visible.iter().all(|idx| view.realized.contains(idx))
            {
                eprintln!("Collection probe missed {i}, viewport {view:?}");
                return;
            }
            peak = peak.max(view.realized.len());
            timings.push(elapsed);
            if i == n - 1 {
                eprintln!(
                    "Collection probe last item {i}, visible {}, live {}",
                    view.visible.len(),
                    view.realized.len()
                );
                day::sleep(3500).await;
            }
        }
        timings.sort_unstable();
        eprintln!(
            "Collection probe complete: {n} items, {} seeks, peak {peak} cells, median {} ms, max {} ms",
            timings.len(),
            timings[timings.len() / 2],
            timings[timings.len() - 1]
        );
    });
}

#[cfg(all(debug_assertions, target_os = "macos", feature = "appkit"))]
async fn zoom(scene: super::Scene, count: usize) {
    use std::{cell::RefCell, rc::Rc, time::Instant};
    unsafe extern "C" {
        fn day_photos_visible_cells() -> i32;
    }
    for at in [0, count / 2, count - 1] {
        scene.reveal(at);
        day::sleep(900).await;
        let samples = Rc::new(RefCell::new(Vec::new()));
        let capture = samples.clone();
        let clock = day::frame::FrameClock::current();
        let _ticks = clock.subscribe(move |_| {
            // SAFETY: read-only AppKit inspection on the UI thread.
            let cells = unsafe { day_photos_visible_cells() };
            capture.borrow_mut().push((Instant::now(), cells));
            std::ops::ControlFlow::Continue(())
        });
        for step in [1, -1, -1, 1, 1, -1] {
            day::sleep(150).await;
            samples.borrow_mut().clear();
            samples.borrow_mut().push((Instant::now(), i32::MAX));
            scene.zoom_tiles(step);
            day::sleep(360).await;
            let v = samples.borrow();
            let gaps = v
                .windows(2)
                .map(|w| (w[1].0 - w[0].0).as_millis())
                .collect::<Vec<_>>();
            eprintln!(
                "Zoom probe at {at} step {step} min cells {:?} empty {} gaps {gaps:?}",
                v.iter().map(|s| s.1).min(),
                v.iter().filter(|s| s.1 == 0).count()
            );
        }
    }
    eprintln!("Zoom probe complete");
}
