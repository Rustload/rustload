use anyhow::Result;

use super::Db;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct PluginRow {
    pub id: String,
    pub enabled: bool,
    /// JSON object.
    pub settings: String,
}

pub async fn list(db: &Db) -> Result<Vec<PluginRow>> {
    Ok(sqlx::query_as("SELECT * FROM plugins").fetch_all(db).await?)
}

pub async fn save(db: &Db, id: &str, enabled: bool, settings: &str) -> Result<()> {
    sqlx::query(
        "INSERT INTO plugins (id, enabled, settings) VALUES (?, ?, ?)
         ON CONFLICT(id) DO UPDATE SET enabled = excluded.enabled, settings = excluded.settings",
    )
    .bind(id)
    .bind(enabled)
    .bind(settings)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn delete(db: &Db, id: &str) -> Result<()> {
    sqlx::query("DELETE FROM plugins WHERE id = ?").bind(id).execute(db).await?;
    Ok(())
}
