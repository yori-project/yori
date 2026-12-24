//! macOS's Quit menu item (⌘Q): winit's default menu sends `terminate:`
//! straight to `NSApplication`, ending the app without asking about an unsaved
//! snippet draft. Redirecting that item to [`UserEvent::QuitAsked`] routes ⌘Q
//! and the menu's Quit through the same check as closing the last window.

#[cfg(target_os = "macos")]
mod mac {
    use objc2::rc::Retained;
    use objc2::runtime::{AnyObject, NSObject};
    use objc2::{AllocAnyThread, DefinedClass, MainThreadMarker, define_class, msg_send, sel};
    use objc2_app_kit::{NSApplication, NSMenu};
    use objc2_foundation::NSObjectProtocol;
    use std::sync::Arc;

    struct Ivars {
        ask: Arc<dyn Fn() + Send + Sync>,
    }

    define_class!(
        // SAFETY: NSObject has no subclassing requirements and QuitTarget
        // doesn't implement Drop; its ivar is Send + Sync.
        #[unsafe(super = NSObject)]
        #[name = "YoriQuitTarget"]
        #[ivars = Ivars]
        struct QuitTarget;

        // SAFETY: NSObjectProtocol has no safety requirements.
        unsafe impl NSObjectProtocol for QuitTarget {}

        impl QuitTarget {
            #[unsafe(method(quitAsked:))]
            fn quit_asked(&self, _sender: Option<&AnyObject>) {
                (self.ivars().ask)();
            }
        }
    );

    impl QuitTarget {
        fn new(ask: Arc<dyn Fn() + Send + Sync>) -> Retained<QuitTarget> {
            let this = QuitTarget::alloc().set_ivars(Ivars { ask });
            // SAFETY: NSObject's init, whose signature this is.
            unsafe { msg_send![super(this), init] }
        }
    }

    /// Keeps the menu item's target alive while the app runs (NSMenuItem holds
    /// its target weakly).
    pub struct QuitMenu {
        _target: Retained<QuitTarget>,
    }

    /// Redirect every `terminate:` item in the main menu to call `ask`.
    pub fn intercept_quit(ask: impl Fn() + Send + Sync + 'static) -> Option<QuitMenu> {
        let mtm = MainThreadMarker::new()?;
        let main = NSApplication::sharedApplication(mtm).mainMenu()?;
        let target = QuitTarget::new(Arc::new(ask));
        let hooked = redirect_in(&main, target.as_ref());
        hooked.then_some(QuitMenu { _target: target })
    }

    fn redirect_in(menu: &NSMenu, target: &AnyObject) -> bool {
        let mut hooked = false;
        for i in 0..menu.numberOfItems() {
            let Some(item) = menu.itemAtIndex(i) else { continue };
            if item.action() == Some(sel!(terminate:)) {
                // SAFETY: `target` implements `quitAsked:` and outlives the
                // app's event loop via `QuitMenu`.
                unsafe {
                    item.setTarget(Some(target));
                    item.setAction(Some(sel!(quitAsked:)));
                }
                hooked = true;
            }
            if let Some(sub) = item.submenu() {
                hooked |= redirect_in(&sub, target);
            }
        }
        hooked
    }
}

#[cfg(target_os = "macos")]
pub use mac::{QuitMenu, intercept_quit};

/// Elsewhere the OS has no menu item that bypasses the app's close check.
#[cfg(not(target_os = "macos"))]
pub struct QuitMenu;

/// Elsewhere nothing needs redirecting.
#[cfg(not(target_os = "macos"))]
pub fn intercept_quit(_ask: impl Fn() + Send + Sync + 'static) -> Option<QuitMenu> {
    None
}
