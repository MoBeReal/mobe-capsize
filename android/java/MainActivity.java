package io.github.mobereal.capsize;

import android.app.Activity;
import android.app.PendingIntent;
import android.content.ActivityNotFoundException;
import android.content.BroadcastReceiver;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInstaller;
import android.content.res.Configuration;
import android.graphics.Insets;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.system.ErrnoException;
import android.system.Os;
import android.util.Log;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.View;
import android.view.WindowInsets;
import android.widget.FrameLayout;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import quad_native.QuadNative;

/**
 * The app around the game: it gives the game a surface to draw on, and passes on touches,
 * the Back button, and the app being put aside and picked up again. Based on the
 * MainActivity that comes with miniquad (MIT or Apache-2.0 licence).
 */
public class MainActivity extends Activity {
    static {
        System.loadLibrary("capsize");
    }

    /** Whether the game has a panel to close with the Back button (src/android.rs). */
    static native boolean canGoBack();

    /** How fine the screen is, for the game to know how large its cards really are. */
    static native void setDensity(float density);

    /** What the file about the latest release says, or null if it can't be read. */
    static native void updateChecked(byte[] answer);

    /** How much of an update has been downloaded, from 0 to 1. */
    static native void updateProgress(float part);

    /** How an update goes: one of the numbers below (src/android.rs has them too). */
    static native void updateStatus(int status);

    private static final int UPDATE_ASKING = 0, UPDATE_CANCELLED = 1;
    private static final int UPDATE_NOT_DOWNLOADED = 2, UPDATE_NOT_INSTALLED = 3;

    /** The game on screen, for UpdateNews to find. */
    private static MainActivity current;

    /** Android's question whether to update, while the game isn't in front to show it. */
    private Intent question;
    private boolean inFront;

    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        try {
            // Where the game keeps its settings, statistics and the game in progress.
            Os.setenv("CAPSIZE_DIR", getFilesDir().getPath(), true);
        } catch (ErrnoException e) {
            // The game still plays, but can't remember anything.
        }
        setDensity(getResources().getDisplayMetrics().density);
        GameSurface game = new GameSurface(this);
        FrameLayout frame = new FrameLayout(this);
        frame.setBackgroundResource(R.color.dark_sea);
        frame.addView(game);
        // Keep the game clear of the clock, the camera and the navigation bar.
        frame.setOnApplyWindowInsetsListener((view, insets) -> {
            if (Build.VERSION.SDK_INT >= 30) {
                Insets bars = insets.getInsets(
                        WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
                view.setPadding(bars.left, bars.top, bars.right, bars.bottom);
            }
            return insets;
        });
        setContentView(frame);
        game.requestFocus();
        QuadNative.activityOnCreate(this);
        current = this;
    }

    @Override
    public void onConfigurationChanged(Configuration now) {
        super.onConfigurationChanged(now);
        // A foldable's two screens can differ, and the size of everything is a phone setting.
        setDensity(getResources().getDisplayMetrics().density);
    }

    @Override
    protected void onResume() {
        super.onResume();
        QuadNative.activityOnResume();
        inFront = true;
        askToInstall();
    }

    @Override
    protected void onPause() {
        super.onPause();
        inFront = false;
        QuadNative.activityOnPause(); // this also silences the music
    }

    @Override
    protected void onDestroy() {
        super.onDestroy();
        QuadNative.activityOnDestroy();
        // The game is saved after every move, and its library can't be started twice in one
        // process, so end the process as well.
        System.exit(0);
    }

    // miniquad looks these up by name. The game never uses the keyboard or full screen.
    public void setFullScreen(boolean on) {}

    public void showKeyboard(boolean show) {}

    // miniquad looks these up by name too: copying and pasting a deal's number.
    public void setClipboardText(String text) {
        runOnUiThread(() -> {
            ClipboardManager clipboard = (ClipboardManager) getSystemService(CLIPBOARD_SERVICE);
            clipboard.setPrimaryClip(ClipData.newPlainText("MoBe Capsize", text));
        });
    }

    public String getClipboardText() {
        try {
            ClipboardManager clipboard = (ClipboardManager) getSystemService(CLIPBOARD_SERVICE);
            ClipData clip = clipboard.getPrimaryClip();
            if (clip == null || clip.getItemCount() == 0) {
                return null;
            }
            CharSequence text = clip.getItemAt(0).coerceToText(this);
            return text == null ? null : text.toString();
        } catch (RuntimeException e) {
            return null; // the phone won't let the game read it
        }
    }

    // The game calls these three (src/android.rs) to update itself.

    /** Read the file about the latest release. */
    public void checkForUpdate(String url) {
        new Thread(() -> {
            byte[] answer = null;
            try (InputStream in = open(url)) {
                ByteArrayOutputStream all = new ByteArrayOutputStream();
                copy(in, all, 0);
                answer = all.toByteArray();
            } catch (IOException | RuntimeException e) {
                // Most likely, there's no internet.
            }
            updateChecked(answer);
        }).start();
    }

    /** Download a new version of the app and hand it to Android, which asks the player. */
    public void installUpdate(String url, long size) {
        new Thread(() -> {
            PackageInstaller installer = getPackageManager().getPackageInstaller();
            int id = -1;
            int problem = UPDATE_NOT_INSTALLED;
            try {
                for (PackageInstaller.SessionInfo left : installer.getMySessions()) {
                    installer.abandonSession(left.getSessionId()); // from an earlier try
                }
                PackageInstaller.SessionParams params = new PackageInstaller.SessionParams(
                        PackageInstaller.SessionParams.MODE_FULL_INSTALL);
                params.setAppPackageName(getPackageName());
                params.setSize(size);
                id = installer.createSession(params);
                try (PackageInstaller.Session session = installer.openSession(id)) {
                    problem = UPDATE_NOT_DOWNLOADED;
                    try (InputStream in = open(url);
                            OutputStream out = session.openWrite("game", 0, size)) {
                        if (copy(in, out, size) != size) {
                            throw new IOException("The download stopped early.");
                        }
                        session.fsync(out);
                    }
                    problem = UPDATE_NOT_INSTALLED;
                    // Android adds its answer to this message, so it has to be changeable.
                    int flags = PendingIntent.FLAG_UPDATE_CURRENT
                            | (Build.VERSION.SDK_INT >= 31 ? PendingIntent.FLAG_MUTABLE : 0);
                    Intent news = new Intent(this, UpdateNews.class);
                    session.commit(PendingIntent.getBroadcast(this, 0, news, flags).getIntentSender());
                }
            } catch (IOException | RuntimeException e) {
                Log.w("Capsize", "The update failed", e);
                if (id != -1) {
                    try {
                        installer.abandonSession(id);
                    } catch (RuntimeException gone) {
                        // It has ended already.
                    }
                }
                updateStatus(problem);
            }
        }).start();
    }

    /** Show a page in the browser. */
    public void openPage(String url) {
        runOnUiThread(() -> {
            try {
                startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(url)));
            } catch (ActivityNotFoundException e) {
                // There is no browser.
            }
        });
    }

    private static InputStream open(String url) throws IOException {
        HttpURLConnection connection = (HttpURLConnection) new URL(url).openConnection();
        connection.setConnectTimeout(15000);
        connection.setReadTimeout(30000);
        connection.setRequestProperty("User-Agent", "MoBe-Capsize"); // GitHub wants a name
        return connection.getInputStream(); // this fails if the answer isn't OK
    }

    /** Copy everything, telling the game how far it is if the size is known. */
    private static long copy(InputStream in, OutputStream out, long size) throws IOException {
        byte[] part = new byte[65536];
        long done = 0;
        for (int n; (n = in.read(part)) > 0; ) {
            out.write(part, 0, n);
            done += n;
            if (size > 0) {
                updateProgress(Math.min((float) done / size, 1f));
            }
        }
        return done;
    }

    /**
     * What Android says about installing an update. Only Android can send it: the manifest
     * doesn't let other apps.
     */
    public static class UpdateNews extends BroadcastReceiver {
        @Override
        public void onReceive(Context context, Intent news) {
            MainActivity game = current;
            if (game == null) {
                return; // the game was closed in the meantime
            }
            int status = news.getIntExtra(
                    PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
            if (status == PackageInstaller.STATUS_PENDING_USER_ACTION) {
                game.question = news.getParcelableExtra(Intent.EXTRA_INTENT);
                updateStatus(UPDATE_ASKING);
                game.askToInstall();
            } else if (status == PackageInstaller.STATUS_FAILURE_ABORTED) {
                updateStatus(UPDATE_CANCELLED);
            } else if (status != PackageInstaller.STATUS_SUCCESS) {
                Log.w("Capsize", "Not installed: "
                        + news.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE));
                updateStatus(UPDATE_NOT_INSTALLED);
            }
        }
    }

    /** Show Android's question. That only works while the game is in front. */
    private void askToInstall() {
        if (inFront && question != null) {
            Intent ask = question;
            question = null;
            startActivity(ask);
        }
    }

    /** Where the game is drawn, and where touches arrive. */
    static class GameSurface extends SurfaceView implements SurfaceHolder.Callback {
        private static final int MOVED = 0, ENDED = 1, STARTED = 2;

        private final Activity activity;

        GameSurface(Context context) {
            super(context);
            activity = (Activity) context;
            getHolder().addCallback(this);
            setFocusable(true);
            setFocusableInTouchMode(true);
        }

        @Override
        public void surfaceCreated(SurfaceHolder holder) {
            Surface surface = holder.getSurface();
            if (Build.VERSION.SDK_INT >= 30) {
                // 60 pictures a second are plenty for cards, and spare the battery.
                surface.setFrameRate(60f, Surface.FRAME_RATE_COMPATIBILITY_DEFAULT);
            }
            QuadNative.surfaceOnSurfaceCreated(surface);
        }

        @Override
        public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {
            QuadNative.surfaceOnSurfaceChanged(holder.getSurface(), width, height);
        }

        @Override
        public void surfaceDestroyed(SurfaceHolder holder) {
            QuadNative.surfaceOnSurfaceDestroyed(holder.getSurface());
        }

        @Override
        public boolean onTouchEvent(MotionEvent event) {
            switch (event.getActionMasked()) {
                case MotionEvent.ACTION_DOWN:
                case MotionEvent.ACTION_POINTER_DOWN:
                    send(event, event.getActionIndex(), STARTED);
                    break;
                case MotionEvent.ACTION_UP:
                case MotionEvent.ACTION_POINTER_UP:
                    send(event, event.getActionIndex(), ENDED);
                    break;
                case MotionEvent.ACTION_MOVE:
                    for (int i = 0; i < event.getPointerCount(); i++) {
                        send(event, i, MOVED);
                    }
                    break;
                case MotionEvent.ACTION_CANCEL:
                    for (int i = 0; i < event.getPointerCount(); i++) {
                        send(event, i, ENDED); // let go of whatever is held
                    }
                    break;
                default:
                    break;
            }
            return true;
        }

        /** Only the first finger plays: a second one would pull the held card about. */
        private void send(MotionEvent event, int index, int phase) {
            if (event.getPointerId(index) == 0) {
                QuadNative.surfaceOnTouch(0, phase, event.getX(index), event.getY(index));
            }
        }

        @Override
        public boolean onKeyDown(int key, KeyEvent event) {
            return key == KeyEvent.KEYCODE_BACK || super.onKeyDown(key, event);
        }

        @Override
        public boolean onKeyUp(int key, KeyEvent event) {
            if (key != KeyEvent.KEYCODE_BACK) {
                return super.onKeyUp(key, event);
            }
            if (canGoBack()) {
                QuadNative.surfaceOnKeyDown(key);
                QuadNative.surfaceOnKeyUp(key);
            } else {
                activity.moveTaskToBack(true);
            }
            return true;
        }
    }
}
