# One Device plays at a time, and the server keeps track of it live

Two Devices could play at once and overwrite each other's Position. One Device is now the Playing Device. The others can control it or take playback over. The server holds who that is in memory, with the Entry, Position, speed and a number that rises with every takeover, and passes commands over the live connection it already has. [The cases](../design/playing-across-devices.md) are in the design.

We kept this out of the synced operations. It changes every few seconds, means nothing once stale, and would grow every Device's Library for no lasting value. Positions and listening time still travel as operations, so losing the live record loses nothing.

Devices don't talk to each other directly. That would need discovery and trust between every pair, while each Device already has a trusted connection to the server.

## Consequences

- Without the server there is no control and no takeover. Every Device can still play. When Devices meet again the latest press of Play wins, and the other pauses.
- Commands expire after a few seconds. A Device never starts to sound because of an old command.
- A suspended phone can't be woken. Waking one would need Apple's and Google's push services, which would bring a third party into a private setup, and iOS may still refuse to start sound.
- The web's live connection was for notices only. Native apps now use it too, signed in with their Device token.
