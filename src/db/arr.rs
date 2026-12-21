//! Packages followed by Sonarr, Radarr... and the categories they created.

use anyhow::Result;

use super::Db;
use crate::models::PackageRow;

/// How the application that sent a package refers to it.
#[derive(Debug, Clone, PartialEq)]
pub struct ArrLink {
    /// Info-hash, lowercase hex.
    pub hash: String,
    /// Category in the application's own words, empty for none.
    pub category: String,
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ArrPackage {
    #[sqlx(rename = "arr_hash")]
    pub hash: String,
    #[sqlx(rename = "arr_category")]
    pub category: String,
    #[sqlx(flatten)]
    pub package: PackageRow,
}

const SELECT: &str = "SELECT p.*, a.hash AS arr_hash, a.category AS arr_category
    FROM arr_packages a JOIN packages p ON p.id = a.package_id";

/// Links a package to the application's download; a package added earlier for the same torrent is
/// no longer followed.
pub async fn link(conn: &mut sqlx::SqliteConnection, package_id: i64, link: &ArrLink) -> Result<()> {
    sqlx::query(
        "INSERT INTO arr_packages (package_id, hash, category) VALUES (?, ?, ?)
         ON CONFLICT(hash) DO UPDATE SET package_id = excluded.package_id, category = excluded.category",
    )
    .bind(package_id)
    .bind(&link.hash)
    .bind(&link.category)
    .execute(conn)
    .await?;
    Ok(())
}

/// Followed packages, queued and finished.
pub async fn list(db: &Db) -> Result<Vec<ArrPackage>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!("{SELECT} ORDER BY p.id"))).fetch_all(db).await?)
}

pub async fn find(db: &Db, hash: &str) -> Result<Option<ArrPackage>> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!("{SELECT} WHERE a.hash = ?")))
        .bind(hash.to_ascii_lowercase())
        .fetch_optional(db)
        .await?)
}

/// Category of a package; `None` when no application follows it.
pub async fn category_of(db: &Db, package_id: i64) -> Result<Option<String>> {
    Ok(sqlx::query_scalar("SELECT category FROM arr_packages WHERE package_id = ?")
        .bind(package_id)
        .fetch_optional(db)
        .await?)
}

pub async fn set_category(db: &Db, package_id: i64, category: &str) -> Result<()> {
    sqlx::query("UPDATE arr_packages SET category = ? WHERE package_id = ?")
        .bind(category)
        .bind(package_id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn add_category(db: &Db, name: &str) -> Result<()> {
    sqlx::query("INSERT INTO arr_categories (name) VALUES (?) ON CONFLICT DO NOTHING").bind(name).execute(db).await?;
    Ok(())
}

/// Categories created by the applications, and those of the packages they follow.
pub async fn categories(db: &Db) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar(
        "SELECT name FROM arr_categories UNION SELECT category FROM arr_packages WHERE category != '' ORDER BY 1",
    )
    .fetch_all(db)
    .await?)
}
