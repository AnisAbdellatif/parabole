//! Transient messages: ids and expiry. The UI owns the widgets and the timer that calls `expire`.
use anyhow::Result;
use std::time::{Duration, Instant};

const TTL: Duration = Duration::from_secs(4);

pub struct Toast {
    pub id: i32,
    pub text: String,
    born: Instant,
}

#[derive(Default)]
pub struct Toasts {
    next: i32,
    items: Vec<Toast>,
}

impl Toasts {
    /// Queues a message and returns its id.
    pub fn push(&mut self, text: String, now: Instant) -> i32 {
        self.next += 1;
        let id = self.next;
        self.items.push(Toast {
            id,
            text,
            born: now,
        });
        id
    }

    pub fn remove(&mut self, id: i32) {
        self.items.retain(|t| t.id != id);
    }

    /// Drops every toast older than the TTL and returns their ids.
    pub fn expire(&mut self, now: Instant) -> Vec<i32> {
        let old: Vec<i32> = self
            .items
            .iter()
            .filter(|t| now.saturating_duration_since(t.born) >= TTL)
            .map(|t| t.id)
            .collect();
        self.items.retain(|t| !old.contains(&t.id));
        old
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn items(&self) -> &[Toast] {
        &self.items
    }
}

/// The toast text for a failed result; None on success.
pub fn report(res: Result<()>) -> Option<String> {
    res.err().map(|e| format!("{e:#}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::Context;

    #[test]
    fn ids_count_up_and_remove_empties() {
        let (mut t, now) = (Toasts::default(), Instant::now());
        assert_eq!((t.push("a".into(), now), t.push("b".into(), now)), (1, 2));
        t.remove(1);
        assert_eq!(t.items().len(), 1);
        t.remove(2);
        assert!(t.is_empty());
    }

    #[test]
    fn expire_drops_only_toasts_past_the_ttl() {
        let (mut t, now) = (Toasts::default(), Instant::now());
        let old = t.push("old".into(), now);
        let fresh = t.push("fresh".into(), now + Duration::from_secs(3));
        assert!(t.expire(now + Duration::from_millis(3999)).is_empty());
        assert_eq!(t.expire(now + Duration::from_secs(4)), vec![old]);
        assert_eq!(t.expire(now + Duration::from_secs(7)), vec![fresh]);
        assert!(t.is_empty());
    }

    #[test]
    fn report_gives_the_full_error_chain() {
        assert_eq!(report(Ok(())), None);
        let err: Result<()> = Err(anyhow::anyhow!("disk full")).context("save");
        assert_eq!(report(err).as_deref(), Some("save: disk full"));
    }
}
