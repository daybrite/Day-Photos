// Keep the native navigation stack and the original photo view in place.
// All entry points run on the UI thread.
#import <TargetConditionals.h>
#if TARGET_OS_OSX
#import <AppKit/AppKit.h>

// The AppKit stack renders its own Back row below the unified title bar.
static NSView *backRow(NSView *root) {
    if (root.hidden) return nil;
    if ([root isKindOfClass:NSButton.class] &&
        [(NSButton *)root action] == NSSelectorFromString(@"navBack:")) return root.superview;
    for (NSView *child in root.subviews) {
        NSView *row = backRow(child);
        if (row) return row;
    }
    return nil;
}

static NSWindow *photoWindow(void) {
    if (NSApp.mainWindow) return NSApp.mainWindow;
    for (NSWindow *candidate in NSApp.windows) {
        if (candidate.visible && candidate.canBecomeMainWindow) return candidate;
    }
    return nil;
}

void day_photos_chrome(int hidden) {
    static __weak NSWindow *owner;
    static __weak NSView *row, *page;
    static CGFloat headerHeight;
    static NSColor *background;
    static NSWindowTitleVisibility title;
    static BOOL transparent, fullSize, toolbar, buttons[3];
    if (hidden) {
        NSWindow *w = photoWindow();
        if (!w) for (NSWindow *candidate in NSApp.windows) {
            if (candidate.visible && candidate.canBecomeMainWindow) { w = candidate; break; }
        }
        if (!w) return;
        owner = w;
        row = backRow(w.contentView);
        for (NSView *sibling in row.superview.subviews) {
            if (sibling != row && !sibling.hidden && [sibling isKindOfClass:NSClassFromString(@"DayNavPage")]) {
                page = sibling;
                headerHeight = page.frame.origin.y;
                break;
            }
        }
        background = w.backgroundColor;
        title = w.titleVisibility;
        transparent = w.titlebarAppearsTransparent;
        fullSize = (w.styleMask & NSWindowStyleMaskFullSizeContentView) != 0;
        toolbar = w.toolbar.visible;
        for (NSInteger i=0; i<3; ++i) {
            NSButton *button = [w standardWindowButton:i];
            buttons[i] = button.hidden;
            button.hidden = YES;
        }
        w.toolbar.visible = NO;
        w.styleMask |= NSWindowStyleMaskFullSizeContentView;
        w.titleVisibility = NSWindowTitleHidden;
        w.titlebarAppearsTransparent = YES;
        w.backgroundColor = NSColor.blackColor;
        row.hidden = YES;
        if (page) page.frame = page.superview.bounds;
        return;
    }
    NSWindow *w = owner;
    if (!w) return;
    if (page) {
        NSRect frame = page.superview.bounds;
        frame.origin.y += headerHeight;
        frame.size.height -= headerHeight;
        page.frame = frame;
    }
    row.hidden = NO;
    page = nil;
    if (!fullSize) w.styleMask &= ~NSWindowStyleMaskFullSizeContentView;
    w.titlebarAppearsTransparent = transparent;
    w.titleVisibility = title;
    w.backgroundColor = background;
    w.toolbar.visible = toolbar;
    for (NSInteger i=0; i<3; ++i) [w standardWindowButton:i].hidden = buttons[i];
    owner = nil;
    row = nil;
    background = nil;
}
#else
#import <UIKit/UIKit.h>

static UIWindow *photoWindow(void) {
    for (UIScene *scene in UIApplication.sharedApplication.connectedScenes) {
        if (![scene isKindOfClass:UIWindowScene.class]) continue;
        for (UIWindow *w in ((UIWindowScene *)scene).windows) {
            if (w.isKeyWindow) return w;
        }
    }
    return nil;
}

static UINavigationController *navigation(UIViewController *root) {
    if ([root isKindOfClass:UINavigationController.class]) return (UINavigationController *)root;
    for (UIViewController *child in root.childViewControllers) {
        UINavigationController *nav = navigation(child);
        if (nav && nav.viewIfLoaded.window) return nav;
    }
    return nil;
}

void day_photos_chrome(int hidden) {
    static __weak UINavigationController *owner;
    static BOOL wasHidden;
    if (hidden) {
        UINavigationController *nav = navigation(photoWindow().rootViewController);
        if (!nav) return;
        owner = nav;
        wasHidden = nav.navigationBarHidden;
        [nav setNavigationBarHidden:YES animated:NO];
    } else {
        [owner setNavigationBarHidden:wasHidden animated:NO];
        owner = nil;
    }
}

// Day normally stops a canvas at the home indicator. Extend only the
// picture into those insets. Leave the interactive controls inside them.
void day_photos_edges(double *edges) {
    UIEdgeInsets safe = photoWindow().safeAreaInsets;
    edges[0] = safe.left;
    edges[1] = safe.bottom;
    edges[2] = safe.right;
}
#endif

// Measure the existing canvas in window coordinates during the relayout.
// Only its position is needed, never a snapshot or second image view.
#if TARGET_OS_OSX
typedef NSView PhotoView;
#else
typedef UIView PhotoView;
#endif
static PhotoView *findCanvas(PhotoView *view, Class type) {
    if (view.hidden) return nil;
    if ([view isKindOfClass:type]) return view;
    for (PhotoView *child in view.subviews) {
        PhotoView *found = findCanvas(child, type);
        if (found) return found;
    }
    return nil;
}

double day_photos_canvas_top(void) {
    static __weak PhotoView *canvas;
#if TARGET_OS_OSX
    if (!canvas.window) canvas = findCanvas(photoWindow().contentView, NSClassFromString(@"DayCanvas"));
    if (!canvas) return 0;
    return canvas.window.frame.size.height - NSMaxY([canvas convertRect:canvas.bounds toView:nil]);
#else
    if (!canvas.window) canvas = findCanvas(photoWindow(), NSClassFromString(@"DayCanvasView"));
    return CGRectGetMinY([canvas convertRect:canvas.bounds toView:nil]);
#endif
}

#if TARGET_OS_OSX
// Opt-in UI regression probe. Count physically intersecting cells without
// recording any pixels. A logical viewport can be full while the clip is empty.
static int dp_visible_cells(NSView *view) {
    if ([view isKindOfClass:NSScrollView.class]) {
        NSScrollView *scroll = (NSScrollView *)view;
        NSView *doc = scroll.documentView;
        if (doc.frame.size.height > 10000) {
            int count = 0;
            NSRect clip = scroll.documentVisibleRect;
            for (NSView *cell in doc.subviews)
                if (!cell.hidden && NSIntersectsRect(cell.frame, clip)) ++count;
            return count;
        }
    }
    for (NSView *child in view.subviews) {
        int found = dp_visible_cells(child);
        if (found >= 0) return found;
    }
    return -1;
}
int day_photos_visible_cells(void) {
    NSView *content = photoWindow().contentView;
    return content ? dp_visible_cells(content) : -1;
}
#endif
