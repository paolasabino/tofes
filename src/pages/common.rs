//! Peças de tela usadas em várias páginas.

use leptos::prelude::*;

use crate::api::error_message;
use crate::model::{Sector, Viewer, status_label};

#[component]
pub fn TopBar(viewer: Viewer) -> impl IntoView {
    let home = format!("/a/{}", viewer.token);
    view! {
        <header class="topbar" style=format!("--c:{}", viewer.role.color())>
            <a class="brand" href=home>
                "Respostas aos Relatórios da VISA"
            </a>
            <span class="who">
                <span class="dot"></span>
                {viewer.role.label()}
            </span>
        </header>
    }
}

#[component]
pub fn StatusPill(status: Option<String>) -> impl IntoView {
    let code = status.unwrap_or_default();
    let class = format!("pill status-{}", if code.is_empty() { "none" } else { code.as_str() });
    let label = status_label(&code);
    view! { <span class=class>{label}</span> }
}

#[component]
pub fn Progress(done: i64, total: i64) -> impl IntoView {
    let pct = if total == 0 { 0 } else { done * 100 / total };
    view! {
        <span class="progress" title=format!("{done} de {total} itens respondidos")>
            <span class="bar">
                <span class="fill" style=format!("width:{pct}%")></span>
            </span>
            <span class="label">{format!("{done}/{total}")}</span>
        </span>
    }
}

/// Etiqueta colorida de um setor. `pending` = marcado e ainda sem resposta.
#[component]
pub fn SectorChip(sector: Sector, #[prop(optional)] pending: Option<bool>) -> impl IntoView {
    let class = match pending {
        Some(true) => "chip pending",
        Some(false) => "chip done",
        None => "chip",
    };
    let title = match pending {
        Some(true) => format!("{}: aguardando resposta", sector.name),
        Some(false) => format!("{}: respondido", sector.name),
        None => sector.name.clone(),
    };
    view! {
        <span class=class style=format!("--c:{}", sector.color) title=title>
            {sector.short_name}
            {match pending {
                Some(true) => " · pendente",
                Some(false) => " ✓",
                None => "",
            }}
        </span>
    }
}

pub fn error_box(e: &ServerFnError) -> AnyView {
    view! {
        <main class="page narrow">
            <div class="card notice">
                <h1>"Não foi possível abrir"</h1>
                <p>{error_message(e)}</p>
            </div>
        </main>
    }
    .into_any()
}

pub fn loading() -> impl IntoView {
    view! { <main class="page"><p class="muted">"Carregando…"</p></main> }
}

/// Botão de formulário que pede confirmação antes de enviar.
#[component]
pub fn ConfirmButton(
    action: String,
    label: &'static str,
    question: &'static str,
    #[prop(optional)] class: &'static str,
) -> impl IntoView {
    view! {
        <form
            method="post"
            action=action
            class="inline"
            on:submit=move |ev| {
                if !window().confirm_with_message(question).unwrap_or(false) {
                    ev.prevent_default();
                }
            }
        >
            <button type="submit" class=format!("btn {class}")>
                {label}
            </button>
        </form>
    }
}

/// Formulário para cadastrar um relatório a partir do texto copiado do PDF da VISA.
#[component]
pub fn NewReportForm(token: String, #[prop(optional)] units: Option<Vec<(String, String)>>) -> impl IntoView {
    view! {
        <form
            method="post"
            action=format!("/a/{token}/relatorios")
            enctype="multipart/form-data"
            class="form"
        >
            <label>
                "PDF do relatório da VISA"
                <span class="hint">
                    "Anexe o PDF recebido da Vigilância Sanitária. O sistema lê o relatório e separa "
                    "as exigências, as recomendações odontológicas e os documentos solicitados; a data "
                    "da vistoria e os fiscais também são preenchidos. Depois é possível corrigir, incluir "
                    "ou excluir itens. O PDF fica guardado no relatório para consulta."
                </span>
                <input type="file" name="pdf" accept=".pdf,application/pdf" />
            </label>
            {units
                .map(|units| {
                    view! {
                        <label>
                            "Unidade"
                            <span class="hint">"Se ficar em branco, o sistema identifica a unidade pelo PDF."</span>
                            <select name="unidade">
                                <option value="" selected>
                                    "Identificar pelo PDF"
                                </option>
                                {units
                                    .into_iter()
                                    .map(|(id, name)| view! { <option value=id>{name}</option> })
                                    .collect_view()}
                            </select>
                        </label>
                    }
                })}
            <div class="row">
                <label class="grow">
                    "Título"
                    <input name="titulo" placeholder="Relatório de Vistoria Sanitária" />
                </label>
                <label>
                    "Memorando nº"
                    <input name="memorando" placeholder="Ex.: 81.422/2026" />
                </label>
            </div>
            <div class="row">
                <label>"Data da vistoria" <input type="date" name="data_vistoria" /></label>
                <label>"Prazo para resposta" <input type="date" name="prazo" /></label>
                <label class="grow">"Fiscais sanitários" <input name="fiscais" /></label>
            </div>
            <details class="paste">
                <summary>"Sem o PDF? Cole o texto do relatório"</summary>
                <label>
                    "Texto do relatório da VISA"
                    <span class="hint">
                        "Use quando o PDF não puder ser lido (por exemplo, se for digitalizado). Abra o PDF, "
                        "selecione todo o texto (Ctrl+A), copie (Ctrl+C) e cole aqui. Se preferir, deixe "
                        "em branco e inclua os itens um a um depois de cadastrar."
                    </span>
                    <textarea name="texto" rows="10"></textarea>
                </label>
            </details>
            <button type="submit" class="btn primary">
                "Cadastrar relatório"
            </button>
        </form>
    }
}
