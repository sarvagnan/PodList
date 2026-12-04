import Foundation
import PodListDomain

/// Replays unconfirmed local edits over the newest committed State delivered by the store.
/// A committed intent stays in the overlay until its revision is present in the base.
package struct OptimisticLibraryState {
    private struct PendingEdit {
        let id: UUID
        let changes: [Change]
        let at: Int64
        var revision: Int64?
    }

    private var base: EpisodeQueryResult<State>
    private var deferred: EpisodeQueryResult<State>?
    private var pending: [PendingEdit] = []

    package init(snapshot: EpisodeQueryResult<State>) { base = snapshot }

    package var state: State {
        pending.reduce(base.value) { state, edit in
            edit.changes.reduce(state) { StateRules.apply($0, change: $1, at: edit.at) }
        }
    }

    package mutating func apply(_ changes: [Change], at: Int64) -> UUID {
        let id = UUID()
        pending.append(PendingEdit(id: id, changes: changes, at: at))
        return id
    }

    package mutating func committed(_ id: UUID, revision: Int64) {
        guard let index = pending.firstIndex(where: { $0.id == id }) else { return }
        pending[index].revision = revision
        advance()
    }

    package mutating func failed(_ id: UUID) {
        pending.removeAll { $0.id == id }
        advance()
    }

    package mutating func reconcile(_ snapshot: EpisodeQueryResult<State>) {
        guard snapshot.isCurrent(generation: base.generation, since: deferred?.revision ?? base.revision) else { return }
        deferred = snapshot
        advance()
    }

    private mutating func advance() {
        // Until the receipt arrives, a snapshot might already include a pending
        // edit. Holding the latest snapshot avoids applying that edit twice.
        if let deferred, pending.allSatisfy({ $0.revision != nil }) {
            base = deferred
            self.deferred = nil
        }
        let revision = base.revision
        pending.removeAll { $0.revision.map { $0 <= revision } == true }
    }
}

extension EpisodeStore {
    package func state(generation: UInt64 = 0) async throws -> EpisodeQueryResult<State> {
        try await tagged(generation) { try StateIndex.rowsToState($0.stateRows(includingEntryIndex: false)) }
    }

    /// The receipt refers to the committed transaction, even when no State row changed.
    package func commit(_ changes: [Change], at: Int64) async throws -> Int64 {
        try await database.recordWithRevision(changes, at: at)
    }
}

extension LocalDatabase {
    fileprivate func recordWithRevision(_ changes: [Change], at: Int64) throws -> Int64 {
        try recordAll(changes, at: at)
        return libraryRevision()
    }
}
