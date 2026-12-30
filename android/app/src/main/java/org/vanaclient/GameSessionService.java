package org.vanaclient;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.PowerManager;
import android.util.Log;

/** Protect the existing native zone session. All lifecycle calls run on the UI thread. */
public final class GameSessionService extends Service {
    private static final String CHANNEL = "game_session";
    private static final String TAG = "VanaSession";
    private static final long TIMEOUT_MS = 60_000;
    private static GameSessionService current;
    private static boolean visible;
    private static boolean active;

    private final Handler handler = new Handler(Looper.getMainLooper());
    private final Runnable expired = () -> update(this, false);
    private PowerManager.WakeLock cpu;

    static void setVisible(Context context, boolean resumed) {
        visible = resumed;
        if (current != null) {
            current.syncCpu();
        } else if (active && resumed) {
            start(context);
        }
    }

    static void update(Context context, boolean live) {
        active = live;
        if (current != null) {
            current.refresh();
        } else if (live && visible) {
            start(context);
        }
    }

    private static void start(Context context) {
        try {
            context.startForegroundService(new Intent(context, GameSessionService.class));
        } catch (IllegalStateException | SecurityException e) {
            // Android can reject a start while the activity is leaving the foreground.
            Log.w(TAG, "Background session unavailable", e);
        }
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        if (current == null) {
            NotificationManager manager = getSystemService(NotificationManager.class);
            manager.createNotificationChannel(new NotificationChannel(
                    CHANNEL, "Game session", NotificationManager.IMPORTANCE_LOW));
            Intent open = new Intent(this, VanaClientNativeActivity.class);
            PendingIntent resume = PendingIntent.getActivity(this, 0, open, PendingIntent.FLAG_IMMUTABLE);
            Notification notice = new Notification.Builder(this, CHANNEL)
                    .setSmallIcon(R.drawable.ic_session)
                    .setContentTitle(getApplicationInfo().loadLabel(getPackageManager()))
                    .setContentText("Keeping your game connected. Tap to return.")
                    .setContentIntent(resume)
                    .setOngoing(true)
                    .build();
            try {
                startForeground(1, notice);
            } catch (IllegalStateException | SecurityException e) {
                Log.w(TAG, "Cannot protect the game session", e);
                stopSelf();
                return START_NOT_STICKY;
            }
            cpu = getSystemService(PowerManager.class).newWakeLock(
                    PowerManager.PARTIAL_WAKE_LOCK, "VanaClient:GameSession");
            cpu.setReferenceCounted(false);
            current = this;
        }
        refresh();
        return START_NOT_STICKY;
    }

    private void refresh() {
        handler.removeCallbacks(expired);
        syncCpu();
        if (active) {
            // Native renewals arrive every 20 s. A stalled game loop must not hold the service forever.
            handler.postDelayed(expired, TIMEOUT_MS);
        } else {
            current = null;
            stopForeground(STOP_FOREGROUND_REMOVE);
            stopSelf();
        }
    }

    private void syncCpu() {
        if (active && !visible) {
            cpu.acquire(TIMEOUT_MS);
        } else if (cpu.isHeld()) {
            cpu.release();
        }
    }

    @Override
    public void onDestroy() {
        handler.removeCallbacks(expired);
        if (current == this) {
            current = null;
        }
        if (cpu != null && cpu.isHeld()) {
            cpu.release();
        }
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }
}
