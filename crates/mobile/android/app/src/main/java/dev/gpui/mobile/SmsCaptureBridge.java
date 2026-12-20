package dev.gpui.mobile;

import android.Manifest;
import android.app.PendingIntent;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.ActivityInfo;
import android.content.pm.PackageManager;
import android.os.Build;
import android.util.Log;

import androidx.annotation.NonNull;
import androidx.annotation.Nullable;
import androidx.core.app.NotificationCompat;
import androidx.core.app.NotificationManagerCompat;
import androidx.core.content.ContextCompat;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.text.NumberFormat;
import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.Locale;
import java.util.TimeZone;

import rw.umuryango.app.R;

public final class SmsCaptureBridge {

    private static final String TAG = "FamilionSms";
    private static final String PREFS_NAME = "familion_sms_capture";
    private static final String KEY_CONFIG_JSON = "config_json";
    private static final String KEY_PENDING_JSON = "pending_json";
    private static final int MAX_PENDING = 200;
    private static final int SMS_NOTIF_OFFSET = 0x100000;

    public static final String EXTRA_SMS_ID = "sms_id";
    public static final String EXTRA_SMS_SCOPE = "sms_scope";
    public static final String EXTRA_NOTIF_ID = "sms_notif_id";

    private static final Object LOCK = new Object();
    private static volatile boolean sLibLoaded = false;

    @Nullable
    private static String sPendingLaunchFp = null;
    @Nullable
    private static String sPendingLaunchScope = null;

    private SmsCaptureBridge() {
    }

    public static native String nativeProcessSms(
            String sender,
            String body,
            String receivedAtIso,
            String configJson,
            String pendingJson
    );

    public static native void nativeOnSmsAction(String fingerprint, String scope);

    public static native void nativeOnSmsPermissionResult(boolean granted);

    public static boolean ensureNativeLoaded(@NonNull Context context) {
        if (sLibLoaded) {
            return true;
        }
        try {
            ComponentName cn = new ComponentName(context, MainActivity.class);
            ActivityInfo ai = context.getPackageManager()
                    .getActivityInfo(cn, PackageManager.GET_META_DATA);
            String libName = ai.metaData != null
                    ? ai.metaData.getString("android.app.lib_name")
                    : null;
            if (libName != null && !libName.isEmpty()) {
                System.loadLibrary(libName);
                sLibLoaded = true;
                return true;
            }
        } catch (Throwable err) {
            Log.w(TAG, "Unable to load native library in SMS receiver: " + err.getMessage());
        }
        return false;
    }

    public static void saveConfigJson(@NonNull Context context, @NonNull String configJson) {
        SharedPreferences prefs = context.getApplicationContext()
                .getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE);
        prefs.edit().putString(KEY_CONFIG_JSON, configJson).apply();
    }

    @NonNull
    public static String getConfigJson(@NonNull Context context) {
        SharedPreferences prefs = context.getApplicationContext()
                .getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE);
        String raw = prefs.getString(KEY_CONFIG_JSON, "");
        return raw != null ? raw : "";
    }

    public static boolean isSenderEnabledQuick(@NonNull String sender, @NonNull String configJson) {
        if (configJson.isEmpty()) {
            return false;
        }
        try {
            JSONObject cfg = new JSONObject(configJson);
            if (!cfg.optBoolean("enabled", false)) {
                return false;
            }
            JSONArray rules = cfg.optJSONArray("rules");
            if (rules == null) {
                return false;
            }
            String normSender = normalizeSender(sender);
            if (normSender.isEmpty()) {
                return false;
            }
            for (int i = 0; i < rules.length(); i++) {
                JSONObject r = rules.optJSONObject(i);
                if (r != null && r.optBoolean("enabled", false)) {
                    String m = normalizeSender(r.optString("sender_match", ""));
                    if (m.equals(normSender)) {
                        return true;
                    }
                }
            }
        } catch (JSONException ignored) {
        }
        return false;
    }

    @NonNull
    private static String normalizeSender(@NonNull String s) {
        return s.replaceAll("[\\s-]+", "").toLowerCase(Locale.ROOT);
    }

    @Nullable
    public static String handleSharedSmsText(@NonNull Context context, @NonNull String body) {
        String trimmed = body.trim();
        if (trimmed.isEmpty()) {
            return null;
        }
        Context appCtx = context.getApplicationContext();
        String configJson = getConfigJson(appCtx);
        String nowIso = nowIsoUtc();
        if (!ensureNativeLoaded(appCtx)) {
            queueRawFallback(appCtx, "", trimmed, nowIso);
            return null;
        }

        synchronized (LOCK) {
            JSONArray pendingArr = loadPendingArray(appCtx);
            String resultJson;
            try {
                resultJson = nativeProcessSms("", trimmed, nowIso, configJson, pendingArr.toString());
            } catch (UnsatisfiedLinkError err) {
                queueRawFallback(appCtx, "", trimmed, nowIso);
                return null;
            }
            if (resultJson == null || resultJson.isEmpty()) {
                return null;
            }
            try {
                JSONObject res = new JSONObject(resultJson);
                String action = res.optString("action", "skip");
                if ("new".equals(action)) {
                    JSONObject item = res.optJSONObject("item");
                    if (item != null) {
                        pendingArr.put(item);
                        trimToMax(pendingArr);
                        savePendingArray(appCtx, pendingArr);
                        return item.optString("fingerprint", null);
                    }
                } else if ("merge_into".equals(action)) {
                    String fp = res.optString("fingerprint", "");
                    JSONObject merged = res.optJSONObject("merged");
                    if (merged != null && !fp.isEmpty()) {
                        for (int i = 0; i < pendingArr.length(); i++) {
                            JSONObject existing = pendingArr.optJSONObject(i);
                            if (existing != null && fp.equals(existing.optString("fingerprint", ""))) {
                                pendingArr.put(i, merged);
                                break;
                            }
                        }
                        savePendingArray(appCtx, pendingArr);
                        return merged.optString("fingerprint", fp);
                    }
                }
            } catch (JSONException err) {
                Log.w(TAG, "Failed to parse shared SMS nativeProcessSms output", err);
            }
        }
        return null;
    }

    public static void handleIncomingSms(
            @NonNull Context context,
            @NonNull String sender,
            @NonNull String body
    ) {
        Context appCtx = context.getApplicationContext();
        String configJson = getConfigJson(appCtx);
        if (!isSenderEnabledQuick(sender, configJson)) {
            return;
        }

        String nowIso = nowIsoUtc();
        if (!ensureNativeLoaded(appCtx)) {
            queueRawFallback(appCtx, sender, body, nowIso);
            showFallbackNotification(appCtx, sender);
            return;
        }

        synchronized (LOCK) {
            JSONArray pendingArr = loadPendingArray(appCtx);
            String resultJson;
            try {
                resultJson = nativeProcessSms(sender, body, nowIso, configJson, pendingArr.toString());
            } catch (UnsatisfiedLinkError err) {
                queueRawFallback(appCtx, sender, body, nowIso);
                showFallbackNotification(appCtx, sender);
                return;
            }

            if (resultJson == null || resultJson.isEmpty()) {
                return;
            }

            try {
                JSONObject res = new JSONObject(resultJson);
                String action = res.optString("action", "skip");
                if ("new".equals(action)) {
                    JSONObject item = res.optJSONObject("item");
                    if (item != null) {
                        pendingArr.put(item);
                        trimToMax(pendingArr);
                        savePendingArray(appCtx, pendingArr);
                        showSmsNotification(appCtx, item);
                    }
                } else if ("merge_into".equals(action)) {
                    String fp = res.optString("fingerprint", "");
                    JSONObject merged = res.optJSONObject("merged");
                    if (merged != null && !fp.isEmpty()) {
                        for (int i = 0; i < pendingArr.length(); i++) {
                            JSONObject existing = pendingArr.optJSONObject(i);
                            if (existing != null && fp.equals(existing.optString("fingerprint", ""))) {
                                pendingArr.put(i, merged);
                                break;
                            }
                        }
                        savePendingArray(appCtx, pendingArr);
                        showSmsNotification(appCtx, merged);
                    }
                }
            } catch (JSONException err) {
                Log.w(TAG, "Failed to parse nativeProcessSms output", err);
            }
        }
    }

    private static void queueRawFallback(
            @NonNull Context context,
            @NonNull String sender,
            @NonNull String body,
            @NonNull String nowIso
    ) {
        synchronized (LOCK) {
            JSONArray arr = loadPendingArray(context);
            try {
                JSONObject raw = new JSONObject();
                raw.put("raw", true);
                raw.put("sender", sender);
                raw.put("body", body);
                raw.put("received_at", nowIso);
                arr.put(raw);
                trimToMax(arr);
                savePendingArray(context, arr);
            } catch (JSONException ignored) {
            }
        }
    }

    @NonNull
    public static String takePendingJson(@NonNull Context context) {
        synchronized (LOCK) {
            JSONArray arr = loadPendingArray(context);
            savePendingArray(context, new JSONArray());
            return arr.toString();
        }
    }

    public static void removePending(@NonNull Context context, @NonNull String fingerprint) {
        synchronized (LOCK) {
            JSONArray arr = loadPendingArray(context);
            JSONArray next = new JSONArray();
            for (int i = 0; i < arr.length(); i++) {
                JSONObject obj = arr.optJSONObject(i);
                if (obj != null && !fingerprint.equals(obj.optString("fingerprint", ""))) {
                    next.put(obj);
                }
            }
            savePendingArray(context, next);
        }
    }

    public static void storeLaunchAction(@NonNull String fp, @Nullable String scope) {
        if (fp.trim().isEmpty()) {
            return;
        }
        synchronized (LOCK) {
            sPendingLaunchFp = fp.trim();
            sPendingLaunchScope = (scope != null && !scope.trim().isEmpty())
                    ? scope.trim()
                    : "personal";
        }
    }

    public static void storeLaunchAction(@Nullable Intent intent) {
        if (intent == null) {
            return;
        }
        String fp = intent.getStringExtra(EXTRA_SMS_ID);
        if (fp == null || fp.trim().isEmpty()) {
            return;
        }
        storeLaunchAction(fp, intent.getStringExtra(EXTRA_SMS_SCOPE));
    }

    @NonNull
    public static String takeLaunchActionJson() {
        String fp;
        String scope;
        synchronized (LOCK) {
            fp = sPendingLaunchFp;
            scope = sPendingLaunchScope;
            sPendingLaunchFp = null;
            sPendingLaunchScope = null;
        }
        if (fp == null || fp.isEmpty()) {
            return "";
        }
        try {
            JSONObject obj = new JSONObject();
            obj.put("fingerprint", fp);
            obj.put("scope", scope != null ? scope : "personal");
            return obj.toString();
        } catch (JSONException e) {
            return "";
        }
    }

    public static int notificationIdForFingerprint(@NonNull String fp) {
        return SMS_NOTIF_OFFSET + (fp.hashCode() & 0x00FFFFFF);
    }

    private static void showSmsNotification(@NonNull Context context, @NonNull JSONObject item) {
        NotificationChannels.ensureChannels(context);
        if (Build.VERSION.SDK_INT >= 33
                && ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS)
                != PackageManager.PERMISSION_GRANTED) {
            return;
        }

        String fp = item.optString("fingerprint", "");
        if (fp.isEmpty()) {
            return;
        }
        int notifId = notificationIdForFingerprint(fp);
        String providerLabel = displayProvider(item.optString("provider", ""));
        String title = "Familion · " + providerLabel;
        String body = formatNotificationBody(item);

        PendingIntent personalPi = buildOpenActionIntent(context, notifId * 3 + 1, fp, "personal");
        PendingIntent familyPi = buildOpenActionIntent(context, notifId * 3 + 2, fp, "family");
        PendingIntent ignorePi = buildIgnoreIntent(context, notifId, fp);

        NotificationCompat.Builder builder = new NotificationCompat.Builder(
                context,
                NotificationChannels.CHANNEL_MONEY_SMS
        )
                .setSmallIcon(R.drawable.ic_launcher_foreground)
                .setColor(ContextCompat.getColor(context, R.color.notification_accent))
                .setContentTitle(title)
                .setContentText(body)
                .setStyle(new NotificationCompat.BigTextStyle().bigText(body))
                .setPriority(NotificationCompat.PRIORITY_HIGH)
                .setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
                .setAutoCancel(true)
                .setContentIntent(personalPi)
                .addAction(0, "Personal", personalPi)
                .addAction(0, "Family", familyPi)
                .addAction(0, "Ignore", ignorePi);

        try {
            NotificationManagerCompat.from(context).notify(notifId, builder.build());
        } catch (SecurityException err) {
            Log.w(TAG, "SMS notification blocked by permission", err);
        }
    }

    private static void showFallbackNotification(@NonNull Context context, @NonNull String sender) {
        NotificationChannels.ensureChannels(context);
        if (Build.VERSION.SDK_INT >= 33
                && ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS)
                != PackageManager.PERMISSION_GRANTED) {
            return;
        }
        int notifId = notificationIdForFingerprint("raw:" + sender);
        Intent intent = new Intent(context, MainActivity.class);
        intent.setFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP | Intent.FLAG_ACTIVITY_CLEAR_TOP | Intent.FLAG_ACTIVITY_NEW_TASK);
        PendingIntent pi = PendingIntent.getActivity(
                context,
                notifId,
                intent,
                PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE
        );

        NotificationCompat.Builder builder = new NotificationCompat.Builder(
                context,
                NotificationChannels.CHANNEL_MONEY_SMS
        )
                .setSmallIcon(R.drawable.ic_launcher_foreground)
                .setColor(ContextCompat.getColor(context, R.color.notification_accent))
                .setContentTitle("New message from " + sender)
                .setContentText("Tap to record in Familion")
                .setPriority(NotificationCompat.PRIORITY_HIGH)
                .setAutoCancel(true)
                .setContentIntent(pi);

        try {
            NotificationManagerCompat.from(context).notify(notifId, builder.build());
        } catch (SecurityException ignored) {
        }
    }

    private static PendingIntent buildOpenActionIntent(
            @NonNull Context context,
            int requestCode,
            @NonNull String fp,
            @NonNull String scope
    ) {
        Intent intent = new Intent(context, MainActivity.class);
        intent.setAction("rw.umuryango.app.SMS_ACTION_" + scope + "_" + requestCode);
        intent.setFlags(
                Intent.FLAG_ACTIVITY_SINGLE_TOP
                        | Intent.FLAG_ACTIVITY_CLEAR_TOP
                        | Intent.FLAG_ACTIVITY_NEW_TASK
        );
        intent.putExtra(EXTRA_SMS_ID, fp);
        intent.putExtra(EXTRA_SMS_SCOPE, scope);
        return PendingIntent.getActivity(
                context,
                requestCode,
                intent,
                PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE
        );
    }

    private static PendingIntent buildIgnoreIntent(
            @NonNull Context context,
            int notifId,
            @NonNull String fp
    ) {
        Intent intent = new Intent(context, SmsActionReceiver.class);
        intent.setAction(SmsActionReceiver.ACTION_IGNORE);
        intent.putExtra(EXTRA_SMS_ID, fp);
        intent.putExtra(EXTRA_NOTIF_ID, notifId);
        return PendingIntent.getBroadcast(
                context,
                notifId * 3 + 3,
                intent,
                PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE
        );
    }

    @NonNull
    private static String formatNotificationBody(@NonNull JSONObject item) {
        String amountStr = formatAmount(item.optString("amount", "0"), item.optString("fee", "0"));
        JSONObject kindObj = item.optJSONObject("kind");
        String type = kindObj != null ? kindObj.optString("type", "expense") : "expense";
        String party = item.optString("counterparty", item.optString("sender", ""));

        if ("transfer".equals(type) && kindObj != null) {
            String from = displayProvider(kindObj.optString("from", ""));
            String to = displayProvider(kindObj.optString("to", ""));
            return "Transfer " + amountStr + " RWF " + from + " -> " + to;
        }
        if ("income".equals(type)) {
            return "Income " + amountStr + " RWF <- " + party;
        }
        return "Expense " + amountStr + " RWF -> " + party;
    }

    @NonNull
    private static String formatAmount(@NonNull String amountRaw, @Nullable String feeRaw) {
        try {
            double amt = Double.parseDouble(amountRaw);
            double fee = (feeRaw != null && !feeRaw.isEmpty() && !"null".equals(feeRaw))
                    ? Double.parseDouble(feeRaw)
                    : 0.0;
            long total = Math.round(amt + fee);
            return NumberFormat.getNumberInstance(Locale.US).format(total);
        } catch (NumberFormatException e) {
            return amountRaw;
        }
    }

    @NonNull
    private static String displayProvider(@NonNull String key) {
        switch (key) {
            case "mtn_momo":
                return "MTN MoMo";
            case "airtel_money":
                return "Airtel Money";
            case "bank_of_kigali":
                return "BK";
            case "equity":
                return "Equity";
            case "im_bank":
                return "I&M";
            case "zigama":
                return "Zigama CSS";
            default:
                return "SMS";
        }
    }

    @NonNull
    private static JSONArray loadPendingArray(@NonNull Context context) {
        SharedPreferences prefs = context.getApplicationContext()
                .getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE);
        String raw = prefs.getString(KEY_PENDING_JSON, "[]");
        try {
            return new JSONArray(raw != null ? raw : "[]");
        } catch (JSONException e) {
            return new JSONArray();
        }
    }

    private static void savePendingArray(@NonNull Context context, @NonNull JSONArray arr) {
        SharedPreferences prefs = context.getApplicationContext()
                .getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE);
        prefs.edit().putString(KEY_PENDING_JSON, arr.toString()).apply();
    }

    private static void trimToMax(@NonNull JSONArray arr) {
        while (arr.length() > MAX_PENDING) {
            arr.remove(0);
        }
    }

    @NonNull
    private static String nowIsoUtc() {
        SimpleDateFormat sdf = new SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ss'Z'", Locale.US);
        sdf.setTimeZone(TimeZone.getTimeZone("UTC"));
        return sdf.format(new Date());
    }
}
