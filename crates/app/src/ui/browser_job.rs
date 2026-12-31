//! Windows Job Object lifecycle for `YoriBrowser` child processes (T10h.7).
//!
//! Assigns each spawned `YoriBrowser.exe` to a non-inheritable Job Object with
//! `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` so that even if `Yori.exe` is killed
//! abruptly, Windows terminates the browser and every renderer/GPU child.

use std::process::{Child, Command};

#[cfg(windows)]
pub(super) struct ChildJob(*mut std::ffi::c_void);

#[cfg(not(windows))]
pub(super) struct ChildJob;

/// Apply platform-specific spawn flags (no console window on Windows).
pub(super) fn configure_command(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = cmd;
}

/// Attach `child` to a kill-on-close Job Object on Windows.
pub(super) fn attach(child: &Child) -> Option<ChildJob> {
    #[cfg(windows)]
    {
        attach_windows(child)
    }
    #[cfg(not(windows))]
    {
        let _ = child;
        Some(ChildJob)
    }
}

#[cfg(windows)]
impl Drop for ChildJob {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: `self.0` is a valid Job Object handle owned exclusively by `ChildJob`.
            unsafe {
                win32::CloseHandle(self.0);
            }
        }
    }
}

#[cfg(windows)]
fn attach_windows(child: &Child) -> Option<ChildJob> {
    use std::os::windows::io::AsRawHandle;
    const JOB_OBJECT_EXTENDED_LIMIT_INFORMATION: u32 = 9;
    const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: u32 = 0x0000_2000;
    // SAFETY: Standard Win32 Job Object setup with a null (non-inheritable) security descriptor.
    unsafe {
        let job = win32::CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if job.is_null() {
            return None;
        }
        let mut info: win32::JobObjectExtendedLimitInformation = std::mem::zeroed();
        info.basic.limit_flags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let ok = win32::SetInformationJobObject(
            job,
            JOB_OBJECT_EXTENDED_LIMIT_INFORMATION,
            (&raw const info).cast(),
            std::mem::size_of::<win32::JobObjectExtendedLimitInformation>() as u32,
        );
        if ok == 0 {
            win32::CloseHandle(job);
            return None;
        }
        if win32::AssignProcessToJobObject(job, child.as_raw_handle().cast()) == 0 {
            win32::CloseHandle(job);
            return None;
        }
        Some(ChildJob(job))
    }
}

#[cfg(windows)]
mod win32 {
    use std::ffi::c_void;

    #[repr(C)]
    pub(super) struct JobObjectBasicLimitInformation {
        pub(super) per_process_user_time_limit: i64,
        pub(super) per_job_user_time_limit: i64,
        pub(super) limit_flags: u32,
        pub(super) minimum_working_set_size: usize,
        pub(super) maximum_working_set_size: usize,
        pub(super) active_process_limit: u32,
        pub(super) affinity: usize,
        pub(super) priority_class: u32,
        pub(super) scheduling_class: u32,
    }

    #[repr(C)]
    pub(super) struct JobObjectExtendedLimitInformation {
        pub(super) basic: JobObjectBasicLimitInformation,
        pub(super) io_info: [u64; 6],
        pub(super) process_memory_limit: usize,
        pub(super) job_memory_limit: usize,
        pub(super) peak_process_memory_used: usize,
        pub(super) peak_job_memory_used: usize,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        pub(super) fn CreateJobObjectW(attrs: *const c_void, name: *const u16) -> *mut c_void;
        pub(super) fn SetInformationJobObject(job: *mut c_void, class: u32, info: *const c_void, len: u32) -> i32;
        pub(super) fn AssignProcessToJobObject(job: *mut c_void, process: *mut c_void) -> i32;
        pub(super) fn CloseHandle(handle: *mut c_void) -> i32;
    }
}
