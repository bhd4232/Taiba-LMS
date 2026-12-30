use loco_rs::prelude::*;

use crate::models::{
    course_import::{self, ImportedCourse},
    sites,
};

pub struct CoursesImport;

#[async_trait]
impl Task for CoursesImport {
    fn task(&self) -> TaskInfo {
        TaskInfo {
            name: "courses:import".to_string(),
            detail: "Add courses from an import file; those already there are skipped. With `site`, the new ones are published on it.\nUsage:\ncargo loco task courses:import file:../seed-data/courses.json site:main".to_string(),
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
        let entries: Vec<ImportedCourse> =
            serde_json::from_str(&tokio::fs::read_to_string(file).await?)?;

        let report = course_import::run(&ctx.db, entries, site_id).await?;
        println!(
            "Added {} courses, skipped {} already there.",
            report.created.len(),
            report.skipped
        );
        Ok(())
    }
}
