#if os(macOS)
    import Bindings
    import Client

    extension BackendSetup {
        var bindings: BackendConfig {
            BackendConfig(
                appData: appData, database: database, resources: resources, logs: logs, downloads: downloads,
                llamaServer: llamaServer, keychainService: keychainService, keychainAccount: keychainAccount,
                appName: appName, appVersion: appVersion, homeDir: homeDir, hexDataDir: hexDataDir,
                mcpCommand: mcpCommand)
        }
    }
#endif
