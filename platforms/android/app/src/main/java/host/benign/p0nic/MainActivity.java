package host.benign.p0nic;

import android.app.NativeActivity;
import android.content.res.Configuration;
import android.graphics.Insets;
import android.os.Build;
import android.os.Bundle;
import android.util.DisplayMetrics;
import android.view.DisplayCutout;
import android.view.RoundedCorner;
import android.view.View;
import android.view.Window;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;

/**
 * Full-screen edge-to-edge NativeActivity host for P0NIC.
 * Keeps the display awake during arena runs, renders across punch-hole cutouts,
 * and pushes live WindowInsets (cutout + gesture/system-bar + rounded-corner
 * safe margins) into Rust so UI controls clear device edges without letterboxing
 * the 3D arena.
 */
public class MainActivity extends NativeActivity {
    private static volatile boolean nativeLibLoaded = false;

    static {
        ensureNativeLoaded();
    }

    private static void ensureNativeLoaded() {
        if (!nativeLibLoaded) {
            try {
                System.loadLibrary("p0nic");
                nativeLibLoaded = true;
            } catch (UnsatisfiedLinkError ignored) {
                // NativeActivity will still dlopen libp0nic.so in super.onCreate();
                // we retry before pushing insets once the window is attached.
            }
        }
    }

    private static native void nativeSetSafeAreaInsets(
            int winW, int winH, int top, int right, int bottom, int left);

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        ensureNativeLoaded();
        Window window = getWindow();
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            WindowManager.LayoutParams attrs = window.getAttributes();
            attrs.layoutInDisplayCutoutMode =
                    WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS;
            window.setAttributes(attrs);
        } else if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            WindowManager.LayoutParams attrs = window.getAttributes();
            attrs.layoutInDisplayCutoutMode =
                    WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
            window.setAttributes(attrs);
        }
        installInsetsListener(window.getDecorView());
        applyImmersiveMode();
        requestSafeAreaSync();
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (hasFocus) {
            applyImmersiveMode();
            requestSafeAreaSync();
        }
    }

    @Override
    public void onConfigurationChanged(Configuration newConfig) {
        super.onConfigurationChanged(newConfig);
        applyImmersiveMode();
        requestSafeAreaSync();
    }

    private void installInsetsListener(View decor) {
        decor.setOnApplyWindowInsetsListener((view, insets) -> {
            publishSafeArea(view, insets);
            return view.onApplyWindowInsets(insets);
        });
        decor.addOnLayoutChangeListener((view, l, t, r, b, ol, ot, or, ob) -> {
            if ((r - l) != (or - ol) || (b - t) != (ob - ot)) {
                WindowInsets current = view.getRootWindowInsets();
                if (current != null) {
                    publishSafeArea(view, current);
                }
            }
        });
    }

    private void requestSafeAreaSync() {
        View decor = getWindow().getDecorView();
        decor.post(() -> {
            WindowInsets current = decor.getRootWindowInsets();
            if (current != null) {
                publishSafeArea(decor, current);
            }
            decor.requestApplyInsets();
        });
    }

    private static int cornerRadius(RoundedCorner corner) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S && corner != null) {
            return Math.max(0, corner.getRadius());
        }
        return 0;
    }

    @SuppressWarnings("deprecation")
    private void publishSafeArea(View view, WindowInsets insets) {
        int winW = view.getWidth();
        int winH = view.getHeight();
        if (winW <= 0 || winH <= 0) {
            DisplayMetrics dm = getResources().getDisplayMetrics();
            winW = dm.widthPixels;
            winH = dm.heightPixels;
        }
        if (winW <= 0 || winH <= 0) {
            return;
        }

        boolean portrait = winH >= winW;
        int top = 0;
        int right = 0;
        int bottom = 0;
        int left = 0;

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            Insets cutout = insets.getInsets(WindowInsets.Type.displayCutout());
            Insets gestures = insets.getInsets(WindowInsets.Type.mandatorySystemGestures());
            Insets statusBars = insets.getInsetsIgnoringVisibility(WindowInsets.Type.statusBars());
            Insets navBars = insets.getInsetsIgnoringVisibility(WindowInsets.Type.navigationBars());

            if (portrait) {
                // Portrait phones have generous height (~830 logical px): clear the
                // camera punch-hole, status bar band, and bottom gesture/nav zone.
                top = Math.max(cutout.top, Math.max(gestures.top, statusBars.top));
                int navBottom = Math.min(navBars.bottom, winH / 14);
                bottom = Math.max(cutout.bottom, Math.max(gestures.bottom, navBottom));
                left = Math.max(cutout.left, Math.min(navBars.left, winW / 14));
                right = Math.max(cutout.right, Math.min(navBars.right, winW / 14));
            } else {
                // Landscape height is tight (~374 logical px): never spend vertical
                // space on hidden status bars; clear side cutouts and the bottom pill.
                top = cutout.top;
                int gestBottom = Math.min(gestures.bottom, winH / 16);
                bottom = Math.max(cutout.bottom, gestBottom);
                int navLeft = Math.min(navBars.left, winW / 12);
                int navRight = Math.min(navBars.right, winW / 12);
                left = Math.max(cutout.left, navLeft);
                right = Math.max(cutout.right, navRight);
            }

            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                int tl = cornerRadius(insets.getRoundedCorner(RoundedCorner.POSITION_TOP_LEFT));
                int tr = cornerRadius(insets.getRoundedCorner(RoundedCorner.POSITION_TOP_RIGHT));
                int bl = cornerRadius(insets.getRoundedCorner(RoundedCorner.POSITION_BOTTOM_LEFT));
                int br = cornerRadius(insets.getRoundedCorner(RoundedCorner.POSITION_BOTTOM_RIGHT));
                int topCorner = Math.min(Math.max(tl, tr) / 3, winH / 32);
                int bottomCorner = Math.min(Math.max(bl, br) / 3, winH / 32);
                int sideCorner = Math.min(Math.max(Math.max(tl, tr), Math.max(bl, br)) / 3, winW / 32);
                if (portrait) {
                    top = Math.max(top, topCorner);
                    bottom = Math.max(bottom, bottomCorner);
                } else {
                    left = Math.max(left, sideCorner);
                    right = Math.max(right, sideCorner);
                    bottom = Math.max(bottom, bottomCorner);
                }
            }
        } else if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            DisplayCutout cutout = insets.getDisplayCutout();
            if (cutout != null) {
                top = cutout.getSafeInsetTop();
                right = cutout.getSafeInsetRight();
                bottom = cutout.getSafeInsetBottom();
                left = cutout.getSafeInsetLeft();
            }
            if (portrait) {
                top = Math.max(top, Math.min(insets.getStableInsetTop(), winH / 14));
                bottom = Math.max(bottom, Math.min(insets.getStableInsetBottom(), winH / 14));
            } else {
                left = Math.max(left, Math.min(insets.getStableInsetLeft(), winW / 12));
                right = Math.max(right, Math.min(insets.getStableInsetRight(), winW / 12));
                bottom = Math.max(bottom, Math.min(insets.getStableInsetBottom(), winH / 16));
            }
        } else if (portrait) {
            top = Math.min(insets.getStableInsetTop(), winH / 16);
            bottom = Math.min(insets.getStableInsetBottom(), winH / 16);
        }

        ensureNativeLoaded();
        try {
            nativeSetSafeAreaInsets(winW, winH, top, right, bottom, left);
        } catch (UnsatisfiedLinkError ignored) {
            // Native library not yet linked; next focus/layout event will retry.
        }
    }

    @SuppressWarnings("deprecation")
    private void applyImmersiveMode() {
        Window window = getWindow();
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            window.setDecorFitsSystemWindows(false);
            WindowInsetsController controller = window.getInsetsController();
            if (controller != null) {
                controller.hide(WindowInsets.Type.statusBars() | WindowInsets.Type.navigationBars());
                controller.setSystemBarsBehavior(
                        WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
            }
        } else {
            View decor = window.getDecorView();
            decor.setSystemUiVisibility(
                    View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                            | View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                            | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                            | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                            | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                            | View.SYSTEM_UI_FLAG_FULLSCREEN);
        }
    }
}
