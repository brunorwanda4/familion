package dev.gpui.mobile;

import android.Manifest;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.provider.Settings;
import android.util.Log;
import android.view.KeyEvent;
import android.view.WindowManager;

import androidx.activity.OnBackPressedCallback;
import androidx.activity.OnBackPressedDispatcher;
import androidx.activity.OnBackPressedDispatcherOwner;
import androidx.annotation.NonNull;
import androidx.core.app.ActivityCompat;
import androidx.core.app.NotificationManagerCompat;
import androidx.core.content.ContextCompat;
import androidx.core.content.FileProvider;
import androidx.core.view.WindowCompat;
import androidx.core.view.WindowInsetsControllerCompat;
import androidx.lifecycle.Lifecycle;
import androidx.lifecycle.LifecycleOwner;
import androidx.lifecycle.LifecycleRegistry;

import com.google.firebase.FirebaseApp;
import com.google.firebase.messaging.FirebaseMessaging;

import java.io.File;
import java.io.IOException;

public class MainActivity extends GpuiActivity implements LifecycleOwner, OnBackPressedDispatcherOwner {

    private static final String TAG = "Familion";
    private static final int REQ_POST_NOTIFICATIONS = 9021;
    private boolean keepScreenOnRequested;
    private final LifecycleRegistry mLifecycleRegistry = new LifecycleRegistry(this);
    private final OnBackPressedDispatcher mBackPressedDispatcher = new OnBackPressedDispatcher(new Runnable() {
        @Override
        public void run() {
            MainActivity.super.onBackPressed();
        }
    });

    @NonNull
    @Override
    public Lifecycle getLifecycle() {
        return mLifecycleRegistry;
    }

    @NonNull
    @Override
    public OnBackPressedDispatcher getOnBackPressedDispatcher() {
        return mBackPressedDispatcher;
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        mLifecycleRegistry.handleLifecycleEvent(Lifecycle.Event.ON_CREATE);

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            mBackPressedDispatcher.setOnBackInvokedDispatcher(getOnBackInvokedDispatcher());
        }

        mBackPressedDispatcher.addCallback(this, new OnBackPressedCallback(true) {
            @Override
            public void handleOnBackPressed() {
                if (!nativeOnBack()) {
                    setEnabled(false);
                    mBackPressedDispatcher.onBackPressed();
                    setEnabled(true);
                }
            }
        });

        super.onCreate(savedInstanceState);
        handleSmsIntent(getIntent(), false);
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        handleSmsIntent(intent, true);
    }

    private void handleSmsIntent(Intent intent, boolean deliverLive) {
        if (intent == null) {
            return;
        }
        String sharedText = extractSharedText(intent);
        if (sharedText != null && !sharedText.trim().isEmpty()) {
            String fp = SmsCaptureBridge.handleSharedSmsText(this, sharedText);
            if (fp != null && !fp.isEmpty()) {
                if (deliverLive) {
                    try {
                        SmsCaptureBridge.nativeOnSmsAction(fp, "personal");
                    } catch (UnsatisfiedLinkError ignored) {
                        SmsCaptureBridge.storeLaunchAction(fp, "personal");
                    }
                } else {
                    SmsCaptureBridge.storeLaunchAction(fp, "personal");
                }
            }
            return;
        }
        String fp = intent.getStringExtra(SmsCaptureBridge.EXTRA_SMS_ID);
        if (fp != null && !fp.trim().isEmpty()) {
            String scope = intent.getStringExtra(SmsCaptureBridge.EXTRA_SMS_SCOPE);
            String resolvedScope = scope != null && !scope.trim().isEmpty() ? scope.trim() : "personal";
            if (deliverLive) {
                try {
                    SmsCaptureBridge.nativeOnSmsAction(fp.trim(), resolvedScope);
                } catch (UnsatisfiedLinkError ignored) {
                    SmsCaptureBridge.storeLaunchAction(fp.trim(), resolvedScope);
                }
            } else {
                SmsCaptureBridge.storeLaunchAction(fp.trim(), resolvedScope);
            }
        }
    }

    private static String extractSharedText(Intent intent) {
        String action = intent.getAction();
        if (Intent.ACTION_SEND.equals(action)
                && intent.getType() != null
                && intent.getType().startsWith("text/")) {
            return intent.getStringExtra(Intent.EXTRA_TEXT);
        }
        if (Intent.ACTION_PROCESS_TEXT.equals(action)) {
            CharSequence cs = intent.getCharSequenceExtra(Intent.EXTRA_PROCESS_TEXT);
            return cs != null ? cs.toString() : null;
        }
        return null;
    }

    @Override
    protected void onStart() {
        super.onStart();
        mLifecycleRegistry.handleLifecycleEvent(Lifecycle.Event.ON_START);
    }

    @Override
    protected void onResume() {
        super.onResume();
        mLifecycleRegistry.handleLifecycleEvent(Lifecycle.Event.ON_RESUME);
        updateKeepScreenOn();
    }

    @Override
    protected void onPause() {
        getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        mLifecycleRegistry.handleLifecycleEvent(Lifecycle.Event.ON_PAUSE);
        super.onPause();
    }

    public void setKeepScreenOn(boolean on) {
        keepScreenOnRequested = on;
        runOnUiThread(this::updateKeepScreenOn);
    }

    private void updateKeepScreenOn() {
        if (keepScreenOnRequested) {
            getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        } else {
            getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        }
    }

    public void setSystemBarsContrast(boolean darkIcons) {
        runOnUiThread(() -> {
            WindowInsetsControllerCompat controller =
                    WindowCompat.getInsetsController(getWindow(), getWindow().getDecorView());
            if (controller != null) {
                controller.setAppearanceLightStatusBars(darkIcons);
                controller.setAppearanceLightNavigationBars(darkIcons);
            }
        });
    }

    public int requestInstallUpdate(String apkPath) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O
                && !getPackageManager().canRequestPackageInstalls()) {
            runOnUiThread(() -> {
                Intent intent = new Intent(
                        Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                        Uri.parse("package:" + getPackageName()));
                intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                startActivity(intent);
            });
            return 1;
        }

        try {
            File apk = new File(apkPath).getCanonicalFile();
            File updateDir = new File(getCacheDir(), "updates").getCanonicalFile();
            if (!apk.isFile() || !apk.getPath().startsWith(updateDir.getPath() + File.separator)) {
                return -1;
            }
            Uri uri = FileProvider.getUriForFile(
                    this, getPackageName() + ".fileprovider", apk);
            runOnUiThread(() -> {
                Intent intent = new Intent(Intent.ACTION_VIEW);
                intent.setDataAndType(uri, "application/vnd.android.package-archive");
                intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_ACTIVITY_NEW_TASK);
                startActivity(intent);
            });
            return 0;
        } catch (IOException | RuntimeException error) {
            Log.e(TAG, "Failed to launch APK update installer", error);
            return -1;
        }
    }

    public String updateCachePath() {
        return new File(getCacheDir(), "updates").getAbsolutePath();
    }

    public void openExternalUrl(String url) {
        if (url == null || url.trim().isEmpty()) {
            return;
        }
        final String target = url.trim();
        runOnUiThread(() -> {
            try {
                Intent intent = new Intent(Intent.ACTION_VIEW, Uri.parse(target));
                intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                startActivity(intent);
            } catch (RuntimeException error) {
                Log.e(TAG, "Failed to open external URL: " + target, error);
            }
        });
    }

    public void launchGoogleSignIn(String webClientId) {
        GoogleAuthBridge.signIn(this, webClientId);
    }

    public boolean hasNotificationPermission() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            return ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS)
                    == PackageManager.PERMISSION_GRANTED;
        }
        return NotificationManagerCompat.from(this).areNotificationsEnabled();
    }

    public void requestNotificationPermission() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            if (hasNotificationPermission()) {
                GpuiActivity.notifyPermissionResult(true);
                return;
            }
            runOnUiThread(() -> ActivityCompat.requestPermissions(
                    this,
                    new String[]{Manifest.permission.POST_NOTIFICATIONS},
                    REQ_POST_NOTIFICATIONS
            ));
        } else {
            GpuiActivity.notifyPermissionResult(hasNotificationPermission());
        }
    }

    @Override
    public void onRequestPermissionsResult(
            int requestCode,
            @NonNull String[] permissions,
            @NonNull int[] grantResults
    ) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults);
        if (requestCode == REQ_POST_NOTIFICATIONS) {
            boolean granted = grantResults.length > 0
                    && grantResults[0] == PackageManager.PERMISSION_GRANTED;
            GpuiActivity.notifyPermissionResult(granted);
        }
    }

    public boolean hasSmsPermission() {
        return true;
    }

    public void requestSmsPermission() {
        try {
            SmsCaptureBridge.nativeOnSmsPermissionResult(true);
        } catch (UnsatisfiedLinkError ignored) {
        }
    }

    public void syncSmsCaptureConfig(String configJson) {
        SmsCaptureBridge.saveConfigJson(this, configJson != null ? configJson : "");
    }

    public String takePendingSmsJson() {
        return SmsCaptureBridge.takePendingJson(this);
    }

    public void removePendingSms(String fingerprint) {
        if (fingerprint != null && !fingerprint.isEmpty()) {
            SmsCaptureBridge.removePending(this, fingerprint);
        }
    }

    public String consumeLaunchSmsActionJson() {
        return SmsCaptureBridge.takeLaunchActionJson();
    }

    public void fetchFcmToken() {
        try {
            if (FirebaseApp.getApps(this).isEmpty()) {
                return;
            }
            FirebaseMessaging.getInstance().getToken().addOnCompleteListener(task -> {
                if (task.isSuccessful()) {
                    String token = task.getResult();
                    if (token != null && !token.trim().isEmpty()) {
                        GpuiActivity.notifyFcmToken(token.trim());
                    }
                }
            });
        } catch (Throwable err) {
            Log.d(TAG, "FCM token retrieval skipped (Firebase not configured): " + err.getMessage());
        }
    }

    public void syncLocalReminders(String remindersJson) {
        LocalReminderBridge.syncReminders(this, remindersJson != null ? remindersJson : "[]");
    }

    public void cancelAllLocalReminders() {
        LocalReminderBridge.cancelAllReminders(this);
    }

    public String consumePendingNotificationTapJson() {
        return GpuiActivity.takePendingNotificationTapJson();
    }

    @Override
    protected void onStop() {
        mLifecycleRegistry.handleLifecycleEvent(Lifecycle.Event.ON_STOP);
        super.onStop();
    }

    @Override
    protected void onDestroy() {
        mLifecycleRegistry.handleLifecycleEvent(Lifecycle.Event.ON_DESTROY);
        super.onDestroy();
    }

    @Override
    public void onBackPressed() {
        if (mBackPressedDispatcher.hasEnabledCallbacks()) {
            mBackPressedDispatcher.onBackPressed();
        } else {
            super.onBackPressed();
        }
    }

    @Override
    public boolean dispatchKeyEvent(KeyEvent event) {
        if (event.getKeyCode() == KeyEvent.KEYCODE_BACK) {
            if (event.getAction() == KeyEvent.ACTION_UP) {
                mBackPressedDispatcher.onBackPressed();
            }
            return true;
        }
        return super.dispatchKeyEvent(event);
    }

    @Override
    public native boolean nativeOnBack();
}
