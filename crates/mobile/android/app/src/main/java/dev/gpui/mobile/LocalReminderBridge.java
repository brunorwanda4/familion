package dev.gpui.mobile;

import android.app.AlarmManager;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.os.Build;
import android.util.Log;

import androidx.annotation.NonNull;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

public final class LocalReminderBridge {

    private static final String TAG = "FamilionReminders";
    private static final String PREFS_NAME = "familion_local_reminders";
    private static final String KEY_REMINDERS_JSON = "reminders_json";
    private static final int BASE_REQUEST_CODE = 100000;

    private LocalReminderBridge() {
    }

    public static void syncReminders(@NonNull Context context, @NonNull String remindersJson) {
        Context appContext = context.getApplicationContext();
        NotificationChannels.ensureChannels(appContext);

        cancelStoredAlarms(appContext);

        AlarmManager alarmManager =
                (AlarmManager) appContext.getSystemService(Context.ALARM_SERVICE);
        if (alarmManager == null) {
            return;
        }

        JSONArray incoming;
        try {
            incoming = new JSONArray(remindersJson);
        } catch (JSONException err) {
            Log.w(TAG, "Invalid reminder sync payload", err);
            return;
        }

        long nowMs = System.currentTimeMillis();
        JSONArray active = new JSONArray();
        for (int i = 0; i < incoming.length(); i++) {
            JSONObject obj = incoming.optJSONObject(i);
            if (obj == null) {
                continue;
            }
            long triggerAt = obj.optLong("trigger_at_epoch_ms", 0L);
            if (triggerAt <= nowMs) {
                continue;
            }
            if (scheduleSingleAlarm(appContext, alarmManager, obj, triggerAt)) {
                active.put(obj);
            }
        }

        SharedPreferences prefs = appContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE);
        prefs.edit().putString(KEY_REMINDERS_JSON, active.toString()).apply();
    }

    public static void cancelAllReminders(@NonNull Context context) {
        Context appContext = context.getApplicationContext();
        cancelStoredAlarms(appContext);
        SharedPreferences prefs = appContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE);
        prefs.edit().remove(KEY_REMINDERS_JSON).apply();
    }

    public static void rescheduleAll(@NonNull Context context) {
        Context appContext = context.getApplicationContext();
        NotificationChannels.ensureChannels(appContext);

        SharedPreferences prefs = appContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE);
        String saved = prefs.getString(KEY_REMINDERS_JSON, null);
        if (saved == null || saved.trim().isEmpty()) {
            return;
        }
        syncReminders(appContext, saved);
    }

    private static void cancelStoredAlarms(@NonNull Context appContext) {
        AlarmManager alarmManager =
                (AlarmManager) appContext.getSystemService(Context.ALARM_SERVICE);
        if (alarmManager == null) {
            return;
        }
        SharedPreferences prefs = appContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE);
        String saved = prefs.getString(KEY_REMINDERS_JSON, null);
        if (saved == null || saved.trim().isEmpty()) {
            return;
        }

        try {
            JSONArray previous = new JSONArray(saved);
            for (int i = 0; i < previous.length(); i++) {
                JSONObject obj = previous.optJSONObject(i);
                if (obj == null) {
                    continue;
                }
                int id = obj.optInt("id", i + 1);
                Intent intent = new Intent(appContext, ReminderAlarmReceiver.class);
                intent.setAction("rw.umuryango.app.REMINDER_ALARM_" + id);
                PendingIntent pi = PendingIntent.getBroadcast(
                        appContext,
                        BASE_REQUEST_CODE + (id & 0x0FFFFFFF),
                        intent,
                        PendingIntent.FLAG_NO_CREATE | PendingIntent.FLAG_IMMUTABLE
                );
                if (pi != null) {
                    alarmManager.cancel(pi);
                    pi.cancel();
                }
            }
        } catch (JSONException ignored) {
        }
    }

    private static boolean scheduleSingleAlarm(
            @NonNull Context appContext,
            @NonNull AlarmManager alarmManager,
            @NonNull JSONObject obj,
            long triggerAtMs
    ) {
        int id = obj.optInt("id", 0);
        if (id <= 0) {
            return false;
        }
        String channel = obj.optString("channel", NotificationChannels.CHANNEL_PLANS_REMINDERS);
        String title = obj.optString("title", "Familion");
        String body = obj.optString("body", "");
        if (body.trim().isEmpty()) {
            return false;
        }
        String targetScreen = obj.optString("target_screen", "projects");
        String itemId = obj.optString("item_id", "");

        Intent intent = new Intent(appContext, ReminderAlarmReceiver.class);
        intent.setAction("rw.umuryango.app.REMINDER_ALARM_" + id);
        intent.putExtra("notification_id", id);
        intent.putExtra("channel", channel);
        intent.putExtra("title", title);
        intent.putExtra("body", body);
        intent.putExtra(NotificationChannels.EXTRA_TARGET_SCREEN, targetScreen);
        intent.putExtra(NotificationChannels.EXTRA_ITEM_ID, itemId);

        int requestCode = BASE_REQUEST_CODE + (id & 0x0FFFFFFF);
        PendingIntent pendingIntent = PendingIntent.getBroadcast(
                appContext,
                requestCode,
                intent,
                PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE
        );

        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                if (alarmManager.canScheduleExactAlarms()) {
                    alarmManager.setExactAndAllowWhileIdle(
                            AlarmManager.RTC_WAKEUP,
                            triggerAtMs,
                            pendingIntent
                    );
                } else {
                    alarmManager.setAndAllowWhileIdle(
                            AlarmManager.RTC_WAKEUP,
                            triggerAtMs,
                            pendingIntent
                    );
                }
            } else if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) {
                alarmManager.setExactAndAllowWhileIdle(
                        AlarmManager.RTC_WAKEUP,
                        triggerAtMs,
                        pendingIntent
                );
            } else {
                alarmManager.setExact(AlarmManager.RTC_WAKEUP, triggerAtMs, pendingIntent);
            }
            return true;
        } catch (SecurityException err) {
            Log.w(TAG, "Exact alarm denied, falling back to inexact allowWhileIdle", err);
            alarmManager.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, triggerAtMs, pendingIntent);
            return true;
        } catch (RuntimeException err) {
            Log.e(TAG, "Failed to schedule local reminder alarm", err);
            return false;
        }
    }
}
