use leptos::prelude::*;
use leptos_meta::{MetaTags, Stylesheet, Title, provide_meta_context};
use leptos_router::{
    components::{Route, Router, Routes},
    path,
};

use crate::pages::{home::HomePage, report::ReportPage};

/// The HTML document the server renders around the app.
pub fn shell(options: LeptosOptions) -> impl IntoView {
    view! {
        <!DOCTYPE html>
        <html lang="pt-BR">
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
        <Title text="Respostas aos Relatórios da VISA" />
        <Router>
            <Routes fallback=|| view! { <Landing message="Página não encontrada." /> }>
                <Route path=path!("/") view=|| view! { <Landing message="" /> } />
                <Route path=path!("/a/:token") view=HomePage />
                <Route path=path!("/a/:token/r/:id") view=ReportPage />
            </Routes>
        </Router>
    }
}

#[component]
fn Landing(message: &'static str) -> impl IntoView {
    view! {
        <main class="page narrow">
            <div class="card notice">
                <h1>"Respostas aos Relatórios da VISA"</h1>
                {(!message.is_empty()).then(|| view! { <p><strong>{message}</strong></p> })}
                <p>
                    "Acesse pelo link que você recebeu da Gerência da Atenção Básica. "
                    "Cada unidade e cada setor tem o seu próprio link."
                </p>
            </div>
        </main>
    }
}
