//! Ações dos formulários (POST) e download de anexos.
//!
//! As telas enviam formulários HTML comuns para estas rotas; cada ação valida o link
//! de acesso, grava e redireciona de volta para a página (303 See Other).

use std::collections::HashMap;

use axum::{
    Form, Router,
    body::Body,
    extract::{DefaultBodyLimit, Multipart, Path, State, multipart::MultipartError},
    http::{StatusCode, header},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
};
use sqlx::types::{Uuid, chrono::NaiveDate};

use super::access::{Actor, resolve};
use super::parser::{find_unit, parse_report};
use super::pdf_text::{has_text, pdf_text};
use crate::state::AppState;

const MAX_UPLOAD: usize = 60 * 1024 * 1024;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/a/{token}/r/{id}/itens/{item}/respostas", post(add_response))
        .route("/a/{token}/r/{id}/respostas/{response}/editar", post(edit_response))
        .route("/a/{token}/r/{id}/respostas/{response}/excluir", post(delete_response))
        .route("/a/{token}/r/{id}/itens", post(add_item))
        .route("/a/{token}/r/{id}/itens/{item}/editar", post(edit_item))
        .route("/a/{token}/r/{id}/itens/{item}/excluir", post(delete_item))
        .route("/a/{token}/r/{id}/finalizar", post(submit_report))
        .route("/a/{token}/r/{id}/reabrir", post(reopen_report))
        .route("/a/{token}/r/{id}/excluir", post(delete_report))
        .route("/a/{token}/relatorios", post(create_report))
        .route("/a/{token}/unidades", post(add_unit))
        .route("/a/{token}/unidades/{id}/{action}", post(set_unit_active))
        .route("/a/{token}/r/{id}/documento", get(super::document::page))
        .route("/a/{token}/r/{id}/documento/dados", post(super::document::save_unit_info))
        .route("/a/{token}/links/{kind}/{target}", post(regenerate_link))
        .route("/a/{token}/anexos/{id}", get(download))
        .route("/a/{token}/r/{id}/original", get(download_source))
        .layer(DefaultBodyLimit::max(MAX_UPLOAD))
}

// ---------- erros ----------

pub struct AppError(StatusCode, String);

impl AppError {
    pub(super) fn bad(msg: impl Into<String>) -> Self {
        AppError(StatusCode::BAD_REQUEST, msg.into())
    }
    pub(super) fn forbidden() -> Self {
        AppError(
            StatusCode::FORBIDDEN,
            "Você não tem permissão para esta ação.".into(),
        )
    }
    pub(super) fn not_found() -> Self {
        AppError(StatusCode::NOT_FOUND, "Não encontrado. Verifique o link.".into())
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let page = format!(
            "<!DOCTYPE html><html lang=\"pt-BR\"><head><meta charset=\"utf-8\">\
             <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
             <link rel=\"stylesheet\" href=\"/pkg/tofes.css\"><title>Atenção</title></head>\
             <body><main class=\"page narrow\"><div class=\"card notice\"><h1>Atenção</h1><p>{}</p>\
             <p><a class=\"btn\" href=\"javascript:history.back()\">Voltar</a></p></div></main></body></html>",
            html_escape(&self.1)
        );
        (self.0, Html(page)).into_response()
    }
}

impl From<sqlx::Error> for AppError {
    fn from(e: sqlx::Error) -> Self {
        if matches!(e, sqlx::Error::RowNotFound) {
            return AppError::not_found();
        }
        tracing::error!("database error: {e}");
        AppError(StatusCode::INTERNAL_SERVER_ERROR, "Erro ao acessar o banco de dados.".into())
    }
}

impl From<anyhow::Error> for AppError {
    fn from(e: anyhow::Error) -> Self {
        tracing::error!("{e:#}");
        AppError(StatusCode::INTERNAL_SERVER_ERROR, "Erro inesperado. Tente novamente.".into())
    }
}

impl From<MultipartError> for AppError {
    fn from(e: MultipartError) -> Self {
        AppError::bad(format!(
            "Não foi possível receber o formulário ({}). Arquivos podem ter no máximo {} MB no total.",
            e.body_text(),
            MAX_UPLOAD / 1024 / 1024
        ))
    }
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

pub(super) type Res<T = Redirect> = Result<T, AppError>;

// ---------- auxiliares ----------

pub(super) async fn actor(st: &AppState, token: &str) -> Res<Actor> {
    resolve(&st.db, token).await?.ok_or_else(AppError::not_found)
}

struct ReportMeta {
    submitted: bool,
}

/// Carrega o relatório e confere se quem acessa pode vê-lo.
async fn report_for(st: &AppState, actor: &Actor, id: Uuid) -> Res<ReportMeta> {
    let (unit_id, submitted) = sqlx::query_as::<_, (Uuid, bool)>(
        "select unit_id, submitted_at is not null from reports where id = $1",
    )
    .bind(id)
    .fetch_optional(&st.db)
    .await?
    .ok_or_else(AppError::not_found)?;
    if !actor.can_see_unit(unit_id) {
        return Err(AppError::not_found());
    }
    Ok(ReportMeta { submitted })
}

fn can_edit_items(actor: &Actor, report: &ReportMeta) -> bool {
    actor.is_gab() || (actor.unit_id().is_some() && !report.submitted)
}

async fn item_in_report(st: &AppState, item: Uuid, report: Uuid) -> Res<()> {
    let found = sqlx::query_scalar::<_, bool>(
        "select exists(select 1 from items where id = $1 and report_id = $2)",
    )
    .bind(item)
    .bind(report)
    .fetch_one(&st.db)
    .await?;
    if found { Ok(()) } else { Err(AppError::not_found()) }
}

fn back(token: &str, id: Uuid, anchor: Option<Uuid>) -> Redirect {
    match anchor {
        Some(a) => Redirect::to(&format!("/a/{token}/r/{id}#item-{a}")),
        None => Redirect::to(&format!("/a/{token}/r/{id}")),
    }
}

fn parse_date(s: Option<&String>) -> Option<NaiveDate> {
    s.and_then(|v| NaiveDate::parse_from_str(v.trim(), "%Y-%m-%d").ok())
}

/// Tipos de anexo aceitos (pela extensão), com o tipo usado ao servir o arquivo.
fn allowed_type(file_name: &str) -> Option<&'static str> {
    let ext = file_name.rsplit_once('.')?.1.to_ascii_lowercase();
    Some(match ext.as_str() {
        "pdf" => "application/pdf",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        _ => return None,
    })
}

pub(super) fn field(f: &HashMap<String, String>, name: &str) -> String {
    f.get(name).map(|s| s.trim().to_string()).unwrap_or_default()
}

fn safe_file_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let cleaned: String = base
        .chars()
        .map(|c| if c.is_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '_' })
        .collect();
    let cleaned = cleaned.trim_matches('_');
    if cleaned.is_empty() { "arquivo".into() } else { cleaned.chars().take(100).collect() }
}

async fn attachment_keys_where(st: &AppState, sql: &str, id: Uuid) -> Res<Vec<String>> {
    Ok(sqlx::query_scalar::<_, String>(sql).bind(id).fetch_all(&st.db).await?)
}

async fn remove_objects(st: &AppState, keys: Vec<String>) {
    for key in keys {
        if let Err(e) = st.storage.delete(&key).await {
            tracing::warn!("could not delete object {key}: {e}");
        }
    }
}

const SECTOR_CODES: &[&str] = &["gab", "patrimonio", "infraestrutura", "gaf", "almoxarifado", "gsb"];

// ---------- respostas ----------

struct Upload {
    name: String,
    content_type: String,
    data: Vec<u8>,
}

/// Campos do formulário de resposta, já validados.
struct ResponseForm {
    author: String,
    body: String,
    responsible: String,
    status: String,
    deadline: String,
    marked: Vec<String>,
    uploads: Vec<Upload>,
    /// Anexos existentes marcados para remoção (só na edição).
    remove: Vec<Uuid>,
}

/// Lê e valida o formulário de resposta. `own_sector` é o setor que assina a
/// resposta: ele não aciona a si mesmo.
async fn read_response_form(form: &mut Multipart, own_sector: Option<&str>) -> Res<ResponseForm> {
    let mut fields: HashMap<String, String> = HashMap::new();
    let mut marked: Vec<String> = Vec::new();
    let mut uploads: Vec<Upload> = Vec::new();
    let mut remove: Vec<Uuid> = Vec::new();
    while let Some(f) = form.next_field().await? {
        let name = f.name().unwrap_or_default().to_string();
        if name == "anexos" {
            let file_name = f.file_name().unwrap_or_default().to_string();
            if file_name.is_empty() {
                continue;
            }
            let Some(content_type) = allowed_type(&file_name) else {
                return Err(AppError::bad(format!(
                    "O arquivo \"{file_name}\" não é aceito. Anexe somente PDF, Word (.doc ou .docx), PNG ou JPEG."
                )));
            };
            let data = f.bytes().await?.to_vec();
            if !data.is_empty() {
                uploads.push(Upload { name: file_name, content_type: content_type.to_string(), data });
            }
        } else if name == "setores" {
            let code = f.text().await?;
            if SECTOR_CODES.contains(&code.as_str()) && !marked.contains(&code) {
                marked.push(code);
            }
        } else if name == "remover_anexo" {
            if let Ok(id) = f.text().await?.trim().parse::<Uuid>() {
                remove.push(id);
            }
        } else {
            let value = f.text().await?;
            fields.insert(name, value);
        }
    }

    let author = field(&fields, "autor");
    let body = field(&fields, "resposta");
    let responsible = field(&fields, "responsavel");
    let status = field(&fields, "situacao");
    if author.is_empty() || body.is_empty() || responsible.is_empty() {
        return Err(AppError::bad("Preencha a resposta, o responsável e o seu nome."));
    }
    if !matches!(status.as_str(), "C" | "EA" | "P") {
        return Err(AppError::bad("Escolha a situação: Concluído, Em andamento ou Pendente."));
    }
    let date_label = if status == "C" { "Concluído em" } else { "Solicitado em" };
    let date = NaiveDate::parse_from_str(field(&fields, "data").trim(), "%d/%m/%Y")
        .map_err(|_| AppError::bad(format!("Informe a data ({date_label}) no formato dd/mm/aaaa.")))?;
    let today = sqlx::types::chrono::Utc::now()
        .with_timezone(&sqlx::types::chrono::FixedOffset::west_opt(3 * 3600).unwrap())
        .date_naive();
    if date > today {
        return Err(AppError::bad(format!("A data ({date_label}) não pode ser depois de hoje.")));
    }
    let deadline = format!("{date_label} {}", date.format("%d/%m/%Y"));
    if status == "C" {
        marked.clear(); // demandas concluídas não acionam outros setores
    }
    if let Some(me) = own_sector {
        marked.retain(|c| c != me); // quem responde não aciona a si mesmo
    }
    Ok(ResponseForm { author, body, responsible, status, deadline, marked, uploads, remove })
}

/// Grava os anexos no armazenamento e no banco. `tag` diferencia os nomes dos
/// arquivos enviados em momentos diferentes para a mesma resposta.
async fn store_uploads(
    st: &AppState,
    conn: &mut sqlx::PgConnection,
    report: Uuid,
    response: Uuid,
    uploads: Vec<Upload>,
    tag: &str,
) -> Res<()> {
    for (n, up) in uploads.into_iter().enumerate() {
        let key = format!("anexos/{report}/{response}/{tag}{}-{}", n + 1, safe_file_name(&up.name));
        let size = up.data.len() as i64;
        st.storage
            .put(&key, up.data, &up.content_type)
            .await
            .map_err(|e| anyhow::anyhow!("upload of {key} failed: {e}"))?;
        sqlx::query(
            "insert into attachments (response_id, storage_key, file_name, content_type, size_bytes)
             values ($1, $2, $3, $4, $5)",
        )
        .bind(response)
        .bind(&key)
        .bind(&up.name)
        .bind(&up.content_type)
        .bind(size)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

/// Aciona os setores no item; quem já tinha respondido volta a ficar pendente.
async fn request_sectors(conn: &mut sqlx::PgConnection, item: Uuid, codes: &[String]) -> Res<()> {
    for code in codes {
        sqlx::query(
            "insert into sector_requests (item_id, sector) values ($1, $2)
             on conflict (item_id, sector) do update set answered_at = null, created_at = now()",
        )
        .bind(item)
        .bind(code)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

/// Marcações que nenhuma resposta faz mais e que ninguém respondeu deixam de existir.
async fn drop_orphan_requests(conn: &mut sqlx::PgConnection, item: Uuid) -> Res<()> {
    sqlx::query(
        "delete from sector_requests q where q.item_id = $1 and q.answered_at is null
         and not exists (select 1 from responses r where r.item_id = q.item_id and q.sector = any(r.marked_sectors))",
    )
    .bind(item)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

async fn add_response(
    State(st): State<AppState>,
    Path((token, id, item)): Path<(String, Uuid, Uuid)>,
    mut form: Multipart,
) -> Res {
    let actor = actor(&st, &token).await?;
    let report = report_for(&st, &actor, id).await?;
    item_in_report(&st, item, id).await?;
    if actor.unit_id().is_some() && report.submitted {
        return Err(AppError::bad(
            "Este relatório já foi finalizado. Peça à Gerência da Atenção Básica para reabri-lo.",
        ));
    }
    let f = read_response_form(&mut form, actor.sector_code()).await?;

    let mut tx = st.db.begin().await?;
    let response_id: Uuid = sqlx::query_scalar(
        "insert into responses
           (item_id, author_unit_id, author_sector, author_name, body, responsible, deadline, status, marked_sectors)
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9) returning id",
    )
    .bind(item)
    .bind(actor.unit_id())
    .bind(actor.sector_code())
    .bind(&f.author)
    .bind(&f.body)
    .bind(&f.responsible)
    .bind(&f.deadline)
    .bind(&f.status)
    .bind(&f.marked)
    .fetch_one(&mut *tx)
    .await?;
    store_uploads(&st, &mut tx, id, response_id, f.uploads, "").await?;
    request_sectors(&mut tx, item, &f.marked).await?;

    if let Some(code) = actor.sector_code() {
        sqlx::query(
            "update sector_requests set answered_at = now()
             where item_id = $1 and sector = $2 and answered_at is null",
        )
        .bind(item)
        .bind(code)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(back(&token, id, Some(item)))
}

/// Uma resposta do relatório, com quem a enviou.
struct ResponseOwner {
    item: Uuid,
    author_unit: Option<Uuid>,
    author_sector: Option<String>,
}

async fn response_in_report(st: &AppState, response: Uuid, report: Uuid) -> Res<ResponseOwner> {
    let (item, author_unit, author_sector) = sqlx::query_as::<_, (Uuid, Option<Uuid>, Option<String>)>(
        "select p.item_id, p.author_unit_id, p.author_sector from responses p
         join items i on i.id = p.item_id where p.id = $1 and i.report_id = $2",
    )
    .bind(response)
    .bind(report)
    .fetch_optional(&st.db)
    .await?
    .ok_or_else(AppError::not_found)?;
    Ok(ResponseOwner { item, author_unit, author_sector })
}

/// Quem enviou a resposta (o mesmo link) e a GAB podem editá-la ou excluí-la.
/// A unidade perde esse direito quando o relatório é finalizado.
fn can_change_response(actor: &Actor, report: &ReportMeta, owner: &ResponseOwner) -> bool {
    actor.is_gab()
        || (owner.author_unit.is_some() && owner.author_unit == actor.unit_id() && !report.submitted)
        || (owner.author_sector.is_some() && owner.author_sector.as_deref() == actor.sector_code())
}

async fn edit_response(
    State(st): State<AppState>,
    Path((token, id, response)): Path<(String, Uuid, Uuid)>,
    mut form: Multipart,
) -> Res {
    let actor = actor(&st, &token).await?;
    let report = report_for(&st, &actor, id).await?;
    let owner = response_in_report(&st, response, id).await?;
    if !can_change_response(&actor, &report, &owner) {
        return Err(AppError::forbidden());
    }
    // As regras de acionamento valem para quem assina a resposta, não para quem edita.
    let f = read_response_form(&mut form, owner.author_sector.as_deref()).await?;

    let previous: Vec<String> = sqlx::query_scalar("select marked_sectors from responses where id = $1")
        .bind(response)
        .fetch_one(&st.db)
        .await?;
    let newly_marked: Vec<String> =
        f.marked.iter().filter(|c| !previous.contains(c)).cloned().collect();

    let mut tx = st.db.begin().await?;
    sqlx::query(
        "update responses set author_name = $2, body = $3, responsible = $4, deadline = $5,
                status = $6, marked_sectors = $7, updated_at = now()
         where id = $1",
    )
    .bind(response)
    .bind(&f.author)
    .bind(&f.body)
    .bind(&f.responsible)
    .bind(&f.deadline)
    .bind(&f.status)
    .bind(&f.marked)
    .execute(&mut *tx)
    .await?;

    let removed_keys: Vec<String> = sqlx::query_scalar(
        "delete from attachments where response_id = $1 and id = any($2) returning storage_key",
    )
    .bind(response)
    .bind(&f.remove)
    .fetch_all(&mut *tx)
    .await?;
    let tag = format!("{}-", sqlx::types::chrono::Utc::now().timestamp_millis());
    store_uploads(&st, &mut tx, id, response, f.uploads, &tag).await?;

    request_sectors(&mut tx, owner.item, &newly_marked).await?;
    drop_orphan_requests(&mut tx, owner.item).await?;
    tx.commit().await?;
    remove_objects(&st, removed_keys).await;
    Ok(back(&token, id, Some(owner.item)))
}

async fn delete_response(
    State(st): State<AppState>,
    Path((token, id, response)): Path<(String, Uuid, Uuid)>,
) -> Res {
    let actor = actor(&st, &token).await?;
    let report = report_for(&st, &actor, id).await?;
    let owner = response_in_report(&st, response, id).await?;
    if !can_change_response(&actor, &report, &owner) {
        return Err(AppError::forbidden());
    }
    let (item, author_sector) = (owner.item, owner.author_sector);

    let keys = attachment_keys_where(
        &st,
        "select storage_key from attachments where response_id = $1",
        response,
    )
    .await?;
    let mut tx = st.db.begin().await?;
    sqlx::query("delete from responses where id = $1")
        .bind(response)
        .execute(&mut *tx)
        .await?;
    drop_orphan_requests(&mut tx, item).await?;
    // Se o setor apagou sua única resposta, a demanda volta a ficar pendente.
    if let Some(code) = &author_sector {
        sqlx::query(
            "update sector_requests set answered_at = null where item_id = $1 and sector = $2
             and not exists (select 1 from responses where item_id = $1 and author_sector = $2)",
        )
        .bind(item)
        .bind(code)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    remove_objects(&st, keys).await;
    Ok(back(&token, id, Some(item)))
}

// ---------- itens ----------

fn item_kind(f: &HashMap<String, String>) -> &'static str {
    match f.get("tipo").map(String::as_str) {
        Some("odontologia") => "odontologia",
        Some("documento") => "documento",
        _ => "exigencia",
    }
}

async fn add_item(
    State(st): State<AppState>,
    Path((token, id)): Path<(String, Uuid)>,
    Form(f): Form<HashMap<String, String>>,
) -> Res {
    let actor = actor(&st, &token).await?;
    report_for(&st, &actor, id).await?;
    if !actor.is_gab() {
        return Err(AppError::forbidden());
    }
    let finding = field(&f, "encontrado");
    if finding.is_empty() {
        return Err(AppError::bad("Descreva o item (o que foi apontado pela VISA)."));
    }
    let item: Uuid = sqlx::query_scalar(
        "insert into items (report_id, kind, number, finding, requirement, position)
         values ($1, $2, $3, $4, $5, (select coalesce(max(position), 0) + 1 from items where report_id = $1))
         returning id",
    )
    .bind(id)
    .bind(item_kind(&f))
    .bind(field(&f, "numero"))
    .bind(finding)
    .bind(field(&f, "adequacao"))
    .fetch_one(&st.db)
    .await?;
    Ok(back(&token, id, Some(item)))
}

async fn edit_item(
    State(st): State<AppState>,
    Path((token, id, item)): Path<(String, Uuid, Uuid)>,
    Form(f): Form<HashMap<String, String>>,
) -> Res {
    let actor = actor(&st, &token).await?;
    let report = report_for(&st, &actor, id).await?;
    if !can_edit_items(&actor, &report) {
        return Err(AppError::forbidden());
    }
    item_in_report(&st, item, id).await?;
    let finding = field(&f, "encontrado");
    if finding.is_empty() {
        return Err(AppError::bad("O item precisa de uma descrição."));
    }
    sqlx::query("update items set number = $2, finding = $3, requirement = $4 where id = $1")
        .bind(item)
        .bind(field(&f, "numero"))
        .bind(finding)
        .bind(field(&f, "adequacao"))
        .execute(&st.db)
        .await?;
    Ok(back(&token, id, Some(item)))
}

async fn delete_item(
    State(st): State<AppState>,
    Path((token, id, item)): Path<(String, Uuid, Uuid)>,
) -> Res {
    let actor = actor(&st, &token).await?;
    let report = report_for(&st, &actor, id).await?;
    item_in_report(&st, item, id).await?;
    let has_responses = sqlx::query_scalar::<_, bool>(
        "select exists(select 1 from responses where item_id = $1)",
    )
    .bind(item)
    .fetch_one(&st.db)
    .await?;
    if !(actor.is_gab() || (can_edit_items(&actor, &report) && !has_responses)) {
        return Err(AppError::bad(
            "Só é possível excluir itens que ainda não têm respostas.",
        ));
    }
    let keys = attachment_keys_where(
        &st,
        "select a.storage_key from attachments a join responses p on p.id = a.response_id where p.item_id = $1",
        item,
    )
    .await?;
    sqlx::query("delete from items where id = $1").bind(item).execute(&st.db).await?;
    remove_objects(&st, keys).await;
    Ok(back(&token, id, None))
}

// ---------- relatórios ----------

async fn submit_report(State(st): State<AppState>, Path((token, id)): Path<(String, Uuid)>) -> Res {
    let actor = actor(&st, &token).await?;
    report_for(&st, &actor, id).await?;
    if actor.unit_id().is_none() && !actor.is_gab() {
        return Err(AppError::forbidden());
    }
    let missing = sqlx::query_scalar::<_, i64>(
        "select count(*) from items i where i.report_id = $1 and not exists (
           select 1 from responses p left join sectors s on s.code = p.author_sector
           where p.item_id = i.id and (p.author_unit_id is not null or s.is_central))",
    )
    .bind(id)
    .fetch_one(&st.db)
    .await?;
    if missing > 0 {
        return Err(AppError::bad(format!(
            "Ainda há {missing} item(ns) sem resposta da unidade. Responda todos antes de finalizar."
        )));
    }
    sqlx::query("update reports set submitted_at = now() where id = $1 and submitted_at is null")
        .bind(id)
        .execute(&st.db)
        .await?;
    Ok(back(&token, id, None))
}

async fn reopen_report(State(st): State<AppState>, Path((token, id)): Path<(String, Uuid)>) -> Res {
    let actor = actor(&st, &token).await?;
    if !actor.is_gab() {
        return Err(AppError::forbidden());
    }
    sqlx::query("update reports set submitted_at = null where id = $1")
        .bind(id)
        .execute(&st.db)
        .await?;
    Ok(back(&token, id, None))
}

async fn delete_report(State(st): State<AppState>, Path((token, id)): Path<(String, Uuid)>) -> Res {
    let actor = actor(&st, &token).await?;
    if !actor.is_gab() {
        return Err(AppError::forbidden());
    }
    let keys = attachment_keys_where(
        &st,
        "select a.storage_key from attachments a join responses p on p.id = a.response_id
         join items i on i.id = p.item_id where i.report_id = $1",
        id,
    )
    .await?;
    let source: Option<String> =
        sqlx::query_scalar("select source_pdf_key from reports where id = $1")
            .bind(id)
            .fetch_optional(&st.db)
            .await?
            .flatten();
    let keys: Vec<String> = keys.into_iter().chain(source).collect();
    sqlx::query("delete from reports where id = $1").bind(id).execute(&st.db).await?;
    remove_objects(&st, keys).await;
    Ok(Redirect::to(&format!("/a/{token}")))
}

async fn create_report(
    State(st): State<AppState>,
    Path(token): Path<String>,
    mut form: Multipart,
) -> Res {
    let actor = actor(&st, &token).await?;
    let mut f: HashMap<String, String> = HashMap::new();
    let mut pdf: Option<Upload> = None;
    while let Some(field) = form.next_field().await? {
        let name = field.name().unwrap_or_default().to_string();
        if name == "pdf" {
            let file_name = field.file_name().unwrap_or_default().to_string();
            let data = field.bytes().await?.to_vec();
            if file_name.is_empty() || data.is_empty() {
                continue;
            }
            if !data.starts_with(b"%PDF") {
                return Err(AppError::bad(format!(
                    "O arquivo \"{file_name}\" não é um PDF. Envie o PDF do relatório da VISA."
                )));
            }
            pdf = Some(Upload { name: file_name, content_type: "application/pdf".into(), data });
        } else {
            f.insert(name, field.text().await?);
        }
    }
    // O texto colado tem prioridade; sem ele, lê o PDF.
    let mut text = field(&f, "texto");
    if text.is_empty()
        && let Some(up) = &pdf
    {
        let data = up.data.clone();
        let extracted = tokio::task::spawn_blocking(move || pdf_text(&data))
            .await
            .ok()
            .flatten()
            .unwrap_or_default();
        if !has_text(&extracted) {
            return Err(AppError::bad(
                "Não foi possível ler o texto deste PDF. Ele parece ser digitalizado (uma imagem do papel). \
                 Cadastre de novo colando o texto do relatório ou, depois de cadastrar, inclua os itens um a um.",
            ));
        }
        text = extracted;
    }
    let parsed = parse_report(&text);

    // A unidade escrita no relatório ("RELATÓRIO CSF SUL") confere com a escolhida.
    let units: Vec<(Uuid, String)> =
        sqlx::query_as("select id, name from units where active order by name")
            .fetch_all(&st.db)
            .await?;
    let names: Vec<String> = units.iter().map(|(_, n)| n.clone()).collect();
    let detected = find_unit(&text, &names).map(|i| units[i].clone());
    let chosen = match &actor {
        Actor::Unit { id, .. } => Some(*id),
        _ if actor.is_gab() => f.get("unidade").and_then(|v| Uuid::parse_str(v).ok()),
        _ => return Err(AppError::forbidden()),
    };
    // A Unidade de Teste aceita o PDF de qualquer unidade, para experimentar o sistema.
    let chosen_is_test: bool = match chosen {
        Some(c) => sqlx::query_scalar("select is_test from units where id = $1")
            .bind(c)
            .fetch_optional(&st.db)
            .await?
            .unwrap_or(false),
        None => false,
    };
    let unit_id = match (chosen, &detected) {
        (Some(c), Some((d, d_name))) if c != *d && !chosen_is_test => {
            let c_name: String = sqlx::query_scalar("select name from units where id = $1")
                .bind(c)
                .fetch_optional(&st.db)
                .await?
                .unwrap_or_default();
            return Err(AppError::bad(format!(
                "Este relatório é do {d_name}, mas foi escolhida a unidade {c_name}. Confira a unidade e envie de novo."
            )));
        }
        (Some(c), _) => c,
        (None, Some((d, _))) => *d,
        (None, None) => return Err(AppError::bad("Escolha a unidade do relatório.")),
    };

    let mut title = field(&f, "titulo");
    if title.is_empty() {
        title = "Relatório de Vistoria Sanitária".into();
    }
    let inspection_date = parse_date(f.get("data_vistoria")).or(parsed.inspection_date);
    let mut inspectors = field(&f, "fiscais");
    if inspectors.is_empty() {
        inspectors = parsed.inspectors.clone().unwrap_or_default();
    }

    let mut tx = st.db.begin().await?;
    let id: Uuid = sqlx::query_scalar(
        "insert into reports (unit_id, title, inspection_date, due_date, memo, inspectors)
         values ($1, $2, $3, $4, $5, $6) returning id",
    )
    .bind(unit_id)
    .bind(&title)
    .bind(inspection_date)
    .bind(parse_date(f.get("prazo")))
    .bind(field(&f, "memorando"))
    .bind(&inspectors)
    .fetch_one(&mut *tx)
    .await?;
    if let Some(up) = pdf {
        let key = format!("relatorios/{id}/{}", safe_file_name(&up.name));
        st.storage
            .put(&key, up.data, &up.content_type)
            .await
            .map_err(|e| anyhow::anyhow!("upload of {key} failed: {e}"))?;
        sqlx::query("update reports set source_pdf_key = $2, source_pdf_name = $3 where id = $1")
            .bind(id)
            .bind(&key)
            .bind(&up.name)
            .execute(&mut *tx)
            .await?;
    }
    for (pos, it) in parsed.items.iter().enumerate() {
        sqlx::query(
            "insert into items (report_id, kind, number, finding, requirement, position)
             values ($1, $2, $3, $4, $5, $6)",
        )
        .bind(id)
        .bind(it.kind)
        .bind(&it.number)
        .bind(&it.finding)
        .bind(&it.requirement)
        .bind(pos as i32 + 1)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(back(&token, id, None))
}

// ---------- unidades e links (GAB) ----------

async fn add_unit(
    State(st): State<AppState>,
    Path(token): Path<String>,
    Form(f): Form<HashMap<String, String>>,
) -> Res {
    let actor = actor(&st, &token).await?;
    if !actor.is_gab() {
        return Err(AppError::forbidden());
    }
    let name = field(&f, "nome");
    if name.is_empty() {
        return Err(AppError::bad("Informe o nome da unidade."));
    }
    let inserted = sqlx::query("insert into units (name) values ($1) on conflict (name) do nothing")
        .bind(&name)
        .execute(&st.db)
        .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::bad(format!("Já existe uma unidade chamada \"{name}\".")));
    }
    Ok(Redirect::to(&format!("/a/{token}#unidades")))
}

async fn set_unit_active(
    State(st): State<AppState>,
    Path((token, id, action)): Path<(String, Uuid, String)>,
) -> Res {
    let actor = actor(&st, &token).await?;
    if !actor.is_gab() {
        return Err(AppError::forbidden());
    }
    let active = match action.as_str() {
        "ativar" => true,
        "desativar" => false,
        _ => return Err(AppError::not_found()),
    };
    sqlx::query("update units set active = $2 where id = $1")
        .bind(id)
        .bind(active)
        .execute(&st.db)
        .await?;
    Ok(Redirect::to(&format!("/a/{token}#unidades")))
}

async fn regenerate_link(
    State(st): State<AppState>,
    Path((token, kind, target)): Path<(String, String, String)>,
) -> Res {
    let actor = actor(&st, &token).await?;
    if !actor.is_gab() {
        return Err(AppError::forbidden());
    }
    const NEW_TOKEN: &str = "replace(gen_random_uuid()::text, '-', '')";
    let new_token: String = match kind.as_str() {
        "unidade" => {
            let id = Uuid::parse_str(&target).map_err(|_| AppError::not_found())?;
            sqlx::query_scalar(&format!(
                "update units set access_token = {NEW_TOKEN} where id = $1 returning access_token"
            ))
            .bind(id)
            .fetch_one(&st.db)
            .await?
        }
        "setor" => {
            sqlx::query_scalar(&format!(
                "update sectors set access_token = {NEW_TOKEN} where code = $1 returning access_token"
            ))
            .bind(&target)
            .fetch_one(&st.db)
            .await?
        }
        _ => return Err(AppError::not_found()),
    };
    // Se a GAB trocou o próprio link, segue pelo novo.
    if kind == "setor" && actor.sector_code() == Some(target.as_str()) {
        return Ok(Redirect::to(&format!("/a/{new_token}#links")));
    }
    Ok(Redirect::to(&format!("/a/{token}#links")))
}

// ---------- anexos ----------

fn content_disposition(name: &str) -> String {
    let encoded: String = name
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect();
    format!("inline; filename=\"{}\"; filename*=UTF-8''{encoded}", safe_file_name(name))
}

async fn download(
    State(st): State<AppState>,
    Path((token, id)): Path<(String, Uuid)>,
) -> Result<Response, AppError> {
    let actor = actor(&st, &token).await?;
    let (unit_id, key, name, content_type) = sqlx::query_as::<_, (Uuid, String, String, String)>(
        "select r.unit_id, a.storage_key, a.file_name, a.content_type from attachments a
         join responses p on p.id = a.response_id
         join items i on i.id = p.item_id
         join reports r on r.id = i.report_id
         where a.id = $1",
    )
    .bind(id)
    .fetch_optional(&st.db)
    .await?
    .ok_or_else(AppError::not_found)?;
    if !actor.can_see_unit(unit_id) {
        return Err(AppError::not_found());
    }
    let bytes = st.storage.get(&key).await.map_err(AppError::from)?;
    Ok((
        [
            (header::CONTENT_TYPE, content_type),
            (header::CONTENT_DISPOSITION, content_disposition(&name)),
        ],
        Body::from(bytes),
    )
        .into_response())
}

/// PDF original do relatório da VISA, enviado no cadastro.
async fn download_source(
    State(st): State<AppState>,
    Path((token, id)): Path<(String, Uuid)>,
) -> Result<Response, AppError> {
    let actor = actor(&st, &token).await?;
    let (unit_id, key, name) = sqlx::query_as::<_, (Uuid, Option<String>, Option<String>)>(
        "select unit_id, source_pdf_key, source_pdf_name from reports where id = $1",
    )
    .bind(id)
    .fetch_optional(&st.db)
    .await?
    .ok_or_else(AppError::not_found)?;
    let (Some(key), Some(name)) = (key, name) else {
        return Err(AppError::not_found());
    };
    if !actor.can_see_unit(unit_id) {
        return Err(AppError::not_found());
    }
    let bytes = st.storage.get(&key).await.map_err(AppError::from)?;
    Ok((
        [
            (header::CONTENT_TYPE, "application/pdf".to_string()),
            (header::CONTENT_DISPOSITION, content_disposition(&name)),
        ],
        Body::from(bytes),
    )
        .into_response())
}
