use device_model_platform::store::Db;

#[tokio::test]
#[ignore = "requires DMP_TEST_PG_URL pointing at a dedicated PostgreSQL test database"]
async fn postgres_connect_migrate_and_ready() {
    let Some(url) = std::env::var("DMP_TEST_PG_URL")
        .ok()
        .filter(|value| !value.trim().is_empty())
    else {
        if std::env::var("DMP_REQUIRE_PG").as_deref() == Ok("1") {
            panic!("DMP_REQUIRE_PG=1 but DMP_TEST_PG_URL is not set");
        }
        eprintln!("DMP_TEST_PG_URL is not set; PostgreSQL smoke test skipped");
        return;
    };

    let db = Db::connect(&url, 2).await.expect("connect postgres");
    db.migrate().await.expect("migrate postgres");
    db.ping().await.expect("ping postgres");
    assert!(db.ready().await.expect("ready postgres"));
}
