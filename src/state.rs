//! Shared server state, available to Axum handlers and (via context) to server functions.

use axum::extract::FromRef;
use leptos::prelude::LeptosOptions;
use sqlx::PgPool;

use crate::storage::Storage;

#[derive(Clone, FromRef)]
pub struct AppState {
    pub leptos_options: LeptosOptions,
    pub db: PgPool,
    pub storage: Storage,
    /// Endereço usado para montar os links de acesso mostrados no painel.
    pub public_url: String,
    /// Login e senha do painel da GAB (ADMIN_USER / ADMIN_PASSWORD).
    pub admin: Option<crate::server::admin_auth::AdminCredentials>,
}

impl AppState {
    pub async fn db_status(&self) -> Result<String, String> {
        sqlx::query_scalar::<_, String>("select version()")
            .fetch_one(&self.db)
            .await
            .map(|v| v.split(" on ").next().unwrap_or(&v).to_string())
            .map_err(|e| e.to_string())
    }
}
