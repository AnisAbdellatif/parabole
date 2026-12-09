//! mpv rendered into a GL texture that Slint's femtovg renderer draws as an `Image`.
use super::super::{AppWindow, PlayerApi};
use super::gl::{Loader, ProcAddress, allocate_storage, create_target, proc_address};
use glow::{self, HasContext as _};
use libmpv2::Mpv;
use libmpv2::render::{
    OpenGLInitParams, RenderContext, RenderParam, RenderParamApiType, mpv_render_update,
};
use slint::{
    BorrowedOpenGLTextureBuilder, BorrowedOpenGLTextureOrigin, ComponentHandle, GraphicsAPI,
    RenderingState,
};
use std::num::NonZeroU32;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// GL objects and the mpv render context; lives inside the rendering notifier.
struct Video {
    gl: glow::Context,
    render: Option<RenderContext<'static>>,
    fbo: glow::Framebuffer,
    tex: glow::Texture,
    size: (i32, i32),
    dirty: Arc<AtomicBool>,
    image_size: (i32, i32),
    /// Bumped per rendered frame; bound in the `.slint` so Slint repaints the `Image` (the texture changes in place).
    ticks: i32,
    /// True when `frame()` drew into the FBO during `BeforeRendering`; cleared in `AfterRendering` with `report_swap`.
    rendered_this_pass: bool,
}

/// GL state mpv's renderer may change and femtovg relies on.
struct Saved {
    fbo: Option<glow::Framebuffer>,
    program: Option<glow::Program>,
    vao: Option<glow::VertexArray>,
    array_buffer: Option<glow::Buffer>,
    texture: Option<glow::Texture>,
    active_unit: i32,
    viewport: [i32; 4],
    enabled: [bool; TOGGLES.len()],
}

const TOGGLES: [u32; 5] = [
    glow::BLEND,
    glow::SCISSOR_TEST,
    glow::DEPTH_TEST,
    glow::STENCIL_TEST,
    glow::CULL_FACE,
];

fn id(v: i32) -> Option<NonZeroU32> {
    NonZeroU32::new(v as u32)
}

impl Saved {
    fn capture(gl: &glow::Context) -> Self {
        // SAFETY: the GL context is current inside the rendering notifier.
        unsafe {
            let mut viewport = [0; 4];
            gl.get_parameter_i32_slice(glow::VIEWPORT, &mut viewport);
            let active_unit = gl.get_parameter_i32(glow::ACTIVE_TEXTURE);
            gl.active_texture(glow::TEXTURE0);
            Self {
                fbo: id(gl.get_parameter_i32(glow::FRAMEBUFFER_BINDING))
                    .map(glow::NativeFramebuffer),
                program: id(gl.get_parameter_i32(glow::CURRENT_PROGRAM)).map(glow::NativeProgram),
                vao: id(gl.get_parameter_i32(glow::VERTEX_ARRAY_BINDING))
                    .map(glow::NativeVertexArray),
                array_buffer: id(gl.get_parameter_i32(glow::ARRAY_BUFFER_BINDING))
                    .map(glow::NativeBuffer),
                texture: id(gl.get_parameter_i32(glow::TEXTURE_BINDING_2D))
                    .map(glow::NativeTexture),
                active_unit,
                viewport,
                enabled: std::array::from_fn(|i| gl.is_enabled(TOGGLES[i])),
            }
        }
    }

    fn restore(self, gl: &glow::Context) {
        // SAFETY: as in `capture`.
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, self.fbo);
            gl.use_program(self.program);
            gl.bind_vertex_array(self.vao);
            gl.bind_buffer(glow::ARRAY_BUFFER, self.array_buffer);
            gl.bind_texture(glow::TEXTURE_2D, self.texture);
            gl.active_texture(self.active_unit as u32);
            let [x, y, w, h] = self.viewport;
            gl.viewport(x, y, w, h);
            for (cap, on) in TOGGLES.into_iter().zip(self.enabled) {
                if on {
                    gl.enable(cap);
                } else {
                    gl.disable(cap);
                }
            }
        }
    }
}

impl Video {
    fn new(
        gl: glow::Context,
        mpv: &Mpv,
        loader: Loader<'_>,
        win: slint::Weak<AppWindow>,
    ) -> Option<Self> {
        let mut render = mpv
            .create_render_context([
                RenderParam::ApiType(RenderParamApiType::OpenGl),
                RenderParam::InitParams(OpenGLInitParams {
                    get_proc_address: proc_address,
                    ctx: ProcAddress::new(&loader),
                }),
            ])
            .ok()?;
        let dirty = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&dirty);
        // Coalesce redraw requests so rapid mpv updates never pile up closures on the event loop.
        render.set_update_callback(move || {
            if !flag.swap(true, Ordering::AcqRel) {
                let _ = win.upgrade_in_event_loop(|w| w.window().request_redraw());
            }
        });
        // SAFETY: `Mpv` is boxed in `MpvCore`, which outlives this context (dropped in teardown).
        let render: RenderContext<'static> = unsafe { std::mem::transmute(render) };
        let size = (2, 2);
        // SAFETY: GL context is current during RenderingSetup.
        let (fbo, tex) = unsafe { create_target(&gl, size) }?;
        Some(Self {
            gl,
            render: Some(render),
            fbo,
            tex,
            size,
            dirty,
            image_size: (0, 0),
            ticks: 0,
            rendered_this_pass: false,
        })
    }

    /// Renders a frame when mpv has one (or the pane resized); returns `(rendered, optional_new_image)`.
    fn frame(&mut self, used: (i32, i32)) -> (bool, Option<slint::Image>) {
        let resized = used != self.size;
        let was_dirty = self.dirty.swap(false, Ordering::AcqRel);
        if !resized && !was_dirty {
            return (false, None);
        }
        let has_new_frame = match &self.render {
            Some(r) if was_dirty => r
                .update()
                .map(|flags| (flags & mpv_render_update::Frame) != 0)
                .unwrap_or(true),
            _ => false,
        };
        if !resized && !has_new_frame {
            return (false, None);
        }
        let saved = Saved::capture(&self.gl);
        if resized {
            // SAFETY: GL context current.
            unsafe { allocate_storage(&self.gl, self.tex, used) };
            self.size = used;
        }
        if let Some(r) = &self.render {
            let _ = r.render::<()>(self.fbo.0.get() as i32, used.0, used.1, true);
            self.rendered_this_pass = true;
        }
        saved.restore(&self.gl);
        self.ticks = self.ticks.wrapping_add(1);
        if self.image_size == used {
            return (true, None);
        }
        self.image_size = used;
        let size = [used.0 as u32, used.1 as u32].into();
        // SAFETY: the texture is a live 2D RGBA texture of `used` size owned by this struct.
        let img = unsafe { BorrowedOpenGLTextureBuilder::new_gl_2d_rgba_texture(self.tex.0, size) }
            .origin(BorrowedOpenGLTextureOrigin::BottomLeft)
            .build();
        (true, Some(img))
    }

    /// Informs libmpv right after Slint presents the frame so frame pacing stays locked to vsync.
    fn report_swap(&mut self) {
        if self.rendered_this_pass {
            self.rendered_this_pass = false;
            if let Some(r) = &self.render {
                r.report_swap();
            }
        }
    }

    /// Drops the render context first, then the GL objects.
    fn release(mut self) {
        // libmpv2 frees the callback closure before `mpv_render_context_free`, while the vo thread may
        // still call it: swap in a zero-sized closure (nothing to free) first.
        if let Some(r) = self.render.as_mut() {
            r.set_update_callback(|| {});
        }
        drop(self.render.take());
        // SAFETY: GL context current during teardown.
        unsafe {
            self.gl.delete_framebuffer(self.fbo);
            self.gl.delete_texture(self.tex);
        }
    }
}

/// Registers the notifier. `mpv` must stay valid until the teardown notification; `on_fail` gets the reason.
pub fn install(
    win: &AppWindow,
    mpv: *const Mpv,
    on_ready: impl Fn() + 'static,
    on_fail: impl Fn(String) + 'static,
) -> Result<(), slint::SetRenderingNotifierError> {
    let weak = win.as_weak();
    let mut video: Option<Video> = None;
    // scale factor the render context was built for
    let mut env = 0.0_f32;
    win.window()
        .set_rendering_notifier(move |state, gfx| match state {
            RenderingState::RenderingSetup => {
                let GraphicsAPI::NativeOpenGL { get_proc_address } = gfx else {
                    return on_fail("the renderer is not OpenGL".into());
                };
                // SAFETY: caller keeps the `Mpv` alive until teardown.
                let mpv = unsafe { &*mpv };
                let gl =
                    unsafe { glow::Context::from_loader_function_cstr(|s| get_proc_address(s)) };
                match Video::new(gl, mpv, *get_proc_address, weak.clone()) {
                    Some(v) => {
                        video = Some(v);
                        on_ready();
                    }
                    None => on_fail("libmpv render context failed".into()),
                }
            }
            RenderingState::BeforeRendering => {
                let Some(w) = weak.upgrade() else {
                    return;
                };
                let api = w.global::<PlayerApi>();
                if !api.get_active() {
                    return;
                }
                let scale = w.window().scale_factor();
                if scale != env {
                    // A display change can leave VideoToolbox's
                    // IOSurface interop bound to a stale GL context: rebuild the render context.
                    if env != 0.0
                        && let GraphicsAPI::NativeOpenGL { get_proc_address } = gfx
                    {
                        // SAFETY: caller keeps the `Mpv` alive until teardown.
                        let mpv = unsafe { &*mpv };
                        let gl = unsafe {
                            glow::Context::from_loader_function_cstr(|s| get_proc_address(s))
                        };
                        if let Some(old) = video.take() {
                            old.release();
                        }
                        video = Video::new(gl, mpv, *get_proc_address, weak.clone());
                        if video.is_some() {
                            // freeing the render context shut mpv's video output down: re-enable it
                            let _ = mpv.set_property("vid", "no");
                            let _ = mpv.set_property("vid", "auto");
                        }
                        api.set_frame(slint::Image::default());
                    }
                    env = scale;
                }
                let Some(v) = video.as_mut() else {
                    return;
                };
                let px = |l: f32| ((l * scale).round() as i32).max(2);
                let used = (px(api.get_video_w()), px(api.get_video_h()));
                let (rendered, img) = v.frame(used);
                if let Some(img) = img {
                    api.set_frame(img);
                }
                if rendered {
                    api.set_frame_tick(v.ticks);
                }
            }
            RenderingState::AfterRendering => {
                if let Some(v) = video.as_mut() {
                    v.report_swap();
                }
            }
            RenderingState::RenderingTeardown => {
                if let Some(v) = video.take() {
                    v.release();
                }
            }
            _ => {}
        })
}
