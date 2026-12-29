use std::path::Path;
use std::time::Duration;

use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};

use crate::error::AppResult;

pub mod library;
pub mod meta;
pub mod plugins;

#[derive(Clone)]
pub struct Db {
    pub pool: SqlitePool,
}

impl Db {
    pub async fn connect(path: &Path) -> AppResult<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Normal)
            .busy_timeout(Duration::from_secs(5))
            .foreign_keys(true);

        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect_with(options)
            .await?;

        let db = Self { pool };
        db.migrate().await?;
        Ok(db)
    }

    async fn migrate(&self) -> AppResult<()> {
        let statements = [
            r#"CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL)"#,
            r#"CREATE TABLE IF NOT EXISTS libraries (user_id TEXT PRIMARY KEY, tracks TEXT NOT NULL DEFAULT '[]', playlists TEXT NOT NULL DEFAULT '[]', updated_at INTEGER NOT NULL DEFAULT 0)"#,
            r#"CREATE TABLE IF NOT EXISTS plugins (id TEXT PRIMARY KEY, name TEXT NOT NULL, version TEXT NOT NULL, author TEXT NOT NULL, description TEXT NOT NULL, file_name TEXT NOT NULL, owner_id TEXT NOT NULL, owner_name TEXT NOT NULL, created_at INTEGER NOT NULL)"#,
        ];
        for statement in statements { sqlx::query(statement).execute(&self.pool).await?; }
        Ok(())
    }
}

pub fn now_ms() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_millis() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn root(name:&str)->std::path::PathBuf { let r=std::env::temp_dir().join(format!("aurora-db-{name}-{}",uuid::Uuid::new_v4())); std::fs::create_dir_all(&r).unwrap(); r }
    #[tokio::test]
    async fn meta_and_local_library_round_trip() {
        let r=root("local"); let db=Db::connect(&r.join("a.db")).await.unwrap();
        db.set_meta("k","v").await.unwrap(); assert_eq!(db.get_meta("k").await.unwrap().as_deref(),Some("v"));
        db.save_library("local",&[],&[],42).await.unwrap(); assert_eq!(db.get_library("local").await.unwrap().updated_at,42);
        db.pool.close().await;
        #[cfg(windows)]
        {
            let mut removed = false;
            for _ in 0..40 {
                if std::fs::remove_dir_all(&r).is_ok() {
                    removed = true;
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            assert!(removed, "temporary database directory was not released");
        }
        #[cfg(not(windows))]
        std::fs::remove_dir_all(r).unwrap();
    }
}
