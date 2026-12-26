package io.github.mobereal.capsize;

import android.app.Activity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.res.Configuration;
import android.graphics.Insets;
import android.os.Build;
import android.os.Bundle;
import android.system.ErrnoException;
import android.system.Os;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.View;
import android.view.WindowInsets;
import android.widget.FrameLayout;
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
    }

    @Override
    protected void onPause() {
        super.onPause();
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
