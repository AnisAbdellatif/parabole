use std::sync::{Arc, Condvar, Mutex};

pub const WORKERS: usize = 4;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Size {
    /// 96px thumbnail for list rows.
    Logo,
    /// 360px wide poster for tiles and the series page.
    Poster,
    /// 480px wide, blurred and darkened, for the hero.
    Backdrop,
}

pub const SIZES: [Size; 3] = [Size::Logo, Size::Poster, Size::Backdrop];

impl Size {
    pub fn idx(self) -> usize {
        self as usize
    }

    pub fn cap(self) -> usize {
        match self {
            Size::Logo => 600,
            Size::Poster => 120,
            Size::Backdrop => 16,
        }
    }
}

pub type Key = (Size, String);

/// Newest job first: after a fast scroll the posters on screen go before the ones scrolled past.
#[derive(Default)]
pub struct Queue {
    jobs: Vec<Key>,
    closed: bool,
}

pub type Shared = Arc<(Mutex<Queue>, Condvar)>;

pub fn push(q: &Shared, key: Key) {
    if let Ok(mut g) = q.0.lock() {
        g.jobs.push(key);
        q.1.notify_one();
    }
}

/// Next job, waiting while the queue is empty; None once closed (or the lock is poisoned).
pub fn pop_blocking(q: &Shared) -> Option<Key> {
    let mut g = q.0.lock().ok()?;
    loop {
        if let Some(k) = g.jobs.pop() {
            return Some(k);
        }
        if g.closed {
            return None;
        }
        g = q.1.wait(g).ok()?;
    }
}

/// Wakes every waiting worker; they exit once the queue is empty.
pub fn close(q: &Shared) {
    if let Ok(mut g) = q.0.lock() {
        g.closed = true;
    }
    q.1.notify_all();
}

#[cfg(test)]
pub fn queued(q: &Shared) -> usize {
    q.0.lock().unwrap().jobs.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queue_pops_newest_first() {
        let q = Shared::default();
        for u in ["a", "b", "c"] {
            push(&q, (Size::Logo, u.into()));
        }
        let order: Vec<String> = (0..3)
            .filter_map(|_| pop_blocking(&q))
            .map(|k| k.1)
            .collect();
        assert_eq!(order, ["c", "b", "a"]);
    }

    #[test]
    fn closed_empty_queue_returns_none() {
        let q = Shared::default();
        close(&q);
        assert!(pop_blocking(&q).is_none());
    }
}
