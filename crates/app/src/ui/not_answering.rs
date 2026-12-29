//! The small window of a start that can't go on: Yori is already running and
//! isn't answering. It says so where the person looks, in the app's language
//! and theme, and closing it ends the start.

use super::canvas::{Canvas, Type};
use super::gpu::Gpu;
use super::scene::{Look, Scene};
use super::surface::Surface;
use super::terminal::Terminals;
use super::text::{Face, Fonts};
use super::{chosen_theme, language_font, platform};
use crate::config;
use crate::language::Languages;
use crate::language::messages::second_start as words;
use crate::model::keymap::Platform;
use crate::model::layout::Rect;
use crate::model::theme::{Scheme, Theme};
use crate::paths::Paths;
use std::sync::Arc;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

/// The window's logical size at the UI's usual text size, which it grows
/// with.
const SIZE: (f32, f32) = (420.0, 172.0);
const USUAL_TEXT: f32 = 13.0;
/// Between the window's edge and what it says.
const MARGIN: f32 = 24.0;
/// The height of the button.
const BUTTON: f32 = 32.0;

/// Say it until the person closes the window. The error says why it couldn't
/// be shown.
pub(super) fn say(paths: &Paths) -> Result<(), String> {
    let loaded = config::load(paths, Platform::current(), &config::Last::default());
    let (theme, _) = chosen_theme::resolve(&loaded.settings.theme, None, &loaded.themes);
    let mut fonts = Fonts::load(&loaded.settings.terminal_font)?;
    let languages = language_font::readable(loaded.languages.clone(), &mut fonts, &paths.app_home);
    fonts.set_region(languages.font_region());
    let background = platform::opens_in_background();
    let mut event_loop = EventLoop::with_user_event();
    platform::in_background(&mut event_loop, background);
    let event_loop: EventLoop<FontsRead> = event_loop.build().map_err(|e| format!("no display: {e}"))?;
    let proxy = event_loop.create_proxy();
    fonts.set_wake(move || {
        let _ = proxy.send_event(FontsRead);
    });
    let mut notice = Notice {
        languages,
        theme,
        ui_size: loaded.settings.ui_font_size,
        fonts,
        background,
        open: None,
        button: Rect::default(),
        pointer: (-1.0, -1.0),
        failed: None,
    };
    event_loop.run_app(&mut notice).map_err(|e| format!("the window's event loop: {e}"))?;
    notice.failed.map_or(Ok(()), Err)
}

/// More of the installed fonts are read.
struct FontsRead;

/// The window, once it is open, and what it is drawn with.
struct Notice {
    languages: Arc<Languages>,
    theme: Theme,
    ui_size: f32,
    fonts: Fonts,
    background: bool,
    open: Option<(Surface, Gpu)>,
    /// The button, where it was last drawn.
    button: Rect,
    pointer: (f32, f32),
    failed: Option<String>,
}

impl ApplicationHandler<FontsRead> for Notice {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.open.is_some() {
            return;
        }
        match self.open(event_loop) {
            Ok(open) => self.open = Some(open),
            Err(why) => {
                self.failed = Some(why);
                event_loop.exit();
            }
        }
    }

    fn user_event(&mut self, _: &ActiveEventLoop, _: FontsRead) {
        self.redraw();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::RedrawRequested => self.draw(),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => self.resized(),
            WindowEvent::CursorMoved { position, .. } => {
                let at = position.to_logical::<f32>(self.scale());
                self.pointer = (at.x, at.y);
                self.redraw();
            }
            _ if self.closes(&event) => event_loop.exit(),
            _ => {}
        }
    }
}

impl Notice {
    fn open(&self, event_loop: &ActiveEventLoop) -> Result<(Surface, Gpu), String> {
        let attributes = Window::default_attributes()
            .with_title("Yori")
            .with_inner_size(winit::dpi::LogicalSize::<f32>::from(self.size()))
            .with_resizable(false)
            .with_active(!self.background);
        let attributes = platform::as_the_launcher_expects(platform::window_attributes(attributes), event_loop);
        let window = event_loop.create_window(attributes).map_err(|e| format!("opening the window: {e}"))?;
        platform::window_created(&window);
        platform::set_window_theme(&window, self.theme.scheme() == Scheme::Dark);
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_with_display_handle_from_env(Box::new(
            event_loop.owned_display_handle(),
        )));
        let window = Arc::new(window);
        let surface = instance.create_surface(window.clone()).map_err(|e| format!("drawing in the window: {e}"))?;
        let gpu = Gpu::new(instance, Some(&surface))?;
        let surface = Surface::configured(window, surface, &gpu)?;
        surface.window.request_redraw();
        Ok((surface, gpu))
    }

    /// Whether `event` closes the window: its own close button, the
    /// notice's, Enter, Space or Escape.
    fn closes(&self, event: &WindowEvent) -> bool {
        match event {
            WindowEvent::CloseRequested => true,
            WindowEvent::KeyboardInput { event, .. } => {
                event.state == ElementState::Pressed
                    && matches!(event.logical_key, Key::Named(NamedKey::Enter | NamedKey::Space | NamedKey::Escape))
            }
            WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Left, .. } => {
                self.button.contains(self.pointer.0, self.pointer.1)
            }
            _ => false,
        }
    }

    /// The window's logical size.
    fn size(&self) -> (f32, f32) {
        let by = (self.ui_size / USUAL_TEXT).max(1.0);
        (SIZE.0 * by, SIZE.1 * by)
    }

    fn scale(&self) -> f64 {
        self.open.as_ref().map_or(1.0, |(s, _)| s.window.scale_factor())
    }

    fn redraw(&self) {
        if let Some((s, _)) = &self.open {
            s.window.request_redraw();
        }
    }

    fn resized(&mut self) {
        if let Some((s, gpu)) = &mut self.open {
            let size = s.window.inner_size();
            (s.config.width, s.config.height) = (size.width.max(1), size.height.max(1));
            s.surface.configure(&gpu.device, &s.config);
            s.window.request_redraw();
        }
    }

    fn draw(&mut self) {
        let scale = self.scale();
        self.fonts.begin_frame();
        let deferred = self.fonts.deferred();
        let scene = self.words();
        let Some((s, gpu)) = &mut self.open else { return };
        let texture = match s.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => return self.resized(),
            _ => return,
        };
        let view = texture.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let size = (s.config.width, s.config.height);
        gpu.draw(&scene, &mut self.fonts, &view, s.config.format, size, scale as f32, (0.0, 0.0));
        s.window.pre_present_notify();
        gpu.queue.present(texture);
        // A character not looked up yet drew a box: again, once it is.
        if self.fonts.deferred() != deferred && !self.fonts.indexing() {
            s.window.request_redraw();
        }
    }

    /// What the window shows.
    fn words(&mut self) -> Scene {
        let terminals = Terminals::default();
        let look = Look {
            languages: &self.languages,
            theme: &self.theme,
            dressed: None,
            mono_size: self.ui_size,
            ui_size: self.ui_size,
            cell: (1.0, 1.0),
            platform: Platform::current(),
            focused: true,
            hover: None,
            hover_in: None,
            pointer: self.pointer,
            terminals: &terminals,
            blink_on: true,
            dragging: None,
            form: None,
            files: super::files::Editing::default(),
            find: None,
            link: None,
        };
        let mut scene = Scene { size: self.size(), clear: self.theme.ui.dialog, ..Scene::default() };
        self.button = draw_words(&mut Canvas { s: &mut scene, look: &look, fonts: &mut self.fonts });
        scene
    }
}

/// Draw what the window says and its button: where that is.
fn draw_words(c: &mut Canvas) -> Rect {
    let (ui, size) = (c.ui(), c.look.ui_size);
    let line = (size * 1.5).round();
    let (width, height) = c.s.size;
    let wide = width - 2.0 * MARGIN;
    let what = Type { face: Face::UiSemibold, size, colour: ui.text };
    let how = Type { face: Face::Ui, size, colour: ui.secondary };
    let mut y = MARGIN;
    for (set, said) in [(what, words::not_answering()), (how, words::what_to_do())] {
        let said = c.look.show(said);
        for part in c.wrap(set, &said, wide) {
            c.text(Rect::new(MARGIN, y, wide, line), set, part);
            y += line;
        }
        y += 4.0;
    }
    let label = c.look.show(words::close());
    let set = Type { face: Face::UiMedium, size, colour: ui.text_on_accent };
    let w = c.measure(set, label.text()) + 32.0;
    let at = Rect::new(width - MARGIN - w, height - 18.0 - BUTTON, w, BUTTON);
    let over = at.contains(c.look.pointer.0, c.look.pointer.1);
    c.s.rect(at, if over { ui.accent.with_alpha(0.9) } else { ui.accent }, 8.0);
    c.text(Rect::new(at.x + 16.0, at.y, w - 32.0, BUTTON), set, label);
    at
}

#[cfg(test)]
mod tests;
