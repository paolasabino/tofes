//! Código que só roda no servidor: acesso por link, consultas, ações dos formulários
//! e leitura do texto dos relatórios.

pub mod access;
pub mod admin_auth;
pub mod document;
pub mod handlers;
pub mod parser;
pub mod pdf_text;
pub mod queries;

use sqlx::types::chrono::{DateTime, FixedOffset, NaiveDate, Utc};

/// Chapecó (SC) usa UTC−3 o ano todo.
pub fn local_time(ts: DateTime<Utc>) -> String {
    let tz = FixedOffset::west_opt(3 * 3600).unwrap();
    ts.with_timezone(&tz).format("%d/%m/%Y %H:%M").to_string()
}

pub fn date_br(d: NaiveDate) -> String {
    d.format("%d/%m/%Y").to_string()
}
