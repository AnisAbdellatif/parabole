use super::tests::{info, source};
use super::urls;
use crate::model::MediaKind;

fn live_url(output_format: Option<&str>) -> String {
    let mut s = source("http://h.tv:8080", "u", "p");
    s.output_format = output_format.map(str::to_string);
    urls::resolve(&s, &info(MediaKind::Live, None)).unwrap()
}

#[test]
#[cfg(feature = "desktop")]
fn live_defaults_to_ts_on_desktop() {
    assert!(live_url(None).ends_with("/42.ts"));
}

#[test]
#[cfg(not(feature = "desktop"))]
fn live_defaults_to_hls_off_desktop() {
    assert!(live_url(None).ends_with("/42.m3u8"));
}

#[test]
fn explicit_output_format_wins() {
    assert!(live_url(Some("m3u8")).ends_with("/42.m3u8"));
    assert!(live_url(Some("ts")).ends_with("/42.ts"));
}
