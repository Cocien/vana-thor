package org.vanaclient;

import android.app.NativeActivity;
import android.content.Intent;
import android.content.pm.PackageInfo;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Environment;
import android.provider.Settings;
import android.speech.RecognizerIntent;
import java.util.ArrayList;
import java.io.File;
import androidx.core.content.FileProvider;
import android.util.Log;
import android.view.View;
import android.view.Window;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;

/**
 * NativeActivity for {@code libvana_client.so}: full screen, and the system screens Rust asks for (All files access
 * and the browser). Game folders are chosen in the in-app browser under shared storage.
 */
public class VanaClientNativeActivity extends NativeActivity {
    private static final String TAG = "VanaClient";

    static {
        System.loadLibrary("c++_shared");
        System.loadLibrary("vana_client");
    }

    private static native void nativeAfterUiActivity();
    private static native void nativePause();
    private static native void nativeImeInset(int bottom);

    private void installImeInsets() {
        final View decor = getWindow().getDecorView();
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            decor.setOnApplyWindowInsetsListener((view, insets) -> {
                nativeImeInset(insets.isVisible(WindowInsets.Type.ime())
                        ? insets.getInsets(WindowInsets.Type.ime()).bottom : 0);
                return view.onApplyWindowInsets(insets);
            });
            decor.requestApplyInsets();
        } else {
            // Older Android: best effort visible frame (the full-screen window is not resized).
            decor.getViewTreeObserver().addOnGlobalLayoutListener(() -> {
                android.graphics.Rect visible = new android.graphics.Rect();
                decor.getWindowVisibleDisplayFrame(visible);
                int[] location = new int[2];
                decor.getLocationOnScreen(location);
                int bottom = Math.max(0, location[1] + decor.getHeight() - visible.bottom);
                nativeImeInset(bottom > decor.getHeight() / 5 ? bottom : 0);
            });
        }
    }
    private static final int INSTALL_NOTIFICATIONS = 704;

    /** The install worker owns this notification, including while the activity is paused. */
    public void updateInstall(boolean active) {
        runOnUiThread(() -> {
            if (!active || (!isDestroyed() && !isFinishing())) {
                InstallService.update(this, active);
                if (active && Build.VERSION.SDK_INT >= 33
                        && checkSelfPermission(android.Manifest.permission.POST_NOTIFICATIONS)
                                != PackageManager.PERMISSION_GRANTED
                        && !getPreferences(MODE_PRIVATE).getBoolean("askedInstallNotifications", false)) {
                    getPreferences(MODE_PRIVATE).edit().putBoolean("askedInstallNotifications", true).apply();
                    requestPermissions(new String[]{android.Manifest.permission.POST_NOTIFICATIONS},
                            INSTALL_NOTIFICATIONS);
                }
            }
        });
    }

    public void updateInstallProgress(String title, String detail, int percent) {
        runOnUiThread(() -> InstallService.progress(title, detail, percent));
    }

    public void installationFinished(long removed) {
        runOnUiThread(() -> {
            String size = android.text.format.Formatter.formatShortFileSize(this, removed);
            String summary = removed > 0 ? "Installation complete · " + size + " of downloads removed"
                    : "Installation complete · Could not remove downloads";
            android.widget.Toast.makeText(this, summary, android.widget.Toast.LENGTH_LONG).show();
        });
    }

    /** Called from the native event loop on world entry, renewal and logout. */
    public void updateGameSession(boolean active) {
        runOnUiThread(() -> {
            if (!isDestroyed() && !isFinishing()) {
                GameSessionService.update(this, active);
            }
        });
    }

    // The system recogniser owns audio capture. Only the final transcript crosses JNI.
    private static final int SPEECH_REQUEST = 702;
    private static final int PLACE_REQUEST = 703;
    private NavigatorPicker picker, speaking;

    public void showNavigator(long id, String json) {
        runOnUiThread(() -> {
            if (isDestroyed() || isFinishing() || picker != null) {
                NavigatorPicker.complete(id, -1, "");
                return;
            }
            try {
                picker = new NavigatorPicker(this, id, json);
                picker.showOrPreview();
            } catch (org.json.JSONException | WindowManager.BadTokenException e) {
                picker = null;
                NavigatorPicker.complete(id, -1, "");
            }
        });
    }

    void pickerClosed(NavigatorPicker dialog) {
        if (picker == dialog) picker = null;
        if (speaking == dialog) speaking = null;
        applyImmersiveUi();
    }

    void speakDestination(NavigatorPicker dialog) {
        if (speaking != null || speechId != 0 || dialog != picker) return;
        speaking = dialog;
        Intent intent = new Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH);
        intent.putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM);
        intent.putExtra(RecognizerIntent.EXTRA_PROMPT, "Speak a name");
        try {
            startActivityForResult(intent, PLACE_REQUEST);
        } catch (android.content.ActivityNotFoundException | SecurityException e) {
            speaking = null;
            android.widget.Toast.makeText(this, "Speech unavailable. Type a name instead.",
                    android.widget.Toast.LENGTH_SHORT).show();
        }
    }
    private long speechId;
    private static native void nativeDictation(long id, String[] words, boolean unavailable);

    public void dictate(long id) {
        runOnUiThread(() -> {
            if (isFinishing() || isDestroyed() || speechId != 0) {
                nativeDictation(id, new String[0], true);
                return;
            }
            Intent intent = new Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH);
            intent.putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM);
            intent.putExtra(RecognizerIntent.EXTRA_MAX_RESULTS, 3);
            intent.putExtra(RecognizerIntent.EXTRA_PROMPT, "Dictate text to review in Vana");
            speechId = id;
            try {
                startActivityForResult(intent, SPEECH_REQUEST);
            } catch (android.content.ActivityNotFoundException | SecurityException e) {
                speechId = 0;
                nativeDictation(id, new String[0], true);
            }
        });
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (request == PLACE_REQUEST) {
            NavigatorPicker target = speaking;
            speaking = null;
            ArrayList<String> names = result == RESULT_OK && data != null
                    ? data.getStringArrayListExtra(RecognizerIntent.EXTRA_RESULTS) : null;
            if (target != null && target == picker && names != null && !names.isEmpty()) {
                target.transcript(names.get(0));
            }
            return;
        }
        if (request != SPEECH_REQUEST || speechId == 0) return;
        long id = speechId;
        speechId = 0;
        ArrayList<String> words = result == RESULT_OK && data != null
                ? data.getStringArrayListExtra(RecognizerIntent.EXTRA_RESULTS) : null;
        String[] readings = words == null ? new String[0]
                : words.subList(0, Math.min(3, words.size())).toArray(new String[0]);
        nativeDictation(id, readings, result != RESULT_OK && result != RESULT_CANCELED);
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        installImeInsets();
        applyImmersiveUi();
        ThorScreen.onActivityCreated(this);
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (hasFocus) {
            applyImmersiveUi();
            getWindow().getDecorView().requestApplyInsets();
        }
    }

    @Override
    protected void onResume() {
        super.onResume();
        applyImmersiveUi();
        getWindow().getDecorView().requestApplyInsets();
        GameSessionService.setVisible(this, true);
        nativeAfterUiActivity();
        ThorScreen.onResume(this);
    }

    @Override
    protected void onPause() {
        nativePause();
        GameSessionService.setVisible(this, false);
        ThorScreen.onPause();
        super.onPause();
    }

    @Override
    protected void onDestroy() {
        boolean finishing = isFinishing() && !isChangingConfigurations();
        if (picker != null) picker.dismiss();
        if (!isChangingConfigurations()) {
            GameSessionService.update(this, false);
        }
        ThorScreen.onActivityDestroyed();
        super.onDestroy();
        // NativeActivity has now joined android_main. winit only permits one event loop
        // per process, so a relaunch after Exit needs a fresh process. Home, Settings
        // and configuration changes must leave the live game alone.
        if (finishing) {
            android.os.Process.killProcess(android.os.Process.myPid());
        }
    }

    /** Status and navigation bars hidden; a swipe from the edge shows them for a moment. */
    private void applyImmersiveUi() {
        final Window window = getWindow();
        if (window == null) {
            return;
        }
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            window.setDecorFitsSystemWindows(false);
            final WindowInsetsController c = window.getInsetsController();
            if (c != null) {
                c.hide(WindowInsets.Type.statusBars() | WindowInsets.Type.navigationBars());
                c.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
            }
        } else {
            window.getDecorView().setSystemUiVisibility(
                    View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                            | View.SYSTEM_UI_FLAG_FULLSCREEN
                            | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                            | View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                            | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                            | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN);
        }
    }

    public boolean hasAllFilesAccess() {
        return Build.VERSION.SDK_INT < Build.VERSION_CODES.R || Environment.isExternalStorageManager();
    }

    /** Opens Settings at this app's All files access switch (else the list of apps). */
    public void requestAllFilesAccess() {
        runOnUiThread(() -> {
            try {
                Intent intent = new Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION);
                intent.setData(Uri.parse("package:" + getPackageName()));
                startActivity(intent);
            } catch (RuntimeException e) {
                try {
                    startActivity(new Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION));
                } catch (RuntimeException e2) {
                    Log.e(TAG, "All files access settings", e2);
                }
            }
        });
    }

    public void openBrowser(String url) {
        runOnUiThread(() -> {
            try {
                startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(url)));
            } catch (RuntimeException e) {
                Log.e(TAG, "openBrowser", e);
            }
        });
    }

    /** Installed APK version (matches android-v* release tags after the android- prefix). */
    public String appVersionName() {
        try {
            return getPackageManager().getPackageInfo(getPackageName(), 0).versionName;
        } catch (PackageManager.NameNotFoundException e) {
            return "0";
        }
    }

    /** Where the client downloads an update APK (cache; readable by FileProvider). */
    public String updateApkPath() {
        // The only folder the file provider shares.
        File updates = new File(getCacheDir(), "updates");
        updates.mkdirs();
        return new File(updates, "vana-client-update.apk").getAbsolutePath();
    }

    /** Turns the second-screen companion on or off (client/thor.rs). Safe from the game thread. */
    public void setSecondScreen(boolean on, boolean asked) {
        ThorScreen.setEnabled(this, on, asked);
    }

    /** Display and input report for Config → Export diagnostics. Called on the game thread. */
    public String diagnosticsDump() {
        return ThorScreen.diagnosticsDump(this);
    }

    /** The companion's wiki tab. Safe from the game thread; the page lives on the bottom display. */
    public void setWiki(boolean show, String url, boolean back, boolean forward, boolean home, int x, int y, int w, int h) {
        ThorScreen.setWiki(this, show, url, back, forward, home, x, y, w, h);
    }

    /** The Keyboard tab's text box for Android's keyboard (Config Keyboard → Android). Safe from the game thread. */
    public void setImeField(boolean show, boolean enabled, String hint, int x, int y, int w, int h) {
        ThorScreen.setImeField(this, show, enabled, hint, x, y, w, h);
    }

    /** A field on the top screen wants Android's keyboard (on), or no longer does. Safe from the game thread. */
    public void setTopIme(boolean on) {
        ThorScreen.setTopIme(this, on);
    }

    /**
     * Whether the companion took the Android keyboard's line {@code seq}; {@code tell}: refused on the Tell
     * channel. Safe from the game thread.
     */
    public void imeDone(int seq, boolean taken, boolean tell) {
        ThorScreen.imeDone(this, seq, taken, tell);
    }

    /** D-pad or Enter for the wiki page. Safe from the game thread. */
    public void wikiKey(int keyCode) {
        ThorScreen.wikiKey(this, keyCode);
    }

    /** Right-stick scroll of the wiki page. Safe from the game thread. */
    public void wikiScroll(int dx, int dy) {
        ThorScreen.wikiScroll(this, dx, dy);
    }

    /** Check the downloaded package on the worker before offering it to the system installer. */
    @SuppressWarnings("deprecation") // Also supports the API 26 and 27 package manager.
    public boolean matchesUpdate(String path, String version) {
        try {
            PackageManager pm = getPackageManager();
            PackageInfo installed = pm.getPackageInfo(getPackageName(), PackageManager.GET_SIGNATURES);
            PackageInfo candidate = pm.getPackageArchiveInfo(path, PackageManager.GET_SIGNATURES);
            return candidate != null && getPackageName().equals(candidate.packageName)
                    && version.equals(candidate.versionName)
                    // RC tags can share a versionCode. The launcher checks release order before download.
                    && candidate.versionCode >= installed.versionCode
                    && !version.equals(installed.versionName)
                    && installed.signatures != null && installed.signatures.length != 0
                    && java.util.Arrays.equals(installed.signatures, candidate.signatures);
        } catch (PackageManager.NameNotFoundException | RuntimeException e) {
            Log.w(TAG, "Cannot validate app update", e);
            return false;
        }
    }

    /** Opens the system installer for an APK the client downloaded. False if it did not open. Not for the UI thread. */
    public boolean installApk(String path) {
        java.util.concurrent.FutureTask<Boolean> open = new java.util.concurrent.FutureTask<>(() -> {
            try {
                File file = new File(path);
                if (!file.isFile()) {
                    Log.e(TAG, "installApk: missing " + path);
                    return false;
                }
                Uri uri = FileProvider.getUriForFile(this, getPackageName() + ".fileprovider", file);
                Intent intent = new Intent(Intent.ACTION_VIEW);
                intent.setDataAndType(uri, "application/vnd.android.package-archive");
                intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
                intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                startActivity(intent);
                return true;
            } catch (RuntimeException e) {
                Log.e(TAG, "installApk", e);
                return false;
            }
        });
        runOnUiThread(open);
        try {
            return open.get(10, java.util.concurrent.TimeUnit.SECONDS);
        } catch (InterruptedException | java.util.concurrent.ExecutionException
                | java.util.concurrent.TimeoutException e) {
            open.cancel(false);
            Log.e(TAG, "installApk", e);
            return false;
        }
    }
}
