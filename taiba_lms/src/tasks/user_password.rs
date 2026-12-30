use loco_rs::{auth::session_store, prelude::*};

use crate::models::{login_attempts, users};

/// The password reset, until the site can send mail.
pub struct UserPassword;

#[async_trait]
impl Task for UserPassword {
    fn task(&self) -> TaskInfo {
        TaskInfo {
            name: "user:password".to_string(),
            detail: "Set a staff password, sign the user out everywhere and lift any sign-in lock.\nUsage:\ncargo loco task user:password email:a@b.com password:\"...\"".to_string(),
        }
    }

    async fn run(&self, ctx: &AppContext, vars: &task::Vars) -> Result<()> {
        let arg = |name: &str| {
            vars.cli_arg(name)
                .map_err(|_| Error::string(&format!("{name} is mandatory")))
        };
        let email = arg("email")?;
        let password = arg("password")?;
        if password.chars().count() < users::MIN_PASSWORD_LENGTH {
            return Err(Error::string("password must be at least 12 characters"));
        }

        let user = users::Model::find_by_email(&ctx.db, email).await?;
        user.clone()
            .into_active_model()
            .reset_password(&ctx.db, password)
            .await?;
        session_store::sign_out_everywhere(ctx, &user.pid.to_string()).await?;
        login_attempts::Model::forget_account(&ctx.db, &user.email).await?;
        println!("Password changed for {}", user.email);
        Ok(())
    }
}
