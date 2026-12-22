//! Where things are on the disk, once moved or renamed there.

use std::path::Path;

use anyhow::Result;
use sqlx::AssertSqlSafe;

use super::Db;

/// SQL: `column` is the path `?1` or something below it.
fn at_or_below(column: &str) -> String {
    format!("({column} = ?1 OR substr({column}, 1, length(?1) + 1) IN (?1 || '/', ?1 || '\\'))")
}

/// Follows a file or a folder that went from `from` to `to`, with everything below it.
pub async fn relocate(db: &Db, from: &Path, to: &Path) -> Result<()> {
    let (from, name) = (from.to_string_lossy(), to.file_name().map(|n| n.to_string_lossy()));
    let to = to.to_string_lossy();
    let mut tx = super::begin_write(db).await?;
    sqlx::query("UPDATE downloads SET filename = ? WHERE path = ?").bind(name).bind(&from).execute(&mut *tx).await?;
    for (table, column) in [("downloads", "path"), ("downloads", "temp_path"), ("packages", "dest_dir")] {
        let sql = format!(
            "UPDATE {table} SET {column} = ?2 || substr({column}, length(?1) + 1) WHERE {}",
            at_or_below(column)
        );
        sqlx::query(AssertSqlSafe(sql)).bind(&from).bind(&to).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(())
}

/// The package that still needs what is at `path` or below: one not finished or, with `followed`,
/// one Sonarr or Radarr has not imported yet.
pub async fn user_of(db: &Db, path: &Path, followed: bool) -> Result<Option<String>> {
    let sql = format!(
        "SELECT p.name FROM packages p
         WHERE (p.finished_at IS NULL OR (?2 AND p.id IN (SELECT package_id FROM arr_packages)))
           AND ({} OR EXISTS (SELECT 1 FROM downloads d WHERE d.package_id = p.id AND ({} OR {})))
         LIMIT 1",
        at_or_below("p.dest_dir"),
        at_or_below("d.path"),
        at_or_below("d.temp_path")
    );
    Ok(sqlx::query_scalar(AssertSqlSafe(sql)).bind(path.to_string_lossy()).bind(followed).fetch_optional(db).await?)
}

/// Whether another package than `id` has files in `dir` or below.
pub async fn shared(db: &Db, id: i64, dir: &Path) -> Result<bool> {
    let sql = format!("SELECT EXISTS (SELECT 1 FROM packages p WHERE p.id != ?2 AND {})", at_or_below("p.dest_dir"));
    Ok(sqlx::query_scalar(AssertSqlSafe(sql)).bind(dir.to_string_lossy()).bind(id).fetch_one(db).await?)
}
