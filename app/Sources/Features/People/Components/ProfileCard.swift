import Client
import SwiftUI
import UI

/// A person, organization or project's card; Edit turns the same rows into fields, in place.
struct ProfileCard: View {
    /// Nil before the user has a card of their own.
    let detail: EntityDetail?
    let isSelf: Bool
    @Bindable var editor: ProfileEditor

    private var entityType: String { detail?.entity.entityType ?? PeopleShow.person.rawValue }
    private var isPerson: Bool { entityType == PeopleShow.person.rawValue }

    var body: some View {
        VStack(alignment: .leading, spacing: Spacing.small) {
            if let draft = Binding($editor.draft) {
                ContentCard { fields(draft) }
                if let failure = editor.failure { FailureNote(failure) }
            } else if let detail {
                ContentCard { facts(detail) }
            }
        }
        .confirmationDialog(
            PeopleCopy.sameQuestion(editor.known), isPresented: isAsking, titleVisibility: .visible
        ) {
            Button(PeopleCopy.combine, role: .destructive) { Task { await editor.save(combine: true) } }
        } message: {
            Text(PeopleCopy.sameMessage)
        }
    }

    private var isAsking: Binding<Bool> {
        Binding(get: { !editor.known.isEmpty }, set: { if !$0 { editor.known = [] } })
    }

    /// What is known, those left blank left out.
    @ViewBuilder private func facts(_ detail: EntityDetail) -> some View {
        let profile = detail.profile
        if EntityProfile(name: profile.name) == profile {
            Button(PeopleCopy.addDetails) { editor.begin(detail, isSelf: isSelf) }.buttonStyle(.textLink)
        }
        if !profile.otherNames.isEmpty { CardFact(PeopleCopy.alsoCalled, PeopleCopy.list(profile.otherNames)) }
        if !profile.emails.isEmpty { CardFact(PeopleCopy.email, PeopleCopy.list(profile.emails)) }
        if let organization = profile.organization { CardFact(organizationLabel, organization) }
        if let role = profile.role { CardFact(PeopleCopy.role, role) }
        if let about = profile.about { CardFact(PeopleCopy.about, about) }
    }

    @ViewBuilder private func fields(_ profile: Binding<EntityProfile>) -> some View {
        CardFact(PeopleCopy.name) { TextField(PeopleCopy.name, text: profile.name) }
        CardFact(PeopleCopy.alsoCalled) { TokenListField(PeopleCopy.otherNames, tokens: profile.otherNames) }
        if isPerson { CardFact(PeopleCopy.email) { TokenListField(PeopleCopy.emails, tokens: profile.emails) } }
        if entityType != PeopleShow.organization.rawValue {
            CardFact(organizationLabel) { TextField(PeopleCopy.organization, text: profile.organization.orEmpty) }
        }
        if isPerson {
            CardFact(PeopleCopy.role) { TextField(PeopleCopy.rolePrompt, text: profile.role.orEmpty) }
        }
        CardFact(PeopleCopy.about) {
            TextField(PeopleCopy.aboutPrompt, text: profile.about.orEmpty, axis: .vertical).lineLimit(2...)
        }
    }

    private var organizationLabel: String { isPerson ? PeopleCopy.worksAt : PeopleCopy.organization }
}

extension Binding where Value == String? {
    /// Its text to type in; cleared, there is none.
    fileprivate var orEmpty: Binding<String> {
        Binding<String>(get: { wrappedValue ?? "" }, set: { wrappedValue = $0.isEmpty ? nil : $0 })
    }
}

#Preview("Profile card", traits: .fixedLayout(width: Layout.previewPaneWidth, height: Layout.previewPaneHeight)) {
    let client = MockClient.demo()
    let model = EntityViewModel(client: client, id: "entity-sam")
    ProfileCard(detail: model.detail, isSelf: false, editor: model.editor)
        .task { await model.follow() }
        .padding(Layout.sectionGap)
        .background(Palette.page)
}
