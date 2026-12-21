# PodList CLI

Control the open Library in native PodList on macOS or PodList GPUI on macOS, Windows and Linux. Run the desktop app, open a Library and turn on **Enable Command-Line Tool** in **Settings → Automation**. The command has its own setting, separate from MCP, and both are off by default. Enabling it lets other applications running as the same user issue commands too. Turning it off disables this CLI and leaves MCP as it was.

The Debian package installs `/usr/bin/podlist` beside the `podlist-gpui` app. On Windows the installer puts `podlist.exe` beside `podlist-gpui.exe` in `%LOCALAPPDATA%\Programs\PodList`. Use the full path or add that directory to PATH: GPUI Settings can copy the command. Portable folders and Mac app bundles keep the app as `podlist` and the command as `podlist-cli`, beside `podlist-mcp`.

On macOS, choose **Link podlist Command** in the native app's Automation settings, or run the following from the repository root after installing a build that includes the CLI. Both link `~/.local/bin/podlist` to the app's command and refuse to replace another command. The script links the native Mac app by default. Pass a different app path to select GPUI. Ensure `~/.local/bin` is on PATH.

```sh
sh apps/cli/link-macos.sh /Applications/PodList.app
podlist --help
podlist now-playing
podlist playlists --json
```

## Usage

Use the IDs returned by `views`, `playlists`, `episodes` and `search` in place of the example IDs below. Playlist and View names can be ambiguous.

```sh
podlist views
podlist playlists
podlist episodes --view view_id --offset 0 --limit 20
podlist episodes --playlist playlist_id
podlist search "space exploration" --json

podlist play
podlist pause
podlist toggle
podlist skip back
podlist skip forward
podlist seek 1:30
podlist seek -15
podlist speed 1.5
podlist now-playing --json

podlist play episode_id
podlist play episode_id --playlist playlist_id
podlist playlist play playlist_id episode_id
podlist playlist add episode_id second_id --playlist playlist_id --next
podlist playlist add-current playlist_id

podlist episode star episode_id second_id
podlist episode unstar episode_id
podlist episode played episode_id
podlist episode unplayed episode_id
podlist undo
podlist redo

podlist --launch play
```

- `play` resumes playback. With an Episode ID it uses Play Now, which can change the queue. Use `playlist play` to require an existing Entry. Skip moves 15 seconds back or 30 seconds forward.
- `seek` takes seconds or `[h:]m:ss`. A leading `+` or `-` moves relative to the current Position. `speed` takes 0.5 to 3.
- `undo` and `redo` reverse the app's most recent edit, whether it came from this command, a menu or MCP. They work offline like any other edit.
- `playlist add` appends in the supplied order by default. Use `--next` to queue next. Omit the Playlist on `play`, `playlist add` or `playlist add-current` to target the active Playlist.
- List and search commands return 100 items by default. Use `--limit` from 1 to 200 and `--offset` from 0 to 1,000,000. Bulk operations accept up to 200 IDs.
- `--json` returns the action's structured result on stdout, including `has_more` on pages. Errors go to stderr. Exit codes are 0 for success, 1 for a runtime failure and 2 for invalid arguments.

### Launching PodList

Without `--launch` the command never starts the app. With it, a command that finds no listener starts the app beside the command: the enclosing Mac app with `open -g`, `podlist-gpui` beside an installed `podlist`, or `podlist` beside a portable `podlist-cli`. Set `PODLIST_APP` to an absolute path to choose another app. The command then repeats only a read-only `now_playing` probe for up to 45 seconds and sends your command once the app answers. The app still requires **Enable Command-Line Tool**: launching never turns it on. An edit is never retried. If the bridge fails or times out after a connection opened, check the Library before repeating it.

### Completions

```sh
podlist completions zsh > ~/.zfunc/_podlist          # add ~/.zfunc to fpath before compinit
podlist completions bash > ~/.local/share/bash-completion/completions/podlist
podlist completions fish > ~/.config/fish/completions/podlist.fish
podlist completions powershell | Out-String | Invoke-Expression   # add to $PROFILE
```

The scripts complete the `podlist` name. For a portable `podlist-cli`, link or alias it as `podlist`.

## Development

From this directory run

```sh
cargo build --release --locked
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo fmt --check
```

The CLI runs the sibling `podlist-mcp --cli` once and issues one stateless MCP 2026-07-28 `tools/call` request to the app's command-line listener. That listener serves the 16 MCP tools plus `set_speed`, `seek`, `undo` and `redo`, which the MCP listener never lists or accepts. It uses its own socket (`Automation/cli.sock` in the native Mac app, `podlist-cli.sock` in GPUI's data directory) or, on Windows, its own authenticated loopback port and token files. `podlist-mcp --cli` exits with status 3 when nothing accepted the connection, which is the only case `--launch` acts on. For a standalone build, set `PODLIST_MCP_BRIDGE` to the absolute path of a trusted app's bridge. The CLI never opens the Library database directly. If the bridge times out after 30 seconds, check the Library before repeating the command.

Tests use a local stand-in for the bridge and the app. They require no running PodList app or real Library.
