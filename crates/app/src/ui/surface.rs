//! A window's surface and its frames: the OS window opened at its size and
//! place with a wgpu surface, each frame drawn and presented, its time
//! kept for `state`, and the driving panes' sizes sent. Its own module as
//! the window's side of drawing.

mod animation;
#[cfg(any(windows, feature = "harness"))]
mod composition;
mod placement;
mod recovery;
mod replace;
use super::{App, clipboard, gpu, locks, platform};
use crate::language::Languages;
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::event_loop::ActiveEventLoop;
use winit::window::Window;

/// The frames `state` says the causes of (`perf.frame_causes`), and the
/// most causes kept for one.
const FRAMES_EXPLAINED: usize = 8;

/// Keypress latencies kept for `state`.
const KEYS_KEPT: usize = 512;

pub(super) struct Surface {
    pub(super) window: Arc<Window>,
    surface: Option<wgpu::Surface<'static>>,
    normal: placement::Bounds,
    maximizing_from: Option<placement::Bounds>,
    mapping: Option<placement::Placement>,
    pub(super) alpha: Option<wgpu::CompositeAlphaMode>,
    pub(super) config: wgpu::SurfaceConfiguration,
}

#[cfg(feature = "harness")]
pub(super) fn fault(stage: &str) -> bool {
    std::env::var("YORI_TEST_SURFACE_FAILURE").as_deref() == Ok(stage)
}

#[cfg(feature = "harness")]
#[derive(Default, serde::Serialize)]
pub(super) struct PictureFrames {
    pub recover_on_upload: bool,
    pub(super) animation_wakes: u64,
    animation_steps: u64,
    pub(super) scene_builds: u64,
    animation_builds: u64,
    consecutive_replays: u64,
    visible: u64,
    missing: u64,
    pending: u64,
}

#[cfg(feature = "harness")]
impl PictureFrames {
    fn interrupt_upload(&mut self, assets: &super::look_assets::Assets) -> bool {
        assets.uploading() && std::mem::take(&mut self.recover_on_upload)
    }

    fn presented(&mut self, scene: &super::scene::Scene, dressing: &super::dressed::Dressing) {
        use super::scene::Item;
        if scene
            .items
            .iter()
            .any(|item| matches!(item,Item::Paint(p) if p.texture.as_ref().is_some_and(|t|t.upgrade().is_some())))
            && !dressing.paint_failed
        {
            if dressing.waiting() {
                self.pending += 1;
            } else {
                self.visible += 1;
            }
        } else if self.visible > 0 && dressing.selected() {
            self.missing += 1;
        }
    }
}

impl Surface {
    fn draw(
        &mut self,
        gpu: &mut gpu::Gpu,
        scene: &super::scene::Scene,
        fonts: &mut super::text::Fonts,
        texture: wgpu::SurfaceTexture,
    ) {
        let view = texture.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let size = (self.config.width, self.config.height);
        gpu.draw(scene, fonts, &view, self.config.format, size, scene.device_scale, (0., 0.));
        self.window.pre_present_notify();
        gpu.queue.present(texture);
    }

    /// `surface`, of `window`, set to be drawn in by `gpu`.
    pub(super) fn configured(
        window: Arc<Window>,
        surface: wgpu::Surface<'static>,
        gpu: &gpu::Gpu,
    ) -> Result<Surface, String> {
        let opened = Self::prepare(window, surface, gpu)?;
        opened.configure(gpu, &opened.config).map_err(|_| "configuring the drawing surface")?;
        Ok(opened)
    }

    fn prepare(window: Arc<Window>, surface: wgpu::Surface<'static>, gpu: &gpu::Gpu) -> Result<Self, String> {
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&gpu.adapter, size.width.max(1), size.height.max(1))
            .ok_or_else(|| "the window can't be drawn in".to_string())?;
        let caps = surface.get_capabilities(&gpu.adapter);
        // Colours blend as a browser blends them: in sRGB, not linear.
        if let Some(f) = caps.formats.iter().find(|f| !f.is_srgb()) {
            config.format = *f;
        }
        config.present_mode = wgpu::PresentMode::Fifo;
        use wgpu::CompositeAlphaMode::*;
        // Metal calls this PostMultiplied but only changes the layer's opacity flag.
        let preferred = if cfg!(target_os = "macos") { PostMultiplied } else { PreMultiplied };
        let alpha = [preferred, Inherit].into_iter().find(|m| caps.alpha_modes.contains(m));
        let normal = placement::Bounds::of(&window);
        Ok(Surface { window, surface: Some(surface), config, alpha, normal, maximizing_from: None, mapping: None })
    }
}

impl App {
    /// Open the OS window with the current geometry, platform icon and theme.
    fn window_attributes(&self, event_loop: &ActiveEventLoop) -> winit::window::WindowAttributes {
        let (w, h) = self.workspace.win().window;
        let mut attributes = Window::default_attributes()
            .with_title("Yori")
            .with_inner_size(winit::dpi::LogicalSize::new(w as f64, h as f64))
            .with_min_inner_size(winit::dpi::LogicalSize::new(640.0, 400.0))
            .with_active(!self.background);
        if let Some((x, y)) = self.workspace.win().window_position {
            attributes = attributes.with_position(winit::dpi::PhysicalPosition::new(x, y));
        }
        let mut attributes = platform::window_attributes(attributes);
        if self.instance.is_none() {
            attributes = platform::as_the_launcher_expects(attributes, event_loop);
        }
        attributes
    }

    fn make_window(
        &self,
        event_loop: &ActiveEventLoop,
        attributes: winit::window::WindowAttributes,
    ) -> Result<Arc<Window>, String> {
        let window = Arc::new(event_loop.create_window(attributes).map_err(|e| format!("opening the window: {e}"))?);
        platform::window_created(&window);
        platform::set_window_theme(&window, self.window_theme().scheme() == crate::model::theme::Scheme::Dark);
        Ok(window)
    }

    fn ordinary_surface(&mut self, event_loop: &ActiveEventLoop) -> Result<Surface, String> {
        let window = self.make_window(event_loop, self.window_attributes(event_loop))?;
        let instance = match &self.instance {
            Some(i) => i.clone(),
            None => wgpu::Instance::new(wgpu::InstanceDescriptor::new_with_display_handle_from_env(Box::new(
                event_loop.owned_display_handle(),
            ))),
        };
        let surface = instance.create_surface(window.clone()).map_err(|e| format!("drawing in the window: {e}"))?;
        if self.gpu.is_none() {
            self.gpu = Some(gpu::Gpu::new(instance.clone(), Some(&surface))?);
        }
        let Some(gpu) = &self.gpu else { return Err("the window can't be drawn in".into()) };
        self.instance = Some(instance);
        Surface::configured(window, surface, gpu)
    }

    /// Open the current window's OS window, at its size and place, and
    /// what draws in it; the first also sets up the GPU, the clipboard and
    /// the locks, which every window shares.
    pub(super) fn create_surface(&mut self, event_loop: &ActiveEventLoop) -> Result<(), String> {
        let first = self.instance.is_none();
        #[cfg(windows)]
        let request = self.workspace.win().layout.shown.as_ref().map(|l| l.window).unwrap_or_default();
        #[cfg(windows)]
        let (opened, failure) = if first && request.needs_composition() {
            match self.first_composition_surface(event_loop) {
                Ok(surface) => (surface, None),
                Err(why) => (self.ordinary_surface(event_loop)?, Some(why)),
            }
        } else {
            (self.ordinary_surface(event_loop)?, None)
        };
        #[cfg(not(windows))]
        let opened = self.ordinary_surface(event_loop)?;
        let window = opened.window.clone();
        let size = window.inner_size();
        // Input methods compose into the window while the focused pane
        // drives (`sync_ime`); the candidate window follows the
        // cursor cell, set after a frame that moved it.
        window.set_ime_purpose(winit::window::ImePurpose::Terminal);
        if first {
            self.locks = Some(locks::Locks::open(&window));
            self.clipboard = clipboard::Clipboard::open();
            if let Err(why) = &self.clipboard {
                eprintln!("yori-app: {}", Languages::english(why));
            }
        }
        self.ui_mut().scale = window.scale_factor();
        self.workspace.browsers.scale = window.scale_factor() as f32;
        let logical = size.to_logical::<f64>(self.ui().scale);
        self.workspace.set_window((logical.width as f32, logical.height as f32), self.workspace.win().window_position);
        self.workspace.win_mut().window_buttons = platform::window_buttons(&window);
        let dark = window.theme().map(|t| t == winit::window::Theme::Dark);
        self.winit_ids.insert(window.id(), self.ui_current);
        self.ui_mut().surface = Some(opened);
        #[cfg(windows)]
        if let Some(reason) = failure {
            self.apply_window_kind(request, Err(reason));
        }
        self.show_second_starts();
        if first {
            self.workspace.layout_changed = false;
            // Option as Alt where the setting says (the Mac's): winit
            // then gives the key's own character, not Option's (dead keys too).
            self.tell_option_as_alt();
            self.measure_refresh();
            self.system_appearance(dark);
        } else if let Some(s) = &self.ui().surface {
            platform::set_option_as_alt(&s.window, self.settings.option_as_alt);
        }
        self.measure();
        self.redraw();
        Ok(())
    }

    pub(super) fn frame(&mut self) {
        let started = Instant::now();
        self.ui_mut().frame_due = None;
        self.measure();
        if self.ui().dressing.holds_frame() {
            return;
        }
        self.upload_picture();
        self.prepare();
        // UI text with a character not looked up yet (the box for now)
        // makes the frame provisional too, as a terminal row does.
        let deferred = self.fonts.deferred();
        #[cfg(feature = "harness")]
        {
            self.ui_mut().picture_frames.consecutive_replays = 0;
        }
        let scene = self.build();
        let cur = self.ui_current;
        let Some(ui) = self.wins.get_mut(&cur) else { return };

        let (Some(s), Some(gpu)) = (ui.surface.as_mut(), &mut self.gpu) else {
            return;
        };
        #[cfg(feature = "harness")]
        if ui.picture_frames.interrupt_upload(&self.assets) {
            s.acquired(gpu, Ok(wgpu::CurrentSurfaceTexture::Lost));
            ui.frame_asked = true;
            self.because("the surface, out of date");
            return;
        }
        let Some(texture) = s.acquire(gpu) else { return };
        let playback = &mut ui.dressing.playback;
        if let Some(frame) = playback.frame.take() {
            gpu.recycle_frame(frame);
        }
        if playback.granted == 0 {
            s.draw(gpu, &scene, &mut self.fonts, texture);
        } else {
            let view = texture.texture.create_view(&Default::default());
            playback.frame =
                Some(gpu.moving_frame(&scene, &mut self.fonts, &view, &playback.players[..playback.granted]));
            s.window.pre_present_notify();
            gpu.queue.present(texture);
        }
        self.provisional |= self.fonts.deferred() != deferred;
        if gpu.paint_failed() {
            ui.dressing.paint_failed = true;
            self.list_problems();
        }
        self.keep_presented(scene);
        self.frame_presented(started);
    }

    fn keep_presented(&mut self, scene: super::scene::Scene) {
        let version = self.workspace.version;
        let layout = self.workspace.win().layout.presentation;
        let ui = self.ui_mut();
        ui.drawn = version;
        ui.presented_layout = layout;
        ui.dressing.unpresented = false;
        ui.dressing.playback.presented(&scene);
        #[cfg(feature = "harness")]
        ui.picture_frames.presented(&scene, &ui.dressing);
        let scale = ui.scale;
        let Some(s) = &ui.surface else { return };
        if let Some(cursor) = scene.cursor.filter(|c| ui.ime_area != Some(*c)) {
            ui.ime_area = Some(cursor);
            let k = scale;
            s.window.set_ime_cursor_area(
                winit::dpi::PhysicalPosition::new(cursor.x as f64 * k, cursor.y as f64 * k),
                winit::dpi::PhysicalSize::new(cursor.w as f64 * k, cursor.h as f64 * k),
            );
        }
        ui.scene = scene;
    }

    fn frame_presented(&mut self, started: Instant) {
        self.frames += 1;
        // What asked for it, kept with the last few frames.
        self.asked_drawn = true;
        self.frame_causes.push_back((self.frames, self.asked_by.clone()));
        if self.frame_causes.len() > FRAMES_EXPLAINED {
            self.frame_causes.pop_front();
        }
        let presented = Instant::now();
        self.ui_mut().last_frame = Some(presented);
        self.frame_ms.push_back(presented.duration_since(started).as_secs_f64() * 1000.0);
        if self.frame_ms.len() > 256 {
            self.frame_ms.pop_front();
        }
        self.record_key_latency(presented);
        self.send_resizes();
        self.blink_due = self.next_blink(presented);
        // A row drew a box for a character not looked up yet: again at the
        // next refresh, or once the fonts thread knows more.
        if self.provisional && !self.fonts.indexing() {
            // This window again, not every one (each is drawn once a frame).
            if let Some(s) = &self.ui().surface {
                s.window.request_redraw();
                self.ui_mut().frame_asked = true;
                self.because("a character not looked up yet");
            }
        }
    }

    fn record_key_latency(&mut self, presented: Instant) {
        // Keys this frame drew as predicted.
        while let Some(at) = self.predicted_keys.pop_front() {
            self.predicted_ms.push_back(presented.duration_since(at).as_secs_f64() * 1000.0);
            if self.predicted_ms.len() > KEYS_KEPT {
                self.predicted_ms.pop_front();
            }
        }
        // Keys whose echo this frame drew: their latency, to the frame's
        // submission (wgpu doesn't say when it reaches the screen).
        while let Some(&(_, at, echoed)) = self.keys.front() {
            if echoed {
                self.key_ms.push_back(presented.duration_since(at).as_secs_f64() * 1000.0);
                if self.key_ms.len() > KEYS_KEPT {
                    self.key_ms.pop_front();
                }
            } else if presented.duration_since(at) < Duration::from_secs(2) {
                break;
            }
            self.keys.pop_front();
        }
    }
}
