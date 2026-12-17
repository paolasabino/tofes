//! Tela de um relatório: itens, sequência de respostas e formulários.

use leptos::prelude::*;
use leptos_router::hooks::use_params_map;

use super::common::*;
use crate::api::load_report;
use crate::model::*;

#[component]
pub fn ReportPage() -> impl IntoView {
    let params = use_params_map();
    let key = move || {
        let p = params.read();
        (p.get("token").unwrap_or_default(), p.get("id").unwrap_or_default())
    };
    let data = Resource::new(key, |(token, id)| load_report(token, id));
    view! {
        <Suspense fallback=loading>
            {move || Suspend::new(async move {
                match data.await {
                    Ok(d) => view! { <ReportView d /> }.into_any(),
                    Err(e) => error_box(&e),
                }
            })}
        </Suspense>
    }
}

/// O que cada item precisa saber sobre a página.
#[derive(Clone)]
struct Ctx {
    base: String,
    token: String,
    viewer: Viewer,
    sectors: Vec<Sector>,
    can_respond: bool,
    can_edit_items: bool,
}

impl Ctx {
    fn sector(&self, code: &str) -> Option<Sector> {
        self.sectors.iter().find(|s| s.code == code).cloned()
    }
}

#[component]
fn ReportView(d: ReportDetail) -> impl IntoView {
    let s = d.summary.clone();
    let token = d.viewer.token.clone();
    let base = format!("/a/{token}/r/{}", s.id);
    let ctx = Ctx {
        base: base.clone(),
        token: token.clone(),
        viewer: d.viewer.clone(),
        sectors: d.sectors.clone(),
        can_respond: d.can_respond,
        can_edit_items: d.can_edit_items,
    };
    let is_gab = d.viewer.role.is_gab();
    let is_unit = matches!(d.viewer.role, Role::Unit { .. });
    let missing = s.items_total - s.items_answered;
    // Primeiro item ainda sem resposta da unidade (ou da GAB), para continuar de onde parou.
    let next_open = d
        .items
        .iter()
        .find(|i| !i.responses.iter().any(|r| r.from_unit_or_gab))
        .map(|i| format!("#item-{}", i.id));

    let sections = ["exigencia", "odontologia", "documento"]
        .into_iter()
        .filter_map(|kind| {
            let items: Vec<ItemView> = d.items.iter().filter(|i| i.kind == kind).cloned().collect();
            if items.is_empty() {
                return None;
            }
            let ctx = ctx.clone();
            Some(view! {
                <section class="section">
                    <h2>{kind_label(kind)}</h2>
                    {items
                        .into_iter()
                        .map(|item| view! { <ItemCard item ctx=ctx.clone() /> })
                        .collect_view()}
                </section>
            })
        })
        .collect_view();

    view! {
        <TopBar viewer=d.viewer.clone() />
        <main class="page">
            <p class="crumbs">
                <a href=format!("/a/{token}")>"← Voltar"</a>
            </p>
            <header class="card report-head">
                <div>
                    <h1>{s.unit_name.clone()}</h1>
                    <p class="lead">{s.title.clone()}</p>
                    <dl class="meta">
                        {s.inspection_date.clone().map(|v| view! { <div><dt>"Vistoria"</dt><dd>{v}</dd></div> })}
                        {s.due_date.clone().map(|v| view! { <div><dt>"Prazo"</dt><dd>{v}</dd></div> })}
                        {(!d.memo.is_empty()).then(|| view! { <div><dt>"Memorando"</dt><dd>{d.memo.clone()}</dd></div> })}
                        {(!d.inspectors.is_empty()).then(|| view! { <div><dt>"Fiscais"</dt><dd>{d.inspectors.clone()}</dd></div> })}
                        {d.source_pdf.clone().map(|name| view! {
                            <div>
                                <dt>"Relatório da VISA"</dt>
                                <dd>
                                    <a href=format!("{base}/original") target="_blank" rel="external">
                                        {format!("📄 {name}")}
                                    </a>
                                </dd>
                            </div>
                        })}
                    </dl>
                </div>
                <div class="head-side">
                    <Progress done=s.items_answered total=s.items_total />
                    {match &s.submitted_at {
                        Some(at) => view! { <span class="pill status-C">{format!("Finalizado em {at}")}</span> }.into_any(),
                        None if s.items_total == 0 => view! { <span class="pill status-none">"Sem itens"</span> }.into_any(),
                        None if missing > 0 => view! {
                            <span class="muted">{format!("Faltam {missing} item(ns) da unidade")}</span>
                            {next_open.clone().map(|href| view! {
                                <a class="btn primary" href=href rel="external">"Ir para o próximo item sem resposta ↓"</a>
                            })}
                        }.into_any(),
                        None => view! { <span class="pill status-EA">"Todos os itens respondidos"</span> }.into_any(),
                    }}
                    {(s.pending_requests > 0).then(|| view! {
                        <span class="pill status-P">{format!("{} resposta(s) de setor pendente(s)", s.pending_requests)}</span>
                    })}
                    <a
                        class=if s.submitted_at.is_some() { "btn primary" } else { "btn" }
                        href=format!("{base}/documento")
                        target="_blank"
                        rel="external"
                    >
                        {if s.submitted_at.is_some() { "Documento final (PDF)" } else { "Prévia do documento final" }}
                    </a>
                    {d.can_submit.then(|| view! {
                        <ConfirmButton
                            action=format!("{base}/finalizar")
                            label="Finalizar e enviar"
                            question="Finalizar o relatório? Depois disso a unidade não poderá mais alterar as respostas (os setores ainda podem responder)."
                            class="primary"
                        />
                    })}
                    {d.can_reopen.then(|| view! {
                        <ConfirmButton
                            action=format!("{base}/reabrir")
                            label="Reabrir para a unidade"
                            question="Reabrir o relatório para a unidade editar novamente?"
                        />
                    })}
                    {(is_unit && !d.can_submit && s.submitted_at.is_none() && s.items_total > 0).then(|| view! {
                        <span class="hint">"Responda todos os itens para poder finalizar."</span>
                    })}
                </div>
            </header>

            <div class="legend">
                <span class="muted">"Cores: "</span>
                <span class="chip" style=format!("--c:{UNIT_COLOR}")>"Unidade"</span>
                {d.sectors.iter().map(|s| view! { <SectorChip sector=s.clone() /> }).collect_view()}
            </div>

            {sections}

            // Incluir item: só a GAB (para relatórios digitalizados ou item que a leitura
            // do PDF não pegou). A unidade responde apenas aos itens da VISA.
            {is_gab.then(|| view! {
                <details class="card" id="novo-item">
                    <summary>"Incluir item"</summary>
                    <ItemForm action=format!("{base}/itens") with_kind=true />
                </details>
            })}

            {is_gab.then(|| view! {
                <div class="danger-zone">
                    <ConfirmButton
                        action=format!("{base}/excluir")
                        label="Excluir relatório"
                        question="Excluir este relatório com todos os itens, respostas e anexos? Esta ação não pode ser desfeita."
                        class="danger small"
                    />
                </div>
            })}
        </main>
    }
}

#[component]
fn ItemCard(item: ItemView, ctx: Ctx) -> impl IntoView {
    let my_sector = match &ctx.viewer.role {
        Role::Sector(s) if !s.is_central => Some(s.code.clone()),
        _ => None,
    };
    let needs_me = my_sector
        .as_ref()
        .is_some_and(|code| item.requests.iter().any(|r| &r.sector == code && !r.answered));
    let has_responses = !item.responses.is_empty();
    let answered_by_unit_or_gab = item.responses.iter().any(|r| r.from_unit_or_gab);
    let class = if needs_me {
        "item card needs-me"
    } else if !answered_by_unit_or_gab {
        "item card unanswered"
    } else {
        "item card"
    };
    let item_base = format!("{}/itens/{}", ctx.base, item.id);
    // Quem responde não aciona a si mesmo.
    let reply_sectors: Vec<Sector> = ctx
        .sectors
        .iter()
        .filter(|s| !matches!(&ctx.viewer.role, Role::Sector(me) if me.code == s.code))
        .cloned()
        .collect();
    let (finding_label, requirement_label) = match item.kind.as_str() {
        "exigencia" => ("A) Encontrado", "B) Adequação solicitada"),
        "odontologia" => ("Recomendação", ""),
        _ => ("Documento", ""),
    };
    // A unidade responde primeiro; quem foi marcado responde em seguida.
    let open_form = needs_me || (matches!(ctx.viewer.role, Role::Unit { .. }) && !has_responses);
    let can_delete_item = ctx.viewer.role.is_gab() || (ctx.can_edit_items && !has_responses);

    view! {
        <article class=class id=format!("item-{}", item.id)>
            <div class="item-head">
                <span class="num">{item.number.clone()}</span>
                <StatusPill status=item.status() />
                <span class="requests">
                    {item
                        .requests
                        .iter()
                        .filter_map(|r| ctx.sector(&r.sector).map(|s| (s, r.answered)))
                        .map(|(s, answered)| view! { <SectorChip sector=s pending=!answered /> })
                        .collect_view()}
                </span>
                {needs_me.then(|| view! { <span class="pill status-P">"Sua resposta é solicitada"</span> })}
            </div>
            <div class="finding">
                <p>
                    <span class="label">{finding_label}</span>
                    {item.finding.clone()}
                </p>
                {(!item.requirement.is_empty()).then(|| view! {
                    <p><span class="label">{requirement_label}</span>{item.requirement.clone()}</p>
                })}
            </div>

            <div class="thread">
                {item
                    .responses
                    .iter()
                    .cloned()
                    .map(|r| view! { <ResponseCard r ctx=ctx.clone() /> })
                    .collect_view()}
            </div>

            {ctx.can_respond.then(|| view! {
                <ReplyForm
                    action=format!("{item_base}/respostas")
                    sectors=reply_sectors.clone()
                    open=open_form
                    first=!has_responses
                />
            })}

            {ctx.can_edit_items.then(|| view! {
                <details class="edit-item">
                    <summary>"Editar item"</summary>
                    <ItemForm
                        action=format!("{item_base}/editar")
                        number=item.number.clone()
                        finding=item.finding.clone()
                        requirement=item.requirement.clone()
                    />
                    {can_delete_item.then(|| view! {
                        <ConfirmButton
                            action=format!("{item_base}/excluir")
                            label="Excluir item"
                            question="Excluir este item? As respostas e anexos dele também serão excluídos."
                            class="danger small"
                        />
                    })}
                </details>
            })}
        </article>
    }
}

#[component]
fn ResponseCard(r: ResponseView, ctx: Ctx) -> impl IntoView {
    let delete = format!("{}/respostas/{}/excluir", ctx.base, r.id);
    let edit = format!("{}/respostas/{}/editar", ctx.base, r.id);
    let token = ctx.token.clone();
    // Na edição valem os setores de quem assinou a resposta, não de quem edita.
    let edit_sectors: Vec<Sector> =
        ctx.sectors.iter().filter(|s| s.code != r.author_sector).cloned().collect();
    let stamp = match &r.updated_at {
        Some(u) => format!("{} · {} · editada em {u}", r.author_name, r.created_at),
        None => format!("{} · {}", r.author_name, r.created_at),
    };
    view! {
        <div class="response" style=format!("--c:{}", r.author_color) id=format!("resposta-{}", r.id)>
            <div class="response-head">
                <span class="author">{r.author_label.clone()}</span>
                <span class="muted">{stamp}</span>
                <StatusPill status=Some(r.status.clone()) />
            </div>
            <p class="body">{r.body.clone()}</p>
            <dl class="meta small">
                {(!r.responsible.is_empty()).then(|| view! { <div><dt>"Responsável"</dt><dd>{r.responsible.clone()}</dd></div> })}
                {(!r.deadline.is_empty()).then(|| view! { <div><dt>"Data"</dt><dd>{r.deadline.clone()}</dd></div> })}
            </dl>
            {(!r.marked_sectors.is_empty()).then(|| view! {
                <p class="marked">
                    <span class="muted">"Setores acionados: "</span>
                    {r.marked_sectors
                        .iter()
                        .filter_map(|c| ctx.sector(c))
                        .map(|s| view! { <SectorChip sector=s /> })
                        .collect_view()}
                </p>
            })}
            {(!r.attachments.is_empty()).then(|| view! {
                <ul class="files">
                    {r.attachments
                        .iter()
                        .map(|a| {
                            let href = format!("/a/{token}/anexos/{}", a.id);
                            view! {
                                <li>
                                    <a href=href target="_blank" rel="external">
                                        {format!("📎 {}", a.file_name)}
                                    </a>
                                    <span class="muted">{format!(" ({})", format_size(a.size_bytes))}</span>
                                </li>
                            }
                        })
                        .collect_view()}
                </ul>
            })}
            {r.can_change.then(|| view! {
                <ReplyForm
                    action=edit
                    sectors=edit_sectors
                    open=false
                    first=false
                    initial=r.clone()
                />
                <ConfirmButton
                    action=delete
                    label="Excluir resposta"
                    question="Excluir esta resposta e seus anexos?"
                    class="link-btn"
                />
            })}
        </div>
    }
}

/// Digita a data já com as barras: "16102026" vira "16/10/2026".
fn mask_date(raw: &str) -> String {
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).take(8).collect();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i == 2 || i == 4 {
            out.push('/');
        }
        out.push(c);
    }
    out
}

/// "Concluído em 10/12/2026" → "10/12/2026".
fn date_of(deadline: &str) -> String {
    deadline.rsplit(' ').next().map(mask_date).unwrap_or_default()
}

/// Formulário de resposta. Com `initial`, edita uma resposta já enviada.
#[component]
fn ReplyForm(
    action: String,
    sectors: Vec<Sector>,
    open: bool,
    first: bool,
    #[prop(optional)] initial: Option<ResponseView>,
) -> impl IntoView {
    let editing = initial.is_some();
    let init = initial.unwrap_or_else(|| ResponseView {
        id: String::new(),
        author_label: String::new(),
        author_color: String::new(),
        author_name: String::new(),
        body: String::new(),
        responsible: String::new(),
        deadline: String::new(),
        status: String::new(),
        marked_sectors: Vec::new(),
        created_at: String::new(),
        attachments: Vec::new(),
        can_change: false,
        author_sector: String::new(),
        updated_at: None,
        from_unit_or_gab: false,
    });
    let (status, set_status) = signal(init.status.clone());
    let (date, set_date) = signal(date_of(&init.deadline));
    let show_marks = move || matches!(status.get().as_str(), "EA" | "P");
    let date_label = move || match status.get().as_str() {
        "C" => "Concluído em",
        "EA" | "P" => "Solicitado em",
        _ => "Data",
    };
    let summary = if editing {
        "Editar resposta"
    } else if first {
        "Responder este item"
    } else {
        "Acrescentar resposta"
    };
    let class = if editing { "reply edit-response" } else { "reply" };
    let submit = if editing { "Salvar alterações" } else { "Enviar resposta" };
    let st = init.status.clone();
    let marked = init.marked_sectors.clone();
    let existing = init.attachments.clone();
    view! {
        <details class=class open=open>
            <summary>{summary}</summary>
            <form method="post" action=action enctype="multipart/form-data" class="form">
                <p class="hint">"Todos os campos são obrigatórios, exceto os anexos."</p>
                <label>
                    "Resposta / ação corretiva realizada ou proposta"
                    <textarea name="resposta" rows="4" required>{init.body.clone()}</textarea>
                </label>
                <div class="row">
                    <label class="grow">
                        "Responsável"
                        <input
                            name="responsavel"
                            required
                            placeholder="Ex.: Enfermeira da unidade, Patrimônio"
                            value=init.responsible.clone()
                        />
                    </label>
                    <label>
                        "Situação"
                        <select
                            name="situacao"
                            required
                            on:change=move |ev| set_status.set(event_target_value(&ev))
                        >
                            <option value="" disabled selected=st.is_empty()>"Selecione"</option>
                            <option value="C" selected=st == "C">"C – Concluído"</option>
                            <option value="EA" selected=st == "EA">"EA – Em andamento"</option>
                            <option value="P" selected=st == "P">"P – Pendente"</option>
                        </select>
                    </label>
                    <label class:hidden=move || status.get().is_empty()>
                        {date_label}
                        <input
                            name="data"
                            required
                            inputmode="numeric"
                            placeholder="dd/mm/aaaa"
                            maxlength="10"
                            pattern="[0-9]{2}/[0-9]{2}/[0-9]{4}"
                            title="Use o formato dd/mm/aaaa"
                            prop:value=date
                            on:input=move |ev| set_date.set(mask_date(&event_target_value(&ev)))
                        />
                    </label>
                </div>
                <fieldset class="marks" class:hidden=move || !show_marks()>
                    <legend>"Acionar setor (opcional)"</legend>
                    <p class="hint">
                        "Marque o setor ao qual a demanda foi solicitada. Ele verá o item e responderá na sequência."
                    </p>
                    {sectors
                        .into_iter()
                        .map(|s| {
                            let checked = marked.contains(&s.code);
                            view! {
                                <label class="chip-check" style=format!("--c:{}", s.color)>
                                    <input type="checkbox" name="setores" value=s.code checked=checked />
                                    {s.short_name}
                                </label>
                            }
                        })
                        .collect_view()}
                </fieldset>
                {(!existing.is_empty()).then(|| view! {
                    <fieldset class="current-files">
                        <legend>"Anexos enviados"</legend>
                        <p class="hint">"Marque os que devem ser removidos."</p>
                        {existing
                            .into_iter()
                            .map(|a| view! {
                                <label class="check">
                                    <input type="checkbox" name="remover_anexo" value=a.id />
                                    {format!("Remover {} ({})", a.file_name, format_size(a.size_bytes))}
                                </label>
                            })
                            .collect_view()}
                    </fieldset>
                })}
                <label>
                    {if editing { "Novos anexos – opcional" } else { "Anexos (fotos, memorandos, laudos) – opcional" }}
                    <span class="hint">"PDF, Word (.doc/.docx), PNG ou JPEG."</span>
                    <input
                        type="file"
                        name="anexos"
                        multiple
                        accept=".pdf,.doc,.docx,.png,.jpg,.jpeg,application/pdf,application/msword,application/vnd.openxmlformats-officedocument.wordprocessingml.document,image/png,image/jpeg"
                    />
                </label>
                <div class="row end">
                    <label class="grow">
                        "Seu nome"
                        <input name="autor" required autocomplete="name" value=init.author_name.clone() />
                    </label>
                    <button type="submit" class="btn primary">{submit}</button>
                </div>
            </form>
        </details>
    }
}

#[component]
fn ItemForm(
    action: String,
    #[prop(optional)] with_kind: bool,
    #[prop(optional)] number: String,
    #[prop(optional)] finding: String,
    #[prop(optional)] requirement: String,
) -> impl IntoView {
    view! {
        <form method="post" action=action class="form">
            <div class="row">
                {with_kind.then(|| view! {
                    <label>
                        "Tipo"
                        <select name="tipo">
                            <option value="exigencia">"Exigência"</option>
                            <option value="odontologia">"Recomendação odontológica"</option>
                            <option value="documento">"Documento solicitado"</option>
                        </select>
                    </label>
                })}
                <label>"Número" <input name="numero" value=number size="6" /></label>
            </div>
            <label>
                "O que foi apontado (A)"
                <textarea name="encontrado" rows="3" required>{finding}</textarea>
            </label>
            <label>
                "Adequação solicitada (B)"
                <textarea name="adequacao" rows="2">{requirement}</textarea>
            </label>
            <button type="submit" class="btn">"Salvar item"</button>
        </form>
    }
}
