use super::*;

pub(super) static DEFAULT_SQL_DIALECT: DefaultSqlDialect = DefaultSqlDialect;
pub(super) static SQL_LANGUAGE_SERVICE: SqlLanguageService = SqlLanguageService;

pub(super) static FAKE_POSTGRES_METADATA: LazyLock<DriverMetadata> =
    LazyLock::new(|| DriverMetadata {
        id: "fake-postgres".into(),
        display_name: "Fake PostgreSQL".into(),
        description: "Deterministic fake driver for tests".into(),
        category: DatabaseCategory::Relational,
        transfer_family: TransferFamily::Sql,
        deployment_class: None,
        query_language: QueryLanguage::Sql,
        capabilities: DriverCapabilities::RELATIONAL_BASE
            .union(DriverCapabilities::NATIVE_CONSOLE)
            .union(DriverCapabilities::REQUEST_ROW_LIMIT),
        default_port: Some(5432),
        uri_scheme: "postgresql".into(),
        icon: Icon::Postgres,
        syntax: Some(SyntaxInfo {
            identifier_quote: '"',
            string_quote: '\'',
            placeholder_style: dbflux_core::PlaceholderStyle::DollarNumber,
            supports_schemas: true,
            default_schema: Some("public".to_string()),
            case_sensitive_identifiers: true,
            misreads_unknown_quoted_identifiers: false,
        }),
        query: Some(QueryCapabilities::default()),
        mutation: Some(MutationCapabilities {
            supports_upsert: true,
            supports_returning: true,
            ..Default::default()
        }),
        ddl: Some(DdlCapabilities::default()),
        transactions: Some(TransactionCapabilities::default()),
        limits: Some(DriverLimits {
            max_parameters: 32767,
            max_identifier_length: 63,
            max_columns: 250,
            max_indexes_per_table: 32,
            ..Default::default()
        }),
        ssl_modes: None,
        ssl_cert_fields: None,
        classification_override: None,
        default_chunk_size: None,
        supports_lock_timeout: false,
        editor_profile: None,
    });

pub(super) static FAKE_SQLITE_METADATA: LazyLock<DriverMetadata> =
    LazyLock::new(|| DriverMetadata {
        id: "fake-sqlite".into(),
        display_name: "Fake SQLite".into(),
        description: "Deterministic fake driver for tests".into(),
        category: DatabaseCategory::Relational,
        transfer_family: TransferFamily::Sql,
        deployment_class: None,
        query_language: QueryLanguage::Sql,
        capabilities: DriverCapabilities::RELATIONAL_BASE,
        default_port: None,
        uri_scheme: "sqlite".into(),
        icon: Icon::Sqlite,
        syntax: Some(SyntaxInfo {
            identifier_quote: '"',
            string_quote: '\'',
            placeholder_style: dbflux_core::PlaceholderStyle::QuestionMark,
            supports_schemas: false,
            default_schema: None,
            case_sensitive_identifiers: true,
            misreads_unknown_quoted_identifiers: false,
        }),
        query: Some(QueryCapabilities::default()),
        mutation: Some(MutationCapabilities {
            supports_upsert: true,
            supports_returning: true,
            ..Default::default()
        }),
        ddl: Some(DdlCapabilities {
            supports_alter_table: false,
            supports_add_column: true,
            supports_rename_column: true,
            supports_drop_column: false,
            supports_alter_column: false,
            supports_add_constraint: false,
            supports_drop_constraint: false,
            transactional_ddl: false,
            ..Default::default()
        }),
        transactions: Some(TransactionCapabilities {
            supported_isolation_levels: vec![dbflux_core::IsolationLevel::ReadCommitted],
            default_isolation_level: Some(dbflux_core::IsolationLevel::ReadCommitted),
            supports_nested_transactions: false,
            supports_deferrable: true,
            ..Default::default()
        }),
        limits: Some(DriverLimits {
            max_query_length: 1_000_000_000,
            max_parameters: 32766,
            max_identifier_length: 100_000,
            max_columns: 32766,
            max_indexes_per_table: 64,
            ..Default::default()
        }),
        ssl_modes: None,
        ssl_cert_fields: None,
        classification_override: None,
        default_chunk_size: None,
        supports_lock_timeout: false,
        editor_profile: None,
    });
