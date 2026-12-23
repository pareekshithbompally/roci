import Client
import SwiftUI
import UI

/// A group of tools in a routine's form: one row saying how many are on, its popover turning each, or all, on or off.
struct ToolGrantGroup: View {
    struct Tool: Identifiable {
        let id: String
        let name: String
        var detail: String?
    }

    let name: String
    let tools: [Tool]
    /// A connected app's tools can also ask first, and start that way.
    let canAsk: Bool
    @Binding var grants: [String: ToolGrant]

    var body: some View {
        LabeledContent(name) {
            SettingsPopover(name, value: ToolWords.state(on: granted, of: tools.count)) {
                HStack {
                    Button(String(localized: "All On"), action: grantAll).disabled(granted == tools.count)
                    Button(String(localized: "All Off"), action: denyAll).disabled(granted == 0)
                }
                CappedScroll(maxHeight: Layout.listPopoverMaxHeight) {
                    SettingsSection { ForEach(tools) { row($0) } }
                }
            }
        }
    }

    private var granted: Int { tools.count { grants[$0.id] != nil } }

    private func row(_ tool: Tool) -> some View {
        SettingsRow(tool.name, detail: tool.detail) {
            if canAsk {
                Picker(tool.name, selection: $grants[tool.id]) {
                    Text("Allow").tag(ToolGrant?.some(.allow))
                    Text("Ask me").tag(ToolGrant?.some(.ask))
                    Divider()
                    Text("Off").tag(ToolGrant?.none)
                }
                .settingsMenu()
            } else {
                Toggle(tool.name, isOn: $grants.isGranted(tool.id)).settingsSwitch()
            }
        }
    }

    /// Those already on keep what they may do.
    private func grantAll() {
        for tool in tools where grants[tool.id] == nil { grants[tool.id] = canAsk ? .ask : .allow }
    }

    private func denyAll() {
        for tool in tools { grants[tool.id] = nil }
    }
}

extension Binding<[String: ToolGrant]> {
    /// One of Roci's own tools as a switch.
    func isGranted(_ key: String) -> Binding<Bool> {
        Binding<Bool>(get: { wrappedValue[key] != nil }, set: { wrappedValue[key] = $0 ? .allow : nil })
    }
}

#Preview("Tool groups") {
    @Previewable @State var grants: [String: ToolGrant] = ["roci_todo": .allow, "Linear/create_issue": .allow]
    Form {
        ToolGrantGroup(
            name: "Roci",
            tools: [
                .init(id: "roci_knowledge", name: "Meetings & Chats"),
                .init(id: "roci_todo", name: "To-dos", detail: "Always asks before a change"),
            ], canAsk: false, grants: $grants)
        ToolGrantGroup(
            name: "Linear",
            tools: [
                .init(id: "Linear/create_issue", name: "create_issue", detail: "Writes"),
                .init(id: "Linear/list_issues", name: "list_issues"),
            ], canAsk: true, grants: $grants)
    }
    .formStyle(.grouped)
    .frame(width: Layout.paneWidth)
}
