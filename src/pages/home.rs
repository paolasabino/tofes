//! Página inicial de cada link: unidade, setor ou painel da GAB.

use leptos::prelude::*;
use leptos_router::hooks::use_params_map;

use super::common::*;
use crate::api::load_home;
use crate::model::*;

#[component]
pub fn HomePage() -> impl IntoView {
    let params = use_params_map();
    let token = move || params.read().get("token").unwrap_or_default();
    let data = Resource::new(token, load_home);
    view! {
        <Suspense fallback=loading>
            {move || Suspend::new(async move {
                match data.await {
                    Ok(Home::Unit { viewer, reports }) => {
                        view! { <UnitHome viewer reports /> }.into_any()
                    }
                    Ok(Home::Sector { viewer, requests, reports }) => {
                        view! { <SectorHome viewer requests reports /> }.into_any()
                    }
                    Ok(Home::Gab { viewer, requests, public_url, units, sectors, reports }) => {
                        view! { <GabPanel viewer requests public_url units sectors reports /> }.into_any()
                    }
                    Err(e) => error_box(&e),
                }
            })}
        </Suspense>
    }
}

/// Lista de relatórios com progresso.
#[component]
fn ReportList(token: String, reports: Vec<ReportSummary>, show_unit: bool) -> impl IntoView {
    if reports.is_empty() {
        return view! { <p class="muted">"Nenhum relatório cadastrado ainda."</p> }.into_any();
    }
    view! {
        <table class="table">
            <thead>
                <tr>
                    {show_unit.then(|| view! { <th>"Unidade"</th> })}
                    <th>"Relatório"</th>
                    <th>"Vistoria"</th>
                    <th>"Prazo"</th>
                    <th>"Respostas da unidade"</th>
                    <th>"Setores pendentes"</th>
                    <th>"Situação"</th>
                </tr>
            </thead>
            <tbody>
                {reports
                    .into_iter()
                    .map(|r| {
                        let href = format!("/a/{token}/r/{}", r.id);
                        let state = match (&r.submitted_at, r.items_answered == r.items_total && r.items_total > 0) {
                            (Some(at), _) => view! { <span class="pill status-C">{format!("Finalizado em {at}")}</span> }.into_any(),
                            (None, true) => view! { <span class="pill status-EA">"Pronto para finalizar"</span> }.into_any(),
                            (None, false) => view! { <span class="pill status-none">"Em preenchimento"</span> }.into_any(),
                        };
                        let action = match (&r.submitted_at, r.items_answered, r.items_total) {
                            (Some(_), _, _) => "Abrir",
                            (None, a, t) if t > 0 && a == t => "Revisar e finalizar",
                            (None, 0, _) => "Começar a responder",
                            _ => "Continuar respondendo",
                        };
                        let primary = r.submitted_at.is_none() && !show_unit;
                        view! {
                            <tr>
                                {show_unit.then(|| view! { <td><a href=href.clone()>{r.unit_name.clone()}</a></td> })}
                                <td>
                                    <a href=href.clone()>{r.title.clone()}</a>
                                    <div class="row-action">
                                        <a class=if primary { "btn primary small" } else { "btn small" } href=href>
                                            {format!("{action} →")}
                                        </a>
                                    </div>
                                </td>
                                <td>{r.inspection_date.clone().unwrap_or_else(|| "—".into())}</td>
                                <td>{r.due_date.clone().unwrap_or_else(|| "—".into())}</td>
                                <td><Progress done=r.items_answered total=r.items_total /></td>
                                <td>
                                    {if r.pending_requests > 0 {
                                        view! { <span class="pill status-P">{r.pending_requests}</span> }.into_any()
                                    } else {
                                        view! { <span class="muted">"—"</span> }.into_any()
                                    }}
                                </td>
                                <td>{state}</td>
                            </tr>
                        }
                    })
                    .collect_view()}
            </tbody>
        </table>
    }
    .into_any()
}

#[component]
fn UnitHome(viewer: Viewer, reports: Vec<ReportSummary>) -> impl IntoView {
    let token = viewer.token.clone();
    let name = viewer.role.label();
    view! {
        <TopBar viewer />
        <main class="page">
            <h1>{name}</h1>
            <p class="lead">
                "Responda cada item do relatório da Vigilância Sanitária. Quando a demanda depender "
                "de outro setor, marque o setor na sua resposta: ele será avisado e responderá na sequência."
            </p>
            <section class="card">
                <h2>"Relatórios da unidade"</h2>
                <p class="muted">
                    "Cada resposta fica salva assim que você clica em \"Enviar resposta\". Você pode "
                    "fechar e voltar outro dia pelo mesmo link: clique em \"Continuar respondendo\" para "
                    "seguir de onde parou. Quando todos os itens estiverem respondidos, finalize o relatório."
                </p>
                <ReportList token=token.clone() reports show_unit=false />
            </section>
            <details class="card">
                <summary>"Cadastrar um relatório"</summary>
                <p class="muted">
                    "Normalmente a Gerência da Atenção Básica já cadastra o relatório. "
                    "Use esta opção somente se o seu relatório não aparece acima."
                </p>
                <NewReportForm token />
            </details>
        </main>
    }
}

/// Itens em que o setor (ou a GAB) foi acionado.
#[component]
fn RequestTable(token: String, requests: Vec<PendingRequest>) -> impl IntoView {
    view! {
        <table class="table">
            <thead>
                <tr>
                    <th>"Unidade"</th>
                    <th>"Item"</th>
                    <th>"Apontamento"</th>
                    <th>"Marcado em"</th>
                    <th>"Respondido em"</th>
                    <th></th>
                </tr>
            </thead>
            <tbody>
                {requests
                    .into_iter()
                    .map(|r| {
                        let href = format!("/a/{token}/r/{}#item-{}", r.report_id, r.item_id);
                        view! {
                            <tr>
                                <td>{r.unit_name}</td>
                                <td class="num">{r.item_number}</td>
                                <td class="clip">{r.finding}</td>
                                <td>{r.requested_at}</td>
                                <td>{r.answered_at.unwrap_or_default()}</td>
                                <td><a class="btn small" href=href>"Abrir"</a></td>
                            </tr>
                        }
                    })
                    .collect_view()}
            </tbody>
        </table>
    }
}

#[component]
fn SectorHome(viewer: Viewer, requests: Vec<PendingRequest>, reports: Vec<ReportSummary>) -> impl IntoView {
    let token = viewer.token.clone();
    let (pending, answered): (Vec<_>, Vec<_>) =
        requests.into_iter().partition(|r| r.answered_at.is_none());
    let sector = match &viewer.role {
        Role::Sector(s) => s.clone(),
        Role::Unit { .. } => unreachable!(),
    };
    let pending_count = pending.len();
    let answered_count = answered.len();
    view! {
        <TopBar viewer />
        <main class="page">
            <h1 class="with-chip">
                {sector.name.clone()}
                <SectorChip sector=sector.clone() />
            </h1>
            <section class="card accent" style=format!("--c:{}", sector.color)>
                <h2>{format!("Itens aguardando a sua resposta ({pending_count})")}</h2>
                {if pending.is_empty() {
                    view! { <p class="muted">"Nenhuma demanda pendente no momento."</p> }.into_any()
                } else {
                    view! { <RequestTable token=token.clone() requests=pending /> }.into_any()
                }}
            </section>
            <details class="card">
                <summary>{format!("Já respondidos ({answered_count})")}</summary>
                <RequestTable token=token.clone() requests=answered />
            </details>
            <details class="card">
                <summary>"Todos os relatórios"</summary>
                <p class="muted">
                    "O setor também pode responder itens em que não foi marcado."
                </p>
                <ReportList token reports show_unit=true />
            </details>
        </main>
    }
}

#[component]
fn GabPanel(
    viewer: Viewer,
    requests: Vec<PendingRequest>,
    public_url: String,
    units: Vec<UnitRow>,
    sectors: Vec<SectorRow>,
    reports: Vec<ReportSummary>,
) -> impl IntoView {
    let token = viewer.token.clone();
    let real = || units.iter().filter(|u| !u.is_test);
    let with_report = real().filter(|u| u.reports > 0).count();
    let finished = real().filter(|u| u.reports > 0 && u.submitted == u.reports).count();
    let pending_sectors: i64 = sectors.iter().filter(|s| !s.sector.is_central).map(|s| s.pending).sum();
    let gab_pending: Vec<PendingRequest> =
        requests.into_iter().filter(|r| r.answered_at.is_none()).collect();
    let gab_color = sectors
        .iter()
        .find(|s| s.sector.is_central)
        .map(|s| s.sector.color.clone())
        .unwrap_or_default();
    let unit_options: Vec<(String, String)> =
        units.iter().filter(|u| u.active).map(|u| (u.id.clone(), u.name.clone())).collect();
    let (units, inactive): (Vec<UnitRow>, Vec<UnitRow>) = units.into_iter().partition(|u| u.active);
    let link = {
        let public_url = public_url.clone();
        move |t: &str| format!("{public_url}/a/{t}")
    };

    view! {
        <TopBar viewer />
        <main class="page wide">
            <h1>"Painel da Gerência da Atenção Básica"</h1>

            {(!gab_pending.is_empty()).then(|| view! {
                <section class="card accent" style=format!("--c:{gab_color}")>
                    <h2>{format!("Itens aguardando a resposta da GAB ({})", gab_pending.len())}</h2>
                    <p class="muted">"Itens em que a unidade ou um setor acionou a Gerência da Atenção Básica."</p>
                    <RequestTable token=token.clone() requests=gab_pending.clone() />
                </section>
            })}

            <div class="stats">
                <div class="stat">
                    <span class="value">{with_report}</span>
                    <span class="label">"unidades com relatório"</span>
                </div>
                <div class="stat">
                    <span class="value">{finished}</span>
                    <span class="label">"unidades finalizaram"</span>
                </div>
                <div class="stat">
                    <span class="value">{with_report - finished}</span>
                    <span class="label">"unidades em preenchimento"</span>
                </div>
                <div class="stat">
                    <span class="value">{pending_sectors}</span>
                    <span class="label">"respostas de setores pendentes"</span>
                </div>
            </div>

            <section class="card">
                <h2>"Setores"</h2>
                <div class="sector-grid">
                    {sectors
                        .iter()
                        .filter(|s| !s.sector.is_central)
                        .map(|s| {
                            view! {
                                <div class="sector-card" style=format!("--c:{}", s.sector.color)>
                                    <strong>{s.sector.name.clone()}</strong>
                                    <span class="big">{s.pending}</span>
                                    <span class="muted">"pendentes"</span>
                                    <span class="muted">{format!("{} respondidas", s.answered)}</span>
                                </div>
                            }
                        })
                        .collect_view()}
                </div>
            </section>

            <section class="card">
                <h2>"Relatórios"</h2>
                <ReportList token=token.clone() reports show_unit=true />
            </section>

            <details class="card">
                <summary>"Cadastrar relatório da VISA"</summary>
                <NewReportForm token=token.clone() units=unit_options />
            </details>

            <section class="card" id="links">
                <h2>"Links de acesso"</h2>
                <p class="muted">
                    "Envie a cada unidade e a cada setor somente o seu próprio link. "
                    "Quem tem o link consegue acessar; se um link for repassado indevidamente, gere um novo."
                </p>
                <h3>"Setores"</h3>
                <table class="table">
                    <tbody>
                        {sectors
                            .iter()
                            .map(|s| {
                                let url = link(&s.token);
                                let regen = format!("/a/{token}/links/setor/{}", s.sector.code);
                                view! {
                                    <tr>
                                        <td><SectorChip sector=s.sector.clone() /></td>
                                        <td class="grow"><input class="link" readonly value=url /></td>
                                        <td>
                                            <ConfirmButton
                                                action=regen
                                                label="Gerar novo link"
                                                question="O link atual deixará de funcionar. Continuar?"
                                                class="small"
                                            />
                                        </td>
                                    </tr>
                                }
                            })
                            .collect_view()}
                    </tbody>
                </table>
                <h3 id="unidades">{format!("Unidades desta rodada ({})", units.iter().filter(|u| !u.is_test).count())}</h3>
                <table class="table">
                    <thead>
                        <tr>
                            <th>"Unidade"</th>
                            <th>"Link"</th>
                            <th>"Respostas"</th>
                            <th>"Relatórios finalizados"</th>
                            <th></th>
                        </tr>
                    </thead>
                    <tbody>
                        {units
                            .into_iter()
                            .map(|u| {
                                let url = link(&u.token);
                                let regen = format!("/a/{token}/links/unidade/{}", u.id);
                                let deactivate = format!("/a/{token}/unidades/{}/desativar", u.id);
                                view! {
                                    <tr>
                                        <td>
                                            {u.name}
                                            {u.is_test.then(|| view! { " " <span class="pill status-EA">"teste"</span> })}
                                        </td>
                                        <td class="grow"><input class="link" readonly value=url /></td>
                                        <td><Progress done=u.items_answered total=u.items_total /></td>
                                        <td>{format!("{} de {}", u.submitted, u.reports)}</td>
                                        <td>
                                            <ConfirmButton
                                                action=regen
                                                label="Gerar novo link"
                                                question="O link atual desta unidade deixará de funcionar. Continuar?"
                                                class="small"
                                            />
                                            " "
                                            <ConfirmButton
                                                action=deactivate
                                                label="Desativar"
                                                question="Desativar esta unidade? O link dela deixa de funcionar (os relatórios e respostas são mantidos)."
                                                class="small"
                                            />
                                        </td>
                                    </tr>
                                }
                            })
                            .collect_view()}
                    </tbody>
                </table>
                <p class="hint">
                    "A \"Unidade de Teste\" serve para treinar: use o link dela para experimentar todos os passos. "
                    "Ela não entra nos totais do painel; depois, exclua o relatório de teste."
                </p>
                {(!inactive.is_empty()).then(|| {
                    let count = inactive.len();
                    view! {
                        <details class="inactive">
                            <summary>{format!("Unidades fora desta rodada ({count}) — sem link ativo")}</summary>
                            <table class="table">
                                <tbody>
                                    {inactive
                                        .into_iter()
                                        .map(|u| {
                                            let activate = format!("/a/{token}/unidades/{}/ativar", u.id);
                                            view! {
                                                <tr>
                                                    <td class="grow">{u.name}</td>
                                                    <td>
                                                        <form method="post" action=activate class="inline">
                                                            <button type="submit" class="btn small">"Ativar"</button>
                                                        </form>
                                                    </td>
                                                </tr>
                                            }
                                        })
                                        .collect_view()}
                                </tbody>
                            </table>
                        </details>
                    }
                })}
                <form method="post" action=format!("/a/{token}/unidades") class="form row">
                    <label class="grow">"Nova unidade" <input name="nome" required placeholder="Ex.: CSF Nova Esperança" /></label>
                    <button type="submit" class="btn">"Incluir unidade"</button>
                </form>
            </section>
        </main>
    }
}
