//! Starting the backend on an empty folder with no Apple frameworks (as the CLI runs).

use roci_api::{Backend, BackendConfig};

#[tokio::test]
async fn starts_on_an_empty_folder_and_reports_the_apple_features_absent() {
    let dir = tempfile::tempdir().unwrap();
    let app_data = dir.path().join("app");
    std::fs::create_dir_all(&app_data).unwrap();
    // A fresh models.dev catalog on disk, so starting fetches nothing.
    let catalog = serde_json::json!({
        "fetchedAt": roci_core::now_ms(),
        "data": { "test": { "id": "test", "name": "Test", "models": {} } },
    });
    std::fs::write(app_data.join("models-dev.json"), catalog.to_string()).unwrap();
    let paths = roci_core::Paths {
        database: app_data.join("test.db"),
        resources: dir.path().join("resources"),
        logs: dir.path().join("logs"),
        downloads: dir.path().join("downloads"),
        llama_server: None,
        app_data,
    };
    let backend = Backend::start(BackendConfig {
        paths,
        keychain: roci_core::KeychainItem {
            service: "api-tests".into(),
            account: "api-tests".into(),
        },
        app_name: "TestApp".into(),
        hex_data_dir: dir.path().join("hex"),
        apple_on_device: None,
        apple_speech: None,
        duplex_audio: None,
        document_reader: None,
        calendar: None,
        notes: None,
        notifier: None,
        home_dir: dir.path().join("home"),
        mcp_command: None,
        app_version: "0.0.0".into(),
    })
    .await
    .unwrap();

    let capabilities = backend.capabilities();
    assert!(!capabilities.apple_on_device_model);
    assert!(!capabilities.apple_speech);
    assert!(!capabilities.document_reader);
    assert!(!capabilities.calendar);
    assert!(!capabilities.notifications);
    assert!(!capabilities.call_detection);
    assert!(!capabilities.llama_server);
    assert!(dir.path().join("app/test.db").exists());
    backend.shutdown().await;
}
