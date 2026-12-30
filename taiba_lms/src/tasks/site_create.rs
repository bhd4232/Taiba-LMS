use loco_rs::prelude::*;

use crate::models::sites;

/// How the two sites are made on a server: there is no screen for it, so staff
/// cannot change a domain or a theme.
pub struct SiteCreate;

#[async_trait]
impl Task for SiteCreate {
    fn task(&self) -> TaskInfo {
        TaskInfo {
            name: "site:create".to_string(),
            detail: "Create a site, or change its names, domain and theme.\nUsage:\ncargo loco task site:create key:main name_ar:\"...\" name_en:\"...\" domain:example.com theme:taiba|second".to_string(),
        }
    }

    async fn run(&self, ctx: &AppContext, vars: &task::Vars) -> Result<()> {
        let arg = |name: &str| {
            vars.cli_arg(name)
                .map(|value| value.trim())
                .map_err(|_| Error::string(&format!("{name} is mandatory")))
        };
        let theme = arg("theme")?;
        if !matches!(theme, "taiba" | "second") {
            return Err(Error::string("theme must be taiba or second"));
        }
        let domain = arg("domain")?.to_ascii_lowercase();
        if domain.is_empty() || domain.contains(['/', ':', ' ']) {
            return Err(Error::string("domain is a bare name, such as example.com"));
        }
        let site = sites::Model::save(
            &ctx.db,
            arg("key")?,
            arg("name_ar")?,
            arg("name_en")?,
            &domain,
            theme,
        )
        .await?;
        println!("Site {} answers on {}", site.key, site.domain);
        Ok(())
    }
}
