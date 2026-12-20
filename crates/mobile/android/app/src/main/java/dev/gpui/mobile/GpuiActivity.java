package dev.gpui.mobile;

import android.content.Intent;
import android.content.pm.ActivityInfo;
import android.content.pm.PackageManager;
import android.media.AudioManager;
import android.net.Uri;
import android.os.Bundle;
import android.util.Log;
import android.view.KeyEvent;

import androidx.annotation.NonNull;
import androidx.annotation.Nullable;
import androidx.core.graphics.Insets;
import androidx.core.splashscreen.SplashScreen;
import androidx.core.view.ViewCompat;
import androidx.core.view.WindowCompat;
import androidx.core.view.WindowInsetsCompat;

import org.json.JSONException;
import org.json.JSONObject;

public class GpuiActivity extends GpuiInputActivity {

    private static final String TAG = "Familion";
    private static volatile boolean sNativeLibLoaded = false;
    private static final Object PENDING_TAP_LOCK = new Object();
    @Nullable
    private static String sPendingTargetScreen = null;
    @Nullable
    private static String sPendingItemId = null;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        SplashScreen splash = SplashScreen.installSplashScreen(this);

        if (!sNativeLibLoaded) {
            try {
                ActivityInfo ai = getPackageManager().getActivityInfo(
                        getComponentName(), PackageManager.GET_META_DATA);
                String libName = ai.metaData != null
                        ? ai.metaData.getString("android.app.lib_name")
                        : null;
                if (libName != null) {
                    System.loadLibrary(libName);
                    sNativeLibLoaded = true;
                } else {
                    Log.w(TAG, "android.app.lib_name metadata missing on activity");
                }
            } catch (PackageManager.NameNotFoundException e) {
                Log.e(TAG, "Activity metadata lookup failed while loading native library", e);
            } catch (UnsatisfiedLinkError e) {
                Log.e(TAG, "Failed to load native library in GpuiActivity.onCreate", e);
            }
        }

        NotificationChannels.ensureChannels(this);
        storePendingNotificationTap(getIntent());

        splash.setKeepOnScreenCondition(() -> !isNativeReady());
        setVolumeControlStream(AudioManager.STREAM_MUSIC);

        WindowCompat.setDecorFitsSystemWindows(getWindow(), false);
        ViewCompat.setOnApplyWindowInsetsListener(getWindow().getDecorView(), (v, insets) -> {
            float density = getResources().getDisplayMetrics().density;
            if (density <= 0f) {
                density = 1f;
            }
            Insets bars = insets.getInsets(
                    WindowInsetsCompat.Type.systemBars() | WindowInsetsCompat.Type.displayCutout()
            );
            Insets ime = insets.getInsets(WindowInsetsCompat.Type.ime());
            try {
                nativeSetInsets(
                        Math.round(bars.left / density),
                        Math.round(bars.top / density),
                        Math.round(bars.right / density),
                        Math.round(bars.bottom / density),
                        Math.round(ime.bottom / density)
                );
            } catch (UnsatisfiedLinkError ignored) {
            }
            return insets;
        });

        super.onCreate(savedInstanceState);
    }

    private boolean isNativeReady() {
        if (!sNativeLibLoaded) {
            return false;
        }
        try {
            return nativeIsInitialized();
        } catch (UnsatisfiedLinkError e) {
            return false;
        }
    }

    @Override
    public boolean dispatchKeyEvent(KeyEvent event) {
        int keyCode = event.getKeyCode();
        switch (keyCode) {
            case KeyEvent.KEYCODE_VOLUME_UP:
            case KeyEvent.KEYCODE_VOLUME_DOWN:
            case KeyEvent.KEYCODE_VOLUME_MUTE:
            case KeyEvent.KEYCODE_MEDIA_PLAY:
            case KeyEvent.KEYCODE_MEDIA_PAUSE:
            case KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE:
            case KeyEvent.KEYCODE_MEDIA_NEXT:
            case KeyEvent.KEYCODE_MEDIA_PREVIOUS:
            case KeyEvent.KEYCODE_MEDIA_STOP:
            case KeyEvent.KEYCODE_HEADSETHOOK:
                return super.dispatchKeyEvent(event);
            default:
                return super.dispatchKeyEvent(event);
        }
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);

        if (intent == null) {
            return;
        }

        Uri data = intent.getData();
        if (data != null) {
            String url = data.toString();
            Log.i("GpuiActivity", "onNewIntent deeplink: " + url);
            try {
                nativeOnDeepLink(url);
            } catch (UnsatisfiedLinkError e) {
                Log.w("GpuiActivity", "nativeOnDeepLink not available yet");
            }
        }

        String targetScreen = intent.getStringExtra(NotificationChannels.EXTRA_TARGET_SCREEN);
        if (targetScreen != null && !targetScreen.trim().isEmpty()) {
            String itemId = intent.getStringExtra(NotificationChannels.EXTRA_ITEM_ID);
            notifyNotificationTap(targetScreen, itemId != null ? itemId : "");
        }
    }

    private static void storePendingNotificationTap(@Nullable Intent intent) {
        if (intent == null) {
            return;
        }
        String targetScreen = intent.getStringExtra(NotificationChannels.EXTRA_TARGET_SCREEN);
        if (targetScreen == null || targetScreen.trim().isEmpty()) {
            return;
        }
        String itemId = intent.getStringExtra(NotificationChannels.EXTRA_ITEM_ID);
        synchronized (PENDING_TAP_LOCK) {
            sPendingTargetScreen = NotificationChannels.normalizeTargetScreen(targetScreen);
            sPendingItemId = (itemId != null && !itemId.trim().isEmpty()) ? itemId.trim() : null;
        }
    }

    @NonNull
    public static String takePendingNotificationTapJson() {
        String targetScreen;
        String itemId;
        synchronized (PENDING_TAP_LOCK) {
            if (sPendingTargetScreen == null) {
                return "";
            }
            targetScreen = sPendingTargetScreen;
            itemId = sPendingItemId;
            sPendingTargetScreen = null;
            sPendingItemId = null;
        }
        try {
            JSONObject obj = new JSONObject();
            obj.put("target_screen", targetScreen);
            if (itemId != null && !itemId.isEmpty()) {
                obj.put("item_id", itemId);
            }
            return obj.toString();
        } catch (JSONException err) {
            return "";
        }
    }

    public static void notifyFcmToken(@Nullable String token) {
        if (token == null || token.trim().isEmpty()) {
            return;
        }
        try {
            nativeOnFcmToken(token.trim());
        } catch (UnsatisfiedLinkError | RuntimeException ignored) {
        }
    }

    public static void notifyPermissionResult(boolean granted) {
        try {
            nativeOnNotificationPermissionResult(granted);
        } catch (UnsatisfiedLinkError | RuntimeException ignored) {
        }
    }

    public static void notifyNotificationTap(@NonNull String targetScreen, @Nullable String itemId) {
        String normalizedTarget = NotificationChannels.normalizeTargetScreen(targetScreen);
        String cleanItemId = itemId != null ? itemId.trim() : "";
        if (sNativeLibLoaded) {
            try {
                nativeOnNotificationTap(normalizedTarget, cleanItemId);
                return;
            } catch (UnsatisfiedLinkError | RuntimeException ignored) {
            }
        }
        synchronized (PENDING_TAP_LOCK) {
            sPendingTargetScreen = normalizedTarget;
            sPendingItemId = cleanItemId.isEmpty() ? null : cleanItemId;
        }
    }

    private static native void nativeSetInsets(
            int left, int top, int right, int bottom, int imeBottom
    );

    private static native boolean nativeIsInitialized();

    private static native void nativeOnDeepLink(String url);

    private static native void nativeOnFcmToken(String token);

    private static native void nativeOnNotificationPermissionResult(boolean granted);

    private static native void nativeOnNotificationTap(String targetScreen, String itemId);

    public native boolean nativeOnBack();
}
