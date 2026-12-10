//! Runtime configuration, read from environment variables (see `.env.example`).

use anyhow::{Context, Result};

#[derive(Clone, Debug)]
pub struct Config {
    pub database_url: String,
    /// Endereço público do sistema (ex.: https://visa.exemplo.gov.br), usado nos links
    /// de acesso. Se vazio, usa o endereço em que o servidor escuta.
    pub public_url: Option<String>,
    pub s3: S3Config,
}

#[derive(Clone, Debug)]
pub struct S3Config {
    /// Base URL of the S3-compatible service. Leave unset to use AWS itself.
    pub endpoint: Option<String>,
    pub region: String,
    pub bucket: String,
    pub access_key_id: String,
    pub secret_access_key: String,
    /// Path-style URLs (`http://host/bucket/key`). Needed by most self-hosted stores.
    pub force_path_style: bool,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        Ok(Self {
            database_url: required("DATABASE_URL")?,
            public_url: std::env::var("PUBLIC_URL")
                .ok()
                .map(|v| v.trim().trim_end_matches('/').to_string())
                .filter(|v| !v.is_empty()),
            s3: S3Config {
                endpoint: std::env::var("S3_ENDPOINT").ok().filter(|v| !v.is_empty()),
                region: std::env::var("S3_REGION").unwrap_or_else(|_| "us-east-1".into()),
                bucket: required("S3_BUCKET")?,
                access_key_id: required("S3_ACCESS_KEY_ID")?,
                secret_access_key: required("S3_SECRET_ACCESS_KEY")?,
                force_path_style: std::env::var("S3_FORCE_PATH_STYLE")
                    .map(|v| matches!(v.to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
                    .unwrap_or(true),
            },
        })
    }
}

fn required(name: &str) -> Result<String> {
    std::env::var(name).with_context(|| format!("missing environment variable {name}"))
}
