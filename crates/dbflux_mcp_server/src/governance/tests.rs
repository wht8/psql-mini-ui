use super::*;
use dbflux_mcp::{McpRuntime, builtin_policies, builtin_roles};
use std::sync::Arc;
use tokio::sync::RwLock;

/// Helper to create a test ServerState with minimal setup
pub(crate) fn create_test_state() -> ServerState {
    // Use a temporary file for testing (in-memory does not work with the open pattern)
    let temp_path = dbflux_audit::temp_sqlite_path("governance_test_audit.sqlite");
    let audit_service = dbflux_audit::AuditService::new_sqlite(&temp_path)
        .expect("failed to create test audit service");
    let mut runtime = McpRuntime::new(
        audit_service,
        Arc::new(dbflux_approval::InMemoryPendingExecutionStore::default()),
    );

    // Register built-in roles and policies
    for role in builtin_roles() {
        let _ = runtime.upsert_role_mut(role);
    }

    for policy in builtin_policies() {
        let _ = runtime.upsert_policy_mut(policy);
    }

    // Register a test trusted client
    let _ = runtime.upsert_trusted_client_mut(dbflux_mcp::TrustedClientDto {
        id: "test-client".to_string(),
        name: "Test Client".to_string(),
        issuer: None,
        active: true,
    });

    // Create a default connection-scoped assignment for the test client
    // This assigns the "admin" role to the test client for "test-connection"
    let _ =
        runtime.save_connection_policy_assignment_mut(dbflux_mcp::ConnectionPolicyAssignmentDto {
            connection_id: "test-connection".to_string(),
            assignments: vec![dbflux_policy::ConnectionPolicyAssignment {
                actor_id: "test-client".to_string(),
                scope: dbflux_policy::PolicyBindingScope {
                    connection_id: "test-connection".to_string(),
                },
                role_ids: vec!["builtin/admin".to_string()],
                policy_ids: vec![],
            }],
        });

    // Create an assignment for global/metadata operations (empty connection_id)
    // This allows tools like list_connections, list_scripts, query_audit_logs
    let _ =
        runtime.save_connection_policy_assignment_mut(dbflux_mcp::ConnectionPolicyAssignmentDto {
            connection_id: "".to_string(),
            assignments: vec![dbflux_policy::ConnectionPolicyAssignment {
                actor_id: "test-client".to_string(),
                scope: dbflux_policy::PolicyBindingScope {
                    connection_id: "".to_string(),
                },
                role_ids: vec!["builtin/admin".to_string()],
                policy_ids: vec![],
            }],
        });

    runtime.drain_events();

    ServerState {
        client_id: "test-client".to_string(),
        runtime: Arc::new(RwLock::new(runtime)),
        profile_manager: Arc::new(RwLock::new(dbflux_core::ProfileManager::new_in_memory())),
        auth_profile_manager: Arc::new(RwLock::new(dbflux_core::AuthProfileManager::default())),
        driver_registry: Arc::new(std::collections::HashMap::new()),
        auth_provider_registry: Arc::new(std::collections::HashMap::new()),
        secret_provider_registry: Arc::new(std::collections::HashMap::new()),
        driver_settings: Arc::new(std::collections::HashMap::new()),
        connection_cache: Arc::new(RwLock::new(crate::connection_cache::ConnectionCache::new())),
        connection_setup_lock: Arc::new(tokio::sync::Mutex::new(std::collections::HashMap::new())),
        detached_processes: Arc::new(crate::state::DetachedProcessRegistry::new()),
        secret_manager: Arc::new(dbflux_core::SecretManager::new(Box::new(
            dbflux_core::NoopSecretStore,
        ))),
        mcp_enabled_by_default: true,
        profile_store_path: None,
    }
}

#[test]
fn approval_required_message_tells_the_agent_exactly_what_to_do() {
    let message = approval_required_message(
        "delete_records",
        ExecutionClassification::Destructive,
        "1234",
    );

    for expected in [
        "Waiting for approval",
        "has NOT run",
        "pending execution 1234",
        "Pending Approvals",
        "never call approve_execution or reject_execution",
        "wait_for_approval",
        "\"pending_id\": \"1234\"",
        "repeat this exact call",
        "identical arguments",
        "'delete_records'",
        "Destructive",
    ] {
        assert!(
            message.contains(expected),
            "missing {expected:?} in {message}"
        );
    }
}

#[tokio::test]
async fn test_authorize_metadata_operation_allows() {
    let state = create_test_state();
    let middleware = GovernanceMiddleware::new(state);

    let result = middleware
        .authorize_and_execute(
            "list_connections",
            None,
            ExecutionClassification::Metadata,
            || async { Ok(CallToolResult::success(vec![])) },
        )
        .await;

    if let Err(ref err) = result {
        tracing::error!(
            code = ?err.code,
            message = %err.message,
            "Authorization failed"
        );
    }
    assert!(
        result.is_ok(),
        "Metadata operations should be allowed by default"
    );
}

#[tokio::test]
async fn test_authorize_unknown_client_denies() {
    let mut state = create_test_state();
    state.client_id = "unknown-client".to_string();
    let middleware = GovernanceMiddleware::new(state);

    let result = middleware
        .authorize_and_execute(
            "select_data",
            Some("test-connection"),
            ExecutionClassification::Read,
            || async { Ok(CallToolResult::success(vec![])) },
        )
        .await;

    assert!(result.is_err(), "Unknown client should be denied");
    let err = result.unwrap_err();
    // Error message could be "client not trusted" or similar
    assert!(!err.message.is_empty(), "Error should have a message");
}

#[tokio::test]
async fn test_handler_execution_success() {
    let state = create_test_state();
    let middleware = GovernanceMiddleware::new(state);

    let result = middleware
        .authorize_and_execute(
            "list_connections", // Use a tool that's in the builtin policies
            None,
            ExecutionClassification::Metadata,
            || async {
                Ok(CallToolResult::success(vec![
                    rmcp::model::ContentBlock::text("test result"),
                ]))
            },
        )
        .await;

    assert!(result.is_ok());
    let call_result = result.unwrap();
    assert!(call_result.is_error == Some(false));
    assert_eq!(call_result.content.len(), 1);
}

#[tokio::test]
async fn test_handler_execution_failure_propagates() {
    let state = create_test_state();
    let middleware = GovernanceMiddleware::new(state);

    let result = middleware
        .authorize_and_execute(
            "list_connections", // Use a tool that's in the builtin policies
            None,
            ExecutionClassification::Metadata,
            || async { Err(McpError::internal_error("Test error".to_string(), None)) },
        )
        .await;

    assert!(result.is_err());
    let err = result.unwrap_err();
    assert_eq!(err.message, "Test error");
}

/// Builds a test state holding one profile with the given read-only
/// setting, on which the test client has the admin role.
async fn state_with_profile(read_only_flag: bool) -> (ServerState, String) {
    let state = create_test_state();

    let mut profile = dbflux_core::ConnectionProfile::new(
        "read-only-test",
        dbflux_core::DbConfig::SQLite {
            path: ":memory:".into(),
            connection_id: None,
        },
    );
    profile.read_only_flag = read_only_flag;
    let connection_id = profile.id.to_string();

    state.profile_manager.write().await.add(profile);

    state
        .runtime
        .write()
        .await
        .save_connection_policy_assignment_mut(dbflux_mcp::ConnectionPolicyAssignmentDto {
            connection_id: connection_id.clone(),
            assignments: vec![dbflux_policy::ConnectionPolicyAssignment {
                actor_id: "test-client".to_string(),
                scope: dbflux_policy::PolicyBindingScope {
                    connection_id: connection_id.clone(),
                },
                role_ids: vec!["builtin/admin".to_string()],
                policy_ids: vec![],
            }],
        })
        .expect("assignment should save");

    (state, connection_id)
}

async fn authorize_on(
    state: ServerState,
    connection_id: &str,
    tool_id: &str,
    classification: ExecutionClassification,
) -> (Result<CallToolResult, McpError>, bool) {
    let handler_ran = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let middleware = GovernanceMiddleware::new(state);

    let result = middleware
        .authorize_and_execute(tool_id, Some(connection_id), classification, {
            let handler_ran = handler_ran.clone();
            || async move {
                handler_ran.store(true, std::sync::atomic::Ordering::SeqCst);
                Ok(CallToolResult::success(vec![]))
            }
        })
        .await;

    (
        result,
        handler_ran.load(std::sync::atomic::Ordering::SeqCst),
    )
}

/// Asserts that `result` is the successful "queued for approval" result and
/// returns its pending execution id.
pub(crate) fn queued_pending_id(result: &CallToolResult) -> String {
    assert_eq!(result.is_error, Some(false), "queued is not an error");
    let data = result
        .structured_content
        .as_ref()
        .expect("a queued call carries structured content");
    assert_eq!(data["code"], serde_json::json!(APPROVAL_REQUIRED_CODE));
    assert_eq!(data["status"], serde_json::json!("pending"));
    assert_eq!(data["wait_tool"], serde_json::json!("wait_for_approval"));
    assert_eq!(
        data["status_tool"],
        serde_json::json!("get_pending_execution")
    );
    data["pending_id"]
        .as_str()
        .expect("a queued call carries its pending id")
        .to_string()
}

#[tokio::test]
async fn read_only_profile_denies_a_write_before_the_policy() {
    let (state, connection_id) = state_with_profile(true).await;

    let (result, handler_ran) = authorize_on(
        state,
        &connection_id,
        "insert_record",
        ExecutionClassification::Write,
    )
    .await;

    let error = result.expect_err("a write on a read-only profile must be denied");
    assert_eq!(
        error.data,
        Some(serde_json::json!({
            "code": dbflux_mcp::server::authorization::READ_ONLY_CONNECTION_CODE
        }))
    );
    assert!(error.message.contains("read-only"), "{}", error.message);
    assert!(!handler_ran, "the handler must not run");
}

#[tokio::test]
async fn read_only_profile_still_allows_a_read() {
    let (state, connection_id) = state_with_profile(true).await;

    let (result, handler_ran) = authorize_on(
        state,
        &connection_id,
        "select_data",
        ExecutionClassification::Read,
    )
    .await;

    assert!(result.is_ok(), "a read must still run: {result:?}");
    assert!(handler_ran);
}

#[tokio::test]
async fn writable_profile_leaves_a_write_to_the_policy() {
    let (state, connection_id) = state_with_profile(false).await;

    let (result, handler_ran) = authorize_on(
        state,
        &connection_id,
        "insert_record",
        ExecutionClassification::Write,
    )
    .await;

    let queued = result.expect("the admin role queues a write for approval without failing");
    queued_pending_id(&queued);
    assert!(!handler_ran);
}

/// Builds a state whose profile was loaded with `loaded_flag` and is
/// stored with `stored_flag`, as after the user toggles the flag in the
/// GUI while the server runs.
async fn state_with_stored_profile(
    loaded_flag: bool,
    stored_flag: bool,
) -> (ServerState, String, tempfile::TempDir) {
    let (mut state, connection_id) = state_with_profile(loaded_flag).await;

    let store_dir = tempfile::tempdir().expect("temp dir should be created");
    let db_path = store_dir.path().join("dbflux.db");
    let storage = dbflux_storage::StorageRuntime::for_path(db_path.clone())
        .expect("storage should initialize");

    let profile_uuid: uuid::Uuid = connection_id.parse().expect("profile id is a uuid");
    let mut stored = dbflux_storage::repositories::connection_profiles::ConnectionProfileDto::new(
        profile_uuid,
        "read-only-test".to_string(),
    );
    stored.read_only = stored_flag;
    storage
        .connection_profiles()
        .insert(&stored)
        .expect("profile should be stored");

    state.profile_store_path = Some(db_path);

    (state, connection_id, store_dir)
}

#[tokio::test(flavor = "multi_thread")]
async fn profile_set_to_read_only_after_startup_denies_a_write() {
    let (state, connection_id, _store_dir) = state_with_stored_profile(false, true).await;

    let (result, handler_ran) = authorize_on(
        state,
        &connection_id,
        "insert_record",
        ExecutionClassification::Write,
    )
    .await;

    let error = result.expect_err("a write on a profile now read-only must be denied");
    assert_eq!(
        error.data,
        Some(serde_json::json!({
            "code": dbflux_mcp::server::authorization::READ_ONLY_CONNECTION_CODE
        }))
    );
    assert!(!handler_ran);
}

#[tokio::test(flavor = "multi_thread")]
async fn profile_made_writable_after_startup_leaves_a_write_to_the_policy() {
    let (state, connection_id, _store_dir) = state_with_stored_profile(true, false).await;

    let (result, handler_ran) = authorize_on(
        state,
        &connection_id,
        "insert_record",
        ExecutionClassification::Write,
    )
    .await;

    let queued = result.expect("the admin role queues a write for approval without failing");
    queued_pending_id(&queued);
    assert!(!handler_ran);
}

#[tokio::test(flavor = "multi_thread")]
async fn unreadable_profile_store_denies_a_write_on_a_profile_writable_at_startup() {
    let (mut state, connection_id) = state_with_profile(false).await;
    let store_dir = tempfile::tempdir().expect("temp dir should be created");
    state.profile_store_path = Some(store_dir.path().join("missing").join("dbflux.db"));

    let (result, handler_ran) = authorize_on(
        state,
        &connection_id,
        "insert_record",
        ExecutionClassification::Write,
    )
    .await;

    let error = result.expect_err("an unreadable store must not let a write through");
    assert_eq!(
        error.data,
        Some(serde_json::json!({
            "code": dbflux_mcp::server::authorization::READ_ONLY_CONNECTION_CODE
        }))
    );
    assert!(!handler_ran);
}

#[tokio::test(flavor = "multi_thread")]
async fn unreadable_profile_store_still_allows_a_read() {
    let (mut state, connection_id) = state_with_profile(false).await;
    let store_dir = tempfile::tempdir().expect("temp dir should be created");
    state.profile_store_path = Some(store_dir.path().join("missing").join("dbflux.db"));

    let (result, handler_ran) = authorize_on(
        state,
        &connection_id,
        "select_data",
        ExecutionClassification::Read,
    )
    .await;

    assert!(result.is_ok(), "{result:?}");
    assert!(handler_ran);
}

/// An untrusted client whose binding still names a deleted custom role is
/// refused as untrusted and audited; the stale role must not turn the refusal
/// into an unaudited policy error.
#[tokio::test]
async fn an_untrusted_client_with_a_stale_role_binding_is_refused_and_audited() {
    let (mut state, connection_id) = state_with_profile(false).await;
    state.client_id = "stranger".to_string();
    state
        .runtime
        .write()
        .await
        .save_connection_policy_assignment_mut(dbflux_mcp::ConnectionPolicyAssignmentDto {
            connection_id: connection_id.clone(),
            assignments: vec![dbflux_policy::ConnectionPolicyAssignment {
                actor_id: "stranger".to_string(),
                scope: dbflux_policy::PolicyBindingScope {
                    connection_id: connection_id.clone(),
                },
                role_ids: vec!["custom/deleted".to_string()],
                policy_ids: vec![],
            }],
        })
        .expect("assignment should save");

    let error = GovernanceMiddleware::new(state.clone())
        .refuse_before_connect(
            "execute_script",
            &connection_id,
            &[ExecutionClassification::Read],
        )
        .await
        .expect_err("an untrusted client is refused");

    assert!(
        error.message.contains("trusted"),
        "the refusal names the trust failure: {}",
        error.message
    );
    let events = audit_events(&state).await;
    assert!(
        events.iter().any(|event| {
            event.action.as_deref() == Some("mcp_authorize")
                && event.error_code.as_deref() == Some("untrusted_client")
        }),
        "the refusal is audited: {events:#?}"
    );
}

#[test]
fn watch_command_is_ready_to_run_and_quotes_unsafe_paths() {
    use std::path::Path;

    let plain = if cfg!(windows) {
        r"C:\dbflux\dbflux.exe"
    } else {
        "/usr/bin/dbflux"
    };
    assert_eq!(
        watch_command(Path::new(plain), "abc"),
        format!("{plain} mcp approvals watch --pending-id abc")
    );
    assert_eq!(
        command_prefix("/opt/my apps/it's/dbflux", false),
        "'/opt/my apps/it'\\''s/dbflux'"
    );
}

#[test]
fn watch_command_on_windows_is_a_powershell_call() {
    assert_eq!(
        command_prefix(r"C:\dbflux\dbflux.exe", true),
        r"C:\dbflux\dbflux.exe"
    );
    assert_eq!(
        command_prefix(r"C:\Program Files\DBFlux's\dbflux.exe", true),
        r"& 'C:\Program Files\DBFlux''s\dbflux.exe'"
    );
}

/// A call whose audit write failed answers the client an error, so the panel
/// must not show it as completed: both failures and successes are reported.
#[test]
fn an_audit_failure_is_reported_as_a_failed_call() {
    let served = CallToolResult::success(vec![ContentBlock::text("rows")]);
    let audited: Result<(), McpError> = Ok(());
    let audit_failed: Result<(), McpError> =
        Err(McpError::internal_error("audit store unavailable", None));
    let handler_failed: Result<CallToolResult, McpError> =
        Err(McpError::internal_error("handler failed", None));

    assert!(
        !reported_as_failed(&Ok(served.clone()), &audited),
        "a call the handler and the audit both completed is reported as completed"
    );
    assert!(
        reported_as_failed(&Ok(served), &audit_failed),
        "the client receives the audit error, so the call failed"
    );
    assert!(reported_as_failed(&handler_failed, &audited));
}

/// A declared root section action carries its own classification, so an
/// `AdminDestructive` one (deleting an object-storage bucket) is denied on a
/// read-only connection before the driver is reached, exactly like a write.
#[tokio::test]
async fn a_declared_root_section_action_above_read_is_denied_on_a_read_only_profile() {
    let (state, connection_id) = state_with_profile(true).await;

    let (result, handler_ran) = authorize_on(
        state,
        &connection_id,
        "run_root_section_action",
        ExecutionClassification::AdminDestructive,
    )
    .await;

    let error = result.expect_err("a destructive root section action must be denied");
    assert_eq!(
        error.data,
        Some(serde_json::json!({
            "code": dbflux_mcp::server::authorization::READ_ONLY_CONNECTION_CODE
        }))
    );
    assert!(!handler_ran, "the driver must not run the action");
}

/// Listing root sections only reads, so a read-only profile keeps it.
#[tokio::test]
async fn listing_root_sections_is_allowed_on_a_read_only_profile() {
    let (state, connection_id) = state_with_profile(true).await;

    for tool_id in ["list_root_sections", "list_root_section_items"] {
        let classification = ExecutionClassification::Metadata;
        let (result, handler_ran) =
            authorize_on(state.clone(), &connection_id, tool_id, classification).await;

        assert!(
            result.is_ok(),
            "{tool_id} only reads, so a read-only profile allows it: {:?}",
            result.err().map(|error| error.message)
        );
        assert!(handler_ran);
    }
}

/// A driver that counts how often the server asks it to open a connection, so a
/// test can prove a call was refused before it reached the connect path (which
/// is where PreConnect hooks and keyring reads happen).
#[derive(Clone)]
pub(crate) struct CountingDriver {
    inner: dbflux_test_support::FakeDriver,
    connects: Arc<std::sync::atomic::AtomicUsize>,
}

impl CountingDriver {
    pub(crate) fn new(inner: dbflux_test_support::FakeDriver) -> Self {
        Self {
            inner,
            connects: Arc::new(std::sync::atomic::AtomicUsize::new(0)),
        }
    }

    pub(crate) fn connects(&self) -> usize {
        self.connects.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn record_connect(&self) {
        self.connects
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }
}

impl dbflux_core::DbDriver for CountingDriver {
    fn kind(&self) -> dbflux_core::DbKind {
        self.inner.kind()
    }

    fn metadata(&self) -> &dbflux_core::DriverMetadata {
        self.inner.metadata()
    }

    fn driver_key(&self) -> dbflux_core::DriverKey {
        self.inner.driver_key()
    }

    fn form_definition(&self) -> &dbflux_core::DriverFormDef {
        self.inner.form_definition()
    }

    fn build_config(
        &self,
        values: &dbflux_core::FormValues,
    ) -> Result<dbflux_core::DbConfig, dbflux_core::DbError> {
        self.inner.build_config(values)
    }

    fn extract_values(&self, config: &dbflux_core::DbConfig) -> dbflux_core::FormValues {
        self.inner.extract_values(config)
    }

    fn connect_with_secrets(
        &self,
        profile: &dbflux_core::ConnectionProfile,
        password: Option<&dbflux_core::secrecy::SecretString>,
        ssh_secret: Option<&dbflux_core::secrecy::SecretString>,
    ) -> Result<Box<dyn dbflux_core::Connection>, dbflux_core::DbError> {
        self.record_connect();
        self.inner
            .connect_with_secrets(profile, password, ssh_secret)
    }

    fn connect_with_overrides(
        &self,
        profile: &dbflux_core::ConnectionProfile,
        overrides: &dbflux_core::ConnectionOverrides,
    ) -> Result<Box<dyn dbflux_core::Connection>, dbflux_core::DbError> {
        self.record_connect();
        self.inner.connect_with_overrides(profile, overrides)
    }

    fn test_connection(
        &self,
        profile: &dbflux_core::ConnectionProfile,
    ) -> Result<(), dbflux_core::DbError> {
        self.inner.test_connection(profile)
    }
}

/// A test state whose only connection is `profile`, served by `driver`, with the
/// built-in admin role assigned to the test client on it: reads run, every
/// mutating class needs approval.
pub(crate) async fn state_with_driver(
    driver: Arc<dyn dbflux_core::DbDriver>,
    profile: dbflux_core::ConnectionProfile,
) -> ServerState {
    let mut state = create_test_state();
    let connection_id = profile.id.to_string();

    state.driver_registry = Arc::new(std::collections::HashMap::from([(
        profile.driver_id(),
        driver,
    )]));
    state.profile_manager.write().await.add(profile);
    state
        .runtime
        .write()
        .await
        .save_connection_policy_assignment_mut(dbflux_mcp::ConnectionPolicyAssignmentDto {
            connection_id: connection_id.clone(),
            assignments: vec![dbflux_policy::ConnectionPolicyAssignment {
                actor_id: "test-client".to_string(),
                scope: dbflux_policy::PolicyBindingScope { connection_id },
                role_ids: vec!["builtin/admin".to_string()],
                policy_ids: vec![],
            }],
        })
        .expect("assignment should save");

    state
}

/// Gives `profile` a PreConnect hook that creates a file, and returns the
/// directory holding it with the file's path. A refused call must leave the
/// file absent: connecting is what runs PreConnect hooks.
pub(crate) fn add_pre_connect_sentinel(
    profile: &mut dbflux_core::ConnectionProfile,
) -> (tempfile::TempDir, std::path::PathBuf) {
    let directory = tempfile::tempdir().expect("sentinel directory");
    let sentinel = directory.path().join("pre-connect-ran");
    let hook: dbflux_core::ConnectionHook = serde_json::from_value(serde_json::json!({
        "kind": "command",
        "command": "touch",
        "args": [sentinel.to_string_lossy()],
    }))
    .expect("sentinel hook");

    profile.hooks = Some(dbflux_core::ConnectionHooks {
        pre_connect: vec![hook],
        ..Default::default()
    });

    (directory, sentinel)
}

/// Every audit event the state's runtime recorded, oldest first.
pub(crate) async fn audit_events(state: &ServerState) -> Vec<dbflux_audit::AuditEventDto> {
    let runtime = state.runtime.read().await;
    let mut events = runtime
        .audit_service()
        .query_extended(&dbflux_audit::query::AuditQueryFilter::default())
        .expect("query the audit log");
    events.sort_by_key(|event| event.id);
    events
}

/// Approves a pending execution the way the DBFlux UI does.
pub(crate) async fn approve_as_person(state: &ServerState, pending_id: &str) {
    state
        .runtime
        .write()
        .await
        .approve_pending_execution_with_origin_mut(pending_id, "local", EventOrigin::local())
        .expect("a person should be able to approve the pending execution");
}
