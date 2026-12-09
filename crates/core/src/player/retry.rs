use std::time::Duration;

const BACKOFF_MS: [u64; 5] = [250, 600, 1_200, 2_500, 4_000];

pub const MAX_RETRIES: u32 = BACKOFF_MS.len() as u32;

/// Delay before retry number `attempt` (0-based) of a dropped or stalled live stream:
/// fast initial recovery (250 ms) with capped exponential backoff, then give up.
pub fn backoff(attempt: u32) -> Option<Duration> {
    BACKOFF_MS
        .get(attempt as usize)
        .copied()
        .map(Duration::from_millis)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_retries_with_fast_initial_backoff() {
        let ms: Vec<_> = (0..7)
            .map(|a| backoff(a).map(|d| d.as_millis() as u64))
            .collect();
        assert_eq!(
            ms,
            [
                Some(250),
                Some(600),
                Some(1_200),
                Some(2_500),
                Some(4_000),
                None,
                None
            ]
        );
    }
}
