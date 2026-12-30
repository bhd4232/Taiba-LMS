use loco_rs::testing::prelude::*;
use serial_test::serial;
use taiba_lms::{
    app::App,
    models::{
        course_import::{self, ImportedCourse},
        courses, sites, training_fields,
    },
};

fn entries(second_field: &str) -> Vec<ImportedCourse> {
    serde_json::from_value(serde_json::json!([
        {
            "field": "eng", "title": "دورة أولى", "source_url": "https://example.test/one",
            "duration_hours": 16, "duration_days": null, "online": true, "onsite": false,
            "intro": "نبذة", "objectives": "هدف",
            "modules": [{"title": "محور", "description": "تفاصيل"}]
        },
        {
            "field": second_field, "title": "دورة ثانية", "source_url": "https://example.test/two",
            "duration_hours": null, "duration_days": 3, "online": false, "onsite": true,
            "intro": "", "objectives": "", "modules": []
        }
    ]))
    .unwrap()
}

#[tokio::test]
#[serial]
async fn imports_once_and_publishes_on_the_given_site() {
    let boot = boot_test::<App>().await.unwrap();
    let db = &boot.app_context.db;
    let site = sites::Model::ensure(db, "main", "الأول", "First", "one.localhost", "taiba")
        .await
        .unwrap();
    training_fields::Model::ensure(db, "eng", "هندسة", "Engineering", 0)
        .await
        .unwrap();

    let first = course_import::run(db, entries("eng"), Some(site.id))
        .await
        .unwrap();
    assert_eq!((first.created.len(), first.skipped), (2, 0));
    assert_eq!(
        first.created[0].published_site_ids(db).await.unwrap(),
        [site.id]
    );
    let draft = first.created[0].draft(db).await.unwrap();
    assert_eq!(draft.duration_hours, "16");
    assert_eq!(draft.modules[0].description_ar, "تفاصيل");

    let again = course_import::run(db, entries("eng"), Some(site.id))
        .await
        .unwrap();
    assert_eq!((again.created.len(), again.skipped), (0, 2));
    assert_eq!(courses::Model::overview(db).await.unwrap().len(), 2);
}

#[tokio::test]
#[serial]
async fn one_bad_entry_means_nothing_is_written() {
    let boot = boot_test::<App>().await.unwrap();
    let db = &boot.app_context.db;
    training_fields::Model::ensure(db, "eng", "هندسة", "Engineering", 0)
        .await
        .unwrap();

    assert!(course_import::run(db, entries("unknown"), None)
        .await
        .is_err());
    assert!(courses::Model::overview(db).await.unwrap().is_empty());
}
