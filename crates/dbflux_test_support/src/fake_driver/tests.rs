use super::{FakeDriver, FakeQueryOutcome};
use crate::fixtures;
use dbflux_core::{
    ConnectionProfile, DbConfig, DbDriver, DbError, DbKind, QueryRequest, ReadOnlyEnforcement,
    SchemaLoadingStrategy,
};

#[test]
fn sqlite_build_config_requires_path() {
    let driver = FakeDriver::new(DbKind::SQLite);
    let result = driver.build_config(&dbflux_core::FormValues::new());

    assert!(matches!(result, Err(DbError::InvalidProfile(_))));
}

#[test]
fn execute_uses_configured_outcome_and_records_stats() {
    let matching =
        dbflux_core::QueryResult::text("matching".to_string(), std::time::Duration::ZERO);
    let fallback = dbflux_core::QueryResult::text("default".to_string(), std::time::Duration::ZERO);

    let driver = FakeDriver::new(DbKind::Postgres)
        .with_query_error("SELECT boom", "boom")
        .with_default_result(fallback);

    driver.set_query_outcome("SELECT 1", FakeQueryOutcome::success(matching));

    let profile = ConnectionProfile::new("fake", DbConfig::default_postgres());
    let connection = driver
        .connect(&profile)
        .expect("fake connection should work");

    let matched = connection
        .execute(&QueryRequest::new("SELECT 1"))
        .expect("the configured query should succeed");
    assert_eq!(matched.text_body.as_deref(), Some("matching"));

    let unmatched = connection
        .execute(&QueryRequest::new("SELECT 2"))
        .expect("an unmatched query should use the default result");
    assert_eq!(unmatched.text_body.as_deref(), Some("default"));

    let query_err = connection.execute(&QueryRequest::new("SELECT boom"));
    assert!(matches!(query_err, Err(DbError::QueryFailed(_))));

    let stats = driver.stats();
    assert_eq!(stats.executed_requests.len(), 3);
    assert_eq!(stats.executed_requests[1].sql, "SELECT 2");
}

#[test]
fn cancel_and_cancel_active_update_stats() {
    let driver = FakeDriver::new(DbKind::Postgres);
    let profile = ConnectionProfile::new("fake", DbConfig::default_postgres());
    let connection = driver
        .connect(&profile)
        .expect("fake connection should work");

    let (handle, _) = connection
        .execute_with_handle(&QueryRequest::new("SELECT 1"))
        .expect("query should execute with handle");

    connection.cancel(&handle).expect("cancel should succeed");
    connection
        .cancel_active()
        .expect("cancel active should succeed");

    let stats = driver.stats();
    assert_eq!(stats.cancelled_handle_count, 1);
    assert_eq!(stats.cancel_active_calls, 1);
}

#[test]
fn schema_and_list_databases_use_configured_snapshot() {
    let driver = FakeDriver::new(DbKind::Postgres).with_schema(
        fixtures::relational_schema_with_table("app", "public", "users"),
    );
    let profile = ConnectionProfile::new("fake", DbConfig::default_postgres());
    let connection = driver
        .connect(&profile)
        .expect("fake connection should work");

    let schema = connection.schema().expect("schema should be available");
    assert_eq!(schema.databases().len(), 1);
    assert_eq!(schema.databases()[0].name, "app");

    let databases = connection
        .list_databases()
        .expect("list databases should succeed");
    assert_eq!(databases.len(), 1);
    assert_eq!(databases[0].name, "app");
}

#[test]
fn connection_reports_expected_schema_loading_strategy_by_kind() {
    let cases = vec![
        (
            DbKind::Postgres,
            SchemaLoadingStrategy::ConnectionPerDatabase,
        ),
        (DbKind::SQLite, SchemaLoadingStrategy::SingleDatabase),
    ];

    for (kind, expected_strategy) in cases {
        let driver = FakeDriver::new(kind);

        let config = match kind {
            DbKind::Postgres => DbConfig::default_postgres(),
            DbKind::SQLite => DbConfig::SQLite {
                path: "/tmp/fake.db".into(),
                connection_id: None,
            },
        };

        let profile = ConnectionProfile::new("fake", config);
        let connection = driver
            .connect(&profile)
            .expect("fake connection should work");

        assert_eq!(connection.schema_loading_strategy(), expected_strategy);
    }
}

fn connect_postgres(driver: &FakeDriver) -> Box<dyn dbflux_core::Connection> {
    let profile = ConnectionProfile::new("fake", DbConfig::default_postgres());
    driver
        .connect(&profile)
        .expect("fake connection should work")
}

fn read_only_request() -> QueryRequest {
    QueryRequest::new("SELECT 1").with_read_only(ReadOnlyEnforcement::Required)
}

#[test]
fn fake_without_enforcement_records_and_refuses_read_only_requests() {
    let driver = FakeDriver::new(DbKind::Postgres);
    let connection = connect_postgres(&driver);

    assert!(!connection.metadata().enforces_read_only());

    let result = connection.execute(&read_only_request());

    assert!(matches!(result, Err(DbError::NotSupported(_))));
    let executed = driver.stats().executed_requests;
    assert_eq!(executed.len(), 1);
    assert_eq!(executed[0].read_only, ReadOnlyEnforcement::Required);
}

#[test]
fn fake_with_read_only_enforcement_declares_it_and_runs_the_request() {
    let driver = FakeDriver::new(DbKind::Postgres).with_read_only_enforcement();
    let connection = connect_postgres(&driver);

    assert!(driver.metadata().enforces_read_only());
    assert!(connection.metadata().enforces_read_only());
    assert!(connection.execute(&read_only_request()).is_ok());
    assert_eq!(
        driver.stats().executed_requests[0].read_only,
        ReadOnlyEnforcement::Required
    );
}

#[test]
fn enforcement_after_refusal_clears_the_refusal() {
    let driver = FakeDriver::new(DbKind::Postgres)
        .with_read_only_refusal()
        .with_read_only_enforcement();
    let connection = connect_postgres(&driver);

    assert!(connection.metadata().enforces_read_only());
    assert!(connection.execute(&read_only_request()).is_ok());
}

#[test]
fn refusal_after_enforcement_refuses() {
    let driver = FakeDriver::new(DbKind::Postgres)
        .with_read_only_enforcement()
        .with_read_only_refusal();
    let connection = connect_postgres(&driver);

    assert!(matches!(
        connection.execute(&read_only_request()),
        Err(DbError::NotSupported(_))
    ));
}

#[test]
fn fake_with_read_only_refusal_declares_enforcement_but_refuses_at_execution() {
    let driver = FakeDriver::new(DbKind::Postgres).with_read_only_refusal();
    let connection = connect_postgres(&driver);

    assert!(connection.metadata().enforces_read_only());
    assert!(matches!(
        connection.execute(&read_only_request()),
        Err(DbError::NotSupported(_))
    ));
    assert!(connection.execute(&QueryRequest::new("SELECT 1")).is_ok());
}
