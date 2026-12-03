package org.vanaclient;

import android.app.Activity;
import android.app.Presentation;
import android.content.Context;
import android.hardware.display.DisplayManager;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.util.Log;
import android.graphics.Bitmap;
import android.net.Uri;
import android.view.Display;
import android.view.MotionEvent;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.View;
import android.view.Window;
import android.view.WindowManager;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.FrameLayout;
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
        Screen screen = presentation;
        if (screen != null) {
            screen.resumeWeb();
        }
    }

    static void onPause() {
        Screen screen = presentation;
        if (screen != null) {
            screen.pauseWeb();
        }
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

    /**
     * The wiki tab's page. Posted to the UI thread, like {@link #setEnabled}. The WebView exists only while that
     * tab is up, and it is paused whenever it is hidden or the activity pauses.
     */
    public static void setWiki(
            Activity a, boolean show, String url, boolean back, boolean forward, boolean home, int x, int y, int w, int h) {
        a.runOnUiThread(() -> {
            Screen screen = presentation;
            if (screen != null) {
                screen.applyWiki(show, url, back, forward, home, x, y, w, h);
            }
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

    private static native void nativeWikiExternal(byte external);

    private static final class Screen extends Presentation implements SurfaceHolder.Callback {
        private FrameLayout root;
        private WebView web;
        private boolean wikiShown;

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
                w.setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE);
                // The bottom panel defaults to 120 Hz. The companion draws at 10-30 fps: ask for 60.
                WindowManager.LayoutParams lp = w.getAttributes();
                lp.preferredRefreshRate = 60f;
                w.setAttributes(lp);
            }
            root = new FrameLayout(getContext());
            SurfaceView sv = new SurfaceView(getContext());
            sv.getHolder().addCallback(this);
            sv.setOnTouchListener((v, event) -> {
                dispatch(event);
                return true;
            });
            root.addView(sv, new FrameLayout.LayoutParams(
                    FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT));
            setContentView(root);
        }

        @Override
        public void dismiss() {
            pauseWeb();
            if (web != null) {
                web.destroy();
                web = null;
            }
            super.dismiss();
        }

        void pauseWeb() {
            if (web != null) {
                web.onPause();
                web.pauseTimers();
            }
        }

        void resumeWeb() {
            if (web != null && wikiShown) {
                web.onResume();
                web.resumeTimers();
            }
        }

        void applyWiki(boolean show, String url, boolean back, boolean forward, boolean home, int x, int y, int w, int h) {
            wikiShown = show;
            Window window = getWindow();
            if (!show) {
                if (web != null) {
                    web.setVisibility(View.GONE);
                    pauseWeb();
                }
                if (window != null) {
                    window.addFlags(WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE);
                }
                return;
            }
            ensureWeb();
            FrameLayout.LayoutParams lp = new FrameLayout.LayoutParams(Math.max(w, 1), Math.max(h, 1));
            lp.leftMargin = Math.max(x, 0);
            lp.topMargin = Math.max(y, 0);
            web.setLayoutParams(lp);
            web.setVisibility(View.VISIBLE);
            web.onResume();
            web.resumeTimers();
            if (window != null) {
                // A field on the page can take the keyboard, and it belongs to this display, not the game.
                window.clearFlags(WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE);
            }
            String current = web.getUrl();
            boolean blank = current == null || current.isEmpty() || current.equals("about:blank");
            if (home || (blank && (url == null || url.isEmpty()))) {
                web.loadUrl("https://www.bg-wiki.com");
            } else if (url != null && !url.isEmpty()) {
                web.loadUrl(url);
            }
            if (back && web.canGoBack()) {
                web.goBack();
            } else if (forward && web.canGoForward()) {
                web.goForward();
            }
        }

        private void ensureWeb() {
            if (web != null) {
                return;
            }
            web = new WebView(getContext());
            web.setWebViewClient(new WebViewClient() {
                @Override
                public void onPageStarted(WebView view, String url, Bitmap favicon) {
                    nativeWikiExternal(externalHost(url) ? (byte) 1 : (byte) 0);
                }
            });
            web.getSettings().setJavaScriptEnabled(true);
            web.getSettings().setDomStorageEnabled(true);
            web.setVisibility(View.GONE);
            root.addView(web, new FrameLayout.LayoutParams(1, 1));
        }

        private static boolean externalHost(String url) {
            if (url == null) {
                return false;
            }
            String host = Uri.parse(url).getHost();
            if (host == null) {
                return false;
            }
            host = host.toLowerCase();
            return !host.equals("bg-wiki.com") && !host.equals("www.bg-wiki.com");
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
