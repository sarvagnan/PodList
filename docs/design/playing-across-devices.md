# Playing across Devices

**Status: agreed by the owner on 26 Dec 2026. Not built yet.**

Tracked in `pod-apx.31.3` (move), `pod-apx.31.4` (control), `pod-apx.31.8` (live connection) and `pod-uijz` (shared settings).

## What happens today

- The Library is shared, but no Device knows whether another is playing. Two can play at once.
- A playing Device reports its Position every 15 seconds. It keeps its own Episode even if the Cursor moves on another Device. A paused Device follows the newest State.
- Two Devices playing the same Entry overwrite each other's Position. The newest listen wins.
- The web app hears about changes at once. The Apple apps ask once a minute, so what they show can be over a minute old.
- A speed picked in the player and a sleep timer stay on the Device where they were set.

## What it should do

One Device plays at a time: the **Playing Device**. The others show it in the playback bar, for example "Playing on Pixel", with two choices:

- **Control:** the buttons here work the other Device. Sound stays there.
- **Move here:** the other Device pauses and this one goes on from the same place.

Opening the app never interrupts with a dialog. The choice appears only when a person presses Play here while another Device plays.

A press that can't show a question (headphones, media keys, lock screen, car, Siri, Shortcuts, MCP, command line) means this Device, so it moves playback here. While this Device is controlling another, those keys control the other.

## Can the other Device be reached?

The server decides, from a connection each Device keeps open while it plays or is on screen.

| State | How we know | Offered |
| --- | --- | --- |
| **Playing, connected** | Answered in the last 30 seconds | Control, Move here |
| **Playing, lost** | Was playing, then stopped answering | Continue here, from its last known place. Says when it was last heard |
| **Paused, connected** | Said it paused, still answering | Play here. Control only if this Device was already controlling it |
| **Paused, gone** | Paused, then closed or suspended | Play here. No question |
| **Old version** | Reports Positions but never connects | "Played on Pixel 2 minutes ago". No Control |
| **Server not reachable from here** | This Device is offline | Plays here at once. Settled on reconnecting, see below |

An iPhone or iPad is reachable while it plays. iOS suspends the app soon after a pause, so a phone paused from afar usually can't be started again from afar. The controls then change to **Play here**. This needs checking on a real device. Android has a similar but longer limit. A Mac stays reachable while awake.

## Moving, step by step

1. This Device gets the audio ready first. If it can't be played here, the other keeps playing and this one says why.
2. It asks the server to become the Playing Device.
3. The server tells the other Device to stop. It pauses, saves its Position and listening time, and answers with its exact place.
4. This Device starts there, with the same Entry, speed and sleep timer.
5. With no answer in 3 seconds, this Device starts from the last known place. That can repeat a few seconds, and never skips any. The other pauses as soon as it is heard from.

## Cases

| Case | Result |
| --- | --- |
| Play on the same Episode that plays elsewhere | Ask: Move here, or Control |
| Play on a different Episode | Ask: play it here (the other pauses), or play it there |
| Two Devices press Play together | The server takes them in order. The later one plays, the earlier one pauses |
| The other Device played offline and reconnects while this one plays | The latest press of Play keeps playing and the other pauses and says why. If the two places differ by more than a minute, the other place is offered as a jump |
| Both offline from each other | Both can play. Settled as above on reconnecting. Listening time from both is kept, as now |
| Server restarts | Playing Devices announce themselves again. Nothing stops |
| The other Device crashes, sleeps or runs out of battery | Becomes "lost" after 30 seconds, then Continue here |
| A Mac wakes and wants to go on, but playback has moved | Stays paused |
| A phone call or alarm ends after playback has moved | Stays paused |
| A command arrives late | Dropped after 5 seconds. A Device must never start making noise minutes later |
| A command meant for an earlier Episode | Refused, and the controls refresh |
| Two Devices control the same one | Allowed. Commands are taken in order and both see the result |
| A browser tab refuses to start sound | The controlling Device says that the browser needs a click |
| Several tabs of one browser | One Device, as now |
| The Device is removed from the server | Its connection closes. It can't be controlled, and vanishes from the bar |
| A Standalone Device | Nothing changes. There is no server to ask |
| The server is older, or was rolled back | The whole feature hides. Playing works as today |
| The Episode ends while controlled | The other Device goes on with the Playlist, and the controls follow |
| Rewind here while another Device plays that Playlist | The other pauses first, so its next report can't undo the Rewind |

Only the Playing Device counts listening time, so controlling never counts twice.

## How it is built

- The server keeps the Playing Device in memory: Device, Entry, Position, speed, sleep timer, playing or paused, and a number that rises with every takeover. It is not part of the synced operations, so it adds nothing to the Library.
- It uses the server's existing live connection. The Apple, Android and desktop apps start using it too, so changes also arrive at once instead of within a minute.
- The rules go in the shared Rust library with fixtures. Each app adds only its buttons and its player's pause and start.
- This is a new protocol version. The server is updated first, and older apps go on working.
- Phones keep the connection only while playing or on screen, for the battery.

Not included: volume from afar, two Devices playing in step, and waking a sleeping Device.

## Playback settings

Most are already shared.

| Setting | Before | Agreed |
| --- | --- | --- |
| Speed, Skip intro, Skip outro, Volume boost | Shared | Shared |
| Normalize volume, Enhance speech, Trim silence, Mono audio | Shared | Shared |
| Every Podcast's own overrides | Shared | Shared |
| Play puts an Episode | Each Device | **Shared** |
| Playing from a Playlist | Each Device | **Shared** |
| Resume with context | Each Device | **Shared** |
| Load next Episode early | Each Device | Each Device: it depends on the connection and data plan |
| Download Rules, Wi-Fi only | Each Device | Each Device |
| Speed picked in the player | Android: saved for all podcasts. Elsewhere: this Episode only | **The same everywhere** |

When settings become shared, a choice someone changed from the default wins over one never touched. If two Devices were changed differently, the first to update wins and the other says what changed.

## Decisions (owner, 26 Dec 2026)

1. Pressing Play here while another Device plays asks: Move here, or Control.
2. When two Devices turn out to be playing after one was offline, the latest press of Play wins. The other place is offered as a jump.
3. Play puts an Episode, Playing from a Playlist and Resume with context are shared.
4. A speed picked in the player is saved for all podcasts, with this podcast as the second choice, on every client.
