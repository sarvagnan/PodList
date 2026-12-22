import Foundation
import PodListData
import PodListDomain

private let pageSize = 500
private let episodesPerFeed = 350
private let notesWords = """
    field episode starts question back people workshop telescope river junction evening late conversation
    methods changed time measurements years public station records details publisher visit ends reading
    list weather story tracks sound buildings coastline villages across hills new winter ships learns
    listen history music migration engines book cities market survey current signals project radio
    archive photograph pages guest speakers reading maps forest desert morning named bells wheels site
    gardens wooden natural temperature weekly trains source engineers measured carefully café newspaper
    quoted perspective journalists train unknown updated spacing growth produces routes editorial archive
    earlier speakers neighbourhood supplies tools astronomy volunteers coast closed transit collection
    """.split(separator: " ").map(String.init)

private enum Variant: String {
    case inlineCheckpoint = "inline-checkpoint", checkpointAfterIngest = "checkpoint-after-ingest"
    case normal, indexNotes = "index-notes", indexNotes128 = "index-notes-128"
    case noAscendingPublished = "no-ascending-published", noDuration = "no-duration"
}

private struct PageTiming: Encodable {
    let firstEpisode: Int
    let episodeCount: Int
    let seconds: Double
    let sqlSeconds: [String: Double]
}

private struct IndexReport: Encodable {
    let indexedEpisodes: Int
    let seconds: Double
    let p95BatchSeconds: Double
    let maxBatchSeconds: Double
    let fileBytes: Int
    let liveBytes: Int64
    let searchBytes: Int64?
}

private struct Report: Encodable {
    let variant: String
    let episodes: Int
    let averageNotesBytes: Double
    let backgroundIndex: IndexReport?
    let upsertSeconds: Double
    let writerCacheSpills: Int
    let pages: [PageTiming]
    let sqlSeconds: [String: Double]
    let listMedianSeconds: [String: Double]
    let fullLibraryReadSeconds: Double
    let fileBytes: Int
    let liveBytes: Int64
    let searchBytes: Int64?
}

private func seconds(_ duration: Duration) -> Double {
    let parts = duration.components
    return Double(parts.seconds) + Double(parts.attoseconds) / 1e18
}

private func subscription(_ index: Int) -> Subscription {
    Subscription(id: "synthetic-feed-\(index)", feedUrl: "https://example.test/feed/\(index)",
                 title: "Synthetic podcast \(index)", author: nil, description: nil, artwork: nil, subscribedAt: 0,
                 unsubscribedAt: nil, playedThreshold: nil, playbackSettings: .init())
}

private func episode(_ index: Int, subscription: String) -> Episode {
    var random = UInt64(index) &+ 39
    var notes = "Field notes for episode \(index). "
    notes.reserveCapacity(2_340)
    while notes.utf8.count < 2_300 {
        random = random &* 2_862_933_555_777_941_757 &+ 3_037_000_493
        notes += notesWords[Int((random >> 32) % UInt64(notesWords.count))]
        notes += random % 11 == 0 ? ". " : " "
    }
    return Episode(id: "synthetic-episode-\(index)", subscriptionId: subscription, guid: "guid-\(index)",
                   title: "Railway notes — Episode \(index)", description: notes, published: Int64(index % 76_000),
                   duration: Double(180 + index % 4_800), audioUrl: "https://example.test/audio/\(index)",
                   artwork: nil, chapters: [], audioUpdatedAt: nil)
}

private func prepare(_ variant: Variant, db: LocalDatabase) async throws {
    let removed: [String] = switch variant {
    case .normal, .indexNotes, .indexNotes128, .inlineCheckpoint, .checkpointAfterIngest: []
    case .noAscendingPublished: ["episode_published_asc", "episode_subscription_published_asc"]
    case .noDuration: ["episode_duration_asc", "episode_duration_desc"]
    }
    if variant == .inlineCheckpoint { try await db.setAutomaticCheckpointPages(1000) }
    if variant == .checkpointAfterIngest { try await db.setAutomaticCheckpointPages(0) }
    for name in removed { try await db.execute("DROP INDEX IF EXISTS \(name)") }
}

private func measureLists(db: LocalDatabase) async throws -> [String: Double] {
    var timings: [String: Double] = [:]
    for sort in ViewSort.allCases {
        for scope in ["library", "subscription"] {
            let filter: ViewFilter = scope == "library" ? .init() : .init(podcasts: .init(mode: .include, subscriptionIds: ["synthetic-feed-0"]))
            let view = View(id: "bench-list", name: "Bench list", filter: filter, sort: sort, limit: 200)
            _ = try await db.evaluate(view, now: 0)
            var elapsed: [Double] = []
            for _ in 0..<7 {
                let start = ContinuousClock.now
                _ = try await db.evaluate(view, now: 0)
                elapsed.append(seconds(start.duration(to: .now)))
            }
            timings["\(scope).\(sort.rawValue)"] = elapsed.sorted()[elapsed.count / 2]
        }
    }
    return timings
}

private func label(_ sql: String) -> String {
    if sql.hasPrefix("INSERT INTO episode_notes") { return "Episode notes upsert" }
    if sql.hasPrefix("INSERT INTO episode ") { return "Episode upsert" }
    if sql.hasPrefix("INSERT INTO subscription ") { return "Subscription upsert" }
    if sql.hasPrefix("SELECT id, audio_url") { return "Chapter-cache lookup" }
    if sql.hasPrefix("PRAGMA optimize") { return "PRAGMA optimize" }
    if sql == "BEGIN IMMEDIATE" || sql == "COMMIT" { return sql }
    return "Other SQL"
}

private func run(count: Int, variant: Variant) async throws -> Report {
    let directory = FileManager.default.temporaryDirectory.appendingPathComponent("podlist-upsert-\(UUID())")
    try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: false)
    defer { try? FileManager.default.removeItem(at: directory) }
    let file = directory.appendingPathComponent("library.sqlite")
    let db = try LocalDatabase(path: file.path)
    try await prepare(variant, db: db)
    try await db.ensureState()
    var timings: [String: Double] = [:]
    let cacheSpillsBefore = await db.writerCacheSpills()
    var pages: [PageTiming] = []
    var notesBytes = 0
    for start in stride(from: 0, to: count, by: pageSize) {
        let end = min(start + pageSize, count)
        let subscriptions = (start / episodesPerFeed ... (end - 1) / episodesPerFeed).map(subscription)
        let episodes = (start..<end).map { episode($0, subscription: "synthetic-feed-\($0 / episodesPerFeed)") }
        notesBytes += episodes.reduce(0) { $0 + $1.description.utf8.count }
        await db.startStatementTiming()
        let began = ContinuousClock.now
        try await db.upsertLibrary(subscriptions: subscriptions, episodes: episodes, cursor: Int64(end), catalogueComplete: end == count)
        let elapsed = seconds(began.duration(to: .now))
        let statements = await db.finishStatementTiming()
        let pageSQL = statements.reduce(into: [String: Double]()) { $0[label($1.key), default: 0] += seconds($1.value) }
        for (statement, timing) in pageSQL { timings[statement, default: 0] += timing }
        pages.append(PageTiming(firstEpisode: start, episodeCount: episodes.count, seconds: elapsed, sqlSeconds: pageSQL))
    }
    let cacheSpills = await db.writerCacheSpills() - cacheSpillsBefore
    let countRead = try await db.query("SELECT count(*) AS n FROM episode").first?["n"]?.int
    guard countRead == Int64(count) else { throw DatabaseFailure(description: "Unexpected Episode count: \(countRead ?? -1)") }
    let listTimings = try await measureLists(db: db)
    let size = try await sizes(db: db, file: file)
    let readStart = ContinuousClock.now
    let readCount = try await db.episodeStore.count(.search(""), generation: 0).value
    let readTime = seconds(readStart.duration(to: .now))
    guard readCount == count else { throw DatabaseFailure(description: "Snapshot missed Episodes") }
    let backgroundIndex: IndexReport?
    if variant == .indexNotes || variant == .indexNotes128 {
        var batches: [Double] = [], indexed = 0
        let began = ContinuousClock.now
        while true {
            let start = ContinuousClock.now
            let delta = try await db.indexPendingEpisodes(limit: variant == .indexNotes128 ? 128 : 32)
            if delta == 0 { break }
            indexed += delta
            batches.append(seconds(start.duration(to: .now)))
        }
        let total = seconds(began.duration(to: .now))
        let final = try await sizes(db: db, file: file)
        let sorted = batches.sorted()
        backgroundIndex = IndexReport(indexedEpisodes: indexed, seconds: total,
            p95BatchSeconds: sorted.isEmpty ? 0 : sorted[(sorted.count - 1) * 95 / 100], maxBatchSeconds: sorted.last ?? 0,
            fileBytes: final.file, liveBytes: final.live, searchBytes: final.search)
    } else { backgroundIndex = nil }
    return Report(variant: variant.rawValue, episodes: count, averageNotesBytes: Double(notesBytes) / Double(count),
                  backgroundIndex: backgroundIndex, upsertSeconds: pages.reduce(0) { $0 + $1.seconds },
                  writerCacheSpills: cacheSpills, pages: pages, sqlSeconds: timings, listMedianSeconds: listTimings, fullLibraryReadSeconds: readTime,
                  fileBytes: size.file, liveBytes: size.live, searchBytes: size.search)
}

private func sizes(db: LocalDatabase, file: URL) async throws -> (file: Int, live: Int64, search: Int64?) {
    await db.waitForPassiveCheckpoints()
    try await db.truncateCheckpoint()
    let pages = try await db.query("PRAGMA page_count").first?["page_count"]?.int ?? 0
    let free = try await db.query("PRAGMA freelist_count").first?["freelist_count"]?.int ?? 0
    let pageSize = try await db.query("PRAGMA page_size").first?["page_size"]?.int ?? 0
    let search = try? await db.query("SELECT coalesce(sum(pgsize),0) AS bytes FROM dbstat WHERE name GLOB '*_search_*'")
        .first?["bytes"]?.int
    let attributes = try FileManager.default.attributesOfItem(atPath: file.path)
    let bytes = (attributes[.size] as? NSNumber)?.intValue ?? 0
    return (bytes, (pages - free) * pageSize, search)
}

do {
    let arguments = CommandLine.arguments.dropFirst()
    guard let argument = arguments.first, let count = Int(argument), count > 0 else {
        throw DatabaseFailure(description: "Usage: BenchUpsert <episode-count> [normal|index-notes|index-notes-128|no-ascending-published|no-duration|inline-checkpoint|checkpoint-after-ingest ...]")
    }
    let options = arguments.dropFirst()
    let variants = try options.map { option in
        guard let variant = Variant(rawValue: option) else { throw DatabaseFailure(description: "Unknown variant: \(option)") }
        return variant
    }
    var reports: [Report] = []
    for variant in variants.isEmpty ? [.normal] : variants { reports.append(try await run(count: count, variant: variant)) }
    let encoder = JSONEncoder()
    encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
    print(String(decoding: try encoder.encode(reports), as: UTF8.self))
} catch {
    FileHandle.standardError.write(Data("BenchUpsert: \(error)\n".utf8))
    exit(1)
}
