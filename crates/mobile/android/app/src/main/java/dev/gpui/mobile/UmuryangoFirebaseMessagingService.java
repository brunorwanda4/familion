package dev.gpui.mobile;

import androidx.annotation.NonNull;

import com.google.firebase.messaging.FirebaseMessagingService;
import com.google.firebase.messaging.RemoteMessage;

import java.util.Map;

public class UmuryangoFirebaseMessagingService extends FirebaseMessagingService {

    @Override
    public void onNewToken(@NonNull String token) {
        super.onNewToken(token);
        GpuiActivity.notifyFcmToken(token);
    }

    @Override
    public void onMessageReceived(@NonNull RemoteMessage remoteMessage) {
        super.onMessageReceived(remoteMessage);

        Map<String, String> data = remoteMessage.getData();
        String channel = data.get("channel");
        String title = data.get("title");
        String body = data.get("body");
        String targetScreen = data.get("target_screen");
        String itemId = data.get("item_id");
        String eventType = data.get("event_type");

        if ((title == null || title.trim().isEmpty()) && remoteMessage.getNotification() != null) {
            title = remoteMessage.getNotification().getTitle();
        }
        if ((body == null || body.trim().isEmpty()) && remoteMessage.getNotification() != null) {
            body = remoteMessage.getNotification().getBody();
        }
        if (body == null || body.trim().isEmpty()) {
            return;
        }

        int notificationId = computeNotificationId(eventType, itemId, body);
        boolean highPriority =
                NotificationChannels.CHANNEL_FAMILY_APPROVALS.equals(channel)
                        || remoteMessage.getPriority() == RemoteMessage.PRIORITY_HIGH;

        NotificationChannels.showSystemNotification(
                getApplicationContext(),
                channel,
                notificationId,
                title,
                body,
                targetScreen,
                itemId,
                highPriority
        );
    }

    private static int computeNotificationId(String eventType, String itemId, String body) {
        String key = (eventType != null ? eventType : "")
                + ":"
                + (itemId != null && !itemId.isEmpty() ? itemId : String.valueOf(System.currentTimeMillis()))
                + ":"
                + body.hashCode();
        int hash = key.hashCode() & 0x7FFFFFFF;
        return hash == 0 ? 1001 : hash;
    }
}
