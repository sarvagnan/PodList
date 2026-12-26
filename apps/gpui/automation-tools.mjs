const text = { type: "string", minLength: 1 }
const ids = { type: "array", items: text, minItems: 1, maxItems: 200 }
const page = {
  offset: { type: "integer", minimum: 0, maximum: 1000000 },
  limit: { type: "integer", minimum: 1, maximum: 200 }
}
const tool = (name, properties = {}, required = []) => ({
  name,
  inputSchema: { type: "object", properties, required, additionalProperties: false }
})

// The tools `podlist-mcp` must offer. Keep this list identical to
// PodListUI.AutomationActions.tools on the Mac.
export const tools = [
  tool("play"),
  tool("pause"),
  tool("toggle"),
  tool("skip_back"),
  tool("skip_forward"),
  tool("now_playing"),
  tool("play_episode", { episode_id: text, playlist_id: text }, ["episode_id"]),
  tool("play_in_playlist", { episode_id: text, playlist_id: text }, ["episode_id", "playlist_id"]),
  tool(
    "add_episodes",
    { episode_ids: ids, playlist_id: text, placement: { type: "string", enum: ["next", "last"] } },
    ["episode_ids"]
  ),
  tool("add_current", { playlist_id: text }),
  tool("list_views", page),
  tool("list_playlists", page),
  tool("list_episodes", { ...page, view_id: text, playlist_id: text }),
  tool("search_episodes", { ...page, text }, ["text"]),
  tool("set_starred", { episode_ids: ids, starred: { type: "boolean" } }, [
    "episode_ids",
    "starred"
  ]),
  tool("set_played", { episode_ids: ids, played: { type: "boolean" } }, ["episode_ids", "played"])
].sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0))
