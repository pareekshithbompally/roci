#if os(iOS)
    import Bindings
    import Client
    import Foundation

    /// The calls the computer answers (`with_calls!` in crates/wire).
    extension RemoteClient {
        @concurrent public func listItems(before: ItemCursor?, limit: Int, filter: ItemFilter) async throws
            -> [SessionItem]
        {
            try await ClientError.mapping {
                try await remote.listItems(before: before?.bindings, limit: UInt32(limit), filter: filter.bindings)
                    .compactMap(SessionItem.init)
            }
        }

        @concurrent public func getItems(kind: ItemKind, ids: [String]) async throws -> [SessionItem] {
            try await ClientError.mapping {
                try await remote.getItems(kind: kind.bindings, ids: ids).compactMap(SessionItem.init)
            }
        }

        @concurrent public func countItems() async throws -> ItemCounts {
            try await ClientError.mapping { ItemCounts(try await remote.countItems()) }
        }

        @concurrent public func getChat(id: String) async throws -> Chat {
            try await ClientError.mapping { Chat(try await remote.getChat(id: id)) }
        }

        @concurrent public func getChatMessages(id: String, beforeSeq: Int64?, limit: Int) async throws
            -> ChatMessagePage
        {
            try await ClientError.mapping {
                ChatMessagePage(
                    try await remote.getChatMessages(id: id, beforeSeq: beforeSeq, limit: UInt32(clamping: limit)))
            }
        }

        @concurrent public func renameChat(id: String, title: String) async throws {
            try await ClientError.mapping { try await remote.renameChat(id: id, title: title) }
        }

        @concurrent public func deleteChat(id: String) async throws {
            try await ClientError.mapping { try await remote.deleteChat(id: id) }
        }

        @concurrent public func setChatModel(id: String, model: String) async throws {
            try await ClientError.mapping { try await remote.setChatModel(id: id, model: model) }
        }

        @concurrent public func getChatUsage(chatId: String) async throws -> ChatUsage? {
            try await ClientError.mapping { try await remote.getChatUsage(chatId: chatId).map(ChatUsage.init) }
        }

        @concurrent public func findPassage(chatId: String, key: String) async throws -> ReplySource? {
            try await ClientError.mapping {
                try await remote.findPassage(chatId: chatId, key: key).map(ReplySource.init)
            }
        }

        @concurrent public func findReferences(words: String, group: ReferenceGroup?, chatId: String?, skip: Int)
            async throws -> ReferencePage
        {
            try await ClientError.mapping {
                ReferencePage(
                    try await remote.findReferences(
                        words: words, group: group?.bindings, chatId: chatId, skip: UInt32(clamping: skip)))
            }
        }

        @concurrent public func getChatTools(chatId: String?) async throws -> ChatToolsMenu {
            try await ClientError.mapping { ChatToolsMenu(try await remote.getChatTools(chatId: chatId)) }
        }

        @concurrent public func getAttachOptions(chatId: String?) async throws -> AttachOptions {
            try await ClientError.mapping { AttachOptions(try await remote.getAttachOptions(chatId: chatId)) }
        }

        @concurrent public func listModelChoices(_ job: ModelJob) async throws -> ModelChoices {
            try await ClientError.mapping { ModelChoices(try await remote.listModelChoices(job: job.bindings)) }
        }

        @concurrent public func getDefaultModels() async throws -> DefaultModels {
            try await ClientError.mapping { DefaultModels(try await remote.getDefaultModels()) }
        }

        @concurrent public func updateDefaultModels(_ change: DefaultModelsChange) async throws {
            try await ClientError.mapping { try await remote.updateDefaultModels(change: change.bindings) }
        }

        /// What was saved of it while the computer can't be reached.
        @concurrent public func getPersonalization() async throws -> Personalization {
            try await ClientError.mapping { Personalization(try await remote.getPersonalization()) }
        }

        @concurrent public func updatePersonalization(_ change: PersonalizationChange) async throws
            -> PersonalizationProblem?
        {
            try await ClientError.mapping {
                try await remote.updatePersonalization(change: change.bindings).map(PersonalizationProblem.init)
            }
        }

        @concurrent public func answerProposal(
            messageId: String, callId: String, approved: Bool, edits: ProposalEdits
        ) async throws -> Proposal {
            try await ClientError.mapping {
                Proposal(
                    try await remote.answerProposal(
                        messageId: messageId, callId: callId, approved: approved, edits: edits.bindings))
            }
        }

        @concurrent public func undoProposal(messageId: String, callId: String) async throws -> Proposal {
            try await ClientError.mapping {
                Proposal(try await remote.undoProposal(messageId: messageId, callId: callId))
            }
        }

        @concurrent public func answerMcpApproval(callId: String, decision: McpDecision) async throws {
            try await ClientError.mapping {
                try await remote.answerMcpApproval(callId: callId, decision: decision.bindings)
            }
        }

        @concurrent public func findKeptFile(source: URL) async throws -> String? {
            try await ClientError.mapping { try await remote.findKeptFile(source: source.path) }
        }

        @concurrent public func getKnowledgeFile(path: String) async throws -> KnowledgeFile? {
            try await ClientError.mapping { try await remote.getKnowledgeFile(path: path).map(KnowledgeFile.init) }
        }

        @concurrent public func getArtifact(id: String) async throws -> ArtifactDetail {
            try await ClientError.mapping { ArtifactDetail(try await remote.getArtifact(id: id)) }
        }

        @concurrent public func findArtifact(path: String) async throws -> Artifact? {
            try await ClientError.mapping { try await remote.findArtifact(path: path).map(Artifact.init) }
        }

        @concurrent public func listChatArtifacts(chatId: String) async throws -> [Artifact] {
            try await ClientError.mapping { try await remote.listChatArtifacts(chatId: chatId).map(Artifact.init) }
        }

        @concurrent public func listGallery(kind: GalleryKind, tag: String?, before: ItemCursor?, limit: Int)
            async throws -> [GalleryItem]
        {
            try await ClientError.mapping {
                try await remote.listGallery(
                    kind: kind.bindings, tag: tag, before: before?.bindings, limit: UInt32(clamping: limit)
                ).map(GalleryItem.init)
            }
        }

        @concurrent public func countGallery(kind: GalleryKind, tag: String?) async throws -> Int {
            try await ClientError.mapping { Int(try await remote.countGallery(kind: kind.bindings, tag: tag)) }
        }

        @concurrent public func getGalleryItem(path: String) async throws -> GalleryItem? {
            try await ClientError.mapping { try await remote.getGalleryItem(path: path).map(GalleryItem.init) }
        }

        @concurrent public func listArtifactTags() async throws -> [String] {
            try await ClientError.mapping { try await remote.listArtifactTags() }
        }

        @concurrent public func deleteAsset(id: String) async throws {
            try await ClientError.mapping { try await remote.deleteAsset(id: id) }
        }

        @concurrent public func listDictations(cursor: String?, limit: Int) async throws -> DictationPage {
            try await ClientError.mapping {
                DictationPage(try await remote.listDictations(cursor: cursor, limit: UInt32(clamping: limit)))
            }
        }

        @concurrent public func deleteDictation(id: String) async throws {
            try await ClientError.mapping { try await remote.deleteDictation(id: id) }
        }

        @concurrent public func search(query: String, kinds: [SearchKind], cursor: String?, limit: Int) async throws
            -> SearchPage
        {
            try await ClientError.mapping {
                SearchPage(
                    try await remote.search(
                        query: query, kinds: kinds.map(\.bindings), cursor: cursor, limit: UInt32(clamping: limit)))
            }
        }
    }
#endif
