extension ChatToolsMenu {
    /// Switches a built-in tool, as Rust would answer next.
    mutating func set(_ tool: ChatTool, on: Bool) {
        let path: WritableKeyPath<ChatToolsMenu, BuiltIn> =
            switch tool {
            case .meetingTools: \.meetings
            case .todos: \.todos
            case .settings: \.settings
            case .skills: \.skills
            case .imageGeneration: \.imageGeneration
            case .audioGeneration: \.audioGeneration
            case .resultViews: \.resultViews
            case .artifacts: \.artifacts
            case .webSearch: \.webSearch
            case .appleNotes: \.appleNotes
            case .appleCalendar: \.appleCalendar
            }
        self[keyPath: path].on = on
    }

    /// Switches MCP tools by key.
    mutating func set(keys: [String], on: Bool) {
        for server in servers.indices {
            for tool in servers[server].tools.indices where keys.contains(servers[server].tools[tool].key) {
                servers[server].tools[tool].on = on
            }
        }
    }
}
