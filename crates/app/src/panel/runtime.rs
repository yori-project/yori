//! A local guest receives only the current panel's bounded protocol.
mod approval;
mod cache;
mod cpu;
mod discovery;
#[cfg(target_os = "linux")]
mod filter;
#[cfg(any(feature = "harness", test))]
mod fixture;
mod github;
mod handover;
#[cfg(target_os = "linux")]
mod launch;
#[cfg(target_os = "macos")]
pub(crate) mod mac;
mod registry;
pub(super) use discovery::inspect_choice;
pub(super) use registry::browse;
mod pipe;
mod portable;
mod runner;
pub(super) mod signed;
mod storage;
pub(crate) use discovery::names;
pub(super) use discovery::{BAD_CACHE, clear_index, inspect};
#[cfg(all(test, target_os = "linux"))]
mod cpu_tests;
#[cfg(all(test, target_os = "linux"))]
mod tests;
#[cfg(any(test, target_os = "macos"))]
mod trust;

use super::session::{Draft, Latest, Work};
use super::{
    package::Package,
    protocol::{Request, Snapshot, View},
};
use std::{
    io,
    process::Child,
    sync::mpsc,
    time::{Duration, Instant},
};

const WITHIN: Duration = Duration::from_secs(5);
#[cfg(target_os = "linux")]
const BWRAP: &str = "/usr/bin/bwrap";

pub(super) fn remove_cache(p: &Package) -> storage::Result<()> {
    let _lease = discovery::lease(&p.repository)?;
    uninstall(p)
}
fn uninstall(p: &Package) -> storage::Result<()> {
    let dir = cache::directory(p)?;
    discovery::remove(p)?;
    cache::remove(&dir)
}
struct Sandbox(Child, Option<cpu::Guard>, #[cfg(target_os = "linux")] std::fs::File);

#[cfg(target_os = "linux")]
type Endpoint = Sandbox;
#[cfg(target_os = "macos")]
use mac::supervisor::Supervisor as Endpoint;

// No work can be submitted before the first view. Disconnection is cancellation.
fn opening(requests: &mpsc::Receiver<Work>) -> storage::Result<()> {
    match requests.try_recv() {
        Err(mpsc::TryRecvError::Empty) => Ok(()),
        _ => Err("Panel closed before opening"),
    }
}

impl Sandbox {
    #[cfg(target_os = "linux")]
    fn stopped(&self) -> bool {
        self.check_running().is_err()
    }
    fn check_running(&self) -> storage::Result<()> {
        if self.1.as_ref().is_none_or(cpu::Guard::stopped) { Err("Panel process stopped") } else { Ok(()) }
    }
}

impl Endpoint {
    fn open(
        &mut self,
        p: &Package,
        current: &mut Snapshot,
        store: Option<&storage::store::Store>,
        requests: &mpsc::Receiver<Work>,
    ) -> storage::Result<View> {
        let view = approval::guard(p, || {
            opening(requests)?;
            self.turn(current.opening()?, Instant::now() + WITHIN)
        })?;
        current.accept(&view)?;
        if let Some(previous) = approval::guard(p, || {
            opening(requests)?;
            self.check_running()?;
            discovery::activate(p, store)
        })? && cache::directory(&previous).and_then(|dir| cache::remove(&dir)).is_err()
        {
            // The durable index already selects the new release. Never roll it back for a cleanup failure.
            eprintln!("yori-app: could not remove a superseded panel executable");
        }
        Ok(view)
    }
}

impl Sandbox {
    #[cfg(target_os = "linux")]
    fn start(package: &Package, requests: &mpsc::Receiver<Work>) -> storage::Result<Self> {
        if package.portable() {
            // Downloading can be slow. Never hold the policy lock across it.
            let directory = cache::directory(package)?;
            portable::install(&directory, package)?;
            let module = portable::module(&directory, package)?;
            return approval::guard(package, || {
                opening(requests)?;
                portable::launch(&module)
            });
        }
        let bytes = cache::executable(package)?;
        approval::guard(package, || {
            opening(requests)?;
            Self::launch(&bytes, BWRAP).map_err(|_| "cannot start panel isolation")
        })
    }

    #[cfg(target_os = "linux")]
    fn launch(bytes: &[u8], launcher: &str) -> io::Result<Self> {
        launch::launch(bytes, launcher)
    }
    #[cfg(target_os = "macos")]
    fn prepare(child: Child) -> io::Result<Self> {
        let mut sandbox = Self(child, None);
        pipe::nonblocking(&sandbox.0)?;
        sandbox.1 = Some(cpu::Guard::start(cpu::Process::new(sandbox.0.id())?)?);
        Ok(sandbox)
    }
    fn exchange(&mut self, request: &[u8], deadline: Instant) -> io::Result<Vec<u8>> {
        let guard = self.1.as_ref().ok_or(io::ErrorKind::BrokenPipe)?;
        guard.exchange(deadline, || pipe::exchange(&mut self.0, request, deadline))
    }
}

impl Endpoint {
    fn submit(
        &mut self,
        request: Request,
        current: &mut Snapshot,
        store: Option<&storage::store::Store>,
    ) -> storage::Result<View> {
        let view = self.turn(request, Instant::now() + WITHIN)?;
        current.accept(&view)?;
        if let Some(store) = store {
            store.save(current)?;
        }
        Ok(view)
    }

    fn turn(&mut self, request: Request, deadline: Instant) -> Result<View, &'static str> {
        let mut line = serde_json::to_vec(&request).map_err(|_| "cannot encode panel request")?;
        line.push(b'\n');
        let reply = self.exchange(&line, deadline).map_err(|_| "panel stopped or isolation unavailable")?;
        View::parse(&reply, request.turn)
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        // No sampler may reference the child once reaping begins.
        drop(self.1.take());
        #[cfg(target_os = "linux")]
        launch::stop(&self.2, &mut self.0);
        #[cfg(target_os = "macos")]
        terminate(&mut self.0);
    }
}

// Reserve part of the shutdown budget for reaping, even after a full turn.
const REAP_WINDOW: Duration = Duration::from_millis(250);

fn terminate(child: &mut Child) {
    if let Err(error) = child.kill() {
        eprintln!("yori-app: cannot stop panel process: {error}");
    }
    if let Err(error) = reap(child, Instant::now() + REAP_WINDOW) {
        eprintln!("yori-app: cannot confirm panel process exit: {error}");
    }
}

fn reap(child: &mut Child, deadline: Instant) -> io::Result<()> {
    while child.try_wait()?.is_none() {
        if Instant::now() >= deadline {
            return Err(io::ErrorKind::TimedOut.into());
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    Ok(())
}

pub(super) fn serve(
    package: &Package,
    requests: mpsc::Receiver<Work>,
    latest: Latest,
    send: impl Fn(View) -> bool,
) -> Result<(), &'static str> {
    opening(&requests)?;
    let _lease = discovery::preflight(package)?;
    approval::revalidate(package)?;
    let mut panel = Active::start(package, &requests)?;
    let view = panel.sandbox.open(package, &mut panel.current, panel.store.as_ref(), &requests)?;
    panel.run(view, requests, latest, send)
}

struct Active<'a> {
    sandbox: Endpoint,
    current: Snapshot,
    store: Option<storage::store::Store>,
    #[cfg(target_os = "macos")]
    installed: mac::Installed<'a>,
    #[cfg(target_os = "linux")]
    package: &'a Package,
}

impl<'a> Active<'a> {
    fn start(package: &'a Package, requests: &mpsc::Receiver<Work>) -> storage::Result<Self> {
        #[cfg(target_os = "macos")]
        let installed = mac::Installed::open(package, requests)?;
        if !package.runs_here() {
            return Err(discovery::INCOMPATIBLE);
        }
        opening(requests)?;
        let (store, current) = storage::store::Store::open(package)?;
        #[cfg(target_os = "linux")]
        let sandbox = Sandbox::start(package, requests)?;
        #[cfg(target_os = "macos")]
        let sandbox = installed.launch(requests)?;
        Ok(Self {
            sandbox,
            current,
            store,
            #[cfg(target_os = "macos")]
            installed,
            #[cfg(target_os = "linux")]
            package,
        })
    }

    fn run(
        mut self,
        view: View,
        requests: mpsc::Receiver<Work>,
        latest: Latest,
        send: impl Fn(View) -> bool,
    ) -> storage::Result<()> {
        // Sent whatever the guest does next: it says that the release is installed.
        if !send(view) {
            return Ok(());
        }
        loop {
            self.sandbox.check_running()?;
            let stopped = || self.sandbox.stopped();
            match next_action(&requests, &latest, &mut self.current, &mut self.store, stopped)? {
                Some(Work::Submit(request)) => {
                    let view = self.sandbox.submit(request, &mut self.current, self.store.as_ref())?;
                    self.sandbox.check_running()?;
                    if !send(view) {
                        return Ok(());
                    }
                }
                Some(Work::Remove) => return self.remove(),
                Some(Work::SaveDraft | Work::RevokeStorage) => unreachable!(),
                None => return Ok(()),
            }
        }
    }

    fn remove(self) -> storage::Result<()> {
        drop(self.sandbox);
        #[cfg(target_os = "macos")]
        self.installed.remove()?;
        #[cfg(target_os = "linux")]
        uninstall(self.package)?;
        Err(super::delivery::REMOVED)
    }
}

fn next_action(
    requests: &mpsc::Receiver<Work>,
    latest: &Latest,
    current: &mut Snapshot,
    store: &mut Option<storage::store::Store>,
    stopped: impl Fn() -> bool,
) -> Result<Option<Work>, &'static str> {
    loop {
        match requests.recv_timeout(Duration::from_millis(250)) {
            Ok(Work::SaveDraft) => save_latest(latest, current, store.as_ref())?,
            Ok(Work::RevokeStorage) => *store = None,
            Ok(Work::Submit(_)) if stopped() => break,
            Ok(work) => return dispatch(work, current, store.as_ref()),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(None),
        }
        if stopped() {
            break;
        }
    }
    drain_stopped(requests, latest, current, store)
}

fn save_latest(latest: &Latest, current: &mut Snapshot, store: Option<&storage::store::Store>) -> storage::Result<()> {
    let draft = std::mem::take(&mut *latest.lock().map_err(|_| "panel draft unavailable")?);
    save_draft(draft, current, store)
}

fn dispatch(work: Work, current: &Snapshot, store: Option<&storage::store::Store>) -> storage::Result<Option<Work>> {
    if let Work::Submit(request) = &work
        && store.is_some()
        && current.fields != request.fields
    {
        return Err("panel draft changed before dispatch");
    }
    Ok(Some(work))
}

// Close admission atomically with taking the last accepted edit. A save
// or a timeout can race another enqueue. Never hold the lock during I/O.
fn drain_stopped(
    requests: &mpsc::Receiver<Work>,
    latest: &Latest,
    current: &mut Snapshot,
    store: &mut Option<storage::store::Store>,
) -> storage::Result<Option<Work>> {
    let mut draft = {
        let mut slot = latest.lock().map_err(|_| "panel draft unavailable")?;
        std::mem::replace(&mut *slot, Draft::Closed)
    };
    for work in requests.try_iter() {
        match work {
            Work::SaveDraft => save_draft(std::mem::take(&mut draft), current, store.as_ref())?,
            Work::RevokeStorage => *store = None,
            Work::Remove => return Ok(Some(Work::Remove)),
            Work::Submit(_) => break,
        }
    }
    Err("Panel process stopped")
}

fn save_draft(draft: Draft, current: &mut Snapshot, store: Option<&storage::store::Store>) -> storage::Result<()> {
    let Draft::Queued(fields) = draft else { return Err("panel draft unavailable") };
    current.fields = fields;
    if let Some(store) = store {
        store.save(current)?;
    }
    Ok(())
}
