package dev.gpui.mobile;

import android.Manifest;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.os.Build;
import android.util.Log;

import androidx.annotation.NonNull;
import androidx.annotation.Nullable;
import androidx.core.app.NotificationCompat;
import androidx.core.app.NotificationManagerCompat;
import androidx.core.content.ContextCompat;

import rw.umuryango.app.R;

public final class NotificationChannels {

    private static final String TAG = "FamilionNotify";

    public static final String CHANNEL_FAMILY_APPROVALS = "family_approvals";
    public static final String CHANNEL_MONEY_ACTIVITY = "money_activity";
    public static final String CHANNEL_PLANS_REMINDERS = "plans_reminders";
    public static final String CHANNEL_SYSTEM_UPDATES = "system_updates";
    public static final String CHANNEL_MONEY_SMS = "money_sms";

    public static final String EXTRA_TARGET_SCREEN = "target_screen";
    public static final String EXTRA_ITEM_ID = "item_id";

    private static final int ACCENT_COLOR_HEX = 0xFFBA181B;

    private NotificationChannels() {
    }

    public static void ensureChannels(@NonNull Context context) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) {
            return;
        }
        NotificationManager manager =
                (NotificationManager) context.getSystemService(Context.NOTIFICATION_SERVICE);
        if (manager == null) {
            return;
        }

        NotificationChannel approvals = new NotificationChannel(
                CHANNEL_FAMILY_APPROVALS,
                "Family Approvals",
                NotificationManager.IMPORTANCE_HIGH
        );
        approvals.setDescription("Join requests and custody handover confirmations");
        approvals.enableLights(true);
        approvals.setLightColor(ACCENT_COLOR_HEX);
        approvals.enableVibration(true);
        approvals.setLockscreenVisibility(Notification.VISIBILITY_PUBLIC);

        NotificationChannel money = new NotificationChannel(
                CHANNEL_MONEY_ACTIVITY,
                "Money Activity",
                NotificationManager.IMPORTANCE_DEFAULT
        );
        money.setDescription("Family income, expenses, and custody handovers");
        money.enableLights(true);
        money.setLightColor(ACCENT_COLOR_HEX);
        money.setLockscreenVisibility(Notification.VISIBILITY_PUBLIC);

        NotificationChannel plans = new NotificationChannel(
                CHANNEL_PLANS_REMINDERS,
                "Plans & Reminders",
                NotificationManager.IMPORTANCE_DEFAULT
        );
        plans.setDescription("Upcoming events, tasks, recurring bills, and loan due dates");
        plans.enableLights(true);
        plans.setLightColor(ACCENT_COLOR_HEX);
        plans.setLockscreenVisibility(Notification.VISIBILITY_PUBLIC);

        NotificationChannel system = new NotificationChannel(
                CHANNEL_SYSTEM_UPDATES,
                "System & Updates",
                NotificationManager.IMPORTANCE_LOW
        );
        system.setDescription("App updates and background sync status");
        system.setLockscreenVisibility(Notification.VISIBILITY_PUBLIC);

        NotificationChannel moneySms = new NotificationChannel(
                CHANNEL_MONEY_SMS,
                "Payments from SMS",
                NotificationManager.IMPORTANCE_HIGH
        );
        moneySms.setDescription("Detected MoMo and bank payment SMS ready to record");
        moneySms.enableLights(true);
        moneySms.setLightColor(ACCENT_COLOR_HEX);
        moneySms.enableVibration(true);
        moneySms.setLockscreenVisibility(Notification.VISIBILITY_PUBLIC);

        manager.createNotificationChannel(approvals);
        manager.createNotificationChannel(money);
        manager.createNotificationChannel(plans);
        manager.createNotificationChannel(system);
        manager.createNotificationChannel(moneySms);
    }

    @NonNull
    public static String normalizeChannel(@Nullable String raw) {
        if (raw == null) {
            return CHANNEL_MONEY_ACTIVITY;
        }
        switch (raw.trim()) {
            case CHANNEL_FAMILY_APPROVALS:
                return CHANNEL_FAMILY_APPROVALS;
            case CHANNEL_PLANS_REMINDERS:
                return CHANNEL_PLANS_REMINDERS;
            case CHANNEL_SYSTEM_UPDATES:
                return CHANNEL_SYSTEM_UPDATES;
            case CHANNEL_MONEY_SMS:
                return CHANNEL_MONEY_SMS;
            case CHANNEL_MONEY_ACTIVITY:
            default:
                return CHANNEL_MONEY_ACTIVITY;
        }
    }

    @NonNull
    public static String normalizeTargetScreen(@Nullable String raw) {
        if (raw == null) {
            return "notifications";
        }
        String trimmed = raw.trim().toLowerCase();
        if ("projects".equals(trimmed) || "money".equals(trimmed) || "notifications".equals(trimmed)) {
            return trimmed;
        }
        return "notifications";
    }

    public static void showSystemNotification(
            @NonNull Context context,
            @Nullable String channelId,
            int notificationId,
            @Nullable String title,
            @Nullable String body,
            @Nullable String targetScreen,
            @Nullable String itemId,
            boolean highPriority
    ) {
        Context appContext = context.getApplicationContext();
        ensureChannels(appContext);

        if (Build.VERSION.SDK_INT >= 33
                && ContextCompat.checkSelfPermission(appContext, Manifest.permission.POST_NOTIFICATIONS)
                != PackageManager.PERMISSION_GRANTED) {
            return;
        }

        String resolvedChannel = normalizeChannel(channelId);
        String resolvedTarget = normalizeTargetScreen(targetScreen);
        String resolvedTitle = (title != null && !title.trim().isEmpty()) ? title.trim() : "Familion";
        String resolvedBody = (body != null) ? body.trim() : "";

        Intent tapIntent = new Intent(appContext, MainActivity.class);
        tapIntent.setAction("rw.umuryango.app.NOTIFICATION_TAP_" + notificationId);
        tapIntent.setFlags(
                Intent.FLAG_ACTIVITY_SINGLE_TOP
                        | Intent.FLAG_ACTIVITY_CLEAR_TOP
                        | Intent.FLAG_ACTIVITY_NEW_TASK
        );
        tapIntent.putExtra(EXTRA_TARGET_SCREEN, resolvedTarget);
        if (itemId != null && !itemId.trim().isEmpty()) {
            tapIntent.putExtra(EXTRA_ITEM_ID, itemId.trim());
        }

        PendingIntent pendingIntent = PendingIntent.getActivity(
                appContext,
                notificationId,
                tapIntent,
                PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE
        );

        int priority;
        if (highPriority || CHANNEL_FAMILY_APPROVALS.equals(resolvedChannel)) {
            priority = NotificationCompat.PRIORITY_HIGH;
        } else if (CHANNEL_SYSTEM_UPDATES.equals(resolvedChannel)) {
            priority = NotificationCompat.PRIORITY_LOW;
        } else {
            priority = NotificationCompat.PRIORITY_DEFAULT;
        }

        String category = CHANNEL_PLANS_REMINDERS.equals(resolvedChannel)
                ? NotificationCompat.CATEGORY_REMINDER
                : NotificationCompat.CATEGORY_MESSAGE;

        NotificationCompat.Builder builder = new NotificationCompat.Builder(appContext, resolvedChannel)
                .setSmallIcon(R.drawable.ic_launcher_foreground)
                .setColor(ContextCompat.getColor(appContext, R.color.notification_accent))
                .setContentTitle(resolvedTitle)
                .setContentText(resolvedBody)
                .setStyle(new NotificationCompat.BigTextStyle().bigText(resolvedBody))
                .setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
                .setCategory(category)
                .setPriority(priority)
                .setAutoCancel(true)
                .setContentIntent(pendingIntent);

        try {
            NotificationManagerCompat.from(appContext).notify(notificationId, builder.build());
        } catch (SecurityException err) {
            Log.w(TAG, "Notification dispatch blocked by permission", err);
        }
    }
}
