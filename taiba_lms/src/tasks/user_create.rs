use loco_rs::prelude::*;

use crate::models::{
    site_users::{self, Role},
    sites,
    users::{self, RegisterParams},
};

/// How staff accounts are made: there is no public sign-up.
pub struct UserCreate;

#[async_trait]
impl Task for UserCreate {
    fn task(&self) -> TaskInfo {
        TaskInfo {
            name: "user:create".to_string(),
            detail: "Create a staff account with a role on one site.\nUsage:\ncargo loco task user:create email:a@b.com name:\"Name\" password:\"...\" site:main role:admin|editor".to_string(),
        }
    }

    async fn run(&self, ctx: &AppContext, vars: &task::Vars) -> Result<()> {
        let arg = |name: &str| {
            vars.cli_arg(name)
                .map_err(|_| Error::string(&format!("{name} is mandatory")))
        };
        let role = Role::parse(arg("role")?)
            .ok_or_else(|| Error::string("role must be admin or editor"))?;
        let password = arg("password")?;
        if password.chars().count() < users::MIN_PASSWORD_LENGTH {
            return Err(Error::string("password must be at least 12 characters"));
        }
        let site = sites::Model::find_by_key(&ctx.db, arg("site")?)
            .await?
            .ok_or_else(|| Error::string("no site with this key"))?;

        let user = users::Model::create_with_password(
            &ctx.db,
            &RegisterParams {
                email: arg("email")?.to_string(),
                name: arg("name")?.to_string(),
                password: password.to_string(),
            },
        )
        .await?;
        site_users::Model::grant(&ctx.db, user.id, site.id, role).await?;
        println!(
            "Created {} as {} of {}",
            user.email,
            role.as_str(),
            site.key
        );
        Ok(())
    }
}
