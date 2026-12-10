//! Acesso por link: cada unidade e cada setor tem um token secreto na URL (/a/<token>).

use sqlx::{FromRow, PgPool, types::Uuid};

use crate::model::{Role, Sector};

#[derive(Clone, Debug)]
pub enum Actor {
    Unit { id: Uuid, name: String },
    Sector(Sector),
}

#[derive(FromRow)]
pub struct SectorRow {
    pub code: String,
    pub name: String,
    pub short_name: String,
    pub color: String,
    pub is_central: bool,
}

impl From<SectorRow> for Sector {
    fn from(r: SectorRow) -> Self {
        Sector {
            code: r.code,
            name: r.name,
            short_name: r.short_name,
            color: r.color,
            is_central: r.is_central,
        }
    }
}

impl Actor {
    pub fn is_gab(&self) -> bool {
        matches!(self, Actor::Sector(s) if s.is_central)
    }

    pub fn unit_id(&self) -> Option<Uuid> {
        match self {
            Actor::Unit { id, .. } => Some(*id),
            Actor::Sector(_) => None,
        }
    }

    pub fn sector_code(&self) -> Option<&str> {
        match self {
            Actor::Sector(s) => Some(&s.code),
            Actor::Unit { .. } => None,
        }
    }

    /// A unidade só vê os próprios relatórios; setores e GAB veem todos.
    pub fn can_see_unit(&self, unit: Uuid) -> bool {
        match self {
            Actor::Unit { id, .. } => *id == unit,
            Actor::Sector(_) => true,
        }
    }

    pub fn role(&self) -> Role {
        match self {
            Actor::Unit { id, name } => Role::Unit {
                unit_id: id.to_string(),
                unit_name: name.clone(),
            },
            Actor::Sector(s) => Role::Sector(s.clone()),
        }
    }
}

/// Retorna `None` quando o link não corresponde a nenhuma unidade ou setor.
pub async fn resolve(db: &PgPool, token: &str) -> Result<Option<Actor>, sqlx::Error> {
    if token.len() != 32 || !token.chars().all(|c| c.is_ascii_hexdigit()) {
        return Ok(None);
    }
    if let Some((id, name)) =
        sqlx::query_as::<_, (Uuid, String)>("select id, name from units where access_token = $1 and active")
            .bind(token)
            .fetch_optional(db)
            .await?
    {
        return Ok(Some(Actor::Unit { id, name }));
    }
    let sector = sqlx::query_as::<_, SectorRow>(
        "select code, name, short_name, color, is_central from sectors where access_token = $1",
    )
    .bind(token)
    .fetch_optional(db)
    .await?;
    Ok(sector.map(|s| Actor::Sector(s.into())))
}
