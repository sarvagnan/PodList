//! One Device plays at a time: the Playing Device (docs/design/playing-across-devices.md).
//!
//! [`hub`] is the server's side: who plays, takeovers, commands. It is in memory, never in the
//! operation log. [`device`] is a client's side: what the playback bar shows and when this
//! Device may start sound. [`wire`] is what they say to each other. All three are pure: the
//! caller brings the time and does the sending.

pub mod device;
pub mod hub;
pub mod wire;
