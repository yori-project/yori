//! Ask only for windows with moving pictures. While the portal answers,
//! keep the first frame so an accessible desktop never flashes motion.
use super::look_assets::GpuProxy;

#[derive(Default)]
pub(super) struct Preference {
    #[cfg(target_os = "linux")]
    previous: Option<bool>,
    #[cfg(target_os = "linux")]
    answer: Option<std::sync::Arc<std::sync::OnceLock<bool>>>,
}

impl Preference {
    #[cfg(target_os = "linux")]
    pub fn revisit(&mut self) {
        if let Some(&last) = self.answer.as_ref().and_then(|a| a.get()) {
            self.previous = Some(last);
            self.answer = None;
        }
    }

    pub fn reduced(&mut self, proxy: &GpuProxy) -> bool {
        #[cfg(feature = "harness")]
        if let Ok(value) = std::env::var("YORI_TEST_REDUCE_MOTION") {
            return value == "1";
        }
        self.system(proxy)
    }

    #[cfg(target_os = "macos")]
    fn system(&self, _: &GpuProxy) -> bool {
        objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
    }

    #[cfg(windows)]
    fn system(&self, _: &GpuProxy) -> bool {
        use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW};
        let mut enabled = 1i32;
        // SAFETY: SPI_GETCLIENTAREAANIMATION writes one BOOL to this pointer.
        let ok = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut enabled).cast(), 0) };
        ok != 0 && enabled == 0
    }

    #[cfg(target_os = "linux")]
    fn system(&mut self, proxy: &GpuProxy) -> bool {
        let answer = self.answer.get_or_insert_with(|| {
            let answer = std::sync::Arc::new(std::sync::OnceLock::new());
            let result = answer.clone();
            let proxy = proxy.clone();
            let read = move || {
                let _ = result.set(portal());
                super::event_loop::send(&proxy, super::UserEvent::Animation);
            };
            if std::thread::Builder::new().name("motion preference".into()).spawn(read).is_err() {
                let _ = answer.set(false);
            }
            answer
        });
        answer.get().copied().or(self.previous).unwrap_or(true)
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
    fn system(&self, _: &GpuProxy) -> bool {
        false
    }
}

#[cfg(target_os = "linux")]
fn portal() -> bool {
    std::process::Command::new("/usr/bin/gdbus")
        .args([
            "call",
            "--session",
            "--timeout",
            "1",
            "--dest",
            "org.freedesktop.portal.Desktop",
            "--object-path",
            "/org/freedesktop/portal/desktop",
            "--method",
            "org.freedesktop.portal.Settings.ReadOne",
            "org.freedesktop.appearance",
            "reduced-motion",
        ])
        .output()
        .is_ok_and(|out| out.status.success() && out.stdout.trim_ascii() == b"(<uint32 1>,)")
}
