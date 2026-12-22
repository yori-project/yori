//! Host-only accounting. The worker and watchdog serialize only the
//! kernel sample and phase change, never a pipe operation or disk write.
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub(super) use linux::Process;
#[cfg(target_os = "macos")]
mod darwin;
#[cfg(target_os = "macos")]
pub(super) use darwin::Process;

use std::io;
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

pub(super) const CEILING: u64 = 3600;
const IDLE: Duration = Duration::from_millis(100);
const SAMPLE: Duration = Duration::from_millis(10);

// Child ownership only reserves a numeric PID while exit is waitable.
pub(super) fn require_waitable_children() -> io::Result<()> {
    let mut action = std::mem::MaybeUninit::<libc::sigaction>::uninit();
    // SAFETY: null new disposition queries SIGCHLD without changing it.
    let action = unsafe {
        if libc::sigaction(libc::SIGCHLD, std::ptr::null(), action.as_mut_ptr()) != 0 {
            return Err(io::Error::last_os_error());
        }
        action.assume_init()
    };
    if action.sa_sigaction == libc::SIG_IGN || action.sa_flags & libc::SA_NOCLDWAIT != 0 {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(())
}

enum Phase {
    Idle(Duration),
    Active(Instant),
    Stopped,
}

struct Budget {
    phase: Phase,
    last: Duration,
}

impl Budget {
    fn transition(&mut self, event: Event, cpu: Duration, now: Instant) -> io::Result<()> {
        self.check(cpu, now)?;
        match (&self.phase, event) {
            (_, Event::Sample) => {}
            (Phase::Idle(_), Event::Begin(deadline)) if now >= deadline => return Err(io::ErrorKind::TimedOut.into()),
            (Phase::Idle(_), Event::Begin(deadline)) => self.phase = Phase::Active(deadline),
            (Phase::Active(_), Event::Reply) => self.phase = Phase::Idle(cpu),
            _ => return Err(io::ErrorKind::InvalidInput.into()),
        }
        Ok(())
    }

    fn check(&mut self, cpu: Duration, now: Instant) -> io::Result<()> {
        if cpu < self.last || cpu >= Duration::from_secs(CEILING) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        self.last = cpu;
        match self.phase {
            Phase::Idle(start) if cpu - start >= IDLE => Err(io::ErrorKind::TimedOut.into()),
            Phase::Active(deadline) if now >= deadline => Err(io::ErrorKind::TimedOut.into()),
            Phase::Stopped => Err(io::ErrorKind::BrokenPipe.into()),
            _ => Ok(()),
        }
    }
}

enum Event {
    Sample,
    Begin(Instant),
    Reply,
}

struct Watch {
    process: Process,
    budget: Mutex<Budget>,
}

impl Watch {
    fn update(&self, event: Event) -> io::Result<()> {
        let mut budget = self.budget.lock().map_err(|_| io::ErrorKind::BrokenPipe)?;
        let result = self.process.cpu().and_then(|cpu| budget.transition(event, cpu, Instant::now()));
        if let Err(error) = result {
            budget.phase = Phase::Stopped;
            return Err(error);
        }
        Ok(())
    }

    fn stop(&self) {
        if let Ok(mut budget) = self.budget.lock() {
            budget.phase = Phase::Stopped;
        }
        if let Err(error) = self.process.kill()
            && error.raw_os_error() != Some(libc::ESRCH)
        {
            eprintln!("yori-app: cannot stop panel process: {error}");
        }
    }
}

// Even an unwinding supervisor must stop its guest before it exits.
struct Worker(Arc<Watch>);

impl Drop for Worker {
    fn drop(&mut self) {
        self.0.stop();
    }
}

impl Worker {
    fn run(self, ready: mpsc::Sender<()>, stop: mpsc::Receiver<()>) {
        if self.0.update(Event::Sample).is_err() || ready.send(()).is_err() {
            return;
        }
        while let Err(mpsc::RecvTimeoutError::Timeout) = stop.recv_timeout(SAMPLE) {
            if self.0.update(Event::Sample).is_err() {
                break;
            }
        }
    }
}

pub(super) struct Guard {
    watch: Arc<Watch>,
    stop: mpsc::Sender<()>,
    thread: Option<thread::JoinHandle<()>>,
}

impl Guard {
    pub(super) fn start(process: Process) -> io::Result<Self> {
        let watch = Arc::new(Watch {
            process,
            budget: Mutex::new(Budget { phase: Phase::Idle(Duration::ZERO), last: Duration::ZERO }),
        });
        let (ready, started) = mpsc::channel();
        let (stop, rx) = mpsc::channel();
        let worker = Worker(watch.clone());
        let thread = thread::Builder::new().name("panel-cpu".into()).spawn(move || worker.run(ready, rx))?;
        let guard = Self { watch, stop, thread: Some(thread) };
        started.recv_timeout(super::WITHIN).map_err(|_| io::ErrorKind::BrokenPipe)?;
        Ok(guard)
    }

    #[cfg(all(test, target_os = "linux"))]
    pub(super) fn interrupt(&self) {
        self.stop.send(()).unwrap();
    }

    #[cfg(test)]
    pub(super) fn last_cpu(&self) -> Duration {
        self.watch.budget.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).last
    }

    pub(super) fn stopped(&self) -> bool {
        self.thread.as_ref().is_none_or(thread::JoinHandle::is_finished) || self.watch.update(Event::Sample).is_err()
    }

    pub(super) fn exchange<T>(&self, deadline: Instant, send: impl FnOnce() -> io::Result<T>) -> io::Result<T> {
        let result = self.watch.update(Event::Begin(deadline)).and_then(|()| send()).and_then(|reply| {
            self.watch.update(Event::Reply)?;
            Ok(reply)
        });
        if result.is_err() {
            self.watch.stop();
            if Instant::now() >= deadline {
                #[cfg(test)]
                eprintln!("panel response deadline reached at {:?} total CPU", self.last_cpu());
                return Err(io::ErrorKind::TimedOut.into());
            }
        }
        result
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            eprintln!("yori-app: panel CPU supervisor failed");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_completed_exchange_resets_the_idle_budget() {
        let now = Instant::now();
        let mut budget = Budget { phase: Phase::Idle(Duration::ZERO), last: Duration::ZERO };
        let later = now + Duration::from_secs(60);
        let small = Duration::from_millis(99);
        budget.transition(Event::Sample, small, later).unwrap();
        let begin = Event::Begin(later + super::super::WITHIN);
        assert!(budget.transition(begin, IDLE, later).is_err());

        let mut budget = Budget { phase: Phase::Idle(Duration::ZERO), last: Duration::ZERO };
        budget.transition(Event::Begin(now + super::super::WITHIN), small, now).unwrap();
        let active = Duration::from_secs(2);
        budget.transition(Event::Sample, active, now).unwrap();
        assert!(budget.transition(Event::Begin(later), active, now).is_err());
        budget.transition(Event::Reply, active, now).unwrap();
        budget.transition(Event::Sample, active + small, later).unwrap();
        assert!(budget.transition(Event::Sample, active + IDLE, later).is_err());
    }

    #[test]
    fn active_work_cannot_cross_clock_regression_wall_or_emergency_limits() {
        let now = Instant::now();
        let mut budget = Budget { phase: Phase::Active(now + super::super::WITHIN), last: IDLE };
        assert!(budget.check(Duration::ZERO, now).is_err());
        assert!(budget.check(Duration::from_secs(3600), now).is_err());
        assert!(budget.transition(Event::Reply, IDLE, now + super::super::WITHIN).is_err());
    }
}
