//! Funções de servidor usadas pelas telas para carregar dados.

use leptos::prelude::*;

use crate::model::{Home, ReportDetail};

#[server]
pub async fn load_home(token: String) -> Result<Home, ServerFnError> {
    use crate::server::{access, queries};
    let state = expect_context::<crate::state::AppState>();
    let actor = access::resolve(&state.db, &token)
        .await
        .map_err(internal)?
        .ok_or_else(invalid_link)?;
    queries::home(&state, &actor, &token).await.map_err(internal)
}

#[server]
pub async fn load_report(token: String, id: String) -> Result<ReportDetail, ServerFnError> {
    use crate::server::{access, queries};
    let state = expect_context::<crate::state::AppState>();
    let actor = access::resolve(&state.db, &token)
        .await
        .map_err(internal)?
        .ok_or_else(invalid_link)?;
    let id = sqlx::types::Uuid::parse_str(&id)
        .map_err(|_| ServerFnError::new("Relatório não encontrado."))?;
    queries::report_detail(&state.db, &actor, &token, id)
        .await
        .map_err(internal)?
        .ok_or_else(|| ServerFnError::new("Relatório não encontrado."))
}

#[cfg(feature = "ssr")]
fn internal(e: impl std::fmt::Display) -> ServerFnError {
    tracing::error!("{e}");
    ServerFnError::new("Erro ao carregar os dados. Tente novamente.")
}

#[cfg(feature = "ssr")]
fn invalid_link() -> ServerFnError {
    ServerFnError::new("Link de acesso inválido. Confira o endereço recebido.")
}

/// Mensagem amigável de um erro de função de servidor.
pub fn error_message(e: &ServerFnError) -> String {
    match e {
        ServerFnError::ServerError(m) => m.clone(),
        other => other.to_string(),
    }
}
