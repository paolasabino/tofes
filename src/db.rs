//! PostgreSQL connection pool and migrations.

use anyhow::{Context, Result};
use sqlx::{PgPool, postgres::PgPoolOptions};
use std::time::Duration;

/// Connects to Postgres (retrying while it starts up) and applies pending migrations.
pub async fn connect(database_url: &str) -> Result<PgPool> {
    let mut attempt = 0;
    let pool = loop {
        attempt += 1;
        match PgPoolOptions::new()
            .max_connections(10)
            .acquire_timeout(Duration::from_secs(5))
            .connect(database_url)
            .await
        {
            Ok(pool) => break pool,
            Err(e) if attempt < 15 => {
                tracing::warn!("database not ready (attempt {attempt}): {e}");
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
            Err(e) => return Err(e).context("could not connect to the database"),
        }
    };

    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .context("failed to run database migrations")?;
    tracing::info!("database connected and migrations applied");
    Ok(pool)
}
