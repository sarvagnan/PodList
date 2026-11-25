import ProtocolTestSupport
import Testing
import PodListDomain

private func downloadEpisode(_ id: String, published: Int64 = 100, entry: Bool = false, played: Bool = false, starred: Bool = false) -> DownloadEpisode {
    .init(id: id, subscriptionId: "s", published: published, entry: entry, played: played, starred: starred)
}
@Test(arguments: try Fixtures.document("downloads.json")["cases"].array)
func sharedDownloadPlan(_ vector: JSON) throws {
    let fixture = try Fixtures.document("downloads.json")
    let entries = DownloadPlanner.activeEntries(try fixture["state"].decode())
    let episodes = fixture["episodes"].array.map { row in
        DownloadEpisode(id: row["id"].string, subscriptionId: row["subscriptionId"].string, published: row["published"].int,
                        entry: entries.contains(row["id"].string), played: row["played"].bool, starred: row["starred"].bool)
    }
    let plan = try DownloadPlanner.plan(deviceId: fixture["deviceId"].string, rules: [vector["rule"].decode()], episodes: episodes,
        stored: fixture["stored"].array.map { StoredDownload(episodeId: $0["episodeId"].string, manual: $0["manual"].bool) },
        legacySince: [:], now: 200)
    #expect(try plan.fetch == vector["expected"]["fetch"].decode([String].self))
    #expect(try plan.discard == vector["expected"]["discard"].decode([String].self))
}
@Test func downloadPlannerPreservesLegacySinceAndRetiresItAfterModeTransition() {
    let rule = DownloadRule(subscriptionId: "s", deviceId: "mac", mode: .allNew, keepAtMost: nil)
    let plan = DownloadPlanner.plan(deviceId: "mac", rules: [rule], episodes: [downloadEpisode("new", published: 150)], stored: [], legacySince: ["s": 100], now: 200)
    #expect(plan.fetch == ["new"] && plan.legacySince == ["s": 100])
    let off = DownloadPlanner.plan(deviceId: "mac", rules: [], episodes: [], stored: [], legacySince: plan.legacySince, now: 300)
    #expect(off.legacySince.isEmpty)
    let fresh = DownloadPlanner.plan(deviceId: "mac", rules: [rule], episodes: [downloadEpisode("new", published: 150)], stored: [], legacySince: off.legacySince, now: 300)
    #expect(fresh.fetch.isEmpty && fresh.legacySince == ["s": 300])
}
@Test func downloadProgressHandlesUnknownAndLargeLengths() {
    #expect(DownloadProgress(received: 10, total: -1).fraction == nil)
    #expect(DownloadProgress(received: 3_000_000_000, total: 6_000_000_000).fraction == 0.5)
    #expect(DownloadProgress(received: 100, total: 10).fraction == 1)
    #expect(DownloadProgress(received: -1, total: 10).fraction == 0)
}
