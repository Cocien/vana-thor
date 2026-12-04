package org.vanaclient;

import android.app.Activity;
import android.app.Presentation;
import android.content.Context;
import android.hardware.display.DisplayManager;
import android.net.ConnectivityManager;
import android.net.Network;
import android.net.NetworkCapabilities;
import android.net.NetworkRequest;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.util.DisplayMetrics;
import android.util.Log;
import android.graphics.Bitmap;
import android.graphics.Rect;
import android.net.Uri;
import android.view.Display;
import android.view.InputDevice;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.View;
import android.view.Window;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.FrameLayout;
import android.widget.Toast;
import java.util.concurrent.atomic.AtomicInteger;
import com.google.android.gms.common.ConnectionResult;
import com.google.android.gms.common.GoogleApiAvailability;
import com.google.mlkit.common.MlKit;
import com.google.mlkit.common.MlKitException;
import com.google.mlkit.common.model.DownloadConditions;
import com.google.mlkit.common.model.RemoteModelManager;
import com.google.mlkit.vision.digitalink.DigitalInkRecognition;
import com.google.mlkit.vision.digitalink.DigitalInkRecognitionModel;
import com.google.mlkit.vision.digitalink.DigitalInkRecognitionModelIdentifier;
import com.google.mlkit.vision.digitalink.DigitalInkRecognizer;
import com.google.mlkit.vision.digitalink.DigitalInkRecognizerOptions;
import com.google.mlkit.vision.digitalink.Ink;
import com.google.mlkit.vision.digitalink.RecognitionCandidate;
import java.io.ByteArrayInputStream;
import java.util.ArrayDeque;
import java.util.HashSet;
import java.util.Locale;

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
    /** The player turned Second screen on. A default-on phone that never touched the row stays quiet. */
    private static boolean asked = false;
    private static boolean loggedNone;
    private static boolean logged;
    private static DisplayManager displays;
    private static DisplayManager.DisplayListener listener;
    private static Screen presentation;
    private static int shownId = -1;
    /** The display {@link #pick} chose, and why (`presentation` or `non-default`). */
    private static int pickedId = -1;
    private static String pickedWhy = "none";
    /** The "no second screen" note is shown once per process, on the game's display. */
    private static boolean notedMissing;
    /** VanaThor lines for Export diagnostics. Rust keeps its own ring and merges the two. */
    private static final ArrayDeque<String> LOGS = new ArrayDeque<>();

    private ThorScreen() {}

    /** A Thor or an AYN handheld. An ordinary phone does not match. */
    private static boolean thorLike() {
        String brand = norm(Build.BRAND);
        String maker = norm(Build.MANUFACTURER);
        // Brand and manufacturer match exactly, so "rayn" is not AYN.
        if (brand.equals("ayn") || maker.equals("ayn")) {
            return true;
        }
        String blob = brand + " " + maker + " " + norm(Build.MODEL) + " " + norm(Build.DEVICE) + " " + norm(Build.PRODUCT);
        // Word boundaries, so "author" is not a Thor and "rayn" is not an AYN.
        // "thor" may carry a suffix ("thor2", "thorpro"); only its left edge must be a word start.
        return hasWord(blob, "ayn") || startsWord(blob, "thor");
    }

    private static boolean startsWord(String blob, String word) {
        for (int at = blob.indexOf(word); at >= 0; at = blob.indexOf(word, at + 1)) {
            if (at == 0 || !Character.isLetterOrDigit(blob.charAt(at - 1))) {
                return true;
            }
        }
        return false;
    }

    private static String norm(String s) {
        return s == null ? "" : s.toLowerCase(Locale.US).trim();
    }

    private static boolean hasWord(String blob, String word) {
        int from = 0;
        while (from <= blob.length() - word.length()) {
            int at = blob.indexOf(word, from);
            if (at < 0) {
                return false;
            }
            boolean left = at == 0 || !Character.isLetterOrDigit(blob.charAt(at - 1));
            int end = at + word.length();
            boolean right = end >= blob.length() || !Character.isLetterOrDigit(blob.charAt(end));
            if (left && right) {
                return true;
            }
            from = at + 1;
        }
        return false;
    }

    private static final String AD_CSS =
            "(function(){var s=document.getElementById('thor-ad');if(!s){s=document.createElement('style');s.id='thor-ad';"
                    + "(document.head||document.documentElement).appendChild(s);}s.textContent="
                    + "'.ad,.ads,.adsbygoogle,.ad-slot,.top-ad,.ad-banner,[id^=google_ads],[id^=div-gpt],"
                    + "iframe[src*=\"doubleclick\"],iframe[src*=\"googlesyndication\"]{display:none!important}';})();";

    private static final String[] BLOCKED_HOSTS = {
        "doubleclick.net",
        "googlesyndication.com",
        "googleadservices.com",
        "googletagservices.com",
        "google-analytics.com",
        "googletagmanager.com",
        "adservice.google.com",
        "fundingchoicesmessages.google.com",
        "connect.facebook.net",
        "facebook.net",
        "scorecardresearch.com",
        "quantserve.com",
        "amazon-adsystem.com",
        "adnxs.com",
        "pubmatic.com",
        "rubiconproject.com",
        "criteo.com",
        "taboola.com",
        "outbrain.com",
        "moatads.com",
        "adsafeprotected.com",
        "2mdn.net",
        "media.net",
        "serving-sys.com",
        "chartbeat.com",
        "hotjar.com",
        "cloudflareinsights.com",
        "analytics.tiktok.com",
        "ads.tiktok.com",
        "ads-twitter.com",
        "play.google.com",
    };

    private static boolean blockedHost(String host) {
        if (host == null) {
            return false;
        }
        String h = host.toLowerCase(Locale.US);
        for (String b : BLOCKED_HOSTS) {
            if (h.equals(b) || h.endsWith("." + b)) {
                return true;
            }
        }
        return false;
    }

    /** intent:// and market:// never leave the companion. Other non-http schemes are dropped too. */
    private static boolean blockedNavigation(android.net.Uri uri) {
        if (uri == null) {
            return true;
        }
        String scheme = uri.getScheme();
        if (scheme == null) {
            return true;
        }
        String s = scheme.toLowerCase(Locale.US);
        if (s.equals("intent") || s.equals("market")) {
            return true;
        }
        if (s.equals("http") || s.equals("https") || s.equals("about") || s.equals("data") || s.equals("blob")) {
            return false;
        }
        return true;
    }

    private static void logi(String m) {
        note("I", m);
        Log.i(TAG, m);
    }

    private static void logw(String m) {
        note("W", m);
        Log.w(TAG, m);
    }

    private static void logw(String m, Throwable t) {
        note("W", m + ": " + t);
        Log.w(TAG, m, t);
    }

    private static void loge(String m, Throwable t) {
        note("E", m + ": " + t);
        Log.e(TAG, m, t);
    }

    private static void note(String level, String msg) {
        synchronized (LOGS) {
            while (LOGS.size() >= 300) {
                LOGS.removeFirst();
            }
            LOGS.addLast(System.currentTimeMillis() + "\t" + level + " " + msg);
        }
    }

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
    public static void setEnabled(Activity a, boolean on, boolean userAsked) {
        a.runOnUiThread(() -> {
            activity = a;
            enabled = on;
            asked = userAsked;
            if (!on) {
                // The download was queued or waiting. Say so, or the pad stays on "Waiting for Wi-Fi"
                // after the watcher is gone. A model that is already ready stays ready. State 1
                // (no Play services, or no recognizer) is left alone.
                pauseInk();
            }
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

    /** The Keyboard tab's text box (Config Keyboard → Android), in surface pixels. */
    public static void setImeField(Activity a, boolean show, boolean enabled, String hint, int x, int y, int w, int h) {
        a.runOnUiThread(() -> {
            Screen screen = presentation;
            if (screen != null) {
                screen.applyField(show, enabled, hint, x, y, w, h);
            }
        });
    }

    /**
     * Rust's answer for the box's line {@code seq}: taken (done) or not (the text goes back into the box);
     * {@code tell}: refused on the Tell channel.
     */
    public static void imeDone(Activity a, int seq, boolean taken, boolean tell) {
        a.runOnUiThread(() -> {
            Screen screen = presentation;
            if (screen != null) {
                screen.onImeDone(seq, taken, tell);
            }
        });
    }

    /** D-pad or Enter into the wiki page while that page has the hand cursor. */
    public static void wikiKey(Activity a, int keyCode) {
        a.runOnUiThread(() -> {
            Screen screen = presentation;
            if (screen != null) {
                screen.injectKey(keyCode);
            }
        });
    }

    /** Right-stick scroll of the wiki page, in pixels. */
    public static void wikiScroll(Activity a, int dx, int dy) {
        a.runOnUiThread(() -> {
            Screen screen = presentation;
            if (screen != null) {
                screen.injectScroll(dx, dy);
            }
        });
    }

    /** Starts the one-time model download. Only from Write, and only while the companion is on. */
    public static void inkDownload(Activity a, boolean wifiOnly) {
        a.runOnUiThread(() -> {
            if (!enabled) {
                pauseInk();
                return;
            }
            inkWifi = wifiOnly;
            // Wi-Fi-only waits for Wi-Fi. Any network still waits for a validated route that is not a portal.
            boolean offline = wifiOnly ? !onWifi(a) : !routeUp(a);
            inkWaiting = offline;
            if (inkWaiting) {
                postInk(3);
                if (wifiOnly) {
                    watchWifi(a);
                } else {
                    watchRoute(a);
                }
            }
            // requireWifi keeps a Wi-Fi-only download queued until Wi-Fi. It is not abandoned.
            inkLook(a);
        });
    }

    /** Handwriting was turned off. Stop a download and a route watch that are still running. */
    public static void inkPause(Activity a) {
        if (a == null) {
            return;
        }
        a.runOnUiThread(ThorScreen::pauseInk);
    }

    /** Drops a recognition that is still running, so its text cannot replace a later stroke or a chosen candidate. */
    public static void inkCancel(Activity a) {
        if (a == null) {
            return;
        }
        // Increment here, on the game thread. A listener already queued on the main looper then sees the new generation.
        inkGen.incrementAndGet();
    }

    /** Recognises the pad's ink on the device. Points are device pixels; a NaN pair starts the next stroke. The ink is not uploaded. */
    public static void inkRecognize(Activity a, float[] xy) {
        a.runOnUiThread(() -> inkRead(xy));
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
                Display d = find(displayId);
                if (displayId == shownId && (d == null || !d.isValid())) {
                    dismiss();
                }
                // A later add-on can show up as a change. apply() keeps the window when the same
                // display is still the one pick() wants.
                apply();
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
                logi("no second display");
                loggedNone = true;
            }
            if (!notedMissing && (asked || thorLike())) {
                notedMissing = true;
                Toast.makeText(a, "No second screen found: Config → Export diagnostics", Toast.LENGTH_LONG).show();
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
            logi("companion display id=" + shownId + " why=" + pickedWhy);
        } catch (RuntimeException e) {
            loge("showing the companion", e);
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
            logw("dismissing the companion", e);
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
            logw("no DisplayManager");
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
            logw("DisplayManager returned no displays");
            return;
        }
        for (Display d : all) {
            int w = d.getMode().getPhysicalWidth();
            int h = d.getMode().getPhysicalHeight();
            logi("display id=" + d.getDisplayId()
                    + " name=" + d.getName()
                    + " size=" + w + "x" + h
                    + " flags=0x" + Integer.toHexString(d.getFlags())
                    + " presentation=" + presentation.contains(d.getDisplayId())
                    + " own=" + (d.getDisplayId() == mine));
        }
    }

    /** A presentation display that is not the game's, else any other valid display that is not the default. */
    private static Display pick(Activity a) {
        pickedWhy = "none";
        pickedId = -1;
        DisplayManager dm = manager(a);
        if (dm == null) {
            return null;
        }
        int mine = mine(a);
        Display[] pres = dm.getDisplays(DisplayManager.DISPLAY_CATEGORY_PRESENTATION);
        if (pres != null) {
            for (Display d : pres) {
                if (d.getDisplayId() != mine && d.isValid()) {
                    pickedWhy = "presentation";
                    pickedId = d.getDisplayId();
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
                pickedWhy = "non-default";
                pickedId = d.getDisplayId();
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
                nativeTouch(MotionEvent.ACTION_MOVE, e.getPointerId(i), e.getX(i), e.getY(i), toolOf(e, i));
            }
            return;
        }
        int index = e.getActionIndex();
        nativeTouch(masked, e.getPointerId(index), e.getX(index), e.getY(index), toolOf(e, index));
    }

    /** 1 finger, 2 stylus (or eraser). A stylus on the write pad makes Rust ignore a finger there. */
    private static int toolOf(MotionEvent e, int index) {
        int t = e.getToolType(index);
        if (t == MotionEvent.TOOL_TYPE_STYLUS || t == MotionEvent.TOOL_TYPE_ERASER) {
            return 2;
        }
        if (t == MotionEvent.TOOL_TYPE_FINGER) {
            return 1;
        }
        return 0;
    }

    private static native void nativeSurfaceCreated(Surface surface, int width, int height, float density);

    private static native void nativeSurfaceResized(int width, int height, float density);

    private static native void nativeSurfaceDestroyed();

    private static native void nativeTouch(int action, int pointerId, float x, float y, int tool);

    private static native void nativeWikiExternal(byte external);

    /**
     * A line from Android's keyboard for the chat line; `enter` sends it. False: refused now (the box is not up
     * in the game world); the caller puts the text back. True: queued, and Rust answers with {@link #imeDone}.
     */
    private static native boolean nativeImeText(int seq, String text, boolean enter);

    /**
     * Gives up on line {@code seq}. True: it was still queued and is dropped, so it will never be taken and the
     * text goes back into the box. False: a frame already has it and {@link #imeDone} is on the way.
     */
    private static native boolean nativeImeCancel(int seq);

    /** No answer for a line this long: try to take it back ({@link #nativeImeCancel}); checked again as often. */
    private static final long IME_WAIT_MS = 3000;

    /** A frame had the line but no answer came for this long: assume it was sent and stop waiting (never re-send). */
    private static final long IME_GIVE_UP_MS = 15000;

    /** No Android keyboard activity for this long while it is not seen on either screen: give keys back. */
    private static final long IME_IDLE_MS = 20000;

    /** The top screen (the activity's window) shows the IME. False when that can't be read. */
    private static boolean imeOnTop() {
        Activity a = activity;
        if (a == null || Build.VERSION.SDK_INT < Build.VERSION_CODES.R) {
            return false;
        }
        Window w = a.getWindow();
        View decor = w == null ? null : w.peekDecorView();
        WindowInsets insets = decor == null ? null : decor.getRootWindowInsets();
        return insets != null && insets.isVisible(WindowInsets.Type.ime());
    }

    private static int topDisplayId() {
        Activity a = activity;
        Window w = a == null ? null : a.getWindow();
        View decor = w == null ? null : w.peekDecorView();
        Display d = decor == null ? null : decor.getDisplay();
        return d == null ? -1 : d.getDisplayId();
    }

    /** The "keyboard opened on the top screen" note is shown once per process. */
    private static boolean notedImeTop;

    private static native void nativeInkState(int state);

    /** Last state told to Rust. Turning the companion off must not overwrite 1. */
    private static int inkReported;

    private static void postInk(int state) {
        inkReported = state;
        nativeInkState(state);
    }

    /** Waiting or downloading, and no recognizer yet: the pad goes back to "needs the model". */
    private static void pauseInk() {
        inkWaiting = false;
        // A listener already queued must not post "ready" after the player turned handwriting off.
        inkFetchGen.incrementAndGet();
        unwatchWifi();
        // Drop the previous model. A route callback must not start a download with it
        // before the next isModelDownloaded stores the one just requested.
        inkModel = null;
        if (inkClient == null && (inkReported == 3 || inkReported == 4)) {
            postInk(2);
        }
    }

    private static native void nativeInkText(String text);

    private static DigitalInkRecognizer inkClient;
    private static boolean inkWifi = true;
    private static boolean inkWaiting;
    private static boolean inkTold;
    private static boolean mlKitReady;
    private static final AtomicInteger inkGen = new AtomicInteger();
    private static final AtomicInteger inkFetchGen = new AtomicInteger();
    private static DigitalInkRecognitionModel inkModel;
    private static ConnectivityManager inkCm;
    private static ConnectivityManager.NetworkCallback inkNet;
    private static ConnectivityManager.NetworkCallback inkNetOpen;
    private static ConnectivityManager.NetworkCallback inkRoute;

    /** The recognizer is bundled and downloads with OkHttp. Play services is not a gate. */
    private static void ensureMlKit(Context context) {
        if (mlKitReady) {
            return;
        }
        Context app = context.getApplicationContext();
        if (app == null) {
            app = context;
        }
        try {
            MlKit.initialize(app);
        } catch (IllegalStateException ignored) {
            // Already initialized. The provider is removed; a second call still has to be safe.
        }
        mlKitReady = true;
    }

    private static void inkLook(Activity a) {
        if (!enabled) {
            return;
        }
        ensureMlKit(a);
        DigitalInkRecognitionModelIdentifier id = inkLanguage();
        if (id == null) {
            inkWaiting = false;
            unwatchWifi();
            postInk(1);
            return;
        }
        DigitalInkRecognitionModel model = DigitalInkRecognitionModel.builder(id).build();
        final int gen = inkFetchGen.get();
        RemoteModelManager.getInstance().isModelDownloaded(model).addOnSuccessListener(have -> {
            // Handwriting off bumps the generation. This check must not start a download after that.
            if (!enabled || gen != inkFetchGen.get()) {
                return;
            }
            if (Boolean.TRUE.equals(have)) {
                inkWaiting = false;
                unwatchWifi();
                inkClient = DigitalInkRecognition.getClient(DigitalInkRecognizerOptions.builder(model).build());
                postInk(5);
            } else {
                inkFetch(a, model);
            }
        }).addOnFailureListener(e -> {
            Log.w("ThorScreen", "ink model", e);
            if (!enabled || gen != inkFetchGen.get()) {
                return;
            }
            // A check that failed is not a reason to give up. The download's own listener reports the outcome.
            if (playServicesMissing(a)) {
                inkWaiting = false;
                unwatchWifi();
                toastPlayServices(a);
                postInk(1);
            } else {
                inkFetch(a, model);
            }
        });
    }

    private static void inkFetch(Activity a, DigitalInkRecognitionModel model) {
        if (!enabled) {
            return;
        }
        inkModel = model;
        // Any-network with no route yet: stay on state 3 and do not start the download.
        // A route that arrived before this check is taken here, so the watcher's early callback
        // (before `inkModel` was stored) does not skip the download.
        if (inkWaiting && !inkWifi) {
            if (!routeUp(a)) {
                return;
            }
            inkWaiting = false;
            unwatchWifi();
        }
        if (inkWaiting && onWifi(a)) {
            inkWaiting = false;
            unwatchWifi();
        }
        // Downloading only once a route can carry it. Wi-Fi-only uses onWifi; any network still
        // needs internet that is validated and not a captive portal.
        if (!inkWaiting && (inkWifi || routeUp(a))) {
            postInk(4);
        }
        startDownload(model);
    }

    private static void startDownload(DigitalInkRecognitionModel model) {
        final int gen = inkFetchGen.get();
        DownloadConditions.Builder conditions = new DownloadConditions.Builder();
        if (inkWifi) {
            conditions.requireWifi();
        }
        RemoteModelManager.getInstance().download(model, conditions.build()).addOnSuccessListener(unused -> {
            if (!enabled || gen != inkFetchGen.get()) {
                return;
            }
            inkWaiting = false;
            unwatchWifi();
            inkClient = DigitalInkRecognition.getClient(DigitalInkRecognizerOptions.builder(model).build());
            postInk(5);
        }).addOnFailureListener(e -> {
            Log.w("ThorScreen", "ink download", e);
            if (!enabled || gen != inkFetchGen.get()) {
                return;
            }
            inkWaiting = false;
            unwatchWifi();
            postInk(2);
        });
    }

    /** State 3 until some network is validated and is not a captive portal. Then the download starts. */
    private static void watchRoute(Context context) {
        if (inkRoute != null) {
            return;
        }
        Object service = context.getApplicationContext().getSystemService(Context.CONNECTIVITY_SERVICE);
        if (!(service instanceof ConnectivityManager)) {
            return;
        }
        ConnectivityManager cm = (ConnectivityManager) service;
        Handler handler = new Handler(Looper.getMainLooper());
        // clearCapabilities on API 31 so a network is seen before it is validated, and the later
        // onCapabilitiesChanged is what lets the download start.
        NetworkRequest.Builder req = new NetworkRequest.Builder();
        if (Build.VERSION.SDK_INT >= 31) {
            req.clearCapabilities();
        } else {
            req.addCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET);
        }
        ConnectivityManager.NetworkCallback cb = new ConnectivityManager.NetworkCallback() {
            @Override
            public void onAvailable(Network network) {
                noteRouteReady(cm, network);
            }

            @Override
            public void onCapabilitiesChanged(Network network, NetworkCapabilities caps) {
                noteRouteReady(cm, network);
            }
        };
        try {
            cm.registerNetworkCallback(req.build(), cb, handler);
            inkCm = cm;
            inkRoute = cb;
        } catch (RuntimeException e) {
            logw("ink route watch", e);
        }
    }

    private static void noteRouteReady(ConnectivityManager cm, Network network) {
        if (!enabled || !inkWaiting || inkWifi) {
            return;
        }
        if (!routeReady(cm.getNetworkCapabilities(network))) {
            return;
        }
        DigitalInkRecognitionModel model = inkModel;
        if (model == null) {
            return;
        }
        inkWaiting = false;
        postInk(4);
        unwatchWifi();
        startDownload(model);
    }

    /** A route the download can use: internet, validated, and not a captive portal. */
    private static boolean routeReady(NetworkCapabilities caps) {
        if (caps == null || caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_CAPTIVE_PORTAL)) {
            return false;
        }
        return caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
                && caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED);
    }

    /** State 4 once a Wi-Fi-queued download is allowed to start. */
    private static void watchWifi(Context context) {
        if (inkNet != null) {
            return;
        }
        Object service = context.getApplicationContext().getSystemService(Context.CONNECTIVITY_SERVICE);
        if (!(service instanceof ConnectivityManager)) {
            return;
        }
        ConnectivityManager cm = (ConnectivityManager) service;
        Handler handler = new Handler(Looper.getMainLooper());
        // ML Kit requireWifi uses Wi-Fi or an unmetered network. A captive portal often has neither
        // INTERNET nor VALIDATED, so the Wi-Fi request drops the default capabilities on API 31.
        NetworkRequest.Builder wifi = new NetworkRequest.Builder().addTransportType(NetworkCapabilities.TRANSPORT_WIFI);
        if (Build.VERSION.SDK_INT >= 31) {
            wifi.clearCapabilities();
        }
        NetworkRequest open =
                new NetworkRequest.Builder().addCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED).build();
        ConnectivityManager.NetworkCallback cb = wifiCallback(cm);
        try {
            cm.registerNetworkCallback(wifi.build(), cb, handler);
            inkCm = cm;
            inkNet = cb;
            ConnectivityManager.NetworkCallback openCb = wifiCallback(cm);
            try {
                cm.registerNetworkCallback(open, openCb, handler);
                inkNetOpen = openCb;
            } catch (RuntimeException e) {
                logw("ink unmetered watch", e);
            }
        } catch (RuntimeException e) {
            logw("ink wifi watch", e);
        }
    }

    private static ConnectivityManager.NetworkCallback wifiCallback(ConnectivityManager cm) {
        return new ConnectivityManager.NetworkCallback() {
            @Override
            public void onAvailable(Network network) {
                noteWifiReady(cm, network);
            }

            @Override
            public void onCapabilitiesChanged(Network network, NetworkCapabilities caps) {
                noteWifiReady(cm, network);
            }
        };
    }

    /** State 4 once Wi-Fi or an unmetered network has a route the download can use. */
    private static void noteWifiReady(ConnectivityManager cm, Network network) {
        if (!enabled || !inkWaiting) {
            return;
        }
        if (!wifiReady(cm.getNetworkCapabilities(network))) {
            return;
        }
        inkWaiting = false;
        postInk(4);
        unwatchWifi();
    }

    /**
     * A route ML Kit can actually download on: Wi-Fi or unmetered, with internet, and validated.
     * A captive portal is not a route. The watcher stays until this is true, so a hotel network
     * keeps "Waiting for Wi-Fi" instead of "Downloading".
     */
    private static boolean wifiReady(NetworkCapabilities caps) {
        if (caps == null || caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_CAPTIVE_PORTAL)) {
            return false;
        }
        boolean transport = caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI)
                || caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED);
        return transport
                && caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
                && caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED);
    }

    private static void unwatchWifi() {
        ConnectivityManager cm = inkCm;
        ConnectivityManager.NetworkCallback cb = inkNet;
        ConnectivityManager.NetworkCallback open = inkNetOpen;
        ConnectivityManager.NetworkCallback route = inkRoute;
        inkCm = null;
        inkNet = null;
        inkNetOpen = null;
        inkRoute = null;
        if (cm == null) {
            return;
        }
        if (cb != null) {
            try {
                cm.unregisterNetworkCallback(cb);
            } catch (RuntimeException ignored) {
            }
        }
        if (open != null) {
            try {
                cm.unregisterNetworkCallback(open);
            } catch (RuntimeException ignored) {
            }
        }
        if (route != null) {
            try {
                cm.unregisterNetworkCallback(route);
            } catch (RuntimeException ignored) {
            }
        }
    }

    private static boolean playServicesMissing(Context context) {
        int gps = GoogleApiAvailability.getInstance().isGooglePlayServicesAvailable(context);
        // Updating, a network error, or a timeout can be tried again. Only a missing install hides Write.
        return gps == ConnectionResult.SERVICE_MISSING
                || gps == ConnectionResult.SERVICE_DISABLED
                || gps == ConnectionResult.SERVICE_INVALID;
    }

    /** Once, and only after the player opened Write on a companion that is still up. */
    private static void toastPlayServices(Activity a) {
        if (!enabled || inkTold || a.isFinishing()) {
            return;
        }
        inkTold = true;
        Toast.makeText(
                a,
                "Handwriting needs Google Play services, which this device does not have.",
                Toast.LENGTH_LONG)
                .show();
    }

    private static void inkRead(float[] xy) {
        DigitalInkRecognizer client = inkClient;
        if (client == null || xy == null || xy.length < 2) {
            // No recognizer and no callback would leave Enter waiting on the strokes.
            nativeInkText("");
            return;
        }
        final int gen = inkGen.incrementAndGet();
        Ink.Builder ink = Ink.builder();
        Ink.Stroke.Builder stroke = null;
        long t = android.os.SystemClock.uptimeMillis();
        for (int i = 0; i + 1 < xy.length; i += 2) {
            float x = xy[i];
            float y = xy[i + 1];
            if (Float.isNaN(x) || Float.isNaN(y)) {
                if (stroke != null) {
                    ink.addStroke(stroke.build());
                    stroke = null;
                }
                continue;
            }
            if (stroke == null) {
                stroke = Ink.Stroke.builder();
            }
            stroke.addPoint(Ink.Point.create(x, y, t));
            t += 16;
        }
        if (stroke != null) {
            ink.addStroke(stroke.build());
        }
        client.recognize(ink.build()).addOnSuccessListener(result -> {
            if (gen != inkGen.get()) {
                return;
            }
            StringBuilder text = new StringBuilder();
            int n = 0;
            for (RecognitionCandidate c : result.getCandidates()) {
                if (n > 0) {
                    text.append('\n');
                }
                text.append(c.getText());
                if (++n == 4) {
                    break;
                }
            }
            if (gen != inkGen.get()) {
                return;
            }
            nativeInkText(text.toString());
        }).addOnFailureListener(e -> {
            Log.w("ThorScreen", "ink recognize", e);
            // This recognition finished without a word. Tell Rust, or Enter waits forever on the strokes.
            // A newer stroke or a cancel has a different generation and must not clear that wait.
            if (gen == inkGen.get()) {
                nativeInkText("");
            }
        });
    }

    private static DigitalInkRecognitionModelIdentifier inkLanguage() {
        try {
            DigitalInkRecognitionModelIdentifier id =
                    DigitalInkRecognitionModelIdentifier.fromLanguageTag(Locale.getDefault().toLanguageTag());
            if (id != null) {
                return id;
            }
        } catch (MlKitException ignored) {
        }
        try {
            return DigitalInkRecognitionModelIdentifier.fromLanguageTag("en-US");
        } catch (MlKitException e) {
            return null;
        }
    }

    /** The active network can reach the internet. Not limited to Wi-Fi. */
    private static boolean routeUp(Activity a) {
        NetworkCapabilities caps = activeCaps(a);
        if (caps == null || caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_CAPTIVE_PORTAL)) {
            return false;
        }
        return caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
                && caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED);
    }

    private static NetworkCapabilities activeCaps(Activity a) {
        Object service = a.getSystemService(Context.CONNECTIVITY_SERVICE);
        if (!(service instanceof ConnectivityManager)) {
            return null;
        }
        ConnectivityManager cm = (ConnectivityManager) service;
        Network network = cm.getActiveNetwork();
        if (network == null) {
            return null;
        }
        return cm.getNetworkCapabilities(network);
    }

    private static boolean onWifi(Activity a) {
        return wifiReady(activeCaps(a));
    }

    private static final class Screen extends Presentation implements SurfaceHolder.Callback {
        private FrameLayout root;
        private WikiView web;
        /** The Keyboard tab's box for Android's keyboard. Null until Config Keyboard → Android first shows it. */
        private android.widget.EditText field;
        private boolean fieldShown;
        /** The view the IME is for while {@link #ime}: the wiki page or {@link #field}. */
        private View imeTarget;
        private boolean wikiShown;
        /** A text field on the wiki page wants the keyboard. Otherwise keys stay on the game. */
        private boolean ime;
        /** When setIme(true) last ran. A focus blip during that show must not put the flag back. */
        private long imeShownAt;
        /** The keyboard has actually been visible, so the next "hidden" is the user closing it. */
        private boolean imeSeen;
        /** Bumped on each show, so a delayed hide check from the previous one does nothing. */
        private int imeWatch;
        /** When a text field last created an input connection. */
        private long textAt;
        /** The IME was seen on the top screen (display 0) during this show. Its hiding there then closes ours. */
        private boolean topImeSeen;
        /**
         * Lines sent from the box and not answered yet, by seq in send order. The box was cleared when each was
         * sent; a refused one is put back. Typing and sending more go on meanwhile. UI thread only.
         */
        private final java.util.LinkedHashMap<Integer, InFlight> inFlight = new java.util.LinkedHashMap<>();
        /**
         * Lines that came back and wait behind the box, in order: each Enter sends the box, then the first of
         * these goes into it. Shown as "N more lines waiting" over the box's right end. UI thread only.
         */
        private final java.util.ArrayList<String> waiting = new java.util.ArrayList<>();
        /** The note over the box for {@link #waiting}. */
        private android.widget.TextView waitingNote;
        /** Marks box text that was put back (a span): such a line is never joined with another one. */
        private final Object restoredMark = new Object();
        /** The last "Not sent" hint, replaced by the next one. */
        private Toast notSentToast;
        /** Shared by every Screen, so an answer for an old Screen's line never matches a new one's. UI thread only. */
        private static int nextSeq = 1;
        /** Last typing, Enter or tap in the box: the idle release counts from here. */
        private long fieldUsedAt;
        /** Set while a key is being handed to the activity, so that path cannot call back in here. */
        private boolean routing;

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
            root.getViewTreeObserver().addOnGlobalLayoutListener(() -> {
                Rect vis = new Rect();
                root.getWindowVisibleDisplayFrame(vis);
                int screen = root.getRootView().getHeight();
                noteImeVisible(screen > 0 && screen - vis.bottom > screen / 6);
            });
        }

        @Override
        public void onWindowFocusChanged(boolean hasFocus) {
            super.onWindowFocusChanged(hasFocus);
            if (!hasFocus) {
                onImeHidden();
            }
        }

        /** Back closed the keyboard, or the window lost focus. The IME eats Back, so this is the other path. */
        void onImeHidden() {
            if (!ime) {
                return;
            }
            if (android.os.SystemClock.uptimeMillis() - imeShownAt < 400) {
                return;
            }
            setIme(false, imeTarget);
        }

        void noteImeVisible(boolean visible) {
            if (visible) {
                if (!imeSeen && ime) {
                    Display d = getDisplay();
                    logi("android keyboard: shown on display " + (d == null ? -1 : d.getDisplayId())
                            + " (bottom screen, the companion's)");
                }
                imeSeen = true;
                return;
            }
            if (!imeSeen || !ime) {
                return;
            }
            // Insets often say "hidden" in the same moment we ask for the keyboard. Recheck after the show.
            long age = android.os.SystemClock.uptimeMillis() - imeShownAt;
            if (age < 400 && root != null) {
                final int watch = imeWatch;
                root.postDelayed(() -> {
                    if (watch != imeWatch || !ime) {
                        return;
                    }
                    noteImeVisible(imeLikelyOpen());
                }, 420 - age);
                return;
            }
            imeSeen = false;
            setIme(false, imeTarget);
        }

        boolean imeLikelyOpen() {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R && root != null) {
                WindowInsets insets = root.getRootWindowInsets();
                if (insets != null) {
                    return insets.isVisible(WindowInsets.Type.ime());
                }
            }
            if (root == null) {
                return false;
            }
            Rect vis = new Rect();
            root.getWindowVisibleDisplayFrame(vis);
            int screen = root.getRootView().getHeight();
            return screen > 0 && screen - vis.bottom > screen / 6;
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

        @Override
        public boolean dispatchKeyEvent(KeyEvent event) {
            if (routing) {
                return super.dispatchKeyEvent(event);
            }
            // Back leaves the field and returns the keys to the game. The keyboard hiding on its own does not.
            if (ime && event.getKeyCode() == KeyEvent.KEYCODE_BACK && event.getAction() == KeyEvent.ACTION_UP) {
                setIme(false, imeTarget);
                return true;
            }
            // The box's keyboard is not on this screen (top screen, or not seen at all): a pad press means the
            // player is back in the game, so the window stops taking keys.
            if (ime && imeTarget == field && field != null && !imeSeen && gamepad(event)
                    && event.getAction() == KeyEvent.ACTION_DOWN) {
                logi("android keyboard: pad key while the keyboard is off this screen; keys back to the game");
                setIme(false, field);
            }
            // Gamepad and keys stay with the game. A wiki text field is the exception, and even then a pad
            // press still fights rather than typing into the page.
            if (!ime || gamepad(event)) {
                Activity a = activity;
                if (a != null) {
                    routing = true;
                    try {
                        a.dispatchKeyEvent(event);
                    } finally {
                        routing = false;
                    }
                    return true;
                }
            }
            return super.dispatchKeyEvent(event);
        }

        void injectKey(int keyCode) {
            if (web == null || !wikiShown) {
                return;
            }
            long now = android.os.SystemClock.uptimeMillis();
            web.dispatchKeyEvent(new KeyEvent(now, now, KeyEvent.ACTION_DOWN, keyCode, 0));
            web.dispatchKeyEvent(new KeyEvent(now, now, KeyEvent.ACTION_UP, keyCode, 0));
        }

        void injectScroll(int dx, int dy) {
            if (web == null || !wikiShown) {
                return;
            }
            web.scrollBy(dx, dy);
        }

        void applyWiki(boolean show, String url, boolean back, boolean forward, boolean home, int x, int y, int w, int h) {
            wikiShown = show;
            Window window = getWindow();
            if (!show) {
                setIme(false);
                if (web != null) {
                    web.setVisibility(View.GONE);
                    pauseWeb();
                }
                // The Keyboard tab's box may hold the keyboard: leave the window focusable for it.
                if (window != null && !ime) {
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
            // The window stays not-focusable until a text field actually wants the keyboard. Touch still arrives.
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

        /**
         * Clears FLAG_NOT_FOCUSABLE only while a page field wants the IME, and puts it back afterwards.
         * Showing the keyboard always asks again: the first request is often before the window is focused.
         */
        void setIme(boolean on) {
            setIme(on, web);
        }

        /** {@link #setIme(boolean)} for a given view: the wiki page, or the Keyboard tab's {@link #field}. */
        void setIme(boolean on, View target) {
            Window window = getWindow();
            if (on && target == null) {
                return;
            }
            // Turning off is for the view that has the keyboard: a wiki page load does not close the box's.
            if (window == null || (!on && (imeTarget == null || target != imeTarget))) {
                return;
            }
            InputMethodManager imm = (InputMethodManager) getContext().getSystemService(Context.INPUT_METHOD_SERVICE);
            if (on) {
                ime = true;
                imeTarget = target;
                imeShownAt = android.os.SystemClock.uptimeMillis();
                final int watch = ++imeWatch;
                window.clearFlags(WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE);
                target.requestFocus();
                target.post(() -> {
                    if (!ime || imeTarget != target) {
                        return;
                    }
                    InputMethodManager later =
                            (InputMethodManager) getContext().getSystemService(Context.INPUT_METHOD_SERVICE);
                    if (later != null) {
                        later.showSoftInput(target, InputMethodManager.SHOW_IMPLICIT);
                    }
                });
                if (imm != null) {
                    imm.showSoftInput(target, InputMethodManager.SHOW_IMPLICIT);
                }
                topImeSeen = false;
                fieldUsedAt = imeShownAt;
                watchIme(watch);
                if (target == field) {
                    // Display 4's IME policy is FALLBACK unless set (AYN's ime_show_on_second, or once from the
                    // shell): the keyboard then opens on the top screen. It still types here. Say so once, after
                    // a slow keyboard has had time to show here, and not when a hardware keyboard types instead.
                    target.postDelayed(() -> {
                        if (watch != imeWatch || !ime || imeTarget != field || imeSeen || imeLikelyOpen()) {
                            return;
                        }
                        if (hardKeyboard()) {
                            logi("android keyboard: hardware keyboard attached; no top-screen note");
                            return;
                        }
                        logi("android keyboard: not on this display after 2.5 s (top screen seen: " + topImeSeen
                                + "; IME policy fallback?)");
                        if (!notedImeTop) {
                            notedImeTop = true;
                            Toast.makeText(getContext(),
                                    "Android's keyboard opened on the top screen. A one-time setup on the Thor "
                                            + "moves it to this screen.",
                                    Toast.LENGTH_LONG).show();
                        }
                    }, 2500);
                }
            } else if (ime) {
                View was = imeTarget;
                ime = false;
                imeSeen = false;
                topImeSeen = false;
                imeWatch++;
                imeTarget = null;
                if (imm != null && was != null) {
                    imm.hideSoftInputFromWindow(was.getWindowToken(), 0);
                }
                if (was != null) {
                    was.clearFocus();
                }
                window.addFlags(WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE);
            }
        }

        /** Shows, places or hides the Keyboard tab's box. Rust sends the rect in surface pixels. */
        void applyField(boolean show, boolean enabled, String hint, int x, int y, int w, int h) {
            fieldShown = show;
            if (!show) {
                if (field != null) {
                    setIme(false, field);
                }
                if (field != null) {
                    field.setVisibility(View.GONE);
                }
                showWaiting();
                return;
            }
            ensureField();
            FrameLayout.LayoutParams lp = new FrameLayout.LayoutParams(Math.max(w, 1), Math.max(h, 1));
            lp.leftMargin = Math.max(x, 0);
            lp.topMargin = Math.max(y, 0);
            field.setLayoutParams(lp);
            field.setVisibility(View.VISIBLE);
            if (field.isEnabled() != enabled) {
                // Outside the game world there is no chat line: greyed out, no keyboard, typed text kept.
                if (!enabled) {
                    setIme(false, field);
                }
                field.setEnabled(enabled);
                field.setAlpha(enabled ? 1f : 0.5f);
            }
            String h2 = hint == null ? "" : hint;
            CharSequence was = field.getHint();
            if (was == null || !h2.contentEquals(was)) {
                field.setHint(h2);
            }
            showWaiting();
        }

        /**
         * While the keyboard is up: the top screen's IME insets (logged, and their hiding closes ours), and an
         * idle release for the box when the keyboard can't be seen on either screen. Without this the window keeps
         * focus after Gboard closes on the top screen, and keys go to the hidden box.
         */
        private void watchIme(final int watch) {
            if (root == null) {
                return;
            }
            root.postDelayed(() -> {
                if (watch != imeWatch || !ime) {
                    return;
                }
                boolean top = imeOnTop();
                if (top && !topImeSeen) {
                    topImeSeen = true;
                    logi("android keyboard: shown on display " + topDisplayId() + " (top screen)");
                }
                if (topImeSeen && !top && !imeLikelyOpen()) {
                    logi("android keyboard: closed on the top screen; keys back to the game");
                    setIme(false, imeTarget);
                    return;
                }
                long idle = android.os.SystemClock.uptimeMillis() - fieldUsedAt;
                if (imeTarget == field && !imeSeen && !topImeSeen && !hardKeyboard() && idle > IME_IDLE_MS) {
                    logi("android keyboard: not seen on either screen and idle " + idle + " ms; keys back to the game");
                    setIme(false, field);
                    return;
                }
                watchIme(watch);
            }, 500);
        }

        private boolean hardKeyboard() {
            android.content.res.Configuration c = getContext().getResources().getConfiguration();
            return c.keyboard != android.content.res.Configuration.KEYBOARD_NOKEYS
                    && c.keyboard != android.content.res.Configuration.KEYBOARD_UNDEFINED
                    && c.hardKeyboardHidden == android.content.res.Configuration.HARDKEYBOARDHIDDEN_NO;
        }

        /** A line sent from the box: its text (to put back if refused) and when it was sent. */
        private static final class InFlight {
            final String text;
            final long sentAt;

            InFlight(String text, long sentAt) {
                this.text = text;
                this.sentAt = sentAt;
            }
        }

        /**
         * Rust's answer for line {@code seq}; answers for lines not in flight are ignored. Taken: done (the box
         * was already cleared). Refused: the text comes back ({@link #pullBack}).
         */
        void onImeDone(int seq, boolean taken, boolean tell) {
            InFlight line = inFlight.get(seq);
            if (line == null) {
                return;
            }
            if (taken) {
                inFlight.remove(seq);
                return;
            }
            logi("android keyboard: line " + seq + " not taken; put back in the box");
            pullBack(seq, line.text, tell);
        }

        /**
         * Line {@code seq} (still in {@link #inFlight}) was refused or cancelled: it comes back, and so does every
         * later line that can still be cancelled ({@link #nativeImeCancel} true: still queued, never sent), so
         * nothing sent after a refused line goes out before it. They keep their order: the refused one first.
         * A later line whose cancel returns false was already taken by a frame, which judged it before this
         * refusal reached Java; it is left alone (sent, or refused with its own answer). That narrow race can put
         * one line out of order and is accepted.
         */
        private void pullBack(int seq, String text, boolean tell) {
            java.util.ArrayList<Integer> later = new java.util.ArrayList<>();
            boolean after = false;
            for (Integer k : inFlight.keySet()) {
                if (after) {
                    later.add(k);
                } else if (k == seq) {
                    after = true;
                }
            }
            inFlight.remove(seq);
            java.util.ArrayList<String> back = new java.util.ArrayList<>();
            back.add(text);
            for (Integer k : later) {
                if (nativeImeCancel(k)) {
                    InFlight l = inFlight.remove(k);
                    back.add(l.text);
                    logi("android keyboard: line " + k + " taken back after line " + seq + " was refused");
                } else {
                    logi("android keyboard: line " + k + " already with a frame; left alone");
                }
            }
            putBack(back, tell);
        }

        /**
         * Puts lines that were not sent back, in order, in front of the box and {@link #waiting}: the first goes
         * into the box, the rest wait (a one-line box can't hold several lines). The box is edited in place, so
         * the keyboard's composing word survives where the box's text stays. One line coming back to a box with
         * new typing (and nothing waiting) is joined in front of it with a space, unless either starts with '/'
         * (a command) or the line is a refused Tell, or the box itself holds a line that came back: then the line
         * goes into the box alone and what was in the box waits right after it. Then a short "Not sent" hint.
         */
        private void putBack(java.util.List<String> back, boolean tell) {
            if (field == null || back.isEmpty()) {
                return;
            }
            android.text.Editable e = field.getText();
            if (e == null) {
                return;
            }
            String first = back.get(0);
            String box = e.toString();
            boolean boxRestored = e.getSpanStart(restoredMark) >= 0;
            if (box.isEmpty()) {
                e.append(first);
            } else if (back.size() == 1 && waiting.isEmpty() && !tell && !boxRestored
                    && !first.trim().startsWith("/") && !box.trim().startsWith("/")) {
                e.insert(0, first + " ");
            } else {
                waiting.add(0, box);
                e.replace(0, e.length(), first);
            }
            e.setSpan(restoredMark, 0, e.length(), android.text.Spanned.SPAN_INCLUSIVE_INCLUSIVE);
            waiting.addAll(0, back.subList(1, back.size()));
            showWaiting();
            notSent(first);
        }

        /** After the box was sent: the next waiting line goes into it. */
        private void nextWaiting() {
            if (field == null || waiting.isEmpty()) {
                return;
            }
            android.text.Editable e = field.getText();
            if (e == null || e.length() > 0) {
                return;
            }
            e.append(waiting.remove(0));
            e.setSpan(restoredMark, 0, e.length(), android.text.Spanned.SPAN_INCLUSIVE_INCLUSIVE);
            showWaiting();
        }

        private String waitingText() {
            int n = waiting.size();
            return n == 1 ? "1 more line waiting" : n + " more lines waiting";
        }

        /** The "N more lines waiting" note over the box's right end, and room for it in the box. */
        private void showWaiting() {
            if (field == null) {
                return;
            }
            boolean show = !waiting.isEmpty() && field.getVisibility() == View.VISIBLE;
            if (waitingNote == null) {
                if (!show) {
                    return;
                }
                waitingNote = new android.widget.TextView(getContext());
                waitingNote.setTextColor(0xFFE0B860);
                waitingNote.setGravity(android.view.Gravity.END | android.view.Gravity.CENTER_VERTICAL);
                waitingNote.setPadding(0, 0, 16, 0);
                // Not clickable: taps fall through to the box underneath.
                waitingNote.setClickable(false);
                waitingNote.setFocusable(false);
                root.addView(waitingNote, new FrameLayout.LayoutParams(1, 1));
            }
            int right = 16;
            if (show) {
                waitingNote.setTextSize(android.util.TypedValue.COMPLEX_UNIT_PX, field.getTextSize() * 0.7f);
                String t = waitingText();
                waitingNote.setText(t);
                android.view.ViewGroup.LayoutParams flp = field.getLayoutParams();
                if (flp instanceof FrameLayout.LayoutParams) {
                    FrameLayout.LayoutParams f = (FrameLayout.LayoutParams) flp;
                    FrameLayout.LayoutParams lp = new FrameLayout.LayoutParams(f.width, f.height);
                    lp.leftMargin = f.leftMargin;
                    lp.topMargin = f.topMargin;
                    waitingNote.setLayoutParams(lp);
                }
                waitingNote.setVisibility(View.VISIBLE);
                waitingNote.bringToFront();
                right = 32 + (int) Math.ceil(waitingNote.getPaint().measureText(t));
            } else {
                waitingNote.setVisibility(View.GONE);
            }
            if (field.getPaddingRight() != right) {
                field.setPadding(16, 0, right, 0);
            }
        }

        /** A short, non-blocking note that a line went back into the box. */
        private void notSent(String text) {
            String shown = text.length() > 40 ? text.substring(0, 40) + "…" : text;
            if (!waiting.isEmpty()) {
                shown += " (" + waitingText() + ")";
            }
            if (notSentToast != null) {
                notSentToast.cancel();
            }
            notSentToast = Toast.makeText(getContext(), "Not sent: " + shown, Toast.LENGTH_SHORT);
            notSentToast.show();
        }

        /**
         * Every {@link #IME_WAIT_MS} while line {@code seq} has no answer: take it back if no frame has it yet
         * (nothing was sent: the text goes back in the box). Otherwise a frame has it and its answer is on the
         * way: keep waiting, but after {@link #IME_GIVE_UP_MS} assume it was sent and forget it. Never re-sent.
         */
        private void watchInFlight(final int seq) {
            if (field == null) {
                return;
            }
            field.postDelayed(() -> {
                InFlight line = inFlight.get(seq);
                if (line == null) {
                    return;
                }
                if (nativeImeCancel(seq)) {
                    logi("android keyboard: line " + seq + " not answered in time; taken back, put back in the box");
                    pullBack(seq, line.text, false);
                    return;
                }
                long waited = android.os.SystemClock.uptimeMillis() - line.sentAt;
                if (waited >= IME_GIVE_UP_MS) {
                    inFlight.remove(seq);
                    logi("android keyboard: line " + seq + " still unanswered after " + waited
                            + " ms though a frame had it; assumed sent");
                    return;
                }
                logi("android keyboard: line " + seq + " unanswered after " + waited + " ms; a frame has it, waiting");
                watchInFlight(seq);
            }, IME_WAIT_MS);
        }

        private void ensureField() {
            if (field != null) {
                return;
            }
            field = new android.widget.EditText(getContext());
            field.setSingleLine(true);
            field.setInputType(android.text.InputType.TYPE_CLASS_TEXT);
            field.setImeOptions(EditorInfo.IME_ACTION_SEND
                    | EditorInfo.IME_FLAG_NO_EXTRACT_UI
                    | EditorInfo.IME_FLAG_NO_FULLSCREEN);
            field.setTextColor(0xFFF0E6C8);
            field.setHintTextColor(0xFF8C8270);
            field.setHint("Type here");
            field.setBackgroundColor(0xC0101018);
            field.setPadding(16, 0, 16, 0);
            field.addOnLayoutChangeListener((v, l, t, r, b, ol, ot, or, ob) -> {
                float px = Math.max(12f, (b - t) * 0.45f);
                if (Math.abs(field.getTextSize() - px) > 0.5f) {
                    field.setTextSize(android.util.TypedValue.COMPLEX_UNIT_PX, px);
                }
            });
            // The window is not focusable until the box is tapped: the tap itself asks for the keyboard.
            field.setOnTouchListener((v, event) -> {
                if (!field.isEnabled()) {
                    return false;
                }
                fieldUsedAt = android.os.SystemClock.uptimeMillis();
                if (event.getActionMasked() == MotionEvent.ACTION_UP && !(ime && imeTarget == field)) {
                    setIme(true, field);
                }
                return false;
            });
            field.addTextChangedListener(new android.text.TextWatcher() {
                @Override
                public void beforeTextChanged(CharSequence t, int start, int count, int after) {}

                @Override
                public void onTextChanged(CharSequence t, int start, int before, int count) {
                    fieldUsedAt = android.os.SystemClock.uptimeMillis();
                }

                @Override
                public void afterTextChanged(android.text.Editable e) {}
            });
            field.setOnEditorActionListener((v, actionId, event) -> {
                boolean key = event != null && (event.getKeyCode() == KeyEvent.KEYCODE_ENTER
                        || event.getKeyCode() == KeyEvent.KEYCODE_NUMPAD_ENTER);
                if (key && event.getAction() != KeyEvent.ACTION_DOWN) {
                    return true;
                }
                if (actionId == EditorInfo.IME_ACTION_SEND || actionId == EditorInfo.IME_ACTION_DONE
                        || actionId == EditorInfo.IME_ACTION_GO || key) {
                    sendField(true);
                    return true;
                }
                return false;
            });
            field.setOnFocusChangeListener((v, has) -> {
                if (!has && imeTarget == field) {
                    onImeHidden();
                }
            });
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                field.setOnApplyWindowInsetsListener((v, insets) -> {
                    noteImeVisible(insets.isVisible(WindowInsets.Type.ime()));
                    return v.onApplyWindowInsets(insets);
                });
            }
            field.setVisibility(View.GONE);
            root.addView(field, new FrameLayout.LayoutParams(1, 1));
        }

        /**
         * The box's text goes to the chat line, then Enter. Optimistic: the box is cleared at once (in place, the
         * IME connection stays) and the line is kept in {@link #inFlight} until Rust answers ({@link #onImeDone}).
         * A refused line (a handwriting word still pending, a bad tell name, no game world by then) goes back into
         * the box, with later lines that can still be taken back ({@link #pullBack}). More lines may be sent
         * meanwhile. After a send, the next line in {@link #waiting} goes into the box. The keyboard stays up.
         */
        private void sendField(boolean enter) {
            if (field == null || !field.isEnabled()) {
                return;
            }
            long now = android.os.SystemClock.uptimeMillis();
            fieldUsedAt = now;
            android.text.Editable e = field.getText();
            String text = e == null ? "" : e.toString();
            if (text.isEmpty() && !enter) {
                return;
            }
            int seq = nextSeq++;
            if (nextSeq <= 0) {
                nextSeq = 1;
            }
            if (text.isEmpty()) {
                // A bare Enter: nothing to clear or put back. Its answer is ignored.
                if (nativeImeText(seq, text, enter)) {
                    nextWaiting();
                }
                return;
            }
            e.removeSpan(restoredMark);
            e.clear();
            if (!nativeImeText(seq, text, enter)) {
                logi("android keyboard: line refused (no chat line here); put back in the box");
                putBack(java.util.Collections.singletonList(text), false);
                return;
            }
            inFlight.put(seq, new InFlight(text, now));
            watchInFlight(seq);
            nextWaiting();
        }

        private void ensureWeb() {
            if (web != null) {
                return;
            }
            web = new WikiView(getContext());
            web.setWebViewClient(new WebViewClient() {
                @Override
                public void onPageStarted(WebView view, String url, Bitmap favicon) {
                    setIme(false);
                    nativeWikiExternal(externalHost(url) ? (byte) 1 : (byte) 0);
                }

                @Override
                public void onPageFinished(WebView view, String url) {
                    view.evaluateJavascript(AD_CSS, null);
                }

                @Override
                public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
                    return blockedNavigation(request.getUrl());
                }

                @Override
                public WebResourceResponse shouldInterceptRequest(WebView view, WebResourceRequest request) {
                    android.net.Uri uri = request.getUrl();
                    if (blockedNavigation(uri) || blockedHost(uri.getHost())) {
                        return new WebResourceResponse("text/plain", "utf-8", new ByteArrayInputStream(new byte[0]));
                    }
                    return null;
                }
            });
            web.getSettings().setJavaScriptEnabled(true);
            web.getSettings().setDomStorageEnabled(true);
            web.setOnFocusChangeListener((v, has) -> {
                if (!has) {
                    onImeHidden();
                }
            });
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                web.setOnApplyWindowInsetsListener((v, insets) -> {
                    noteImeVisible(insets.isVisible(WindowInsets.Type.ime()));
                    return v.onApplyWindowInsets(insets);
                });
            }
            web.setVisibility(View.GONE);
            root.addView(web, new FrameLayout.LayoutParams(1, 1));
        }

        private static boolean gamepad(KeyEvent e) {
            int src = e.getSource();
            if ((src & InputDevice.SOURCE_GAMEPAD) == InputDevice.SOURCE_GAMEPAD
                    || (src & InputDevice.SOURCE_JOYSTICK) == InputDevice.SOURCE_JOYSTICK
                    || (src & InputDevice.SOURCE_DPAD) == InputDevice.SOURCE_DPAD) {
                return true;
            }
            // A keyboard's arrows share the D-pad keycodes: they belong to a focused wiki field, not the game.
            if ((src & InputDevice.SOURCE_KEYBOARD) == InputDevice.SOURCE_KEYBOARD) {
                return false;
            }
            int k = e.getKeyCode();
            return (k >= KeyEvent.KEYCODE_DPAD_UP && k <= KeyEvent.KEYCODE_DPAD_CENTER)
                    || (k >= KeyEvent.KEYCODE_BUTTON_A && k <= KeyEvent.KEYCODE_BUTTON_MODE);
        }

        private final class WikiView extends WebView {
            /** A newer tap cancels the delayed hit-test of the previous one. */
            private int tapSeq;

            WikiView(Context context) {
                super(context);
            }

            @Override
            public boolean onTouchEvent(MotionEvent event) {
                boolean handled = super.onTouchEvent(event);
                if (event.getAction() == MotionEvent.ACTION_UP) {
                    // Chromium fills the hit test after this event. Reading it now is the previous tap.
                    final int seq = ++tapSeq;
                    postDelayed(() -> decideField(seq, 0), 80);
                }
                return handled;
            }

            /** A text field may take focus. A link, or anything else we can name, never does. */
            private void decideField(int seq, int pass) {
                if (seq != tapSeq) {
                    return;
                }
                HitTestResult hit = getHitTestResult();
                int type = hit == null ? HitTestResult.UNKNOWN_TYPE : hit.getType();
                if (type == HitTestResult.EDIT_TEXT_TYPE) {
                    setIme(true);
                } else if (type != HitTestResult.UNKNOWN_TYPE) {
                    setIme(false);
                } else if (pass == 0) {
                    postDelayed(() -> decideField(seq, 1), 120);
                } else if (android.os.SystemClock.uptimeMillis() - textAt > 250) {
                    setIme(false);
                }
            }

            @Override
            public InputConnection onCreateInputConnection(EditorInfo outAttrs) {
                InputConnection ic = super.onCreateInputConnection(outAttrs);
                boolean text = ic != null
                        && outAttrs != null
                        && (outAttrs.inputType & EditorInfo.TYPE_MASK_CLASS) == EditorInfo.TYPE_CLASS_TEXT;
                // Only a text connection turns the keyboard on. Ask again after focus; the tap's request is early.
                if (text) {
                    textAt = android.os.SystemClock.uptimeMillis();
                    post(() -> setIme(true));
                }
                return ic;
            }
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
                    logw("setFrameRate", e);
                }
            }
            nativeSurfaceCreated(surface, frame.width(), frame.height(), density);
        }

        @Override
        public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {
            float density = getResources().getDisplayMetrics().density;
            if (density <= 0f) {
                density = 1f;
            }
            nativeSurfaceResized(width, height, density);
        }

        @Override
        public void surfaceDestroyed(SurfaceHolder holder) {
            // Blocks until Rust has dropped the wgpu surface that was using this window.
            nativeSurfaceDestroyed();
        }
    }

    /**
     * Device, every display, every input, and the Java log ring. Rust adds the settings and its own log,
     * then strips secrets. The log block is separated by a line the Rust side splits on.
     */
    public static String diagnosticsDump(Activity a) {
        StringBuilder b = new StringBuilder();
        String version = "unknown";
        try {
            String name = a.getPackageManager().getPackageInfo(a.getPackageName(), 0).versionName;
            if (name != null) {
                version = name;
            }
        } catch (Exception ignored) {
        }
        b.append("app=").append(version).append('\n');
        b.append("brand=").append(Build.BRAND).append('\n');
        b.append("model=").append(Build.MODEL).append('\n');
        b.append("device=").append(Build.DEVICE).append('\n');
        b.append("android=").append(Build.VERSION.RELEASE).append(" sdk=").append(Build.VERSION.SDK_INT).append('\n');
        b.append("picked id=").append(pickedId).append(" why=").append(pickedWhy)
                .append(" shown=").append(shownId).append(" enabled=").append(enabled).append('\n');
        DisplayManager dm = manager(a);
        if (dm == null) {
            b.append("display manager unavailable\n");
        } else {
            Display[] all = dm.getDisplays();
            if (all != null) {
                for (Display d : all) {
                    DisplayMetrics metrics = new DisplayMetrics();
                    d.getRealMetrics(metrics);
                    int w = 0;
                    int h = 0;
                    if (d.getMode() != null) {
                        w = d.getMode().getPhysicalWidth();
                        h = d.getMode().getPhysicalHeight();
                    }
                    b.append("display id=").append(d.getDisplayId())
                            .append(" name=").append(d.getName())
                            .append(" size=").append(w).append('x').append(h)
                            .append(" rotation=").append(d.getRotation())
                            .append(" density=").append(metrics.density)
                            .append(" dpi=").append(metrics.densityDpi)
                            .append(" flags=0x").append(Integer.toHexString(d.getFlags()))
                            .append(" state=").append(d.getState());
                    if (Build.VERSION.SDK_INT >= 34) {
                        try {
                            Object type = Display.class.getMethod("getType").invoke(d);
                            b.append(" type=").append(type);
                        } catch (Exception ignored) {
                        }
                    }
                    b.append('\n');
                }
            }
        }
        int[] ids = InputDevice.getDeviceIds();
        if (ids != null) {
            for (int id : ids) {
                InputDevice dev = InputDevice.getDevice(id);
                if (dev == null) {
                    continue;
                }
                b.append("input name=").append(dev.getName())
                        .append(" sources=0x").append(Integer.toHexString(dev.getSources()));
                if (Build.VERSION.SDK_INT >= 35) {
                    try {
                        Object associated = InputDevice.class.getMethod("getAssociatedDisplayId").invoke(dev);
                        b.append(" display=").append(associated);
                    } catch (Exception ignored) {
                    }
                }
                b.append('\n');
            }
        }
        b.append("\n---log---\n");
        synchronized (LOGS) {
            for (String line : LOGS) {
                b.append(line).append('\n');
            }
        }
        return b.toString();
    }
}
