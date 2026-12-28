-- Read both ends of the episode index with explicit limits. When all
-- episodes belong to one show, SQLite can count the whole index and match plays
-- by episode ID alone. The join still excludes state for missing episodes.
-- If retained plays outnumber the page's episodes, probe by episode instead.
-- With multiple shows, grouping plays costs an extra table lookup and sort,
-- so switch to probes sooner (the measured crossover is about one third).
WITH page AS (
  SELECT id FROM subscription WHERE unsubscribed_at IS NULL
  ORDER BY title COLLATE NOCASE, id LIMIT ? OFFSET ?
), only_show AS MATERIALIZED (
  SELECT id FROM (SELECT subscription_id AS id FROM episode ORDER BY subscription_id LIMIT 1)
  WHERE id = (SELECT subscription_id FROM episode ORDER BY subscription_id DESC LIMIT 1)
), counts AS MATERIALIZED (
  SELECT p.id, CASE WHEN p.id = (SELECT id FROM only_show)
    THEN (SELECT count(*) FROM episode)
    ELSE (SELECT count(*) FROM episode WHERE subscription_id = p.id)
  END AS episodes
  FROM page p
), sparse_played AS MATERIALIZED (
  SELECT e.subscription_id, count(*) AS played
  FROM episode_state st INDEXED BY episode_state_played
  CROSS JOIN episode e ON e.id = st.episode_id
  WHERE st.played_at IS NOT NULL
  GROUP BY e.subscription_id
)
SELECT s.id, s.feed_url AS feedUrl, s.title, s.author, s.description,
  s.artwork_url AS artworkUrl, s.unsubscribed_at IS NULL AS subscribed,
  s.played_threshold AS playedThreshold, s.playback_settings AS playbackSettings,
  c.episodes, c.episodes - CASE
    WHEN c.episodes = 0 THEN 0
    WHEN EXISTS (
      SELECT 1 FROM episode_state INDEXED BY episode_state_played
      WHERE played_at IS NOT NULL LIMIT 1 OFFSET (
        SELECT coalesce(sum(episodes), 0) /
          CASE WHEN EXISTS (SELECT 1 FROM only_show) THEN 1 ELSE 3 END
        FROM counts
      )
    ) THEN (
      SELECT count(*) FROM episode e
      CROSS JOIN episode_state st INDEXED BY episode_state_played ON st.episode_id = e.id
      WHERE e.subscription_id = s.id AND st.played_at IS NOT NULL
    )
    WHEN c.id = (SELECT id FROM only_show) THEN (
      SELECT count(*) FROM episode_state st INDEXED BY episode_state_played
      CROSS JOIN episode e ON e.id = st.episode_id
      WHERE st.played_at IS NOT NULL
    )
    ELSE coalesce((SELECT played FROM sparse_played WHERE subscription_id = s.id), 0)
  END AS unplayed
FROM counts c JOIN subscription s ON s.id = c.id
ORDER BY s.title COLLATE NOCASE, s.id
