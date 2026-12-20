//! Background prefetching of remote profile & family member avatar URLs into local SQLite.

use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use umuryango_core_domain::models::{
    FamilyJoinRequestView, FamilyMemberView, User, UserNotificationView,
};

use crate::db_facade::{ImageCacheRepository, LocalDatabase};

const AVATAR_STALE_REFRESH_SECS: i64 = 3600;

/// Collects unique remote HTTP(S) avatar URLs from user, family members, join requests, and notifications.
pub fn collect_remote_avatar_urls(
    current_user: Option<&User>,
    members: &[FamilyMemberView],
    join_requests: &[FamilyJoinRequestView],
    notifications: &[UserNotificationView],
) -> Vec<String> {
    let mut urls = Vec::new();
    let mut seen = HashSet::new();

    let mut push_url = |opt: Option<&str>| {
        let Some(raw) = opt.map(str::trim).filter(|s| !s.is_empty()) else {
            return;
        };
        if (raw.starts_with("https://") || raw.starts_with("http://"))
            && seen.insert(raw.to_string())
        {
            urls.push(raw.to_string());
        }
    };

    if let Some(user) = current_user {
        push_url(user.avatar_url.as_deref());
    }
    for m in members {
        push_url(m.avatar_url.as_deref());
    }
    for r in join_requests {
        push_url(r.avatar_url.as_deref());
    }
    for n in notifications {
        if let Some((_, Some(actor_url))) = n.event.actor_profile() {
            push_url(Some(actor_url));
        }
    }

    urls
}

/// Downloads any missing or stale remote avatar images into SQLite `cached_images`
/// so they continue rendering cleanly when offline or after cold restart.
pub async fn prefetch_urls_into_db(db: Arc<Mutex<LocalDatabase>>, urls: Vec<String>) {
    if urls.is_empty() {
        return;
    }

    let missing_or_stale: Vec<String> = {
        let Ok(locked) = db.lock() else {
            return;
        };
        let repo = ImageCacheRepository::new(&locked);
        urls.into_iter()
            .filter(|url| {
                !repo
                    .has_recent_image(url, AVATAR_STALE_REFRESH_SECS)
                    .unwrap_or(false)
            })
            .collect()
    };

    if missing_or_stale.is_empty() {
        return;
    }

    let Ok(client) = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(12))
        .user_agent("Familion/0.1")
        .build()
    else {
        return;
    };

    for url in missing_or_stale {
        if let Ok(resp) = client.get(&url).send().await
            && resp.status().is_success()
        {
            let status = resp.status().as_u16();
            let content_type = resp
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .map(ToOwned::to_owned);
            if let Ok(bytes) = resp.bytes().await
                && !bytes.is_empty()
                && let Ok(locked) = db.lock()
            {
                let _ = ImageCacheRepository::new(&locked).save_image(
                    &url,
                    content_type.as_deref(),
                    status,
                    &bytes,
                );
            }
        }
    }
}
