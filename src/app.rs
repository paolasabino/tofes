use leptos::prelude::*;
use leptos_meta::{MetaTags, Stylesheet, Title, provide_meta_context};
use leptos_router::{
    StaticSegment,
    components::{Route, Router, Routes},
};
use serde::{Deserialize, Serialize};

/// The HTML document the server renders around the app.
pub fn shell(options: LeptosOptions) -> impl IntoView {
    view! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <meta charset="utf-8" />
                <meta name="viewport" content="width=device-width, initial-scale=1" />
                <AutoReload options=options.clone() />
                <HydrationScripts options />
                <MetaTags />
            </head>
            <body>
                <App />
            </body>
        </html>
    }
}

#[component]
pub fn App() -> impl IntoView {
    provide_meta_context();

    view! {
        <Stylesheet id="leptos" href="/pkg/tofes.css" />
        <Title text="tofes" />
        <Router>
            <main>
                <Routes fallback=|| "Page not found.".into_view()>
                    <Route path=StaticSegment("") view=HomePage />
                </Routes>
            </main>
        </Router>
    }
}

/// Status of the backing services, shown on the home page.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ServicesHealth {
    pub database: Result<String, String>,
    pub storage: Result<String, String>,
}

#[server]
pub async fn service_status() -> Result<ServicesHealth, ServerFnError> {
    let state = expect_context::<crate::state::AppState>();
    Ok(ServicesHealth {
        database: state.db_status().await,
        storage: state.storage.status().await,
    })
}

#[component]
fn HomePage() -> impl IntoView {
    let status = Resource::new(|| (), |_| service_status());

    view! {
        <h1>"tofes"</h1>
        <p>"The project foundation is running."</p>
        <Suspense fallback=|| view! { <p>"Checking services…"</p> }>
            {move || {
                status
                    .get()
                    .map(|res| match res {
                        Ok(s) => {
                            view! {
                                <ul class="status">
                                    <StatusRow label="PostgreSQL" value=s.database />
                                    <StatusRow label="File storage (S3)" value=s.storage />
                                </ul>
                            }
                                .into_any()
                        }
                        Err(e) => view! { <p class="err">{e.to_string()}</p> }.into_any(),
                    })
            }}
        </Suspense>
    }
}

#[component]
fn StatusRow(label: &'static str, value: Result<String, String>) -> impl IntoView {
    let (class, text) = match value {
        Ok(v) => ("ok", v),
        Err(e) => ("err", e),
    };
    view! {
        <li class=class>
            <strong>{label}</strong>
            ": "
            {text}
        </li>
    }
}
