use clap::{Args, CommandFactory, Parser, Subcommand, ValueEnum};
use serde_json::{Value, json};

#[derive(Parser)]
#[command(
    name = "podlist",
    bin_name = "podlist",
    version,
    about = "Control the running PodList desktop app",
    after_help = "Enable the command-line tool in Settings > Automation. Use views, playlists and search to find IDs."
)]
pub struct Cli {
    /// Return only the structured result on stdout
    #[arg(long, global = true)]
    pub json: bool,
    /// Start PodList if it is not running, wait until it answers, then run the command once
    #[arg(long, global = true)]
    pub launch: bool,
    #[command(subcommand)]
    pub command: Action,
}

#[derive(Subcommand)]
pub enum Action {
    /// Resume playback or play an Episode now, adding it if needed
    Play {
        #[arg(value_parser = text)]
        episode_id: Option<String>,
        #[arg(long, requires = "episode_id", value_parser = text, value_name = "ID")]
        playlist: Option<String>,
    },
    /// Pause playback
    Pause,
    /// Toggle playback
    Toggle,
    /// Skip back 15 seconds or forward 30 seconds
    Skip { direction: Direction },
    /// Seek to a time such as 90, 1:30 or 1:02:03, or by +30 or -15 seconds
    #[command(allow_negative_numbers = true)]
    Seek {
        #[arg(value_parser = seek_target, allow_hyphen_values = true, value_name = "TIME")]
        target: Seek,
    },
    /// Set the playback speed from 0.5 to 3
    Speed {
        #[arg(value_parser = speed, value_name = "RATE")]
        rate: f64,
    },
    /// Undo the most recent edit in PodList
    Undo,
    /// Redo the most recently undone edit
    Redo,
    /// Show current Episode, position and active Playlist
    NowPlaying,
    /// List Views with Episode counts
    Views(Page),
    /// List Playlists with Entry counts
    Playlists(Page),
    /// Show Episodes in a View or ordered Entries in a Playlist
    Episodes {
        #[command(flatten)]
        source: Source,
        #[command(flatten)]
        page: Page,
    },
    /// Search Episode titles, Podcasts and show notes
    Search {
        #[arg(value_parser = text)]
        query: String,
        #[command(flatten)]
        page: Page,
    },
    /// Manage Playlist Entries
    #[command(subcommand)]
    Playlist(Playlist),
    /// Set star or played status on one or more Episodes
    Episode {
        change: Change,
        #[command(flatten)]
        ids: Ids,
    },
    /// Print a shell completion script
    #[command(
        after_help = "zsh:        podlist completions zsh > ~/.zfunc/_podlist\n\
bash:       podlist completions bash > ~/.local/share/bash-completion/completions/podlist\n\
fish:       podlist completions fish > ~/.config/fish/completions/podlist.fish\n\
PowerShell: podlist completions powershell | Out-String | Invoke-Expression"
    )]
    Completions { shell: Shell },
}

#[derive(Clone, Copy, ValueEnum)]
pub enum Shell {
    Bash,
    Zsh,
    Fish,
    Powershell,
}

impl Shell {
    pub fn script(self) -> String {
        let shell = match self {
            Self::Bash => clap_complete::Shell::Bash,
            Self::Zsh => clap_complete::Shell::Zsh,
            Self::Fish => clap_complete::Shell::Fish,
            Self::Powershell => clap_complete::Shell::PowerShell,
        };
        let mut script = Vec::new();
        clap_complete::generate(shell, &mut Cli::command(), "podlist", &mut script);
        String::from_utf8_lossy(&script).into_owned()
    }
}

/// An absolute Position or a signed offset, in seconds.
#[derive(Clone, Debug, PartialEq)]
pub enum Seek {
    To(f64),
    By(f64),
}

fn seek_target(s: &str) -> Result<Seek, String> {
    const USAGE: &str = "use seconds or [h:]m:ss, optionally signed, such as 90, 1:30, +30 or -15";
    let (sign, rest) = match s.as_bytes().first() {
        Some(b'+') => (Some(1.0), &s[1..]),
        Some(b'-') => (Some(-1.0), &s[1..]),
        _ => (None, s),
    };
    let parts: Vec<&str> = rest.split(':').collect();
    if parts.len() > 3 {
        return Err(USAGE.into());
    }
    let mut seconds = 0.0;
    for (i, part) in parts.iter().enumerate() {
        let last = i == parts.len() - 1;
        let valid = !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_digit() || (last && c == '.'))
            && part.matches('.').count() <= 1;
        let value: f64 = part.parse().ok().filter(|_| valid).ok_or(USAGE)?;
        if i > 0 && value >= 60.0 {
            return Err(USAGE.into());
        }
        seconds = seconds * 60.0 + value;
    }
    if !seconds.is_finite() || seconds > 1_000_000.0 {
        return Err("supply a time up to 1,000,000 seconds".into());
    }
    Ok(match sign {
        Some(sign) => Seek::By(sign * seconds),
        None => Seek::To(seconds),
    })
}

fn speed(s: &str) -> Result<f64, String> {
    let rate = s.trim_end_matches(['x', '×']);
    match rate.parse::<f64>() {
        Ok(rate) if (0.5..=3.0).contains(&rate) => Ok(rate),
        _ => Err("supply a speed from 0.5 to 3, such as 1.5".into()),
    }
}

#[derive(Args)]
pub struct Page {
    /// Skip this many results
    #[arg(long, default_value_t = 0, value_parser = clap::value_parser!(u32).range(0..=1_000_000))]
    offset: u32,
    /// Page size (1 to 200)
    #[arg(long, default_value_t = 100, value_parser = clap::value_parser!(u32).range(1..=200))]
    limit: u32,
}

#[derive(Args)]
#[group(required = true, multiple = false)]
pub struct Source {
    #[arg(long, value_parser = text, value_name = "ID")]
    view: Option<String>,
    #[arg(long, value_parser = text, value_name = "ID")]
    playlist: Option<String>,
}

#[derive(Args)]
pub struct Ids {
    #[arg(value_name = "EPISODE_ID", required = true, num_args = 1..=200, value_parser = text)]
    values: Vec<String>,
}

#[derive(Subcommand)]
pub enum Playlist {
    /// Play an existing Playlist Entry
    Play {
        #[arg(value_parser = text)]
        playlist_id: String,
        #[arg(value_parser = text)]
        episode_id: String,
    },
    /// Add or move Episodes in order (defaults to the active Playlist)
    Add {
        #[command(flatten)]
        ids: Ids,
        #[arg(long, value_parser = text, value_name = "ID")]
        playlist: Option<String>,
        /// Queue next instead of adding to the end
        #[arg(long)]
        next: bool,
    },
    /// Add the current Episode (defaults to the active Playlist)
    AddCurrent {
        #[arg(value_parser = text)]
        playlist_id: Option<String>,
    },
}

#[derive(Clone, ValueEnum)]
pub enum Change {
    Star,
    Unstar,
    Played,
    Unplayed,
}

#[derive(Clone, ValueEnum)]
pub enum Direction {
    Back,
    Forward,
}

fn text(s: &str) -> Result<String, String> {
    if s.trim().is_empty() || s.len() > 8192 {
        return Err("supply nonempty text up to 8192 bytes".into());
    }
    Ok(s.to_owned())
}

impl Page {
    fn args(&self) -> Value {
        json!({"offset": self.offset, "limit": self.limit})
    }
}

fn target(mut args: Value, playlist: Option<String>) -> Value {
    if let Some(id) = playlist {
        args["playlist_id"] = Value::String(id);
    }
    args
}

impl Action {
    /// The tool and arguments to send, or `None` for a command that runs offline.
    pub fn call(self) -> Option<(&'static str, Value)> {
        Some(match self {
            Self::Completions { .. } => return None,
            Self::Seek {
                target: Seek::To(position),
            } => ("seek", json!({ "position": position })),
            Self::Seek {
                target: Seek::By(offset),
            } => ("seek", json!({ "offset": offset })),
            Self::Speed { rate } => ("set_speed", json!({ "speed": rate })),
            Self::Undo => ("undo", json!({})),
            Self::Redo => ("redo", json!({})),
            Self::Play {
                episode_id: None, ..
            } => ("play", json!({})),
            Self::Play {
                episode_id: Some(id),
                playlist,
            } => ("play_episode", target(json!({"episode_id":id}), playlist)),
            Self::Pause => ("pause", json!({})),
            Self::Toggle => ("toggle", json!({})),
            Self::Skip {
                direction: Direction::Back,
            } => ("skip_back", json!({})),
            Self::Skip {
                direction: Direction::Forward,
            } => ("skip_forward", json!({})),
            Self::NowPlaying => ("now_playing", json!({})),
            Self::Views(page) => ("list_views", page.args()),
            Self::Playlists(page) => ("list_playlists", page.args()),
            Self::Episodes { source, page } => {
                let mut args = target(page.args(), source.playlist);
                if let Some(id) = source.view {
                    args["view_id"] = Value::String(id);
                }
                ("list_episodes", args)
            }
            Self::Search { query, page } => {
                let mut args = page.args();
                args["text"] = Value::String(query);
                ("search_episodes", args)
            }
            Self::Playlist(Playlist::Play {
                playlist_id,
                episode_id,
            }) => (
                "play_in_playlist",
                json!({"playlist_id":playlist_id,"episode_id":episode_id}),
            ),
            Self::Playlist(Playlist::Add {
                ids,
                playlist,
                next,
            }) => {
                let placement = if next { "next" } else { "last" };
                (
                    "add_episodes",
                    target(
                        json!({"episode_ids":ids.values,"placement":placement}),
                        playlist,
                    ),
                )
            }
            Self::Playlist(Playlist::AddCurrent { playlist_id }) => {
                ("add_current", target(json!({}), playlist_id))
            }
            Self::Episode { change, ids } => match change {
                Change::Star | Change::Unstar => (
                    "set_starred",
                    json!({"episode_ids":ids.values,"starred":matches!(change,Change::Star)}),
                ),
                Change::Played | Change::Unplayed => (
                    "set_played",
                    json!({"episode_ids":ids.values,"played":matches!(change,Change::Played)}),
                ),
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_every_supported_action() {
        for (args, name, expected) in [
            ("play", "play", json!({})),
            ("pause", "pause", json!({})),
            ("toggle", "toggle", json!({})),
            ("skip back", "skip_back", json!({})),
            ("skip forward", "skip_forward", json!({})),
            ("now-playing", "now_playing", json!({})),
            ("play ep", "play_episode", json!({"episode_id":"ep"})),
            (
                "play ep --playlist pl",
                "play_episode",
                json!({"episode_id":"ep","playlist_id":"pl"}),
            ),
            (
                "playlist play pl ep",
                "play_in_playlist",
                json!({"episode_id":"ep","playlist_id":"pl"}),
            ),
            (
                "playlist add e2 e1 --playlist pl --next",
                "add_episodes",
                json!({"episode_ids":["e2","e1"],"playlist_id":"pl","placement":"next"}),
            ),
            (
                "playlist add e1",
                "add_episodes",
                json!({"episode_ids":["e1"],"placement":"last"}),
            ),
            ("playlist add-current", "add_current", json!({})),
            (
                "playlist add-current pl",
                "add_current",
                json!({"playlist_id":"pl"}),
            ),
            ("views", "list_views", json!({"offset":0,"limit":100})),
            (
                "playlists --offset 100",
                "list_playlists",
                json!({"offset":100,"limit":100}),
            ),
            (
                "episodes --view v --limit 1",
                "list_episodes",
                json!({"offset":0,"limit":1,"view_id":"v"}),
            ),
            (
                "episodes --playlist p",
                "list_episodes",
                json!({"offset":0,"limit":100,"playlist_id":"p"}),
            ),
            (
                "search 技術",
                "search_episodes",
                json!({"offset":0,"limit":100,"text":"技術"}),
            ),
            (
                "episode star e",
                "set_starred",
                json!({"episode_ids":["e"],"starred":true}),
            ),
            (
                "episode unstar e",
                "set_starred",
                json!({"episode_ids":["e"],"starred":false}),
            ),
            (
                "episode played e",
                "set_played",
                json!({"episode_ids":["e"],"played":true}),
            ),
            (
                "episode unplayed e f",
                "set_played",
                json!({"episode_ids":["e","f"],"played":false}),
            ),
            ("seek 90", "seek", json!({"position":90.0})),
            ("seek 1:30.5", "seek", json!({"position":90.5})),
            ("seek 1:02:03", "seek", json!({"position":3723.0})),
            ("seek +30", "seek", json!({"offset":30.0})),
            ("seek -15", "seek", json!({"offset":-15.0})),
            ("seek -1:00", "seek", json!({"offset":-60.0})),
            ("speed 1.5", "set_speed", json!({"speed":1.5})),
            ("speed 2x", "set_speed", json!({"speed":2.0})),
            ("undo", "undo", json!({})),
            ("redo", "redo", json!({})),
            ("--launch undo", "undo", json!({})),
        ] {
            let cli =
                Cli::try_parse_from(std::iter::once("podlist").chain(args.split_whitespace()))
                    .unwrap();
            assert_eq!(cli.command.call(), Some((name, expected)), "{args}");
        }
    }

    #[test]
    fn rejects_ambiguous_or_out_of_bounds_arguments() {
        for args in [
            "episodes",
            "episodes --playlist p --view v",
            "play --playlist p",
            "playlists --offset 1000001",
            "views --limit 0",
            "views --limit 201",
            "playlist add",
            "episode star",
            "skip sideways",
            "seek",
            "seek 1:60",
            "seek 1:2:3:4",
            "seek ++1",
            "seek 1.5:00",
            "seek abc",
            "seek 2000000",
            "speed 0.25",
            "speed 3.5",
            "speed fast",
            "completions elvish",
        ] {
            assert!(
                Cli::try_parse_from(std::iter::once("podlist").chain(args.split_whitespace()))
                    .is_err(),
                "{args}"
            );
        }
        assert!(Cli::try_parse_from(["podlist", "search", "   "]).is_err());
        assert!(
            Cli::try_parse_from(["podlist", "completions", "zsh"])
                .unwrap()
                .command
                .call()
                .is_none()
        );
        assert!(
            Cli::try_parse_from(
                ["podlist", "episode", "star"]
                    .into_iter()
                    .chain(std::iter::repeat_n("id", 201))
            )
            .is_err()
        );
    }
}
