//! OS sleep, suspend, and screen-lock observer (M10i Q5) so any live
//! microphone pass-through turns completely OFF and never silently resumes
//! when the machine sleeps or locks.

/// Guard that keeps the platform sleep/lock observer alive until dropped.
pub struct PowerWatcher {
    #[cfg(all(target_os = "linux", not(feature = "harness")))]
    child: Option<std::process::Child>,
    #[cfg(all(target_os = "macos", not(feature = "harness")))]
    _mac: Option<mac::MacPowerObserver>,
}

impl PowerWatcher {
    /// Start watching OS sleep / screen-lock notifications and invoke `on_event`
    /// whenever the system prepares to sleep or locks its screen.
    pub fn start(on_event: impl Fn() + Send + Sync + 'static) -> Self {
        #[cfg(all(target_os = "linux", not(feature = "harness")))]
        {
            Self { child: linux_spawn(on_event) }
        }
        #[cfg(all(target_os = "macos", not(feature = "harness")))]
        {
            Self { _mac: mac::MacPowerObserver::start(on_event) }
        }
        #[cfg(not(all(any(target_os = "linux", target_os = "macos"), not(feature = "harness"))))]
        {
            let _ = on_event;
            Self {}
        }
    }
}

#[cfg(all(target_os = "linux", not(feature = "harness")))]
impl Drop for PowerWatcher {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[cfg(all(target_os = "linux", not(feature = "harness")))]
fn linux_spawn(on_event: impl Fn() + Send + Sync + 'static) -> Option<std::process::Child> {
    use std::io::{BufRead as _, BufReader};
    use std::process::{Command, Stdio};
    let mut child = Command::new("dbus-monitor")
        .args([
            "--system",
            "type='signal',interface='org.freedesktop.login1.Manager',member='PrepareForSleep'",
            "type='signal',interface='org.freedesktop.login1.Session',member='Lock'",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let stdout = child.stdout.take()?;
    let _ = std::thread::Builder::new().name("yori-mic-power".into()).spawn(move || {
        let mut expect_sleep_bool = false;
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if line.contains("member=Lock") {
                on_event();
                expect_sleep_bool = false;
            } else if line.contains("member=PrepareForSleep") {
                expect_sleep_bool = true;
            } else if expect_sleep_bool {
                if line.contains("boolean true") {
                    on_event();
                }
                expect_sleep_bool = false;
            }
        }
    });
    Some(child)
}

#[cfg(all(target_os = "macos", not(feature = "harness")))]
mod mac {
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject, NSObject};
    use objc2::{AllocAnyThread, DefinedClass, define_class, msg_send, sel};
    use objc2_foundation::{NSObjectProtocol, NSString};
    use std::sync::Arc;

    struct Ivars {
        on_event: Arc<dyn Fn() + Send + Sync>,
    }

    define_class!(
        // SAFETY: NSObject subclass with Send+Sync ivars; registered on
        // NSWorkspace & NSDistributedNotificationCenter and unregistered on Drop.
        #[unsafe(super = NSObject)]
        #[name = "YoriMicPowerTarget"]
        #[ivars = Ivars]
        struct PowerTarget;

        unsafe impl NSObjectProtocol for PowerTarget {}

        impl PowerTarget {
            #[unsafe(method(systemWillSleepOrLock:))]
            fn system_will_sleep_or_lock(&self, _note: Option<&AnyObject>) {
                (self.ivars().on_event)();
            }
        }
    );

    impl PowerTarget {
        fn new(on_event: Arc<dyn Fn() + Send + Sync>) -> Retained<Self> {
            let this = Self::alloc().set_ivars(Ivars { on_event });
            unsafe { msg_send![super(this), init] }
        }
    }

    pub(super) struct MacPowerObserver {
        target: Retained<PowerTarget>,
    }

    impl MacPowerObserver {
        pub(super) fn start(on_event: impl Fn() + Send + Sync + 'static) -> Option<Self> {
            let target = PowerTarget::new(Arc::new(on_event));
            unsafe {
                if let Some(ws_cls) = AnyClass::get(c"NSWorkspace") {
                    let ws: *mut AnyObject = msg_send![ws_cls, sharedWorkspace];
                    if !ws.is_null() {
                        let center: *mut AnyObject = msg_send![ws, notificationCenter];
                        if !center.is_null() {
                            for name in ["NSWorkspaceWillSleepNotification", "NSWorkspaceScreensDidSleepNotification"] {
                                let ns = NSString::from_str(name);
                                let _: () = msg_send![
                                    center,
                                    addObserver: &*target,
                                    selector: sel!(systemWillSleepOrLock:),
                                    name: &*ns,
                                    object: std::ptr::null::<AnyObject>()
                                ];
                            }
                        }
                    }
                }
                if let Some(dc_cls) = AnyClass::get(c"NSDistributedNotificationCenter") {
                    let center: *mut AnyObject = msg_send![dc_cls, defaultCenter];
                    if !center.is_null() {
                        let ns = NSString::from_str("com.apple.screenIsLocked");
                        let _: () = msg_send![
                            center,
                            addObserver: &*target,
                            selector: sel!(systemWillSleepOrLock:),
                            name: &*ns,
                            object: std::ptr::null::<AnyObject>()
                        ];
                    }
                }
            }
            Some(Self { target })
        }
    }

    impl Drop for MacPowerObserver {
        fn drop(&mut self) {
            unsafe {
                if let Some(ws_cls) = AnyClass::get(c"NSWorkspace") {
                    let ws: *mut AnyObject = msg_send![ws_cls, sharedWorkspace];
                    if !ws.is_null() {
                        let center: *mut AnyObject = msg_send![ws, notificationCenter];
                        if !center.is_null() {
                            let _: () = msg_send![center, removeObserver: &*self.target];
                        }
                    }
                }
                if let Some(dc_cls) = AnyClass::get(c"NSDistributedNotificationCenter") {
                    let center: *mut AnyObject = msg_send![dc_cls, defaultCenter];
                    if !center.is_null() {
                        let _: () = msg_send![center, removeObserver: &*self.target];
                    }
                }
            }
        }
    }
}
