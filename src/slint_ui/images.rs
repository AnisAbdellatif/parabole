//! Slint side of the image loader: RgbaImage → slint::Image, plus UI-thread delivery wiring.
use parabole_core::imgcache::Loader;
pub use parabole_core::imgcache::Size;
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
use std::rc::Rc;

pub struct Decoded {
    pub buf: SharedPixelBuffer<Rgba8Pixel>,
}

pub struct Images(Loader<Image>);

impl Images {
    /// `on_ready` runs on a worker thread: `Some(decoded)` on success, `None` on failure.
    pub fn new(
        on_ready: impl Fn(String, Size, Option<Decoded>) + Send + Sync + 'static,
    ) -> Rc<Self> {
        Rc::new(Self(Loader::new(move |url, size, px| {
            let dec = px.map(|p| Decoded {
                buf: SharedPixelBuffer::clone_from_slice(p.as_raw(), p.width(), p.height()),
            });
            on_ready(url, size, dec);
        })))
    }

    /// Cached image or None; on a miss, queues a fetch (once per URL and size).
    pub fn get(&self, url: &str, size: Size) -> Option<Image> {
        self.0.get(url, size)
    }

    pub fn insert(&self, url: String, size: Size, d: Decoded) {
        self.0.insert(url, size, Image::from_rgba8(d.buf));
    }

    pub fn fail(&self, url: String, size: Size) {
        self.0.fail(url, size);
    }
}
