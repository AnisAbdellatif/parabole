use super::MediaKind;
use crate::error::{CoreError, scrub};
use parabole_core::model::{self, PlayRequest};
use parabole_core::playback::probe::PlayerProbe;
use parabole_core::playback::zap::ZapBuffer;
use parabole_core::player::{TrackInfo, TrackKind, clean_request};
use std::fmt;

#[derive(uniffi::Record, Debug, Clone, PartialEq, Eq)]
pub struct Header {
    pub name: String,
    pub value: String,
}

/// Playable stream request. `url` may contain Xtream credentials — never log it.
#[derive(uniffi::Record, Clone, PartialEq)]
pub struct PlayRequestItem {
    /// May contain Xtream credentials; never log.
    pub url: String,
    pub headers: Vec<Header>,
    pub user_agent: Option<String>,
    pub start_s: Option<f64>,
    pub media: MediaKind,
    pub title: String,
    pub is_live: bool,
}

impl fmt::Debug for PlayRequestItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PlayRequestItem")
            .field("url", &"<redacted>")
            .field("headers", &self.headers)
            .field("user_agent", &self.user_agent)
            .field("start_s", &self.start_s)
            .field("media", &self.media)
            .field("title", &self.title)
            .field("is_live", &self.is_live)
            .finish()
    }
}

impl TryFrom<PlayRequest> for PlayRequestItem {
    type Error = CoreError;

    fn try_from(req: PlayRequest) -> Result<Self, Self::Error> {
        let cleaned = clean_request(&req).map_err(|e| CoreError::Invalid {
            detail: scrub(&format!("{e:#}")),
        })?;
        let mut headers = Vec::new();
        if let Some(r) = cleaned.headers.referrer {
            headers.push(Header {
                name: "Referer".into(),
                value: r,
            });
        }
        if let Some(o) = cleaned.headers.origin {
            headers.push(Header {
                name: "Origin".into(),
                value: o,
            });
        }
        let is_live = cleaned.media == model::MediaKind::Live;
        Ok(Self {
            url: cleaned.url,
            headers,
            user_agent: cleaned.headers.user_agent,
            start_s: cleaned.start_s,
            media: cleaned.media.into(),
            title: cleaned.title,
            is_live,
        })
    }
}

#[derive(uniffi::Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackKindItem {
    Video,
    Audio,
    Sub,
}

impl From<TrackKind> for TrackKindItem {
    fn from(k: TrackKind) -> Self {
        match k {
            TrackKind::Video => Self::Video,
            TrackKind::Audio => Self::Audio,
            TrackKind::Sub => Self::Sub,
        }
    }
}

impl From<TrackKindItem> for TrackKind {
    fn from(k: TrackKindItem) -> Self {
        match k {
            TrackKindItem::Video => Self::Video,
            TrackKindItem::Audio => Self::Audio,
            TrackKindItem::Sub => Self::Sub,
        }
    }
}

#[derive(uniffi::Record, Debug, Clone, PartialEq, Eq)]
pub struct TrackItem {
    pub id: i64,
    pub kind: TrackKindItem,
    pub lang: Option<String>,
    pub title: Option<String>,
    pub selected: bool,
}

impl From<TrackInfo> for TrackItem {
    fn from(t: TrackInfo) -> Self {
        Self {
            id: t.id,
            kind: t.kind.into(),
            lang: t.lang,
            title: t.title,
            selected: t.selected,
        }
    }
}

impl From<TrackItem> for TrackInfo {
    fn from(t: TrackItem) -> Self {
        Self {
            id: t.id,
            kind: t.kind.into(),
            title: t.title,
            lang: t.lang,
            selected: t.selected,
        }
    }
}

#[derive(uniffi::Enum, Debug, Clone, PartialEq, Eq)]
pub enum PlayerState {
    Loading,
    Playing,
    Paused,
    Ended,
    Failed { detail: String },
}

#[derive(uniffi::Record, Debug, Clone, PartialEq)]
pub struct ProbeItem {
    pub tracks: Vec<TrackItem>,
    pub time_pos: Option<f64>,
    pub video_codec: Option<String>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub fps: Option<f64>,
    pub video_bitrate: Option<f64>,
    pub channels: Option<i64>,
    pub buffer_s: Option<f64>,
}

impl From<PlayerProbe> for ProbeItem {
    fn from(p: PlayerProbe) -> Self {
        Self {
            tracks: p.tracks.into_iter().map(Into::into).collect(),
            time_pos: p.time_pos,
            video_codec: p.video_codec,
            width: p.width,
            height: p.height,
            fps: p.fps,
            video_bitrate: p.video_bitrate,
            channels: p.channels,
            buffer_s: p.buffer_s,
        }
    }
}

impl From<ProbeItem> for PlayerProbe {
    fn from(p: ProbeItem) -> Self {
        Self {
            tracks: p.tracks.into_iter().map(Into::into).collect(),
            time_pos: p.time_pos,
            video_codec: p.video_codec,
            width: p.width,
            height: p.height,
            fps: p.fps,
            video_bitrate: p.video_bitrate,
            channels: p.channels,
            buffer_s: p.buffer_s,
        }
    }
}

#[derive(uniffi::Record, Debug, Clone, PartialEq)]
pub struct TickReport {
    pub position_s: Option<f64>,
    pub duration_s: Option<f64>,
    pub state: PlayerState,
    pub probe: Option<ProbeItem>,
}

#[derive(uniffi::Enum, Debug, Clone, PartialEq)]
pub enum Directive {
    Reopen {
        request: PlayRequestItem,
    },
    SwitchTo {
        request: PlayRequestItem,
    },
    Stop,
    SelectTrack {
        kind: TrackKindItem,
        id: Option<i64>,
    },
    Toast {
        text: String,
    },
    AutoNext {
        seconds: u32,
        title: String,
    },
    KeepScreenOn {
        on: bool,
    },
    GaveUp {
        detail: String,
    },
}

#[derive(uniffi::Record, Debug, Clone, PartialEq, Eq)]
pub struct ZapView {
    pub digits: String,
    pub title: Option<String>,
}

impl ZapView {
    pub fn from_buffer(buf: &ZapBuffer, title: Option<String>) -> Self {
        Self {
            digits: buf.text().unwrap_or_default().to_string(),
            title,
        }
    }
}

impl From<&ZapBuffer> for ZapView {
    fn from(buf: &ZapBuffer) -> Self {
        Self::from_buffer(buf, None)
    }
}

#[cfg(test)]
#[path = "play_tests.rs"]
mod tests;
