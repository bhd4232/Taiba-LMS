//! Slows password guessing. A sign-in try is recorded before the password is
//! looked at, then counted, so a burst of parallel requests cannot all get in
//! under the limit. Kept in the database, so a restart forgets nothing.

use loco_rs::prelude::*;
use sea_orm::PaginatorTrait;

pub use super::_entities::login_attempts::{self, ActiveModel, Column, Entity, Model};
pub type LoginAttempts = Entity;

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

/// How long a failed try counts against the limits.
pub const WINDOW_SECONDS: i64 = 15 * 60;
/// Tries for one account from one address.
pub const PER_ACCOUNT: u64 = 5;
/// Tries from one address, whatever the account.
pub const PER_ADDRESS: u64 = 20;

fn account_key(email: &str) -> String {
    email.trim().to_lowercase().chars().take(254).collect()
}

impl Model {
    /// Counts this try. `false` means over a limit: do not check the password.
    pub async fn admit(db: &DatabaseConnection, ip: &str, email: &str) -> ModelResult<bool> {
        let account = account_key(email);
        let now = chrono::Utc::now().timestamp();
        Entity::delete_many()
            .filter(Column::AttemptedAt.lte(now - WINDOW_SECONDS))
            .exec(db)
            .await?;
        let attempt = ActiveModel {
            ip: ActiveValue::set(ip.to_string()),
            account: ActiveValue::set(account.clone()),
            attempted_at: ActiveValue::set(now),
            ..Default::default()
        }
        .insert(db)
        .await?;
        let from_address = Entity::find().filter(Column::Ip.eq(ip)).count(db).await?;
        let on_account = Entity::find()
            .filter(Column::Ip.eq(ip))
            .filter(Column::Account.eq(account))
            .count(db)
            .await?;
        if from_address > PER_ADDRESS || on_account > PER_ACCOUNT {
            // A refused try is not kept, so it does not lengthen the wait.
            Entity::delete_by_id(attempt.id).exec(db).await?;
            return Ok(false);
        }
        Ok(true)
    }

    /// The right password was given: forget the earlier misses.
    pub async fn clear(db: &DatabaseConnection, ip: &str, email: &str) -> ModelResult<()> {
        Entity::delete_many()
            .filter(Column::Ip.eq(ip))
            .filter(Column::Account.eq(account_key(email)))
            .exec(db)
            .await?;
        Ok(())
    }

    /// A new password unlocks the account from every address.
    pub async fn forget_account(db: &DatabaseConnection, email: &str) -> ModelResult<()> {
        Entity::delete_many()
            .filter(Column::Account.eq(account_key(email)))
            .exec(db)
            .await?;
        Ok(())
    }
}
