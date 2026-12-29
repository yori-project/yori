//! Dedicated native review window surface creation, resize, and wgpu drawing.

use super::super::scene::{Look, Scene};
use super::super::surface::Surface;
use super::super::{App, platform};
use super::window::ReviewWindow;
use crate::model::handover::ownership::ReviewId;
use std::sync::Arc;
use winit::event_loop::ActiveEventLoop;
use winit::window::{ImePurpose, Window};

const DEFAULT_SIZE: (f32, f32) = (820.0, 660.0);
const MIN_SIZE: (f64, f64) = (520.0, 420.0);

impl App {
    pub(super) fn open_review_window(&self, event_loop: &ActiveEventLoop) -> Result<ReviewWindow, String> {
        let attributes = Window::default_attributes()
            .with_title("Handover brief")
            .with_inner_size(winit::dpi::LogicalSize::new(DEFAULT_SIZE.0 as f64, DEFAULT_SIZE.1 as f64))
            .with_min_inner_size(winit::dpi::LogicalSize::new(MIN_SIZE.0, MIN_SIZE.1))
            .with_active(!self.background)
            .with_ime_allowed(true);
        let attributes = platform::window_attributes(attributes);
        let window =
            Arc::new(event_loop.create_window(attributes).map_err(|e| format!("opening the handover window: {e}"))?);
        platform::window_created(&window);
        platform::set_window_theme(&window, self.theme.scheme() == crate::model::theme::Scheme::Dark);
        platform::set_option_as_alt(&window, self.settings.option_as_alt);
        window.set_ime_purpose(ImePurpose::Normal);

        let instance = self.instance.as_ref().ok_or("graphics instance is unavailable")?;
        let gpu = self.gpu.as_ref().ok_or("graphics device is unavailable")?;
        let surface = instance.create_surface(window.clone()).map_err(|e| format!("drawing handover window: {e}"))?;
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&gpu.adapter, size.width.max(1), size.height.max(1))
            .ok_or_else(|| "the handover window can't be drawn in".to_string())?;
        let caps = surface.get_capabilities(&gpu.adapter);
        if let Some(format) = caps.formats.iter().find(|f| !f.is_srgb()) {
            config.format = *format;
        }
        config.present_mode = wgpu::PresentMode::Fifo;
        surface.configure(&gpu.device, &config);
        let scale = window.scale_factor();
        let logical = size.to_logical::<f64>(scale);
        Ok(ReviewWindow {
            surface: Surface { window, surface, config },
            scene: Scene::default(),
            size: (logical.width as f32, logical.height as f32),
            scale,
            pointer: (-1.0, -1.0),
            hover: None,
            focused: false,
            occluded: false,
            composing: false,
            selecting: false,
            scroll: super::EditorScroll::default(),
            wheel: Default::default(),
            ime_area: None,
            drawn: 0,
        })
    }

    pub(super) fn review_resized(&mut self, review: ReviewId, size: winit::dpi::PhysicalSize<u32>) {
        if let (Some(win), Some(gpu)) = (self.reviews.get_mut(review), &self.gpu) {
            win.surface.config.width = size.width.max(1);
            win.surface.config.height = size.height.max(1);
            win.surface.surface.configure(&gpu.device, &win.surface.config);
            let logical = size.to_logical::<f64>(win.scale);
            win.size = (logical.width as f32, logical.height as f32);
            win.surface.window.request_redraw();
        }
    }

    pub(super) fn rebuild_review_scene(&mut self, review: ReviewId) {
        let Some(win) = self.reviews.get(review) else { return };
        let size = win.size;
        let mut scroll = win.scroll;
        let look = Look {
            languages: &self.workspace.languages,
            theme: &self.theme,
            dressed: None,
            mono_size: self.settings.terminal_font_size,
            ui_size: self.settings.ui_font_size,
            cell: self.personal_cell(),
            platform: self.platform,
            focused: win.focused,
            hover: win.hover.clone(),
            hover_in: None,
            pointer: win.pointer,
            terminals: &self.terminals,
            blink_on: true,
            dragging: None,
            form: None,
            files: crate::ui::files::Editing::default(),
            find: None,
            link: None,
        };
        let mut scene = Scene { size, clear: self.theme.ui.dialog, ..Scene::default() };
        let mut canvas = crate::ui::canvas::Canvas { s: &mut scene, look: &look, fonts: &mut self.fonts };
        super::draw_window(&mut canvas, &self.workspace, review, &mut scroll);
        if let Some(win) = self.reviews.get_mut(review) {
            win.scene = scene;
            win.scroll = scroll;
        }
    }

    pub(super) fn draw_review_window(&mut self, review: ReviewId) {
        if self.reviews.get(review).is_none_or(|win| win.occluded) {
            return;
        }
        self.rebuild_review_scene(review);
        let (Some(win), Some(gpu)) = (self.reviews.get_mut(review), &mut self.gpu) else {
            return;
        };
        let texture = match win.surface.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                win.surface.surface.configure(&gpu.device, &win.surface.config);
                win.surface.window.request_redraw();
                return;
            }
            _ => return,
        };
        win.drawn = self.workspace.version;
        let view = texture.texture.create_view(&wgpu::TextureViewDescriptor::default());
        gpu.draw(
            &win.scene,
            &mut self.fonts,
            &view,
            win.surface.config.format,
            (win.surface.config.width, win.surface.config.height),
            win.scale as f32,
            (0.0, 0.0),
        );
        win.surface.window.pre_present_notify();
        gpu.queue.present(texture);
        if let Some(cursor) = win.scene.cursor.filter(|c| win.ime_area != Some(*c)) {
            win.ime_area = Some(cursor);
            let k = win.scale;
            win.surface.window.set_ime_cursor_area(
                winit::dpi::PhysicalPosition::new(cursor.x as f64 * k, cursor.y as f64 * k),
                winit::dpi::PhysicalSize::new(cursor.w as f64 * k, cursor.h as f64 * k),
            );
        }
    }
}
