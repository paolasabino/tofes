//! Dados trocados entre o servidor e as telas (compartilhados com o navegador).

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sector {
    pub code: String,
    pub name: String,
    pub short_name: String,
    pub color: String,
    pub is_central: bool,
}

/// Quem está acessando, conforme o link usado.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Role {
    Unit { unit_id: String, unit_name: String },
    Sector(Sector),
}

pub const UNIT_COLOR: &str = "#5c6f82";

impl Role {
    pub fn is_gab(&self) -> bool {
        matches!(self, Role::Sector(s) if s.is_central)
    }
    pub fn label(&self) -> String {
        match self {
            Role::Unit { unit_name, .. } => unit_name.clone(),
            Role::Sector(s) => s.name.clone(),
        }
    }
    pub fn color(&self) -> String {
        match self {
            Role::Unit { .. } => UNIT_COLOR.to_string(),
            Role::Sector(s) => s.color.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Viewer {
    pub token: String,
    pub role: Role,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReportSummary {
    pub id: String,
    pub unit_name: String,
    pub title: String,
    pub inspection_date: Option<String>,
    pub due_date: Option<String>,
    pub submitted_at: Option<String>,
    pub items_total: i64,
    pub items_answered: i64,
    pub pending_requests: i64,
}

impl ReportSummary {
    pub fn percent(&self) -> i64 {
        if self.items_total == 0 {
            0
        } else {
            self.items_answered * 100 / self.items_total
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Attachment {
    pub id: String,
    pub file_name: String,
    pub content_type: String,
    pub size_bytes: i64,
}

impl Attachment {
    pub fn is_image(&self) -> bool {
        self.content_type.starts_with("image/")
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ResponseView {
    pub id: String,
    pub author_label: String,
    pub author_color: String,
    pub author_name: String,
    pub body: String,
    pub responsible: String,
    pub deadline: String,
    pub status: String,
    pub marked_sectors: Vec<String>,
    pub created_at: String,
    pub attachments: Vec<Attachment>,
    /// Quem enviou a resposta (o mesmo link) e a GAB podem editar ou excluir.
    pub can_change: bool,
    /// Setor que assinou a resposta (vazio quando foi a unidade).
    pub author_sector: String,
    /// Quando foi editada pela última vez, se foi.
    pub updated_at: Option<String>,
    /// Resposta da unidade ou da GAB (conta para o progresso da unidade).
    pub from_unit_or_gab: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RequestView {
    pub sector: String,
    pub answered: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ItemView {
    pub id: String,
    pub kind: String,
    pub number: String,
    pub finding: String,
    pub requirement: String,
    pub responses: Vec<ResponseView>,
    pub requests: Vec<RequestView>,
}

impl ItemView {
    /// Situação mais recente informada para o item.
    pub fn status(&self) -> Option<String> {
        self.responses.last().map(|r| r.status.clone())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReportDetail {
    pub viewer: Viewer,
    pub summary: ReportSummary,
    pub memo: String,
    pub inspectors: String,
    /// Nome do PDF original da VISA, quando foi enviado no cadastro.
    pub source_pdf: Option<String>,
    pub items: Vec<ItemView>,
    pub sectors: Vec<Sector>,
    /// Pode responder (unidade com relatório não finalizado, setores e GAB).
    pub can_respond: bool,
    pub can_edit_items: bool,
    pub can_submit: bool,
    pub can_reopen: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PendingRequest {
    pub report_id: String,
    pub unit_name: String,
    pub item_id: String,
    pub item_number: String,
    pub finding: String,
    pub requested_at: String,
    pub answered_at: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct UnitRow {
    pub id: String,
    pub name: String,
    pub token: String,
    /// Recebe link nesta rodada; links de unidades inativas não funcionam.
    pub active: bool,
    pub is_test: bool,
    pub reports: i64,
    pub submitted: i64,
    pub items_total: i64,
    pub items_answered: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SectorRow {
    pub sector: Sector,
    pub token: String,
    pub pending: i64,
    pub answered: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Home {
    Unit {
        viewer: Viewer,
        reports: Vec<ReportSummary>,
    },
    Sector {
        viewer: Viewer,
        requests: Vec<PendingRequest>,
        reports: Vec<ReportSummary>,
    },
    Gab {
        viewer: Viewer,
        /// Itens em que alguma unidade ou setor acionou a GAB.
        requests: Vec<PendingRequest>,
        public_url: String,
        units: Vec<UnitRow>,
        sectors: Vec<SectorRow>,
        reports: Vec<ReportSummary>,
    },
}

pub fn status_label(s: &str) -> &'static str {
    match s {
        "C" => "Concluído",
        "EA" => "Em andamento",
        "P" => "Pendente",
        _ => "Sem resposta",
    }
}

pub fn kind_label(k: &str) -> &'static str {
    match k {
        "odontologia" => "Recomendações para o consultório odontológico",
        "documento" => "Documentos solicitados",
        _ => "Exigências do relatório",
    }
}

pub fn format_size(bytes: i64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / 1024.0 / 1024.0)
    } else {
        format!("{} KB", (bytes / 1024).max(1))
    }
}
