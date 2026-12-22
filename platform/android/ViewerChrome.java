package dev.daybrite.photos;

import android.app.Activity;
import android.view.View;
import android.view.ViewGroup;
import com.google.android.material.appbar.AppBarLayout;
import dev.daybrite.day.bridge.DayRuntime;
import dev.daybrite.day.bridge.DayCanvasView;
import java.lang.ref.WeakReference;

// Collapse the app bar itself. Material then lays out the same page all
// the way to the window edge, including the old toolbar hit-test area.
public final class ViewerChrome {
    private static WeakReference<AppBarLayout> hiddenBar = new WeakReference<>(null);

    private static <T extends View> T find(View view, Class<T> type) {
        if (view.getVisibility() != View.VISIBLE) return null;
        if (type.isInstance(view)) return type.cast(view);
        if (view instanceof ViewGroup) {
            ViewGroup group = (ViewGroup)view;
            for (int i = 0; i < group.getChildCount(); ++i) {
                T bar = find(group.getChildAt(i), type);
                if (bar != null) return bar;
            }
        }
        return null;
    }

    private static WeakReference<DayCanvasView> canvas = new WeakReference<>(null);
    private static final int[] location = new int[2];

    public static double canvasTop() {
        DayCanvasView view = canvas.get();
        if (view == null || !view.isShown()) {
            if (!(DayRuntime.ctx instanceof Activity)) return 0;
            Activity activity = (Activity)DayRuntime.ctx;
            view = find(activity.getWindow().getDecorView(), DayCanvasView.class);
            if (view == null) return 0;
            canvas = new WeakReference<>(view);
        }
        view.getLocationInWindow(location);
        return location[1] / (double)view.getResources().getDisplayMetrics().density;
    }

    public static int setHidden(int hidden) {
        if (hidden != 0 && DayRuntime.ctx instanceof Activity) {
            Activity activity = (Activity)DayRuntime.ctx;
            AppBarLayout bar = find(activity.getWindow().getDecorView(), AppBarLayout.class);
            if (bar != null) {
                hiddenBar = new WeakReference<>(bar);
                bar.setVisibility(View.GONE);
            }
        } else {
            AppBarLayout bar = hiddenBar.get();
            if (bar != null) bar.setVisibility(View.VISIBLE);
            hiddenBar.clear();
        }
        return 0;
    }
}
