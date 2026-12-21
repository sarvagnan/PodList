use serde_json::Value;

// Titles and other feed data can include control characters.
pub fn clean(text: &str) -> String {
    text.replace(char::is_control, " ")
}

fn field(item: &Value, key: &str) -> String {
    clean(item[key].as_str().unwrap_or("—"))
}

pub fn summary(value: &Value) -> String {
    for key in ["playlists", "views", "episodes"] {
        if let Some(items) = value[key].as_array() {
            let mut lines: Vec<_> = items
                .iter()
                .map(|row| {
                    let id = field(row, "id");
                    if key == "episodes" {
                        let star = if row["starred"] == true { " ★" } else { "" };
                        let played = if row["played"] == true {
                            " (played)"
                        } else {
                            ""
                        };
                        format!(
                            "{id}  {} — {}{star}{played}",
                            field(row, "title"),
                            field(row, "podcast")
                        )
                    } else {
                        let active = if row["active"] == true {
                            " (active)"
                        } else {
                            ""
                        };
                        format!("{id}  {}  [{}]{active}", field(row, "name"), row["count"])
                    }
                })
                .collect();
            if lines.is_empty() {
                return format!("No {key} on this page.");
            }
            if value["has_more"] == true {
                let next = value["offset"]
                    .as_u64()
                    .unwrap_or_default()
                    .saturating_add(items.len() as u64);
                lines.push(format!(
                    "More {key} available. Continue with --offset {next}"
                ));
            }
            return lines.join("\n");
        }
    }
    if let Some(playing) = value["playing"].as_bool() {
        let playlist = &value["active_playlist"];
        let active = format!(
            "Playlist {} ({})",
            field(playlist, "name"),
            field(playlist, "id")
        );
        if value["episode_id"].is_null() {
            return format!("No current Episode.\n{active}");
        }
        let state = if playing { "Playing" } else { "Paused" };
        let position = value["position"].as_f64().unwrap_or_default() as u64;
        let speed = value["speed"]
            .as_f64()
            .map(|speed| format!("  ·  {speed}×"))
            .unwrap_or_default();
        return format!(
            "{state} at {}:{:02}  {} — {}\nEpisode {}  ·  {active}{speed}",
            position / 60,
            position % 60,
            field(value, "title"),
            field(value, "podcast"),
            field(value, "episode_id")
        );
    }
    if let Some(reversed) = value["reversed"].as_str() {
        let verb = if reversed == "redo" { "Redid" } else { "Undid" };
        return format!("{verb} {}", field(value, "title"));
    }
    if let Some(ids) = value["episode_ids"].as_array() {
        let noun = if ids.len() == 1 {
            "Episode"
        } else {
            "Episodes"
        };
        let mut line = format!("Updated {} {noun}", ids.len());
        if let Some(playlist) = value["playlist_id"].as_str() {
            line.push_str(&format!(" in Playlist {}", clean(playlist)));
        }
        if let Some(title) = value["undo"].as_str().filter(|title| !title.is_empty()) {
            line.push_str(&format!("  ·  {}", clean(title)));
        }
        return line;
    }
    value.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn shows_position_and_active_playlist_even_when_paused() {
        let mut state = json!({
            "playing":false,"episode_id":"e","title":"Dust","podcast":"Science","position":121.7,
            "active_playlist":{"id":"p","name":"Default"}
        });
        assert_eq!(
            summary(&state),
            "Paused at 2:01  Dust — Science\nEpisode e  ·  Playlist Default (p)"
        );
        state["speed"] = json!(1.5);
        assert!(summary(&state).ends_with("Playlist Default (p)  ·  1.5×"));
        state["episode_id"] = Value::Null;
        assert_eq!(summary(&state), "No current Episode.\nPlaylist Default (p)");
        assert_eq!(
            summary(&json!({"reversed":"undo","title":"Star"})),
            "Undid Star"
        );
    }
}
