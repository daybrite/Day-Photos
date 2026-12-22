# Day Photos prototype validation

21 December 2026 · Development builds

## Collection reflow and image requests

The [debug probe](src/probe.rs) exercises the installed Art catalog. Build
macOS AppKit and launch a separate debug instance with
`DAY_PHOTOS_COLLECTION_PROBE=1` and `DAY_PHOTOS_ZOOM_PROBE=1`. It seeks to
indices 0, 12,500 and 24,999. At each position it exercises six size changes,
including reversing direction. The probe samples Day frame callbacks and
counts visible document subviews intersecting AppKit's clip rectangle. It
does not capture pixels. The first interval measures command to callback.
Later intervals describe callback spacing, independent of how many frames
the display server presents.

The original middle run had three confirmed empty viewport samples and gaps
up to 199 ms. Two other transitions had no window available to the original
counter. Reflow used to move cells first and adjust the scroll position in a
later task. Rasterizing every intermediate thumbnail size also occupied the
main thread. Day now applies the extent, offset and final frames together,
retains a bounded set of nearby cells and animates their layers on AppKit.
The normal square thumbnail uses a single bitmap draw. The selected tile
draws its own outline.

| AppKit run | Size changes | Empty viewport samples | Median tick interval | Longest tick interval | Longest time to first tick |
| --- | ---: | ---: | ---: | ---: | ---: |
| Simplified thumbnail drawing | 18 | 0 | 8 ms | 14 ms | 38 ms |
| After targeted cache invalidation | 18 | 0 | 16 ms | 25 ms | 46 ms |
| Repeat on the same final executable | 18 | 0 | 8 ms | 15 ms | 30 ms |

The second run had two intervals above 17 ms out of 382. Timings use whole
milliseconds and depend on refresh cadence and host load. These measurements
cannot guarantee a frame deadline on other hardware or prove that every
newly visible bitmap finished decoding. The AppKit walkthroughs also checked
selection, toolbar zoom, keyboard movement, grouping, viewer navigation,
swipes, double tap, immersive mode, editing and metadata.

The physical iPad Mini completed all 35 seeks across the 25,000 works with a
peak of 60 realized cells. The median time to reach the requested viewport
was 23 ms and the maximum was 90 ms. At the last item the grid reported
30 visible and 45 realized cells. The 42-step collection walkthrough passed
on the physical Galaxy Fold and iPad simulator.

The no-screenshot Device walkthrough passed all 11 applicable steps on the
iPad simulator and Android API 36 test emulator. The opt-in Mac PhotoKit
probe returned 256 of 256 sampled local previews, median 7 ms and p95 11 ms.
No native assets were changed to force a change notification. Synthetic
tests cover snapshot isolation, inserted, updated and removed IDs, cache
eviction, priority, shared requests and cancellation. The separate
24-megapixel synthetic decode and transform test passed.

## Grouped galleries and editing

The [grouping walkthrough](dayscript/collections.yaml) uses the public Art
catalog. It exercises toolbar zoom, grouping, search within the grouped grid,
opening and returning, and removal of headings. The final print sits 4,909
works below its heading. Checking that heading at the last work exercises
pinning well beyond the reuse margin. The AppKit run passed 46 applicable
steps. GTK and Qt on macOS passed 44 each. The iPad simulator and the
physical Galaxy Fold each passed 42. Visual review caught a GTK stacking
problem even though its heading was present in the accessibility tree. The
repeat screenshots show the heading above the tiles on all five hosts.
Windows rendering still needs a native check.

On AppKit, sending ⌘+ and ⌘− to the gallery changed seven columns to five
and back to seven in a 960-point window. The selected image retained its
border. A separate test Library used two generated landscape screenshots.
A native mouse drag exchanged their positions and moved the highlight.
A query from a new SQLite connection confirmed the change after exit.
The storage test also covers a filtered move and rollback of an invalid move.
No user photos were reordered.

The iPad mini 4 repeated the 35-seek debug probe twice with the new controls.
The last run reported 119 ms median and 395 ms maximum for viewport updates,
with a peak of 60 live cells. That probe uses the ungrouped Art catalog.
The AppKit viewer screenshot shows the artwork caption and credit below the
back row after correcting the inspector's title-bar inset.

## Day collection and image browser

These results use the sibling Day checkout and the installed 25,000-work
Art catalog. The app's release lock still points to published crates.
The new APIs require the development checkout until Day publishes them.

| Host | Walkthroughs on the collection build |
| --- | --- |
| macOS AppKit | Art 61/61, keys 47/47, double-tap 32/32, swipe 38/38, generated landscapes 21/21 applicable steps |
| macOS GTK | Art 61/61 and generated landscapes 21/21 applicable steps |
| macOS Qt | Art 61/61 and generated landscapes 21/21 applicable steps |
| Web DOM, Chromium | Generated landscapes 21/21 applicable steps with the Playwright driver |
| Galaxy Fold, Android Material | Art 61/61, double-tap 32/32, swipe 38/38 |
| iPad simulator, UIKit | Art 61/61, double-tap 32/32, swipe 38/38 |
| iPad mini 4, UIKit | Two 35-seek probes, including the last work and return to the first. Final-screen artwork confirmed in a device screenshot. |

The [debug probe](src/probe.rs) runs only with `DAY_PHOTOS_COLLECTION_PROBE=1`.
It waits for Art, requests 32 deterministic positions followed by the middle,
last and first items, and checks the viewport after each seek. Both Mini runs
reported a peak of 60 realized cells. At the bottom there were 30 visible
and 45 realized. The first run had a median of 185 ms and maximum of 433 ms.
The repeat had a median of 120 ms and maximum of 522 ms. Times include task
scheduling and polling in a debug build. They measure the viewport report,
which can precede native presentation and completion of thumbnail decoding.

On the unfolded Galaxy Fold, ten 410 ms upward swipes of 1,045 pixels
with 150 ms pauses produced 951 frames in Android's app-specific
`dumpsys gfxinfo` counters. Android classified 19 frames as janky (2.00%).
The median frame time was 7 ms, the 90th percentile 13 ms and the 95th
percentile 16 ms. The settled grid showed loaded artwork. This short run
does not establish sustained performance or a frame budget on the Mini.

The previous results below describe earlier builds unless repeated above.

## Double-tap zoom

### Galaxy Fold touch regression

Android's gesture detector reports a double tap on the second press. The same press starts a Day drag with zero translation. The viewer now waits for 8 points of motion during a zoom before handing control to the drag. A unit test covers stationary taps, slight finger movement and an intentional drag in both zoom directions.

On the unfolded Galaxy Fold, Android touch input sent two taps roughly 150 ms apart over The Great Wave. Direct display captures showed Fill at 1.2× with the controls visible and 1.0× after another double-tap. A single tap entered immersive mode. The next pair of double-taps filled the screen and restored the complete image. The scripted double-tap action alone skips Android's event ordering, so the walkthrough also follows a double tap with a one-point drag and checks that the zoom finishes.

### Initial cross-platform verification

The 26-step [double-tap walkthrough](dayscript/double-tap.yaml) passed on AppKit, the physical Galaxy Fold and the iPad simulator with Fill selected. In immersive mode, the Great Wave screenshot showed picture detail at all four edges after Fill. Double-tapping again restored the margins on two sides and the complete image. The walkthrough also exercises Fit during zoom. The settings, 61-step Art and 21-step sample editor checks passed on all three. On the iPad simulator, choosing Zoom 5× produced a 5× view. The choice persisted through relaunch and was then set back to Fill. The physical iPad Mini received the signed update and a launch check.

Twenty-one workspace tests passed with two opt-in checks skipped. The tests cover minimum cropping on tall, wide and near-matching views, intermediate zoom steps, the tap anchor and exact endpoints. Formatting, Clippy and locked Cargo metadata passed. Day lint allowed the two existing store privacy URL findings.

## Release motion, photo-only mode and settings

The [photo-only flow](dayscript/immersive.yaml) passed 34 steps on AppKit, the iPad simulator and the physical Galaxy Fold. It opens the inspector, hides the interface, swipes from Hokusai to Van Gogh, zooms and restores the inspector at 2×. On the Fold, a separate Android touch test tapped into the black viewer and released a partial left swipe. A screenshot taken after release showed both paintings. Later frames showed only Van Gogh, and tapping again restored the correct caption. The iPad Mini received the signed build and a launch check. iOS interaction checks used the simulator.

The canvas stays mounted when the toolbar, caption, zoom label and inspector leave the layout. The original image rectangle is measured in window coordinates before the tap. The canvas draws the same bitmap as it expands, then uses the entire viewport for cropping, panning and swipe previews. The [trackpad flow](dayscript/trackpad.yaml) sends Day pan events, checks short and diagonal movements, advances and returns between artworks, and pans while zoomed. These are injected gesture sequences, not physical trackpad input.

The 27-step pan test passed on AppKit, the physical Fold and the iPad simulator. The Fold retried once after a screenshot timeout. At 2× on The Starry Night and 4× on The Great Wave, captures contained image detail along all four outermost pixel rows and columns before and after panning on all three toolkits. Native Mac window and Fold screen captures additionally confirmed that the title and system bars were absent.

The native bar adapters cover AppKit, UIKit and Material. Other backends have the shared canvas behavior and may retain host controls.

The [settings flow](dayscript/settings.yaml) found all four preferences on each toolkit. On the iPad simulator a separate test changed the theme to Dark, turned captions off, selected 8× zoom and confirmed the viewer respected those choices. After relaunch it verified the stored values and restored System, captions on and 4×. The [swipe checks](dayscript/swipe.yaml) passed 38 steps on the three toolkits. The 60-step Art checks passed on the Fold and simulator. The [full-screen keyboard flow](dayscript/immersive-keys.yaml) verified that the Mac viewer still receives arrow keys after Escape restores the toolbar. A separate Mac fixture crossed the boundary between items 24 and 25 in both directions.

Nineteen workspace tests passed with two opt-in checks skipped. Motion tests cover constant velocity in both directions, the 2.5-widths-per-second floor across phone and tablet sizes, dropped frames, stationary releases, short drags, screen-space continuity and full-viewport clipping. Strict Day lint passes when allowing the existing missing store privacy URLs for English and French.

## Live swipe previews

The [swipe walkthrough](dayscript/swipe.yaml) now includes a short drag that must leave the original photo selected. All 36 steps passed on AppKit, the iPad simulator and the physical Galaxy Fold. A separate Fold check used two slow Android input swipes over the public gallery. Mid-gesture captures showed the outgoing photo and the incoming preview simultaneously in both directions. The original title remained in place until release. After release, the viewer showed the expected work each time. The iPad Mini received the new signed build and a launch check. Its gesture tests ran on the simulator.

An isolated 25-image Mac catalog passed the 21-step page-boundary check. The 60-step Art check passed on the Fold and iPad simulator, and the 47-step Mac keyboard check passed. Unit coverage includes source clipping on both sides, portrait preview placement, the final fit rectangle and aspect-preserving Apple image downsampling. Fourteen workspace tests passed with two opt-in tests skipped. The two existing store privacy URL findings remain.

## Afterglow and the photo inspector

The layered Afterglow icon reproduced proposal 02 byte for byte when rendered with the same SVG renderer at 512 px. Day verified all 42 generated host files. The compiled Mac and iPad icons and Android adaptive foreground were inspected. The Mac, iPad Mini and Fold launched with their verified 25,000-work manifests intact.

The [swipe walkthrough](dayscript/swipe.yaml) passed all 33 steps on AppKit, the physical Galaxy Fold and the iPad simulator. It exercises left and right swipes, the first result, vertical movement, pinch and pan, zoom preservation after closing the inspector and return to the grid. Captures showed the inspector changing from Hokusai to Van Gogh with the painting still visible. An additional AppKit run used an isolated catalog of 25 synthetic images. Swiping from 25 to 24 and back changed both the image and the file information. The physical iPad Mini received the signed build and a launch check. The scripted gestures ran on the simulator.

The metadata walkthrough passed on all three tested backends. The Art walkthrough passed on the Fold and iPad simulator. Mac keyboard and sample walkthroughs passed. Format, Clippy, locked metadata and 12 workspace tests passed with two opt-in tests skipped. The two existing store privacy URL findings remain.

## World art collection and viewer

The Mac, Galaxy Fold and iPad Mini 4 received the [25,000-work catalog](museum/README.md). All three apps launched. Each installation retained the earlier 10,050 records and images. The [coverage report](museum/COVERAGE.md) compares artist credits and explains selection limits. The 48 before-and-after rows were checked against the two indexes.

| Target | Installed data checks | UI checks |
| --- | --- | --- |
| Mac, AppKit | 50,000 media hashes and exact desktop manifest | Art 60/60, metadata 33/33 and keyboard 47/47. Separate import and save runs passed 40/40 and 26/26. |
| Galaxy Fold, Android Material | 50,000 media hashes and exact desktop manifest, rechecked manifest after updating APK | Art 60/60 and metadata 33/33. Captures used in-process rendering when Android screen capture failed. |
| iPad Mini 4, UIKit | 50,000 file sizes and exact compact manifest. Read back and verified full JPEG hashes for all 72 Bosch and Pieter Bruegel the Elder search results. | Signed app launched on the device after activation. Physical touch behavior and peak memory remain unmeasured. |
| iPad simulator, UIKit | Desktop gallery | Art 60/60 and metadata 33/33. |

The desktop manifest SHA-256 is `a67923a24a28e50703a62eefc9527bb3148c0077550f301689bce65dba031146`. The compact manifest SHA-256 is `02a90800a72c04ed6f604f7e493d9f49e25d89f8f813287e488d0ffa3636d9c4`. Both catalogs have identical credits, order, source links and original download dimensions. The Mini uses smaller display copies of 13,256 additions and had about 2.83 GB free after installation. Cleanup removed 51 unused staging images and their previews from each installation after checking the files against both catalogs.

The [Art walkthrough](dayscript/art.yaml) verifies the count, absence of pagination, access to work 25,000, return to the last row, search, pinch, drag, 32× zoom, fit, double-tap and reset on the next work. The [information walkthrough](dayscript/metadata.yaml) follows Hokusai’s artist field, checks the 30 Bosch, 126 Brueghel and 42 Pieter Bruegel the Elder matches, and opens *The Garden of Earthly Delights* and *Netherlandish Proverbs*. The [keyboard walkthrough](dayscript/keys.yaml) exercises grid selection, keyboard navigation and transfer of focus from toolbar search.

The [index](museum/catalog.csv) includes 20,091 paintings and 4,909 woodblock prints. All source hashes, display hashes, record codes and image URLs are unique. Full-size display JPEGs and their compact variants decoded locally with the expected dimensions. Every thumbnail decoded at 360 × 360 and matched across editions. Running `python3 tools/museum.py` verified local hashes and reproduced the desktop manifest byte for byte. A full network restoration has not been tested.

Formatting, locked Cargo metadata and Clippy passed. Eleven workspace tests passed with two opt-in tests skipped. Seven Python gallery tests passed. Strict Day lint passed with the existing missing store privacy URL finding allowed. Normal lint reports one missing URL each for English and French.

## Earlier prototype results before the viewer

The walkthrough chooses the generated landscapes, opens a picture, selects square crop, monochrome and half size, waits for a successful preview, checks the resulting 450 × 450 dimensions and resets the controls. Its screenshots contain only generated content. The device walkthrough captures no screenshots. It taps Device, verifies the selected heading and waits for a decoded image to produce dimensions.

| Day target | Test environment | Result |
| --- | --- | --- |
| macos-appkit | Host Mac | 19/19 demo steps. Three authorized PhotoKit benchmark runs plus 135/135 paging steps and 91/91 editor steps, all read-only. |
| macos-gtk | Host Mac | 19/19 demo steps. Also passed 25/25 scripted file-dialog steps including rotation, JPEG export, import and reopening at 900 × 1,200. |
| macos-qt | Host Mac | 19/19 demo steps. |
| ios-uikit | iPhone 17 simulator | 19/19 demo, 9/9 PhotoKit device and 20/20 save-and-reopen steps. Verified side-by-side controls in landscape orientation. |
| android-material | Physical Galaxy Fold | 19/19 demo steps. Left real-device media permissions to the owner. |
| android-material | Android API 36 emulator | 9/9 MediaStore device steps and 20/20 save-and-reopen steps. |
| linux-gtk | ARM Linux VM, Xvfb | 19/19 demo steps. |
| linux-qt | ARM Linux VM, Xvfb | 19/19 demo steps. |
| windows-winui | Windows 11 ARM VM, interactive session | 19/19 demo steps. |
| windows-xaml | Windows 11 ARM VM, legacy XAML Islands | 19/19 demo steps. Optional deprecated target, excluded from the default ten. |
| harmony-arkui | OpenHarmony 6.1 API 23, x86-64 emulator | 19/19 demo steps. The editor rendered the expected picture. The software emulator took 46 s for the initial run and its first gallery capture preceded painting. One later screenshot checkpoint timed out. A separate emulator capture verified the populated three-column gallery. The retry passed 20/20 steps with both screenshots. The demo now includes the extra pause on ArkUI. |
| web-dom | Chromium with the Day Playwright driver | 19/19 demo steps. Storage lasts for one tab. No WebDAV sync in this build. |

The physical iPad was unavailable. A dedicated iPad Pro simulator supplied the additional PhotoKit workload below. PhotoKit enumeration and preview were verified on the Mac and Apple simulators. MediaStore was verified on the Android emulator. Limited-library authorization, revocation, original-file import from native libraries and cloud-only assets still need device tests. Windows, Linux, Harmony and the web use the file import path without a platform photo-library index.

The host used Day CLI 0.8.5 and published Day crates 0.8.7. Linux and Windows used native Cargo builds with the toolkit feature enabled, then the guest Day CLI 0.8.6 development build drove those binaries. These are runtime checks, with no store packaging, production signing or release verification. All 19-step runs used the revised layout and output assertion. The final callback guard was subsequently checked on AppKit, GTK, iOS, Android, Windows and Harmony. The macOS GTK file test used an isolated data directory and scripted responses, so native destination-picker UX remains unverified.

## Scale and integrity

### Mac PhotoKit results

After the owner granted access, the same AppKit debug build enumerated over 36,000 non-hidden image assets. The exact personal library count stays out of this report. Each process took a fresh snapshot sorted by creation date and requested 256 evenly spaced previews at a 256-pixel target size, one at a time. Each pass sampled the same positions. PhotoKit network requests were disabled. Timings include JPEG conversion. System caches were left intact, so the first run does not establish cold-start performance.

| Run | Fetch | Successful previews | Median | p95 | Total including fetch |
| --- | ---: | ---: | ---: | ---: | ---: |
| First | 262 ms | 256/256 | 9 ms | 11 ms | 2.416 s |
| Repeat 1 | 211 ms | 256/256 | 7 ms | 9 ms | 1.978 s |
| Repeat 2 | 174 ms | 256/256 | 8 ms | 10 ms | 2.077 s |

A separate AppKit instance with an isolated app data directory advanced 20 pages and returned 20 pages, with 120 ms pauses. It opened the first photo, waited for the decoded editor preview, then returned to the generated samples. All 135 checks and actions passed in 12.827 s. Day sampled the app’s physical memory footprint 52 times at 250 ms intervals. It peaked at 80.50 MB and ended at 67.01 MB.

The median time from a page tap to finding the first tile in the new page was 29 ms. The maximum was 66 ms. A tile can exist before its image paints. Opening the photo and waiting for the editor dimensions took 945 ms in this one trial. A follow-up run opened the first image on each of 12 successive pages after a 500 ms pause per page. All 12 editor previews decoded. Time from tap to the editor reporting dimensions ranged from 348 to 1,069 ms with a median of 866 ms. Day measured a peak physical footprint of 102.07 MB in this run. These debug-build results include navigation and preview processing. They cannot isolate the source of the delay.

The tests did not verify every thumbnail visually, measure frame rate or establish sustained memory behavior. They took no screenshots, saved no copies and ran no sync. See [the benchmark instructions](README.md#read-only-photokit-benchmark).

### Other checks

- **PhotoKit simulator** — A dedicated iPad Pro simulator had 256 generated JPEGs at 320 × 240 and six simulator images. Fetch returned 262 assets in 806 ms. All 256 sampled requests for local 256-pixel previews succeeded. They produced 1,942,588 JPEG bytes in aggregate. Median request time was 13 ms and p95 was 47 ms. End-to-end time was 5.835 s including the fetch. These sequential measurements include conversion to JPEG. This is a small, synthetic workload with no iCloud delays. It does not establish scrolling frame rate or full-resolution performance.
- **Catalog** — 102 page queries across 100,000 synthetic SQLite records took 0.50–0.75 s per complete run. The test verifies order, page bounds and the final single-item page. Each query opens a database and counts rows. The test excludes image storage, decoding and rendering.
- **Large still image** — A generated 6,000 × 4,000 JPEG with simple color bands decoded in 334 ms. Decode, 1,280-pixel preview, centered square crop, quarter-size monochrome render, JPEG output and verification at 1,000 × 1,000 took 4.60 s in a debug build. This excludes source generation, disk I/O and UI. A detailed real-world image may take longer. Repeat with `cargo test --locked large_still -- --ignored --nocapture`.
- **Exchange** — Two temporary catalogs each started with a different JPEG. Four alternating sync passes against a memory store and again against a localhost WebDAV server resulted in exactly two byte-identical originals on each host. The test also inserted one duplicate. No personal material or external WebDAV account was used. HTTPS, authentication and real server compatibility remain unverified.
- **Checks** — Formatting, locked Cargo metadata, Clippy with warnings denied and four tests passed. Two opt-in tests, the simulator fixture generator and the large still render, also passed when invoked separately. Day lint reports missing English and French store privacy URLs. Supply the published policy before distribution.

## Next steps in priority order

1. **Measure time to a visible image.** Instrument request queueing, native fetch, decode and first paint separately. Repeat the 12-image editor workload in an optimized build and check whether the serialized thumbnail queue delays a selected photo. Test cancellation, stale results and sustained memory use during repeated navigation. Repeat with limited access on physical iPad and Android devices. Keep cloud downloads opt-in.
2. **Make browsing continuous.** Replace the 24-item page controls with a viewport-driven, recycling grid. Add cancellation, visible-first scheduling, prefetch, bounded decoded image caches and stable selection. Day could expose viewport ranges and reusable image handles. The app should own cache budgets. Replace deep SQLite offsets with keyset queries and the Android full ID array with paged queries.
3. **Complete native import.** Keep rendered copies separate from exact originals. Add streamed, explicitly requested native resource imports, permission-change handling and recovery for interrupted imports. Test high-resolution HEIC, JPEG, HDR, orientation, color profiles, RAW companions and live-photo pairs. Use system image decoders or tiled readers for huge originals. Investigate Harmony PhotoAccessHelper before promising parity there.
4. **Add library management.** Persist edit recipes and relationships to originals, favorites, albums and reversible removal. Define retention, restore and sync behavior before enabling any deletion. Add persistent browser storage if the web app is intended for daily use.
5. **Harden sync before real collections.** Add a per-library remote binding, byte estimates, explicit transfer selection, quotas, cancellation, server-level failure reporting and interruption tests. The current sync enumerates both full indexes, assumes a trusted server and skips existing files by presence. Add an integrity audit, verified recovery and incremental exchange. Test concurrent edits and deletion semantics on disposable WebDAV collections.
6. **Prepare for distribution.** Review accessibility and localization at large text sizes, handle very short windows, publish a privacy policy, verify store permission requirements and repeat clean builds using the CLI matching the locked Day version.

**Assessment** — Continue as a Day reference app and a test case for image-heavy interfaces. The common gallery and editor worked across the current targets. Local thumbnail requests were fast on the tested Mac. The remaining questions for a production library are time to first paint, lossless ingestion, bounded memory and recoverability. Keep a separate, proven backup until those are demonstrated.
