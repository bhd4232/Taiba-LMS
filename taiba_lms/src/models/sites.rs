use loco_rs::prelude::*;

pub use super::_entities::sites::{self, ActiveModel, Column, Entity, Model};
pub type Sites = Entity;

#[async_trait::async_trait]
impl ActiveModelBehavior for ActiveModel {
    async fn before_save<C>(self, _db: &C, insert: bool) -> std::result::Result<Self, DbErr>
    where
        C: ConnectionTrait,
    {
        if !insert && self.updated_at.is_unchanged() {
            let mut this = self;
            this.updated_at = sea_orm::ActiveValue::Set(chrono::Utc::now().into());
            Ok(this)
        } else {
            Ok(self)
        }
    }
}

/// `Taiba.localhost:5150` -> `taiba.localhost`
fn domain_of(host: &str) -> String {
    let name = match host.rsplit_once(':') {
        Some((name, port)) if port.chars().all(|c| c.is_ascii_digit()) => name,
        _ => host,
    };
    name.trim_end_matches('.').to_ascii_lowercase()
}

impl Model {
    /// The public site that answers on this `Host` header.
    pub async fn find_by_host(db: &DatabaseConnection, host: &str) -> ModelResult<Option<Self>> {
        Ok(Entity::find()
            .filter(Column::Domain.eq(domain_of(host)))
            .one(db)
            .await?)
    }

    pub async fn find_by_key(db: &DatabaseConnection, key: &str) -> ModelResult<Option<Self>> {
        Ok(Entity::find().filter(Column::Key.eq(key)).one(db).await?)
    }

    pub async fn all(db: &DatabaseConnection) -> ModelResult<Vec<Self>> {
        Ok(Entity::find().order_by_asc(Column::Id).all(db).await?)
    }

    /// Creates the site, or changes the one with this key.
    pub async fn save(
        db: &DatabaseConnection,
        key: &str,
        name_ar: &str,
        name_en: &str,
        domain: &str,
        theme: &str,
    ) -> ModelResult<Self> {
        let Some(site) = Self::find_by_key(db, key).await? else {
            return Self::ensure(db, key, name_ar, name_en, domain, theme).await;
        };
        let mut site = site.into_active_model();
        site.name_ar = ActiveValue::set(name_ar.to_string());
        site.name_en = ActiveValue::set(name_en.to_string());
        site.domain = ActiveValue::set(domain.to_string());
        site.theme = ActiveValue::set(theme.to_string());
        Ok(site.update(db).await?)
    }

    /// Creates the site unless one with this key exists already.
    pub async fn ensure(
        db: &DatabaseConnection,
        key: &str,
        name_ar: &str,
        name_en: &str,
        domain: &str,
        theme: &str,
    ) -> ModelResult<Self> {
        if let Some(site) = Entity::find().filter(Column::Key.eq(key)).one(db).await? {
            return Ok(site);
        }
        Ok(ActiveModel {
            key: ActiveValue::set(key.to_string()),
            name_ar: ActiveValue::set(name_ar.to_string()),
            name_en: ActiveValue::set(name_en.to_string()),
            domain: ActiveValue::set(domain.to_string()),
            theme: ActiveValue::set(theme.to_string()),
            ..Default::default()
        }
        .insert(db)
        .await?)
    }
}

#[cfg(test)]
mod tests {
    use super::domain_of;

    #[test]
    fn host_header_is_reduced_to_the_domain() {
        assert_eq!(domain_of("Taiba.localhost:5150"), "taiba.localhost");
        assert_eq!(domain_of("taibainstitute.com.sa."), "taibainstitute.com.sa");
        assert_eq!(domain_of("[::1]"), "[::1]");
    }
}
