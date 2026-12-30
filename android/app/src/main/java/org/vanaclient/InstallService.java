package org.vanaclient;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.os.Build;
import android.os.IBinder;
import android.util.Log;

/** Keep the existing native installer in the foreground when the player switches apps. */
public final class InstallService extends Service {
    private static final String CHANNEL = "game_files";
    private static final String TAG = "VanaInstall";
    private static final int NOTIFICATION_ID = 2;
    // Accessed only on the main thread. Progress updates must never restart a stopped service.
    private static InstallService running;
    private Notification.Builder notice;

    static void update(Context context, boolean active) {
        Intent intent = new Intent(context, InstallService.class);
        if (!active) {
            running = null;
            context.stopService(intent);
            return;
        }
        try {
            context.startForegroundService(intent);
        } catch (IllegalStateException | SecurityException e) {
            Log.w(TAG, "Background installation unavailable", e);
        }
    }

    static void progress(String title, String detail, int percent) {
        InstallService service = running;
        if (service == null) return;
        NotificationManager manager = service.getSystemService(NotificationManager.class);
        if (!manager.areNotificationsEnabled()) return;
        Notification update = service.notice.setContentTitle(title)
                .setContentText(detail)
                .setStyle(new Notification.BigTextStyle().bigText(detail))
                .setProgress(100, Math.max(0, percent), percent < 0)
                .build();
        try {
            manager.notify(NOTIFICATION_ID, update);
        } catch (SecurityException e) {
            Log.w(TAG, "Install notification unavailable", e);
        }
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        getSystemService(NotificationManager.class).createNotificationChannel(
                new NotificationChannel(CHANNEL, "Game files", NotificationManager.IMPORTANCE_LOW));
        PendingIntent resume = PendingIntent.getActivity(this, 0,
                new Intent(this, VanaClientNativeActivity.class), PendingIntent.FLAG_IMMUTABLE);
        notice = new Notification.Builder(this, CHANNEL)
                .setSmallIcon(R.drawable.ic_session)
                .setContentTitle(getApplicationInfo().loadLabel(getPackageManager()))
                .setContentText("Preparing game files…")
                .setCategory(Notification.CATEGORY_PROGRESS)
                .setProgress(100, 0, true)
                .setContentIntent(resume)
                .setOnlyAlertOnce(true)
                .setOngoing(true);
        if (Build.VERSION.SDK_INT >= 31) {
            notice.setForegroundServiceBehavior(Notification.FOREGROUND_SERVICE_IMMEDIATE);
        }
        try {
            startForeground(NOTIFICATION_ID, notice.build());
            running = this;
        } catch (IllegalStateException | SecurityException e) {
            Log.w(TAG, "Cannot keep installation in the foreground", e);
            stopSelf();
        }
        // There is no worker to resume if Android kills the process.
        return START_NOT_STICKY;
    }

    @Override
    public void onTimeout(int startId, int fgsType) {
        stopSelf();
    }

    @Override
    public void onDestroy() {
        if (running == this) running = null;
        stopForeground(STOP_FOREGROUND_REMOVE);
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }
}
