package dev.gpui.mobile;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

public class ReminderAlarmReceiver extends BroadcastReceiver {

    @Override
    public void onReceive(Context context, Intent intent) {
        if (context == null || intent == null) {
            return;
        }
        int notificationId = intent.getIntExtra("notification_id", 2001);
        String channel = intent.getStringExtra("channel");
        String title = intent.getStringExtra("title");
        String body = intent.getStringExtra("body");
        String targetScreen = intent.getStringExtra(NotificationChannels.EXTRA_TARGET_SCREEN);
        String itemId = intent.getStringExtra(NotificationChannels.EXTRA_ITEM_ID);

        NotificationChannels.showSystemNotification(
                context.getApplicationContext(),
                channel,
                notificationId,
                title,
                body,
                targetScreen,
                itemId,
                false
        );
    }
}
