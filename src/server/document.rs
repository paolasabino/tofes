//! Documento final de resposta à VISA ("Resposta ao Relatório de Vistoria Sanitária –
//! Plano de Ação"), no mesmo formato das respostas já enviadas. É uma página HTML
//! preparada para impressão: o navegador salva em PDF (Imprimir → Salvar como PDF).

use std::collections::HashMap;
use std::fmt::Write as _;

use axum::{
    Form,
    extract::{Path, State},
    response::{Html, Redirect},
};
use sqlx::types::{
    Uuid,
    chrono::{DateTime, FixedOffset, NaiveDate, Utc},
};

use super::access::Actor;
use super::handlers::{AppError, Res, actor, field};
use super::queries::report_detail;
use crate::model::{Attachment, ItemView, ResponseView, format_size};
use crate::state::AppState;

const MONTHS: [&str; 12] = [
    "janeiro", "fevereiro", "março", "abril", "maio", "junho", "julho", "agosto", "setembro",
    "outubro", "novembro", "dezembro",
];

fn date_long(d: NaiveDate) -> String {
    let month: usize = d.format("%m").to_string().parse().unwrap_or(1);
    format!("{} de {} de {}", d.format("%-d"), MONTHS[month - 1], d.format("%Y"))
}

fn today_local(ts: DateTime<Utc>) -> NaiveDate {
    ts.with_timezone(&FixedOffset::west_opt(3 * 3600).unwrap()).date_naive()
}

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            '\n' => out.push_str("<br>"),
            '\r' => {}
            _ => out.push(c),
        }
    }
    out
}

fn or_dash(s: &str) -> String {
    if s.trim().is_empty() { "—".into() } else { esc(s) }
}

struct UnitInfo {
    unit_id: Uuid,
    name: String,
    address: String,
    coordinator: String,
    contact: String,
    inspection_date: Option<NaiveDate>,
    submitted_at: Option<DateTime<Utc>>,
}

async fn unit_info(st: &AppState, report_id: Uuid) -> Res<UnitInfo> {
    let (unit_id, name, address, coordinator, contact, inspection_date, submitted_at) =
        sqlx::query_as::<_, (Uuid, String, String, String, String, Option<NaiveDate>, Option<DateTime<Utc>>)>(
            "select u.id, u.name, u.address, u.coordinator, u.contact, r.inspection_date, r.submitted_at
             from reports r join units u on u.id = r.unit_id where r.id = $1",
        )
        .bind(report_id)
        .fetch_one(&st.db)
        .await?;
    Ok(UnitInfo { unit_id, name, address, coordinator, contact, inspection_date, submitted_at })
}

fn can_edit_info(actor: &Actor, unit_id: Uuid) -> bool {
    actor.is_gab() || actor.unit_id() == Some(unit_id)
}

/// Numera os anexos na ordem em que aparecem no documento.
struct Annexes<'a> {
    list: Vec<(&'a Attachment, String)>,
    number: HashMap<&'a str, usize>,
}

impl<'a> Annexes<'a> {
    fn new(items: &'a [ItemView]) -> Self {
        let mut list = Vec::new();
        let mut number = HashMap::new();
        for item in items {
            let origin = match item.kind.as_str() {
                "odontologia" => format!("Consultório odontológico – {}", item.number),
                "documento" => format!("Documento {}", item.number),
                _ => format!("Item {}", item.number),
            };
            for r in &item.responses {
                for a in &r.attachments {
                    list.push((a, origin.clone()));
                    number.insert(a.id.as_str(), list.len());
                }
            }
        }
        Annexes { list, number }
    }

    fn refs<'r>(&self, responses: impl IntoIterator<Item = &'r ResponseView>) -> String {
        let nums: Vec<String> = responses
            .into_iter()
            .flat_map(|r| r.attachments.iter())
            .filter_map(|a| self.number.get(a.id.as_str()))
            .map(|n| n.to_string())
            .collect();
        match nums.len() {
            0 => "Não se aplica".into(),
            1 => format!("Anexo {}", nums[0]),
            _ => format!("Anexos {}", nums.join(", ")),
        }
    }
}

/// Texto da resposta; com mais de uma resposta no item, identifica quem escreveu
/// (como "PATRIMÔNIO: …" nas respostas anteriores).
fn answer_text(r: &ResponseView, several: bool) -> String {
    if several {
        format!("<strong>{}:</strong> {}", esc(&r.author_label.to_uppercase()), esc(&r.body))
    } else {
        esc(&r.body)
    }
}

fn responsible(r: &ResponseView) -> String {
    if r.responsible.trim().is_empty() { esc(&r.author_label) } else { esc(&r.responsible) }
}

pub async fn page(
    State(st): State<AppState>,
    Path((token, id)): Path<(String, Uuid)>,
) -> Res<Html<String>> {
    let actor = actor(&st, &token).await?;
    let d = report_detail(&st.db, &actor, &token, id).await?.ok_or_else(AppError::not_found)?;
    let info = unit_info(&st, id).await?;
    let annexes = Annexes::new(&d.items);
    let base = format!("/a/{token}/r/{id}");

    let unit_upper = info.name.to_uppercase();
    let file_title = format!(
        "{}_Resposta_Relatorio_Vigilancia_Sanitaria",
        unit_upper.trim_start_matches("CSF ").replace(['/', ' '], "_")
    );
    let doc_date = today_local(info.submitted_at.unwrap_or_else(Utc::now));
    let inspection = info.inspection_date.map(date_long);
    let inspection_short = d.summary.inspection_date.clone().unwrap_or_default();

    let mut h = String::new();
    let _ = write!(
        h,
        r#"<!DOCTYPE html><html lang="pt-BR"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title><style>{css}</style></head><body>"#,
        title = esc(&file_title),
        css = CSS,
    );

    // ---------- barra de ações (não sai no PDF) ----------
    let _ = write!(
        h,
        r#"<div class="toolbar no-print"><div class="bar">
<a href="{base}">← Voltar ao relatório</a>
<button type="button" class="primary" onclick="window.print()">Salvar em PDF / Imprimir</button>
</div>
<p class="tip">Na janela que abrir, escolha <strong>“Salvar como PDF”</strong> como destino.
O nome do arquivo já vem preenchido.</p>"#
    );
    if d.summary.submitted_at.is_none() {
        let _ = write!(
            h,
            r#"<p class="warn">Prévia: este relatório ainda não foi finalizado pela unidade. O documento final é o gerado depois de finalizar.</p>"#
        );
    }
    let missing_info = info.address.is_empty() || info.coordinator.is_empty() || info.contact.is_empty();
    if can_edit_info(&actor, info.unit_id) {
        let _ = write!(
            h,
            r#"<details class="unit-form"{open}><summary>Dados da unidade no documento{hint}</summary>
<form method="post" action="{base}/documento/dados">
<label>Endereço<input name="endereco" value="{a}" placeholder="Ex.: Rua Cunha Porã, 550E, Bairro Efapi"></label>
<label>Coordenador(a) da unidade<input name="coordenador" value="{c}" placeholder="Nome – COREN/SC – Matrícula"></label>
<label>Telefone / e-mail<input name="contato" value="{t}" placeholder="(49) 0000-0000 | csf@chapeco.sc.gov.br"></label>
<button type="submit">Salvar dados</button></form></details>"#,
            open = if missing_info { " open" } else { "" },
            hint = if missing_info { " (preencha antes de gerar o PDF)" } else { "" },
            a = esc(&info.address),
            c = esc(&info.coordinator),
            t = esc(&info.contact),
        );
    }
    h.push_str("</div>");

    // ---------- documento ----------
    let _ = write!(
        h,
        r#"<main class="doc">
<header class="letterhead"><div>PREFEITURA DE CHAPECÓ</div><div>SECRETARIA DE SAÚDE</div></header>
<h1>RESPOSTA AO RELATÓRIO DE VISTORIA SANITÁRIA</h1>
<h2 class="sub">PLANO DE AÇÃO PARA ADEQUAÇÃO DAS EXIGÊNCIAS</h2>
<p class="right">Chapecó, {date}</p>
<p>À<br>Vigilância Sanitária Chapecó</p>
<p><strong>Assunto:</strong> Resposta ao Relatório de Vistoria Sanitária{memo}</p>
<h3>1. IDENTIFICAÇÃO DA UNIDADE DE SAÚDE</h3>
<table class="ident">
<tr><th>Unidade de Saúde</th><td>MUNICÍPIO DE CHAPECÓ – {unit}</td></tr>
<tr><th>Endereço</th><td>{address}</td></tr>
<tr><th>Coordenador(a) da Unidade</th><td>{coord}</td></tr>
<tr><th>Telefone / E-mail</th><td>{contact}</td></tr>
<tr><th>Data da vistoria</th><td>{insp}</td></tr>
<tr><th>Fiscais sanitários</th><td>{fiscais}</td></tr>
</table>
<p>Prezados(as) Fiscais Sanitários(as),</p>
<p class="just">Em atendimento ao Relatório de Vistoria Sanitária referente à vistoria realizada{insp_long} nesta unidade, encaminhamos o Plano de Ação com as medidas corretivas adotadas e/ou programadas para cada uma das exigências apontadas, bem como o registro fotográfico das melhorias realizadas e as cópias dos documentos solicitados.</p>"#,
        date = date_long(doc_date),
        memo = if d.memo.is_empty() { String::new() } else { format!(" - Memorando nº {}", esc(&d.memo)) },
        unit = esc(&unit_upper),
        address = or_dash(&info.address),
        coord = or_dash(&info.coordinator),
        contact = or_dash(&info.contact),
        insp = or_dash(&inspection_short),
        fiscais = or_dash(&d.inspectors),
        insp_long = inspection.map(|v| format!(" em {v}")).unwrap_or_default(),
    );

    let of_kind = |k: &'static str| d.items.iter().filter(move |i| i.kind == k);

    // 2. Exigências: uma linha por resposta, como continuidade do item.
    h.push_str(
        r#"<h3>2. PLANO DE AÇÃO – RESPOSTA ÀS EXIGÊNCIAS DO RELATÓRIO</h3>
<p>Cada item do relatório contém a mesma numeração do relatório da Vigilância Sanitária (VISA).</p>
<p><strong>Legenda Situação:</strong> C = Concluído | EA = Em andamento | P = Pendente</p>
<table class="plan exig"><thead><tr><th>Item</th><th>Não conformidade apontada (resumo do item A)</th>
<th>Ação corretiva realizada ou proposta</th><th>Responsável / Setor demandado</th>
<th>Prazo previsto ou data de conclusão</th><th>Situação (C / EA / P)</th><th>Evidência (Anexo nº)</th></tr></thead><tbody>"#,
    );
    for item in of_kind("exigencia") {
        let rs = &item.responses;
        if rs.is_empty() {
            let _ = write!(
                h,
                r#"<tr><td class="c"><strong>{}</strong></td><td>{}</td><td class="missing">Sem resposta</td><td></td><td></td><td class="c">—</td><td></td></tr>"#,
                esc(&item.number),
                esc(&item.finding)
            );
            continue;
        }
        for (k, r) in rs.iter().enumerate() {
            h.push_str("<tr>");
            if k == 0 {
                let _ = write!(
                    h,
                    r#"<td class="c" rowspan="{n}"><strong>{num}</strong></td><td rowspan="{n}">{finding}</td>"#,
                    n = rs.len(),
                    num = esc(&item.number),
                    finding = esc(&item.finding)
                );
            }
            let _ = write!(
                h,
                r#"<td>{}</td><td>{}</td><td>{}</td><td class="c"><strong>{}</strong></td><td>{}</td></tr>"#,
                answer_text(r, rs.len() > 1),
                responsible(r),
                esc(&r.deadline),
                esc(&r.status),
                annexes.refs([r]),
            );
        }
    }
    h.push_str("</tbody></table>");

    // 2.1 Consultório odontológico
    let odonto: Vec<_> = of_kind("odontologia").collect();
    if !odonto.is_empty() {
        h.push_str(
            r#"<h3>2.1 RECOMENDAÇÕES PARA O CONSULTÓRIO ODONTOLÓGICO (RDC nº 1002/2025)</h3>
<table class="plan"><thead><tr><th>Item</th><th>Recomendação</th><th>Situação atual na unidade / providência adotada</th>
<th>Situação (C / EA / P)</th><th>Evidência (Anexo nº)</th></tr></thead><tbody>"#,
        );
        for item in odonto {
            let several = item.responses.len() > 1;
            let text = if item.responses.is_empty() {
                r#"<span class="missing">Sem resposta</span>"#.to_string()
            } else {
                item.responses.iter().map(|r| answer_text(r, several)).collect::<Vec<_>>().join("<br><br>")
            };
            let recommendation = if item.requirement.is_empty() {
                esc(&item.finding)
            } else {
                format!("{}<br>{}", esc(&item.finding), esc(&item.requirement))
            };
            let _ = write!(
                h,
                r#"<tr><td><strong>{}</strong></td><td class="small">{}</td><td>{}</td><td class="c"><strong>{}</strong></td><td>{}</td></tr>"#,
                esc(&item.number),
                recommendation,
                text,
                esc(&item.status().unwrap_or_else(|| "—".into())),
                annexes.refs(&item.responses),
            );
        }
        h.push_str("</tbody></table>");
    }

    // 3. Documentos
    let docs: Vec<_> = of_kind("documento").collect();
    if !docs.is_empty() {
        h.push_str(
            r#"<h3>3. DOCUMENTOS SOLICITADOS</h3>
<table class="plan"><thead><tr><th>Documento</th><th>Encaminhado</th><th>Data de execução / validade / observação</th>
<th>Anexo nº</th></tr></thead><tbody>"#,
        );
        for item in docs {
            let sent = match item.status().as_deref() {
                Some("C") => "☒ Sim ☐ Não",
                Some(_) => "☐ Sim ☒ Não",
                None => "☐ Sim ☐ Não",
            };
            let several = item.responses.len() > 1;
            let notes: Vec<String> = item
                .responses
                .iter()
                .map(|r| {
                    let mut t = answer_text(r, several);
                    if !r.deadline.trim().is_empty() {
                        let _ = write!(t, "<br><em>{}</em>", esc(&r.deadline));
                    }
                    t
                })
                .collect();
            let _ = write!(
                h,
                r#"<tr><td>{}</td><td class="c nowrap">{}</td><td>{}</td><td>{}</td></tr>"#,
                esc(&item.finding),
                sent,
                if notes.is_empty() { r#"<span class="missing">Sem resposta</span>"#.into() } else { notes.join("<br><br>") },
                annexes.refs(&item.responses),
            );
        }
        h.push_str("</tbody></table>");
    }

    h.push_str(
        r#"<p>Sem mais para o momento, colocamo-nos à disposição para eventuais esclarecimentos.</p>"#,
    );
    let _ = write!(
        h,
        r#"<div class="sign"><div class="line"></div><div>{}</div><div>Coordenação – {}</div></div>"#,
        or_dash(&info.coordinator),
        esc(&info.name)
    );

    // 4. Anexos
    if !annexes.list.is_empty() {
        h.push_str(r#"<h3 class="annex-title">4. RELAÇÃO DE ANEXOS</h3>"#);
        for (n, (a, origin)) in annexes.list.iter().enumerate() {
            let url = format!("/a/{token}/anexos/{}", a.id);
            let _ = write!(
                h,
                r#"<section class="annex"><p><strong>Anexo {} – {}</strong> <span class="muted">({})</span></p>"#,
                n + 1,
                esc(origin),
                esc(&a.file_name)
            );
            if a.is_image() {
                let _ = write!(h, r#"<img src="{url}" alt="{}">"#, esc(&a.file_name));
            } else {
                let _ = write!(
                    h,
                    r#"<p class="file">Arquivo <a href="{url}" target="_blank">{}</a> ({}) – encaminhar junto com este documento.</p>"#,
                    esc(&a.file_name),
                    format_size(a.size_bytes)
                );
            }
            h.push_str("</section>");
        }
    }

    h.push_str("</main></body></html>");
    Ok(Html(h))
}

pub async fn save_unit_info(
    State(st): State<AppState>,
    Path((token, id)): Path<(String, Uuid)>,
    Form(f): Form<HashMap<String, String>>,
) -> Res {
    let actor = actor(&st, &token).await?;
    let info = unit_info(&st, id).await?;
    if !can_edit_info(&actor, info.unit_id) {
        return Err(AppError::forbidden());
    }
    sqlx::query("update units set address = $2, coordinator = $3, contact = $4 where id = $1")
        .bind(info.unit_id)
        .bind(field(&f, "endereco"))
        .bind(field(&f, "coordenador"))
        .bind(field(&f, "contato"))
        .execute(&st.db)
        .await?;
    Ok(Redirect::to(&format!("/a/{token}/r/{id}/documento")))
}

const CSS: &str = r#"
@page { size: A4; margin: 18mm 14mm 18mm 14mm;
  @bottom-center { content: "Resposta ao Relatório de Vistoria Sanitária – Plano de Ação | Página " counter(page) " de " counter(pages); font: 8pt Arial, sans-serif; color: #555; } }
* { box-sizing: border-box; }
body { margin: 0; background: #e9ecef; font: 10.5pt/1.4 Arial, Helvetica, sans-serif; color: #000; }
.toolbar { max-width: 210mm; margin: 0 auto; padding: 12px 0; font-family: system-ui, sans-serif; }
.toolbar .bar { display: flex; justify-content: space-between; align-items: center; }
.toolbar a { color: #1c5fb8; }
.toolbar button { font: inherit; font-weight: 600; padding: 8px 16px; border-radius: 6px; border: 1px solid #1c5fb8; background: #fff; cursor: pointer; }
.toolbar button.primary { background: #1c5fb8; color: #fff; }
.tip { color: #555; font-size: 10pt; margin: 6px 0; }
.warn { background: #fff3cd; border: 1px solid #e8c45c; padding: 8px 12px; border-radius: 6px; }
.unit-form { background: #fff; border: 1px solid #ccd; border-radius: 6px; padding: 8px 12px; margin-top: 6px; }
.unit-form summary { cursor: pointer; font-weight: 600; }
.unit-form form { display: grid; gap: 6px; margin-top: 8px; }
.unit-form label { display: grid; gap: 2px; font-size: 10pt; font-weight: 600; }
.unit-form input { font: inherit; font-weight: normal; padding: 6px; border: 1px solid #bbb; border-radius: 4px; }
.unit-form button { justify-self: start; }
.doc { max-width: 210mm; margin: 0 auto 30px; background: #fff; padding: 16mm 14mm; box-shadow: 0 2px 8px rgba(0,0,0,.15); }
.letterhead { text-align: center; font-weight: bold; border-bottom: 2px solid #000; padding-bottom: 6px; margin-bottom: 14px; letter-spacing: .03em; }
h1 { font-size: 13pt; text-align: center; margin: 10px 0 2px; }
h2.sub { font-size: 11pt; text-align: center; margin: 0 0 14px; font-weight: bold; }
h3 { font-size: 11pt; margin: 18px 0 6px; break-after: avoid; }
p { margin: 6px 0; }
.right { text-align: right; }
.just { text-align: justify; }
table { width: 100%; border-collapse: collapse; margin: 6px 0 10px; }
th, td { border: 1px solid #000; padding: 4px 5px; vertical-align: top; text-align: left; }
thead th { background: #d9e2f3; text-align: center; font-size: 9pt; vertical-align: middle; }
thead { display: table-header-group; }
tr { break-inside: avoid; }
table.ident th { width: 32%; background: #f2f2f2; }
table.plan { font-size: 9pt; }
td.c { text-align: center; }
table.exig th:nth-child(1) { width: 5%; } table.exig th:nth-child(2) { width: 23%; }
table.exig th:nth-child(3) { width: 31%; } table.exig th:nth-child(4) { width: 13%; }
table.exig th:nth-child(5) { width: 11%; } table.exig th:nth-child(6) { width: 7%; }
table.exig th:nth-child(7) { width: 10%; }
td.small { font-size: 8.5pt; }
.nowrap { white-space: nowrap; }
.missing { color: #b00020; font-style: italic; }
.sign { margin: 40px auto 10px; width: 60%; text-align: center; }
.sign .line { border-top: 1px solid #000; margin-bottom: 4px; }
.annex-title { break-before: page; }
.annex { break-inside: avoid; margin-bottom: 14px; }
.annex img { display: block; max-width: 100%; max-height: 120mm; margin: 4px auto; border: 1px solid #ccc; }
.muted { color: #555; font-weight: normal; }
.file a { color: #1c5fb8; }
@media print {
  body { background: #fff; }
  .no-print { display: none !important; }
  .doc { box-shadow: none; padding: 0; max-width: none; margin: 0; }
}
"#;
