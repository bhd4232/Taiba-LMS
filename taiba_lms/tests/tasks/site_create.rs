use loco_rs::{boot::run_task, task, testing::prelude::*};
use serial_test::serial;
use taiba_lms::{app::App, models::sites};

fn vars(domain: &str) -> task::Vars {
    task::Vars::from_cli_args(
        [
            ("key", "main"),
            ("name_ar", "المعهد"),
            ("name_en", "Institute"),
            ("domain", domain),
            ("theme", "taiba"),
        ]
        .into_iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect(),
    )
}

#[tokio::test]
#[serial]
async fn a_site_is_made_once_and_its_domain_can_be_changed() {
    let boot = boot_test::<App>().await.unwrap();
    let db = &boot.app_context.db;
    let name = "site:create".to_string();

    for domain in ["First.Example", "second.example"] {
        run_task::<App>(&boot.app_context, Some(&name), &vars(domain))
            .await
            .unwrap();
    }
    let all = sites::Model::all(db).await.unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].domain, "second.example");

    let refused = run_task::<App>(&boot.app_context, Some(&name), &vars("https://x.example")).await;
    assert!(refused.is_err());
}
