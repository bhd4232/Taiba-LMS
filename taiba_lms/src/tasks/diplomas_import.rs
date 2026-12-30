use loco_rs::prelude::*;

use crate::models::{
    diploma_import::{self, ImportedDiploma},
    sites,
};

pub struct DiplomasImport;

#[async_trait]
impl Task for DiplomasImport {
    fn task(&self) -> TaskInfo {
        TaskInfo {
            name: "diplomas:import".to_string(),
            detail: "Add diplomas from an import file; those already there are skipped. With `site`, the new ones are published on it.\nUsage:\ncargo loco task diplomas:import file:../seed-data/diplomas.json site:main".to_string(),
        }
    }

    async fn run(&self, ctx: &AppContext, vars: &task::Vars) -> Result<()> {
        let file = vars
            .cli_arg("file")
            .map_err(|_| Error::string("file is mandatory"))?;
        let site_id = match vars.cli_arg("site") {
            Ok(key) => Some(
                sites::Model::find_by_key(&ctx.db, key)
                    .await?
                    .ok_or_else(|| Error::string("no site with this key"))?
                    .id,
            ),
            Err(_) => None,
        };
        let entries: Vec<ImportedDiploma> =
            serde_json::from_str(&tokio::fs::read_to_string(file).await?)?;

        let report = diploma_import::run(&ctx.db, entries, site_id).await?;
        println!(
            "Added {} diplomas, skipped {} already there.",
            report.created.len(),
            report.skipped
        );
        Ok(())
    }
}
