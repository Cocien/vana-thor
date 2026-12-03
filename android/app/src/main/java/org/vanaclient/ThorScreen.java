package org.vanaclient;

import android.app.Activity;
import android.app.Presentation;
import android.content.Context;
import android.hardware.display.DisplayManager;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.util.Log;
import android.view.Display;
import android.view.MotionEvent;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.Window;
import android.view.WindowManager;
import java.util.HashSet;

/**
 * The AYN Thor's second display. Android reports it as another {@link Display}; a {@link Presentation} on that
 * display owns a {@link SurfaceView} whose surface is handed to Rust. Touch is consumed here and never delivered
 * to the game activity.
 */
public final class ThorScreen {
    private static final String TAG = "VanaThor";

    private static Activity activity;
    /** Off until Rust has read `Config::second_screen` and called `setSecondScreen`. */
    private static boolean enabled = false;
    private static boolean loggedNone;
    private static boolean logged;
    private static DisplayManager displays;
    private static DisplayManager.DisplayListener listener;
    private static Screen presentation;
    private static int shownId = -1;

    private ThorScreen() {}

    static void onActivityCreated(Activity a) {
        activity = a;
        logDisplays(a);
        listen(a);
        apply();
    }

    static void onResume(Activity a) {
        activity = a;
        apply();
    }

    static void onActivityDestroyed() {
        dismiss();
        if (displays != null && listener != null) {
            displays.unregisterDisplayListener(listener);
        }
        listener = null;
        displays = null;
        activity = null;
    }

    /** Called from the game thread; the window is created on the UI thread. */
    public static void setEnabled(Activity a, boolean on) {
        a.runOnUiThread(() -> {
            activity = a;
            enabled = on;
            if (!logged) {
                logDisplays(a);
            }
            apply();
        });
    }

    private static void listen(Activity a) {
        if (listener != null) {
            return;
        }
        DisplayManager dm = manager(a);
        if (dm == null) {
            return;
        }
        displays = dm;
        listener = new DisplayManager.DisplayListener() {
            @Override
            public void onDisplayAdded(int displayId) {
                apply();
            }

            @Override
            public void onDisplayRemoved(int displayId) {
                if (displayId == shownId) {
                    dismiss();
                }
                apply();
            }

            @Override
            public void onDisplayChanged(int displayId) {
                if (displayId == shownId) {
                    Display d = find(displayId);
                    if (d == null || !d.isValid()) {
                        dismiss();
                        apply();
                    }
                }
            }
        };
        dm.registerDisplayListener(listener, new Handler(Looper.getMainLooper()));
    }

    private static void apply() {
        Activity a = activity;
        if (a == null || a.isFinishing()) {
            return;
        }
        if (!enabled) {
            dismiss();
            return;
        }
        Display pick = pick(a);
        if (pick == null) {
            if (!loggedNone) {
                Log.i(TAG, "no second display");
                loggedNone = true;
            }
            dismiss();
            return;
        }
        loggedNone = false;
        if (presentation != null && shownId == pick.getDisplayId() && pick.isValid()) {
            return;
        }
        dismiss();
        try {
            Screen screen = new Screen(a, pick);
            screen.show();
            presentation = screen;
            shownId = pick.getDisplayId();
            Log.i(TAG, "companion display id=" + shownId);
        } catch (RuntimeException e) {
            Log.e(TAG, "showing the companion", e);
            presentation = null;
            shownId = -1;
        }
    }

    private static void dismiss() {
        Screen screen = presentation;
        presentation = null;
        shownId = -1;
        if (screen == null) {
            return;
        }
        try {
            screen.dismiss();
        } catch (RuntimeException e) {
            Log.w(TAG, "dismissing the companion", e);
        }
    }

    /** Every display, once, so a Thor that is not flagged presentation is still visible in logcat. */
    private static void logDisplays(Activity a) {
        if (logged) {
            return;
        }
        logged = true;
        DisplayManager dm = manager(a);
        if (dm == null) {
            Log.w(TAG, "no DisplayManager");
            return;
        }
        HashSet<Integer> presentation = new HashSet<>();
        Display[] pres = dm.getDisplays(DisplayManager.DISPLAY_CATEGORY_PRESENTATION);
        if (pres != null) {
            for (Display d : pres) {
                presentation.add(d.getDisplayId());
            }
        }
        int mine = mine(a);
        Display[] all = dm.getDisplays();
        if (all == null) {
            Log.w(TAG, "DisplayManager returned no displays");
            return;
        }
        for (Display d : all) {
            int w = d.getMode().getPhysicalWidth();
            int h = d.getMode().getPhysicalHeight();
            Log.i(TAG, "display id=" + d.getDisplayId()
                    + " name=" + d.getName()
                    + " size=" + w + "x" + h
                    + " flags=0x" + Integer.toHexString(d.getFlags())
                    + " presentation=" + presentation.contains(d.getDisplayId())
                    + " own=" + (d.getDisplayId() == mine));
        }
    }

    /** A presentation display that is not the game's, else any other display. */
    private static Display pick(Activity a) {
        DisplayManager dm = manager(a);
        if (dm == null) {
            return null;
        }
        int mine = mine(a);
        Display[] pres = dm.getDisplays(DisplayManager.DISPLAY_CATEGORY_PRESENTATION);
        if (pres != null) {
            for (Display d : pres) {
                if (d.getDisplayId() != mine && d.isValid()) {
                    return d;
                }
            }
        }
        Display[] all = dm.getDisplays();
        if (all == null) {
            return null;
        }
        // Never the default (top) display: a Presentation there is refused. With the game itself on the bottom
        // display, there is no companion (ThorLaunch normally prevents that).
        for (Display d : all) {
            if (d.getDisplayId() != mine && d.getDisplayId() != Display.DEFAULT_DISPLAY && d.isValid()) {
                return d;
            }
        }
        return null;
    }

    private static Display find(int id) {
        if (displays == null) {
            return null;
        }
        for (Display d : displays.getDisplays()) {
            if (d.getDisplayId() == id) {
                return d;
            }
        }
        return null;
    }

    private static DisplayManager manager(Activity a) {
        Object s = a.getSystemService(Context.DISPLAY_SERVICE);
        return s instanceof DisplayManager ? (DisplayManager) s : null;
    }

    private static int mine(Activity a) {
        WindowManager wm = a.getWindowManager();
        if (wm == null || wm.getDefaultDisplay() == null) {
            return -1;
        }
        return wm.getDefaultDisplay().getDisplayId();
    }

    private static void dispatch(MotionEvent e) {
        int masked = e.getActionMasked();
        if (masked == MotionEvent.ACTION_MOVE) {
            for (int i = 0; i < e.getPointerCount(); i++) {
                nativeTouch(MotionEvent.ACTION_MOVE, e.getPointerId(i), e.getX(i), e.getY(i));
            }
            return;
        }
        int index = e.getActionIndex();
        nativeTouch(masked, e.getPointerId(index), e.getX(index), e.getY(index));
    }

    private static native void nativeSurfaceCreated(Surface surface, int width, int height, float density);

    private static native void nativeSurfaceResized(int width, int height);

    private static native void nativeSurfaceDestroyed();

    private static native void nativeTouch(int action, int pointerId, float x, float y);

    private static final class Screen extends Presentation implements SurfaceHolder.Callback {
        Screen(Context outer, Display display) {
            super(outer, display);
        }

        @Override
        protected void onCreate(Bundle savedInstanceState) {
            super.onCreate(savedInstanceState);
            Window w = getWindow();
            if (w != null) {
                // Keys stay with the game. Touch still arrives here, and is not forwarded to the activity.
                w.addFlags(WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE | WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
                // The bottom panel defaults to 120 Hz. The companion draws at 10-30 fps: ask for 60.
                WindowManager.LayoutParams lp = w.getAttributes();
                lp.preferredRefreshRate = 60f;
                w.setAttributes(lp);
            }
            SurfaceView sv = new SurfaceView(getContext());
            sv.getHolder().addCallback(this);
            sv.setOnTouchListener((v, event) -> {
                dispatch(event);
                return true;
            });
            setContentView(sv);
        }

        @Override
        public void surfaceCreated(SurfaceHolder holder) {
            android.graphics.Rect frame = holder.getSurfaceFrame();
            float density = getResources().getDisplayMetrics().density;
            if (density <= 0f) {
                density = 1f;
            }
            Surface surface = holder.getSurface();
            if (surface == null || !surface.isValid()) {
                return;
            }
            if (android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.R) {
                try {
                    // A hint for the panel: this surface never needs more than 30 fps.
                    surface.setFrameRate(30f, Surface.FRAME_RATE_COMPATIBILITY_DEFAULT);
                } catch (RuntimeException e) {
                    Log.w(TAG, "setFrameRate", e);
                }
            }
            nativeSurfaceCreated(surface, frame.width(), frame.height(), density);
        }

        @Override
        public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {
            nativeSurfaceResized(width, height);
        }

        @Override
        public void surfaceDestroyed(SurfaceHolder holder) {
            // Blocks until Rust has dropped the wgpu surface that was using this window.
            nativeSurfaceDestroyed();
        }
    }
}
