//! Consultas que alimentam as telas.

use std::collections::HashMap;

use anyhow::Result;
use sqlx::{
    FromRow, PgPool,
    types::{
        Uuid,
        chrono::{DateTime, NaiveDate, Utc},
    },
};

use super::access::{Actor, SectorRow as SectorDbRow};
use super::{date_br, local_time};
use crate::model::*;
use crate::state::AppState;

pub async fn sectors(db: &PgPool) -> Result<Vec<Sector>> {
    Ok(sqlx::query_as::<_, SectorDbRow>(
        "select code, name, short_name, color, is_central from sectors order by position",
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(Into::into)
    .collect())
}

#[derive(FromRow)]
struct SummaryRow {
    id: Uuid,
    unit_id: Uuid,
    unit_name: String,
    title: String,
    inspection_date: Option<NaiveDate>,
    due_date: Option<NaiveDate>,
    submitted_at: Option<DateTime<Utc>>,
    items_total: i64,
    items_answered: i64,
    pending_requests: i64,
}

impl SummaryRow {
    fn view(&self) -> ReportSummary {
        ReportSummary {
            id: self.id.to_string(),
            unit_name: self.unit_name.clone(),
            title: self.title.clone(),
            inspection_date: self.inspection_date.map(date_br),
            due_date: self.due_date.map(date_br),
            submitted_at: self.submitted_at.map(local_time),
            items_total: self.items_total,
            items_answered: self.items_answered,
            pending_requests: self.pending_requests,
        }
    }
}

/// Um item conta como respondido quando a unidade ou a GAB já respondeu.
const SUMMARY_SQL: &str = "
select r.id, r.unit_id, u.name as unit_name, r.title, r.inspection_date, r.due_date, r.submitted_at,
  (select count(*) from items i where i.report_id = r.id) as items_total,
  (select count(*) from items i where i.report_id = r.id and exists (
      select 1 from responses p left join sectors s on s.code = p.author_sector
      where p.item_id = i.id and (p.author_unit_id is not null or s.is_central))) as items_answered,
  (select count(*) from sector_requests q join items i on i.id = q.item_id
      where i.report_id = r.id and q.answered_at is null) as pending_requests
from reports r join units u on u.id = r.unit_id
where ($1::uuid is null or r.unit_id = $1) and ($2::uuid is null or r.id = $2)
order by u.name, r.created_at desc";

async fn summary_rows(db: &PgPool, unit: Option<Uuid>, report: Option<Uuid>) -> Result<Vec<SummaryRow>> {
    Ok(sqlx::query_as::<_, SummaryRow>(SUMMARY_SQL)
        .bind(unit)
        .bind(report)
        .fetch_all(db)
        .await?)
}

pub async fn home(state: &AppState, actor: &Actor, token: &str) -> Result<Home> {
    let db = &state.db;
    let viewer = Viewer {
        token: token.to_string(),
        role: actor.role(),
    };
    match actor {
        Actor::Unit { id, .. } => {
            let reports = summary_rows(db, Some(*id), None).await?;
            Ok(Home::Unit {
                viewer,
                reports: reports.iter().map(SummaryRow::view).collect(),
            })
        }
        Actor::Sector(s) if !s.is_central => {
            let requests = sector_requests(db, &s.code).await?;
            let reports = summary_rows(db, None, None).await?;
            Ok(Home::Sector {
                viewer,
                requests,
                reports: reports.iter().map(SummaryRow::view).collect(),
            })
        }
        Actor::Sector(_) => {
            let reports = summary_rows(db, None, None).await?;
            let mut totals: HashMap<Uuid, (i64, i64)> = HashMap::new();
            for r in &reports {
                let t = totals.entry(r.unit_id).or_default();
                t.0 += r.items_total;
                t.1 += r.items_answered;
            }
            let units = sqlx::query_as::<_, (Uuid, String, String, bool, bool, i64, i64)>(
                "select u.id, u.name, u.access_token, u.active, u.is_test, count(r.id), count(r.submitted_at)
                 from units u left join reports r on r.unit_id = u.id
                 group by u.id order by u.is_test, u.name",
            )
            .fetch_all(db)
            .await?
            .into_iter()
            .map(|(id, name, token, active, is_test, reports, submitted)| {
                let (items_total, items_answered) = totals.get(&id).copied().unwrap_or_default();
                UnitRow {
                    id: id.to_string(),
                    name,
                    token,
                    active,
                    is_test,
                    reports,
                    submitted,
                    items_total,
                    items_answered,
                }
            })
            .collect();
            let sectors = sqlx::query_as::<_, (String, String, String, String, bool, String, i64, i64)>(
                "select s.code, s.name, s.short_name, s.color, s.is_central, s.access_token,
                   count(q.id) filter (where q.answered_at is null),
                   count(q.id) filter (where q.answered_at is not null)
                 from sectors s left join sector_requests q on q.sector = s.code
                 group by s.code order by s.position",
            )
            .fetch_all(db)
            .await?
            .into_iter()
            .map(|(code, name, short_name, color, is_central, token, pending, answered)| SectorRow {
                sector: Sector {
                    code,
                    name,
                    short_name,
                    color,
                    is_central,
                },
                token,
                pending,
                answered,
            })
            .collect();
            let requests = sector_requests(db, "gab").await?;
            Ok(Home::Gab {
                viewer,
                requests,
                public_url: state.public_url.clone(),
                units,
                sectors,
                reports: reports.iter().map(SummaryRow::view).collect(),
            })
        }
    }
}

async fn sector_requests(db: &PgPool, sector: &str) -> Result<Vec<PendingRequest>> {
    let rows = sqlx::query_as::<_, (Uuid, String, Uuid, String, String, DateTime<Utc>, Option<DateTime<Utc>>)>(
        "select r.id, u.name, i.id, i.number, i.finding, q.created_at, q.answered_at
         from sector_requests q
         join items i on i.id = q.item_id
         join reports r on r.id = i.report_id
         join units u on u.id = r.unit_id
         where q.sector = $1
         order by q.answered_at desc nulls first, q.created_at",
    )
    .bind(sector)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(report_id, unit_name, item_id, item_number, finding, created, answered)| PendingRequest {
            report_id: report_id.to_string(),
            unit_name,
            item_id: item_id.to_string(),
            item_number,
            finding,
            requested_at: local_time(created),
            answered_at: answered.map(local_time),
        })
        .collect())
}

#[derive(FromRow)]
struct ResponseRow {
    id: Uuid,
    item_id: Uuid,
    author_unit_id: Option<Uuid>,
    author_sector: Option<String>,
    unit_name: Option<String>,
    sector_name: Option<String>,
    sector_color: Option<String>,
    author_name: String,
    body: String,
    responsible: String,
    deadline: String,
    status: String,
    marked_sectors: Vec<String>,
    created_at: DateTime<Utc>,
    updated_at: Option<DateTime<Utc>>,
}

/// Retorna `None` se o relatório não existe ou não é visível para quem acessa.
pub async fn report_detail(
    db: &PgPool,
    actor: &Actor,
    token: &str,
    report_id: Uuid,
) -> Result<Option<ReportDetail>> {
    let Some(row) = summary_rows(db, None, Some(report_id)).await?.into_iter().next() else {
        return Ok(None);
    };
    if !actor.can_see_unit(row.unit_id) {
        return Ok(None);
    }
    let submitted = row.submitted_at.is_some();
    let (memo, inspectors, source_pdf) = sqlx::query_as::<_, (String, String, Option<String>)>(
        "select memo, inspectors, source_pdf_name from reports where id = $1",
    )
    .bind(report_id)
    .fetch_one(db)
    .await?;

    let items = sqlx::query_as::<_, (Uuid, String, String, String, String)>(
        "select id, kind, number, finding, requirement from items where report_id = $1
         order by case kind when 'exigencia' then 0 when 'odontologia' then 1 else 2 end, position",
    )
    .bind(report_id)
    .fetch_all(db)
    .await?;
    let item_ids: Vec<Uuid> = items.iter().map(|i| i.0).collect();

    let responses = sqlx::query_as::<_, ResponseRow>(
        "select p.id, p.item_id, p.author_unit_id, p.author_sector,
                u.name as unit_name, s.short_name as sector_name, s.color as sector_color,
                p.author_name, p.body, p.responsible, p.deadline, p.status, p.marked_sectors, p.created_at, p.updated_at
         from responses p
         left join units u on u.id = p.author_unit_id
         left join sectors s on s.code = p.author_sector
         where p.item_id = any($1)
         order by p.created_at",
    )
    .bind(&item_ids)
    .fetch_all(db)
    .await?;
    let response_ids: Vec<Uuid> = responses.iter().map(|r| r.id).collect();

    let mut attachments: HashMap<Uuid, Vec<Attachment>> = HashMap::new();
    for (id, response_id, file_name, content_type, size_bytes) in sqlx::query_as::<_, (Uuid, Uuid, String, String, i64)>(
        "select id, response_id, file_name, content_type, size_bytes from attachments
         where response_id = any($1) order by created_at",
    )
    .bind(&response_ids)
    .fetch_all(db)
    .await?
    {
        attachments.entry(response_id).or_default().push(Attachment {
            id: id.to_string(),
            file_name,
            content_type,
            size_bytes,
        });
    }

    let mut requests: HashMap<Uuid, Vec<RequestView>> = HashMap::new();
    for (item_id, sector, answered) in sqlx::query_as::<_, (Uuid, String, bool)>(
        "select q.item_id, q.sector, q.answered_at is not null from sector_requests q
         join sectors s on s.code = q.sector
         where q.item_id = any($1) order by s.position",
    )
    .bind(&item_ids)
    .fetch_all(db)
    .await?
    {
        requests
            .entry(item_id)
            .or_default()
            .push(RequestView { sector, answered });
    }

    let can_change = |r: &ResponseRow| match actor {
        _ if actor.is_gab() => true,
        Actor::Unit { id, .. } => r.author_unit_id == Some(*id) && !submitted,
        Actor::Sector(s) => r.author_sector.as_deref() == Some(s.code.as_str()),
    };

    let mut by_item: HashMap<Uuid, Vec<ResponseView>> = HashMap::new();
    for r in &responses {
        by_item.entry(r.item_id).or_default().push(ResponseView {
            id: r.id.to_string(),
            author_label: r
                .unit_name
                .clone()
                .or_else(|| r.sector_name.clone())
                .unwrap_or_default(),
            author_color: r.sector_color.clone().unwrap_or_else(|| UNIT_COLOR.to_string()),
            author_name: r.author_name.clone(),
            body: r.body.clone(),
            responsible: r.responsible.clone(),
            deadline: r.deadline.clone(),
            status: r.status.clone(),
            marked_sectors: r.marked_sectors.clone(),
            created_at: local_time(r.created_at),
            attachments: attachments.remove(&r.id).unwrap_or_default(),
            can_change: can_change(r),
            author_sector: r.author_sector.clone().unwrap_or_default(),
            updated_at: r.updated_at.map(local_time),
            from_unit_or_gab: r.author_unit_id.is_some() || r.author_sector.as_deref() == Some("gab"),
        });
    }

    let items = items
        .into_iter()
        .map(|(id, kind, number, finding, requirement)| ItemView {
            id: id.to_string(),
            kind,
            number,
            finding,
            requirement,
            responses: by_item.remove(&id).unwrap_or_default(),
            requests: requests.remove(&id).unwrap_or_default(),
        })
        .collect();

    let summary = row.view();
    let is_unit = actor.unit_id().is_some();
    let complete = summary.items_total > 0 && summary.items_answered == summary.items_total;
    Ok(Some(ReportDetail {
        viewer: Viewer {
            token: token.to_string(),
            role: actor.role(),
        },
        memo,
        inspectors,
        source_pdf,
        items,
        sectors: sectors(db).await?,
        can_respond: !(is_unit && submitted),
        can_edit_items: actor.is_gab() || (is_unit && !submitted),
        can_submit: (is_unit || actor.is_gab()) && !submitted && complete,
        can_reopen: actor.is_gab() && submitted,
        summary,
    }))
}
