//! UI-independent playback state: session bookkeeping, auto-next, zapping, scrobbling, track memory.

pub mod autonext;
#[cfg(feature = "embedded-mpv")]
pub mod chrome;
#[cfg(feature = "embedded-mpv")]
pub mod quality;
pub mod scrobble;
pub mod session;
#[cfg(feature = "embedded-mpv")]
pub mod track_memory;
pub mod zap;
