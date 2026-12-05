//! Image loader core: one LRU per size class, a worker pool fetching and decoding off the UI thread.
//! Generic over the cached value `V` (the UI's image type); decoded pixels come out as `RgbaImage`.
use super::lru::Lru;
use super::queue::{self, Key, SIZES, Shared, Size, WORKERS};
use super::{fx, get_or_fetch, http_client, spawn_prune};
use image::RgbaImage;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A failed download is retried after this long (a Wi-Fi blip must not blank posters all session).
const RETRY_AFTER: Duration = Duration::from_secs(600);

pub struct Loader<V: Clone> {
    lru: RefCell<[Lru<V>; 3]>,
    pending: RefCell<HashSet<Key>>,
    failed: RefCell<HashMap<Key, Instant>>,
    queue: Option<Shared>,
}

impl<V: Clone> Drop for Loader<V> {
    fn drop(&mut self) {
        if let Some(q) = &self.queue {
            queue::close(q);
        }
    }
}

fn is_http(url: &str) -> bool {
    url.starts_with("http://") || url.starts_with("https://")
}

/// Decodes and resizes `bytes` to the size class; None if they are not a supported image.
pub fn decode(bytes: &[u8], size: Size) -> Option<RgbaImage> {
    let src = image::load_from_memory(bytes).ok()?;
    let small = match size {
        Size::Logo => src.thumbnail(96, 96),
        Size::Poster => src.thumbnail(360, 540),
        Size::Backdrop => src.thumbnail(480, 480),
    }
    .to_rgba8();
    Some(if size == Size::Backdrop {
        fx::backdrop(&small)
    } else {
        small
    })
}

impl<V: Clone> Loader<V> {
    /// `Loader::with_dir` caching under the platform cache directory.
    #[cfg(feature = "desktop")]
    pub fn new(on_ready: impl Fn(String, Size, Option<RgbaImage>) + Send + Sync + 'static) -> Self {
        Self::with_dir(super::default_dir(), on_ready)
    }

    /// `on_ready` runs on a worker thread: `Some(pixels)` on success, `None` on failure. No `dir`: no fetching.
    pub fn with_dir(
        dir: Option<std::path::PathBuf>,
        on_ready: impl Fn(String, Size, Option<RgbaImage>) + Send + Sync + 'static,
    ) -> Self {
        let queue = dir
            .inspect(|dir| spawn_prune(dir.clone()))
            .zip(http_client().ok())
            .map(|(dir, client)| {
                let queue = Shared::default();
                let on_ready = Arc::new(on_ready);
                for _ in 0..WORKERS {
                    let (queue, client, dir, on_ready) =
                        (queue.clone(), client.clone(), dir.clone(), on_ready.clone());
                    std::thread::spawn(move || {
                        while let Some((size, url)) = queue::pop_blocking(&queue) {
                            let dec = get_or_fetch(&dir, &client, &url)
                                .ok()
                                .and_then(|b| decode(&b, size));
                            on_ready(url, size, dec);
                        }
                    });
                }
                queue
            });
        Self::with_queue(queue)
    }

    fn with_queue(queue: Option<Shared>) -> Self {
        Self {
            lru: RefCell::new(SIZES.map(|s| Lru::new(s.cap()))),
            pending: Default::default(),
            failed: Default::default(),
            queue,
        }
    }

    fn cached(&self, url: &str, size: Size) -> Option<V> {
        self.lru.borrow_mut()[size.idx()].get(url)
    }

    /// Cached value or None; on a miss, queues a fetch (once per URL and size).
    pub fn get(&self, url: &str, size: Size) -> Option<V> {
        let queue = self.queue.as_ref()?;
        if !is_http(url) {
            return None;
        }
        if let Some(v) = self.cached(url, size) {
            return Some(v);
        }
        let key = (size, url.to_owned());
        let mut failed = self.failed.borrow_mut();
        if failed.get(&key).is_some_and(|t| t.elapsed() < RETRY_AFTER) {
            return None;
        }
        failed.remove(&key);
        drop(failed);
        if self.pending.borrow_mut().insert(key.clone()) {
            queue::push(queue, key);
        }
        None
    }

    pub fn insert(&self, url: String, size: Size, v: V) {
        self.pending.borrow_mut().remove(&(size, url.clone()));
        self.lru.borrow_mut()[size.idx()].insert(url, v);
    }

    pub fn fail(&self, url: String, size: Size) {
        self.pending.borrow_mut().remove(&(size, url.clone()));
        self.failed.borrow_mut().insert((size, url), Instant::now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{DynamicImage, ImageFormat, Rgba};
    use std::io::Cursor;

    fn with_queue() -> (Loader<u8>, Shared) {
        let q = Shared::default();
        (Loader::with_queue(Some(q.clone())), q)
    }

    #[test]
    fn cache_keys_separate_sizes() {
        let (l, _q) = with_queue();
        l.insert("http://x/a".into(), Size::Poster, 1);
        assert!(l.cached("http://x/a", Size::Poster).is_some());
        assert!(l.cached("http://x/a", Size::Logo).is_none());
        assert!(l.cached("http://x/a", Size::Backdrop).is_none());
    }

    #[test]
    fn old_failure_is_retried_fresh_one_is_not() {
        let (l, q) = with_queue();
        let url = "http://x/a";
        l.fail(url.into(), Size::Poster);
        assert!(l.get(url, Size::Poster).is_none());
        assert_eq!(queue::queued(&q), 0);
        let old = Instant::now()
            .checked_sub(RETRY_AFTER + Duration::from_secs(1))
            .unwrap();
        l.failed
            .borrow_mut()
            .insert((Size::Poster, url.into()), old);
        assert!(l.get(url, Size::Poster).is_none());
        assert_eq!(queue::queued(&q), 1);
        assert!(l.failed.borrow().is_empty());
    }

    #[test]
    fn miss_queues_once_and_non_http_never() {
        let (l, q) = with_queue();
        l.get("http://x/a", Size::Logo);
        l.get("http://x/a", Size::Logo);
        l.get("file:///etc/passwd", Size::Logo);
        l.get("javascript:alert(1)", Size::Logo);
        assert_eq!(queue::queued(&q), 1);
        assert!(is_http("https://x") && !is_http("ftp://x"));
    }

    fn png(w: u32, h: u32) -> Vec<u8> {
        let img = DynamicImage::ImageRgba8(RgbaImage::from_pixel(w, h, Rgba([9, 9, 9, 255])));
        let mut out = Cursor::new(Vec::new());
        img.write_to(&mut out, ImageFormat::Png).unwrap();
        out.into_inner()
    }

    #[test]
    fn decode_shrinks_per_size_class_and_rejects_garbage() {
        assert_eq!(
            decode(&png(400, 400), Size::Logo).unwrap().dimensions(),
            (96, 96)
        );
        assert_eq!(
            decode(&png(720, 1080), Size::Poster).unwrap().dimensions(),
            (360, 540)
        );
        assert_eq!(
            decode(&png(960, 480), Size::Backdrop).unwrap().dimensions(),
            (480, 240)
        );
        assert!(decode(b"not an image", Size::Logo).is_none());
    }
}
