//! Login e senha do painel da GAB (HTTP Basic), definidos por variáveis de ambiente.
//!
//! Unidades e setores continuam entrando só pelo link. Todo pedido feito com o link da
//! GAB (`/a/<token da GAB>/...`) exige `ADMIN_USER` e `ADMIN_PASSWORD`: sem eles, o
//! servidor responde 401 com `WWW-Authenticate: Basic`, e o navegador mostra a janela
//! de login e senha. Se as variáveis não estiverem definidas, o painel fica bloqueado.

use axum::{
    body::Body,
    extract::{Request, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use base64::Engine;

use crate::state::AppState;

/// Nome da área protegida, mostrado pelo navegador na janela de login.
pub const REALM: &str = "Basic realm=\"Painel da GAB\", charset=\"UTF-8\"";

#[derive(Clone)]
pub struct AdminCredentials {
    pub user: String,
    pub password: String,
}

impl AdminCredentials {
    pub fn from_env() -> Option<Self> {
        let user = std::env::var("ADMIN_USER").ok()?.trim().to_string();
        let password = std::env::var("ADMIN_PASSWORD").ok()?;
        (!user.is_empty() && !password.is_empty()).then_some(Self { user, password })
    }
}

/// O cabeçalho `Authorization` traz o login e a senha certos.
pub fn authorized(creds: Option<&AdminCredentials>, headers: &HeaderMap) -> bool {
    let Some(creds) = creds else { return false };
    let Some(value) = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()) else {
        return false;
    };
    let Some((scheme, encoded)) = value.trim().split_once(' ') else { return false };
    if !scheme.eq_ignore_ascii_case("basic") {
        return false;
    }
    let Ok(decoded) = base64::engine::general_purpose::STANDARD.decode(encoded.trim()) else {
        return false;
    };
    let Ok(decoded) = String::from_utf8(decoded) else { return false };
    let Some((user, password)) = decoded.split_once(':') else { return false };
    // Compara as duas partes sempre, sem parar na primeira diferença.
    let user_ok = same(user.as_bytes(), creds.user.as_bytes());
    let password_ok = same(password.as_bytes(), creds.password.as_bytes());
    user_ok & password_ok
}

/// Comparação em tempo constante para entradas do mesmo tamanho.
fn same(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Resposta 401 que faz o navegador pedir login e senha.
pub fn challenge(configured: bool) -> Response {
    let body = if configured {
        "<!DOCTYPE html><html lang=\"pt-BR\"><head><meta charset=\"utf-8\"><title>Acesso restrito</title>\
         <link rel=\"stylesheet\" href=\"/pkg/tofes.css\"></head><body><main class=\"page narrow\">\
         <div class=\"card notice\"><h1>Acesso restrito</h1><p>O painel da Gerência da Atenção Básica \
         exige login e senha. Recarregue a página para tentar de novo.</p></div></main></body></html>"
    } else {
        "<!DOCTYPE html><html lang=\"pt-BR\"><head><meta charset=\"utf-8\"><title>Acesso bloqueado</title>\
         <link rel=\"stylesheet\" href=\"/pkg/tofes.css\"></head><body><main class=\"page narrow\">\
         <div class=\"card notice\"><h1>Acesso bloqueado</h1><p>O login do painel da GAB não foi \
         configurado no servidor (variáveis ADMIN_USER e ADMIN_PASSWORD).</p></div></main></body></html>"
    };
    let mut res = (StatusCode::UNAUTHORIZED, [(header::CONTENT_TYPE, "text/html; charset=utf-8")], body)
        .into_response();
    if configured {
        res.headers_mut()
            .insert(header::WWW_AUTHENTICATE, HeaderValue::from_static(REALM));
    }
    res.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res
}

async fn is_admin_token(st: &AppState, token: &str) -> bool {
    sqlx::query_scalar::<_, bool>("select is_central from sectors where access_token = $1")
        .bind(token)
        .fetch_optional(&st.db)
        .await
        .ok()
        .flatten()
        .unwrap_or(false)
}

/// Camada aplicada a todas as rotas: pede login e senha nos endereços do link da GAB.
pub async fn require_admin(State(st): State<AppState>, req: Request<Body>, next: Next) -> Response {
    let token = req
        .uri()
        .path()
        .strip_prefix("/a/")
        .and_then(|rest| rest.split('/').next())
        .filter(|t| !t.is_empty())
        .map(str::to_string);
    if let Some(token) = token
        && is_admin_token(&st, &token).await
        && !authorized(st.admin.as_ref(), req.headers())
    {
        if st.admin.is_some() {
            tracing::warn!("painel da GAB: login ausente ou incorreto");
        }
        return challenge(st.admin.is_some());
    }
    next.run(req).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(value: &str) -> HeaderMap {
        let mut h = HeaderMap::new();
        h.insert(header::AUTHORIZATION, HeaderValue::from_str(value).unwrap());
        h
    }

    #[test]
    fn checks_basic_credentials() {
        let creds = AdminCredentials { user: "gab".into(), password: "s3nh@:x".into() };
        let ok = base64::engine::general_purpose::STANDARD.encode("gab:s3nh@:x");
        let bad = base64::engine::general_purpose::STANDARD.encode("gab:errada");
        assert!(authorized(Some(&creds), &headers(&format!("Basic {ok}"))));
        assert!(authorized(Some(&creds), &headers(&format!("basic {ok}"))));
        assert!(!authorized(Some(&creds), &headers(&format!("Basic {bad}"))));
        assert!(!authorized(Some(&creds), &headers("Bearer x")));
        assert!(!authorized(Some(&creds), &HeaderMap::new()));
        assert!(!authorized(None, &headers(&format!("Basic {ok}"))));
    }
}
