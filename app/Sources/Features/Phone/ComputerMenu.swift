#if os(iOS)
    import Client
    import SwiftUI
    import UI

    /// The Macs to switch to, and pairing one more: under the open one's name in Settings, under an icon on Chats.
    struct ComputerMenu<Label: View>: View {
        let model: PhoneViewModel
        let computers: ComputersViewModel
        @ViewBuilder let label: () -> Label

        var body: some View {
            MenuButton {
                entries()
            } label: {
                label()
            }
            .accessibilityLabel(PhoneCopy.yourMacs)
            .accessibilityValue(model.computer.name)
        }

        private func entries() -> [MenuEntry] {
            let paired = computers.paired.map { computer in
                let isOpen = computer.key == computers.opened
                return MenuEntry.action(
                    computer.name,
                    detail: PhoneCopy.presence(
                        isConnected: isOpen && model.connection == .connected, lastConnected: computer.lastConnected),
                    isChosen: isOpen
                ) { if !isOpen { model.leave(for: .computer(computer)) } }
            }
            return paired + [
                .divider,
                .action(PhoneCopy.pairAnother, icon: .symbol("qrcode.viewfinder")) { model.leave(for: .pairing) },
            ]
        }
    }

    extension View {
        /// Asks before what is unfinished with the open Mac is lost to another one's turn.
        func asksBeforeLeaving(_ model: PhoneViewModel) -> some View {
            alert(
                PhoneCopy.leaveQuestion(model.computer.name),
                isPresented: Binding(get: { model.leavingFor != nil }, set: { if !$0 { model.leavingFor = nil } }),
                presenting: model.leavingFor
            ) { next in
                Button(PhoneCopy.leaveAnyway, role: .destructive) { model.go(to: next) }
                Button(SharedCopy.cancel, role: .cancel) {}
            } message: { _ in
                Text(PhoneCopy.leaveNote)
            }
        }
    }
#endif
