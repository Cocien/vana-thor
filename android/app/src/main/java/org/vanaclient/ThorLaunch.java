package org.vanaclient;

import android.app.Activity;
import android.app.ActivityOptions;
import android.content.Intent;
import android.os.Bundle;
import android.util.Log;
import android.view.Display;

/**
 * The launcher entry. Launchers on the Thor (Cocoon's grid) start apps on the bottom display. The game belongs on
 * the top (default) display, with the companion below, so this plain-Java activity starts the game there and
 * finishes before anything native loads. A started game activity never moves displays itself: winit allows one
 * event loop per process, so it must be launched on the right display the first time.
 */
public final class ThorLaunch extends Activity {
    private static final String TAG = "VanaThor";

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        Intent game = new Intent(this, VanaClientNativeActivity.class);
        game.setAction(Intent.ACTION_MAIN);
        game.addCategory(Intent.CATEGORY_LAUNCHER);
        game.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        Display here = getDisplay();
        int id = here == null ? Display.DEFAULT_DISPLAY : here.getDisplayId();
        try {
            if (id != Display.DEFAULT_DISPLAY) {
                Log.i(TAG, "launched on display " + id + ", starting the game on the top display");
                ActivityOptions opts = ActivityOptions.makeBasic();
                opts.setLaunchDisplayId(Display.DEFAULT_DISPLAY);
                startActivity(game, opts.toBundle());
            } else {
                startActivity(game);
            }
        } catch (RuntimeException e) {
            Log.e(TAG, "starting the game on the top display failed, starting it here", e);
            startActivity(game);
        }
        finish();
    }
}
