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
    require_admin_login(&state, &actor).await?;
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
    require_admin_login(&state, &actor).await?;
    let id = sqlx::types::Uuid::parse_str(&id)
        .map_err(|_| ServerFnError::new("Relatório não encontrado."))?;
    queries::report_detail(&state.db, &actor, &token, id)
        .await
        .map_err(internal)?
        .ok_or_else(|| ServerFnError::new("Relatório não encontrado."))
}

/// As funções de servidor ficam em /api, fora de /a/<token>, então a camada de login
/// não as cobre: o link da GAB também exige login e senha aqui. Responde 401 com
/// `WWW-Authenticate` para o navegador reenviar o login já informado.
#[cfg(feature = "ssr")]
async fn require_admin_login(
    state: &crate::state::AppState,
    actor: &crate::server::access::Actor,
) -> Result<(), ServerFnError> {
    use crate::server::admin_auth::{REALM, authorized};
    use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
    if !actor.is_gab() {
        return Ok(());
    }
    let headers: HeaderMap = leptos_axum::extract().await.unwrap_or_default();
    if authorized(state.admin.as_ref(), &headers) {
        return Ok(());
    }
    let res = expect_context::<leptos_axum::ResponseOptions>();
    res.set_status(StatusCode::UNAUTHORIZED);
    if state.admin.is_some() {
        res.insert_header(header::WWW_AUTHENTICATE, HeaderValue::from_static(REALM));
    }
    Err(ServerFnError::new("Acesso restrito: informe o login e a senha do painel da GAB."))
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
