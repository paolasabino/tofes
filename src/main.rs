#[cfg(feature = "ssr")]
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    use axum::{Router, routing::get};
    use leptos::prelude::*;
    use leptos_axum::{LeptosRoutes, generate_route_list};
    use tofes::app::{App, shell};
    use tofes::{config::Config, db, server::handlers, state::AppState, storage::Storage};
    use tracing_subscriber::EnvFilter;

    // Load .env when running natively; in Docker the variables come from the environment.
    let _ = dotenvy::dotenv();
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let config = Config::from_env()?;
    let conf = get_configuration(None)?;
    let leptos_options = conf.leptos_options;
    let addr = leptos_options.site_addr;
    let public_url = config
        .public_url
        .clone()
        .unwrap_or_else(|| format!("http://{addr}"));

    let db = db::connect(&config.database_url).await?;
    let storage = Storage::new(&config.s3).await;
    storage.ensure_bucket().await;

    if let Ok(gab) =
        sqlx::query_scalar::<_, String>("select access_token from sectors where code = 'gab'")
            .fetch_one(&db)
            .await
    {
        tracing::info!("Painel da GAB: {public_url}/a/{gab}");
    }

    let admin = tofes::server::admin_auth::AdminCredentials::from_env();
    if admin.is_none() {
        tracing::warn!("ADMIN_USER/ADMIN_PASSWORD not set: the GAB panel is blocked");
    }
    let state = AppState {
        leptos_options,
        db,
        storage,
        public_url,
        admin,
    };
    let routes = generate_route_list(App);

    let app = Router::new()
        .route("/healthz", get(health))
        .merge(handlers::routes())
        .leptos_routes_with_context(
            &state,
            routes,
            {
                let state = state.clone();
                move || provide_context(state.clone())
            },
            {
                let options = state.leptos_options.clone();
                move || shell(options.clone())
            },
        )
        .fallback(leptos_axum::file_and_error_handler::<AppState, _>(shell))
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            tofes::server::admin_auth::require_admin,
        ))
        .with_state(state);

    tracing::info!("listening on http://{addr}");
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    axum::serve(listener, app.into_make_service())
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

/// Liveness/readiness probe: 200 when Postgres and storage respond, 503 otherwise.
#[cfg(feature = "ssr")]
async fn health(
    axum::extract::State(state): axum::extract::State<tofes::state::AppState>,
) -> (axum::http::StatusCode, String) {
    let db = state.db_status().await;
    let storage = state.storage.status().await;
    let code = if db.is_ok() && storage.is_ok() {
        axum::http::StatusCode::OK
    } else {
        axum::http::StatusCode::SERVICE_UNAVAILABLE
    };
    (code, format!("database: {db:?}\nstorage: {storage:?}\n"))
}

#[cfg(feature = "ssr")]
async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    // Kubernetes and Docker stop containers with SIGTERM.
    #[cfg(unix)]
    let terminate = async {
        use tokio::signal::unix::{SignalKind, signal};
        match signal(SignalKind::terminate()) {
            Ok(mut s) => {
                s.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}

#[cfg(not(feature = "ssr"))]
pub fn main() {
    // The client entry point lives in lib.rs (`hydrate`).
}
