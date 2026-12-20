package dev.gpui.mobile;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

import androidx.core.app.NotificationManagerCompat;

public class SmsActionReceiver extends BroadcastReceiver {

    public static final String ACTION_IGNORE = "dev.gpui.mobile.SMS_IGNORE";

    @Override
    public void onReceive(Context context, Intent intent) {
        if (context == null || intent == null) {
            return;
        }
        if (!ACTION_IGNORE.equals(intent.getAction())) {
            return;
        }
        String fp = intent.getStringExtra(SmsCaptureBridge.EXTRA_SMS_ID);
        int notifId = intent.getIntExtra(SmsCaptureBridge.EXTRA_NOTIF_ID, -1);
        if (fp != null && !fp.isEmpty()) {
            SmsCaptureBridge.removePending(context, fp);
        }
        if (notifId >= 0) {
            NotificationManagerCompat.from(context).cancel(notifId);
        }
    }
}
