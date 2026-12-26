#if os(iOS)
    import SwiftUI
    import UI

    extension View {
        /// One line over a screen while the Mac can't be used; what was read stays readable under it.
        func connectionNotice(_ model: PhoneViewModel, isHidden: Bool = false) -> some View {
            modifier(ConnectionNotice(model: model, isHidden: isHidden))
        }
    }

    /// Once the Mac is back, the notice's mark regains its copper, and the notice leaves.
    private struct ConnectionNotice: ViewModifier {
        let model: PhoneViewModel
        /// The screen says it by itself.
        let isHidden: Bool
        @State private var isShown: Bool

        /// There from the start on a screen opened while the Mac is away.
        init(model: PhoneViewModel, isHidden: Bool) {
            self.model = model
            self.isHidden = isHidden
            _isShown = State(initialValue: model.problem != nil && !isHidden)
        }

        private var isNeeded: Bool { model.problem != nil && !isHidden }

        func body(content: Content) -> some View {
            content
                .safeAreaInset(edge: .top, spacing: .zero) {
                    if isShown {
                        notice
                            .padding(.horizontal, Spacing.medium)
                            .padding(.vertical, Spacing.xSmall)
                            .transition(.move(edge: .top).combined(with: .opacity))
                    }
                }
                .motion(Motion.standard, value: isShown)
                .task(id: isNeeded) {
                    guard isShown, !isNeeded, !isHidden else { return isShown = isNeeded }
                    try? await Task.sleep(for: Motion.confirmation)
                    if !Task.isCancelled { isShown = false }
                }
        }

        private var notice: some View {
            Notice(
                title, glyph: .connection(isConnected: model.problem == nil),
                action: remedy.map { remedy in PageAction(remedy.title) { model.apply(remedy) } },
                actionRole: .secondary)
        }

        private var title: String {
            guard let problem = model.problem else { return PhoneCopy.connected }
            if model.isTryingAgain { return PhoneCopy.connecting }
            return problem.title(appName: model.appName, computer: model.computer.name)
        }

        private var remedy: ConnectionProblem.Remedy? { model.isTryingAgain ? nil : model.problem?.remedy }
    }
#endif
