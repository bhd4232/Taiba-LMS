//! Who may do what. A user holds one role per site.
//!
//! - An **editor** writes and edits course content.
//! - An **admin** also publishes and unpublishes on their site, and deletes.
//!
//! A course is shared by both sites, so changing one that is live on a site
//! changes that site: it takes a role on every site where it is published.

use std::collections::HashMap;

use loco_rs::prelude::*;

pub use super::_entities::site_users::{self, ActiveModel, Column, Entity, Model};
pub type SiteUsers = Entity;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Admin,
    Editor,
}

impl Role {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Admin => "admin",
            Self::Editor => "editor",
        }
    }

    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "admin" => Some(Self::Admin),
            "editor" => Some(Self::Editor),
            _ => None,
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Admin => "مدير",
            Self::Editor => "محرر",
        }
    }
}

impl Model {
    /// Gives the user this role on the site, replacing any role they had there.
    pub async fn grant(
        db: &DatabaseConnection,
        user_id: i64,
        site_id: i64,
        role: Role,
    ) -> ModelResult<()> {
        let existing = Entity::find()
            .filter(Column::UserId.eq(user_id))
            .filter(Column::SiteId.eq(site_id))
            .one(db)
            .await?;
        if let Some(membership) = existing {
            let mut membership = membership.into_active_model();
            membership.role = ActiveValue::set(role.as_str().to_string());
            membership.update(db).await?;
        } else {
            ActiveModel {
                user_id: ActiveValue::set(user_id),
                site_id: ActiveValue::set(site_id),
                role: ActiveValue::set(role.as_str().to_string()),
                ..Default::default()
            }
            .insert(db)
            .await?;
        }
        Ok(())
    }
}

/// A user's roles, read from the database on every request, so removing
/// someone takes effect at once.
#[derive(Debug, Default)]
pub struct Access {
    roles: HashMap<i64, Role>,
}

impl Access {
    pub async fn load(db: &DatabaseConnection, user_id: i64) -> ModelResult<Self> {
        let roles = Entity::find()
            .filter(Column::UserId.eq(user_id))
            .all(db)
            .await?
            .into_iter()
            .filter_map(|m| Role::parse(&m.role).map(|role| (m.site_id, role)))
            .collect();
        Ok(Self { roles })
    }

    #[must_use]
    pub fn is_member(&self) -> bool {
        !self.roles.is_empty()
    }

    #[must_use]
    pub fn role_on(&self, site_id: i64) -> Option<Role> {
        self.roles.get(&site_id).copied()
    }

    #[must_use]
    pub fn is_admin_of(&self, site_id: i64) -> bool {
        self.role_on(site_id) == Some(Role::Admin)
    }

    /// For what both sites share, such as training fields.
    #[must_use]
    pub fn is_admin_anywhere(&self) -> bool {
        self.roles.values().any(|role| *role == Role::Admin)
    }

    #[must_use]
    pub fn can_publish(&self, site_id: i64) -> bool {
        self.is_admin_of(site_id)
    }

    #[must_use]
    pub fn can_edit(&self, published_on: &[i64]) -> bool {
        self.is_member()
            && published_on
                .iter()
                .all(|site| self.roles.contains_key(site))
    }

    #[must_use]
    pub fn can_delete(&self, published_on: &[i64]) -> bool {
        self.is_admin_anywhere() && published_on.iter().all(|site| self.can_publish(*site))
    }
}

#[cfg(test)]
mod tests {
    use super::{Access, Role};

    fn access(roles: &[(i64, Role)]) -> Access {
        Access {
            roles: roles.iter().copied().collect(),
        }
    }

    #[test]
    fn editor_edits_but_neither_publishes_nor_deletes() {
        let editor = access(&[(1, Role::Editor)]);
        assert!(editor.can_edit(&[]));
        assert!(editor.can_edit(&[1]));
        assert!(!editor.can_edit(&[2]));
        assert!(!editor.can_publish(1));
        assert!(!editor.can_delete(&[]));
    }

    #[test]
    fn admin_of_one_site_cannot_touch_what_is_live_on_the_other() {
        let admin = access(&[(1, Role::Admin)]);
        assert!(admin.can_publish(1));
        assert!(!admin.can_publish(2));
        assert!(!admin.can_edit(&[1, 2]));
        assert!(!admin.can_delete(&[1, 2]));
        assert!(admin.can_delete(&[1]));
    }

    #[test]
    fn a_user_without_a_role_can_do_nothing() {
        let nobody = access(&[]);
        assert!(!nobody.is_member());
        assert!(!nobody.can_edit(&[]));
    }
}
