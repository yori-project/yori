//! The worker retains its direct child until the sampler has joined.
use std::io;
use std::time::Duration;

pub(in crate::panel::runtime) struct Process {
    pid: libc::pid_t,
    numer: u32,
    denom: u32,
}

impl Process {
    // libc exposes the system ABI, but recommends a separate Mach crate.
    #[allow(deprecated)]
    pub(in crate::panel::runtime) fn new(pid: u32) -> io::Result<Self> {
        let mut scale = libc::mach_timebase_info { numer: 0, denom: 0 };
        // SAFETY: the system writes the two fields of this local struct.
        if unsafe { libc::mach_timebase_info(&mut scale) } != 0 || scale.numer == 0 || scale.denom == 0 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(Self { pid: pid as libc::pid_t, numer: scale.numer, denom: scale.denom })
    }

    pub(in crate::panel::runtime) fn cpu(&self) -> io::Result<Duration> {
        let mut task = std::mem::MaybeUninit::<libc::proc_taskinfo>::uninit();
        let size = std::mem::size_of_val(&task) as i32;
        // SAFETY: PROC_PIDTASKINFO writes the exact task structure. Reject partial results.
        let task = unsafe {
            if libc::proc_pidinfo(self.pid, libc::PROC_PIDTASKINFO, 0, task.as_mut_ptr().cast(), size) != size {
                return Err(io::ErrorKind::InvalidData.into());
            }
            task.assume_init()
        };
        let ticks = u128::from(task.pti_total_user) + u128::from(task.pti_total_system);
        let nanos = ticks * u128::from(self.numer) / u128::from(self.denom);
        Ok(Duration::from_nanos(nanos.try_into().map_err(|_| io::ErrorKind::InvalidData)?))
    }

    pub(super) fn kill(&self) -> io::Result<()> {
        // SAFETY: only the worker can reap this child, after joining this thread.
        if unsafe { libc::kill(self.pid, libc::SIGKILL) } == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
    }
}
