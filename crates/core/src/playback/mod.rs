//! UI-independent playback state: session bookkeeping, auto-next, zapping, scrobbling, track memory.

pub mod alternate;
pub mod autonext;
pub mod carousel;
#[cfg(feature = "embedded-mpv")]
pub mod chrome;
pub mod keys;
pub mod lifecycle;
#[cfg(feature = "embedded-mpv")]
pub mod quality;
pub mod recovery;
pub mod scrobble;
pub mod session;
pub mod tick;
#[cfg(feature = "embedded-mpv")]
pub mod track_memory;
pub mod view;
pub mod zap;
