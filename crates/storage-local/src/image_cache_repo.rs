use chrono::{DateTime, Utc};
use rusqlite::{Result, params};

use crate::db::LocalDatabase;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedImage {
    pub url: String,
    pub content_type: Option<String>,
    pub status: u16,
    pub body: Vec<u8>,
    pub updated_at: DateTime<Utc>,
}

pub struct ImageCacheRepository<'a> {
    db: &'a LocalDatabase,
}

impl<'a> ImageCacheRepository<'a> {
    pub fn new(db: &'a LocalDatabase) -> Self {
        Self { db }
    }

    pub fn save_image(
        &self,
        url: &str,
        content_type: Option<&str>,
        status: u16,
        body: &[u8],
    ) -> Result<()> {
        let now = Utc::now().to_rfc3339();
        self.db.conn().execute(
            r#"
            INSERT INTO cached_images (url, content_type, status, body, updated_at)
            VALUES (?1, ?2, ?3, ?4, ?5)
            ON CONFLICT(url) DO UPDATE SET
                content_type = excluded.content_type,
                status = excluded.status,
                body = excluded.body,
                updated_at = excluded.updated_at
            "#,
            params![url, content_type, i64::from(status), body, now],
        )?;
        Ok(())
    }

    pub fn get_image(&self, url: &str) -> Result<Option<CachedImage>> {
        let mut stmt = self.db.conn().prepare(
            "SELECT url, content_type, status, body, updated_at FROM cached_images WHERE url = ?1",
        )?;
        let mut rows = stmt.query([url])?;
        if let Some(row) = rows.next()? {
            let url: String = row.get(0)?;
            let content_type: Option<String> = row.get(1)?;
            let status_i64: i64 = row.get(2)?;
            let body: Vec<u8> = row.get(3)?;
            let updated_str: String = row.get(4)?;
            let updated_at = DateTime::parse_from_rfc3339(&updated_str)
                .map(|dt| dt.with_timezone(&Utc))
                .unwrap_or_else(|_| Utc::now());
            Ok(Some(CachedImage {
                url,
                content_type,
                status: u16::try_from(status_i64).unwrap_or(200),
                body,
                updated_at,
            }))
        } else {
            Ok(None)
        }
    }

    pub fn has_recent_image(&self, url: &str, max_age_secs: i64) -> Result<bool> {
        let mut stmt = self
            .db
            .conn()
            .prepare("SELECT updated_at FROM cached_images WHERE url = ?1")?;
        let mut rows = stmt.query([url])?;
        if let Some(row) = rows.next()? {
            let updated_str: String = row.get(0)?;
            if let Ok(dt) = DateTime::parse_from_rfc3339(&updated_str) {
                let age = (Utc::now() - dt.with_timezone(&Utc)).num_seconds();
                return Ok(age <= max_age_secs);
            }
        }
        Ok(false)
    }
}
