//! What Add a machine's card asks of the client crate: the machines nearby as
//! this machine's daemon tells them while the card is open (looked at once
//! with the card closed), pairing (with a machine
//! nearby, or one anywhere by its `y1:` address; this machine's window, for
//! anywhere when it uses a relay), a pasted key, what an SSH run
//! needs, and reading that run's events file as it grows. Every call goes to
//! the client of this machine's daemon, which does the pairing and the
//! recording itself (the CLI's `yori pair` and `yori machines add` ask it
//! the same); this only passes on the person's answers and says what came
//! back.
//!
//! Each pairing is a task of its own owning its [`yori_client::Pairing`]:
//! it says each event and passes on each answer, and dropping it (on
//! `Stop`, or when the bridge ends) closes a window or drops a dial,
//! which records nothing. Each run being followed is a task too, reading
//! its file every [`FOLLOW_EVERY`] until told its terminal has ended.

use super::answers::as_sent;
use super::{Notice, Notify};
use crate::language::messages::{connect, refusals};
use crate::language::{Said, Theirs};
use crate::model::connect::NotLooking;
use crate::model::connect::{
    ConnectEffect, ConnectNotice, EventLines, FOLLOW_EVERY, MAX_SSH_CONFIG, NEARBY_WAIT, RunEvent, TEST_CONNECT,
    ssh_hosts, test_connect,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;
use yori_client::{Client, NearbyEvent, Options, PairWith};

/// The pairings under way, by the model's id; the watch of the machines
/// nearby (or the one look made with the card closed); the runs being
/// followed.
#[derive(Default)]
pub(super) struct Pairings {
    live: HashMap<u64, (mpsc::UnboundedSender<bool>, JoinHandle<()>)>,
    look: Option<JoinHandle<()>>,
    follow: HashMap<u64, (Option<oneshot::Sender<()>>, JoinHandle<()>)>,
}

impl Drop for Pairings {
    fn drop(&mut self) {
        for (_, (_, task)) in self.live.drain() {
            task.abort();
        }
        for (_, (_, task)) in self.follow.drain() {
            task.abort();
        }
        if let Some(look) = self.look.take() {
            look.abort();
        }
    }
}

impl Pairings {
    /// Carry out `effect` on `here`, the client of this machine's daemon
    /// (`None` while it can't be reached: each ask is answered at once,
    /// saying so, and nothing is kept for later).
    pub(super) fn run(
        &mut self,
        effect: ConnectEffect,
        here: Option<Arc<Client>>,
        options: &Options,
        notify: &Notify,
        tasks: &mut Vec<JoinHandle<()>>,
    ) {
        self.live.retain(|_, (_, task)| !task.is_finished());
        self.follow.retain(|_, (_, task)| !task.is_finished());
        let notify = notify.clone();
        let unconnected = || Said::from(refusals::not_connected());
        match effect {
            ConnectEffect::WatchNearby => {
                // One watch at a time; dropping one (here, or on
                // `StopLooking`) ends the daemon's looking.
                if let Some(old) = self.look.take() {
                    old.abort();
                }
                self.look = Some(tokio::spawn(async move {
                    let say = async |notice| notify.send(Notice::Connect(notice)).await;
                    let Some(here) = here else { return say(ConnectNotice::NearbyEnded(unconnected().into())).await };
                    let mut watch = match here.watch_nearby() {
                        Ok(watch) => watch,
                        Err(e) => return say(ConnectNotice::NearbyEnded(NotLooking::told(e.to_string()))).await,
                    };
                    while let Some(event) = watch.next().await {
                        say(told(event)).await;
                    }
                }));
            }
            ConnectEffect::LookNearby => {
                // One look at a time: a new one replaces one under way.
                if let Some(old) = self.look.take() {
                    old.abort();
                }
                self.look = Some(tokio::spawn(async move {
                    let found = match here {
                        None => Err(unconnected().into()),
                        Some(here) => match tokio::time::timeout(NEARBY_WAIT, here.nearby()).await {
                            Ok(found) => found.map_err(|e| NotLooking::told(e.to_string())),
                            Err(_) => Err(Said::from(connect::expired(Theirs::number(NEARBY_WAIT.as_secs()))).into()),
                        },
                    };
                    notify.send(Notice::Connect(ConnectNotice::Nearby(found))).await;
                }));
            }
            ConnectEffect::StopLooking => {
                if let Some(look) = self.look.take() {
                    look.abort();
                }
            }
            ConnectEffect::Prepare => tasks.push(prepare_effect(here, options.clone(), notify)),
            ConnectEffect::Pair { id, address, fingerprint } => {
                let Some(here) = here else { return ended(id, notify, tasks) };
                let with = PairWith { fingerprint, ..PairWith::default() };
                self.start(id, notify, async move { here.pair(&address, with).await });
            }
            ConnectEffect::OpenWindow { id } => self.open_window_effect(id, here, notify, tasks),
            ConnectEffect::Answer { id, yes } => {
                if let Some((tx, _)) = self.live.get(&id) {
                    let _ = tx.send(yes);
                }
            }
            ConnectEffect::Stop { id } => {
                if let Some((_, task)) = self.live.remove(&id) {
                    task.abort();
                }
            }
            ConnectEffect::Add { key, name, addresses } => tasks.push(tokio::spawn(async move {
                let added = match here {
                    Some(here) => here.add_machine(&key, &name, &addresses).await.map_err(as_sent),
                    None => Err(unconnected()),
                };
                notify.send(Notice::Connect(ConnectNotice::Added(added))).await;
            })),
            ConnectEffect::Follow { run, file } => {
                let (stop, stopped) = oneshot::channel();
                let task = tokio::spawn(follow(run, file, stopped, notify));
                self.follow.insert(run, (Some(stop), task));
            }
            ConnectEffect::Unfollow { run } => match self.follow.get_mut(&run).and_then(|(stop, _)| stop.take()) {
                Some(stop) => {
                    let _ = stop.send(());
                }
                // Not followed (any more): nothing more comes.
                None => tasks.push(tokio::spawn(async move {
                    notify.send(Notice::Connect(ConnectNotice::Run { run, events: Vec::new(), last: true })).await;
                })),
            },
        }
    }

    /// Open an incoming pairing window unless this device runs in remote-only
    /// mode (where it binds no inbound listener).
    fn open_window_effect(
        &mut self,
        id: u64,
        here: Option<Arc<Client>>,
        notify: Notify,
        tasks: &mut Vec<JoinHandle<()>>,
    ) {
        let Some(here) = here else { return ended(id, notify, tasks) };
        if here.is_daemonless() {
            tasks.push(tokio::spawn(async move {
                let why = refusals::pair_from_here().into();
                notify.send(Notice::Connect(ConnectNotice::PairingEnded { id, why })).await;
            }));
            return;
        }
        self.start(id, notify.clone(), open_window(here, id, notify));
    }

    /// A pairing's task: `open` it, then say each event and pass on each
    /// answer until nothing more comes.
    fn start(
        &mut self,
        id: u64,
        notify: Notify,
        open: impl Future<Output = Result<yori_client::Pairing, yori_client::Error>> + Send + 'static,
    ) {
        let (tx, mut answers) = mpsc::unbounded_channel::<bool>();
        let task = tokio::spawn(async move {
            let mut pairing = match open.await {
                Ok(p) => p,
                Err(e) => {
                    let why = connect::cant_pair(as_sent(e)).into();
                    notify.send(Notice::Connect(ConnectNotice::PairingEnded { id, why })).await;
                    return;
                }
            };
            loop {
                // Both arms are cancel-safe: a channel's `recv`, and the
                // pairing's `next`, which is one.
                tokio::select! {
                    event = pairing.next() => match event {
                        Some(event) => notify.send(Notice::Connect(ConnectNotice::Pairing { id, event })).await,
                        None => break,
                    },
                    Some(yes) = answers.recv() => {
                        if let Err(e) = pairing.confirm(yes) {
                            let why = connect::answer_failed(as_sent(e)).into();
                            notify.send(Notice::Connect(ConnectNotice::PairingEnded { id, why })).await;
                        }
                    }
                }
            }
            let why = connect::pairing_ended().into();
            notify.send(Notice::Connect(ConnectNotice::PairingEnded { id, why })).await;
        });
        self.live.insert(id, (tx, task));
    }
}

/// Read local SSH config, locate `yori` (when a local daemon is in use), and
/// fetch this device's public key for the Add a machine card.
fn prepare_effect(here: Option<Arc<Client>>, options: Options, notify: Notify) -> JoinHandle<()> {
    tokio::spawn(async move {
        let hosts = tokio::task::spawn_blocking(read_ssh_config).await.unwrap_or_default();
        let stand_in = test_connect(std::env::var_os(TEST_CONNECT));
        let device_key = match &here {
            Some(here) => here.device_key().await.ok(),
            None => None,
        };
        let yori = match here {
            _ if stand_in.is_some() => stand_in,
            Some(ref here) if !here.is_daemonless() => options.find_yori().await,
            _ => None,
        };
        notify.send(Notice::Connect(ConnectNotice::Prepared { hosts, yori, device_key })).await;
    })
}

/// This machine's pairing window `id`: for
/// anywhere when it uses a relay, else for its networks, as before. A
/// window for anywhere refused (its relay can't be reached) is one for its
/// networks too: the card then says what it says on a machine without
/// one. Which it is is said before any of its news.
async fn open_window(here: Arc<Client>, id: u64, notify: Notify) -> Result<yori_client::Pairing, yori_client::Error> {
    let window = match here.home_relay() {
        Some(Ok(_)) => match here.open_pairing_anywhere().await {
            Ok(window) => window,
            Err(_) => here.open_pairing().await?,
        },
        Some(Err(_)) | None => here.open_pairing().await?,
    };
    let anywhere = window.anywhere().map(str::to_string);
    notify.send(Notice::Connect(ConnectNotice::WindowOpened { id, anywhere, ends: window.ends() })).await;
    Ok(window)
}

/// A pairing asked for while this machine's daemon can't be reached.
fn ended(id: u64, notify: Notify, tasks: &mut Vec<JoinHandle<()>>) {
    tasks.push(tokio::spawn(async move {
        let why = refusals::not_connected().into();
        notify.send(Notice::Connect(ConnectNotice::PairingEnded { id, why })).await;
    }));
}

/// Follow run `run`'s events file: read what it grew by every
/// [`FOLLOW_EVERY`] and say its events, until `stopped` (its terminal
/// ended); then read it to its end, say that with the last word, and
/// remove it (the app's own file, made for this run).
async fn follow(run: u64, file: PathBuf, mut stopped: oneshot::Receiver<()>, notify: Notify) {
    let mut at = 0u64;
    let mut lines = EventLines::default();
    loop {
        let last = tokio::select! {
            _ = tokio::time::sleep(FOLLOW_EVERY) => false,
            _ = &mut stopped => true,
        };
        let events = read_more(&file, &mut at, &mut lines);
        if !events.is_empty() || last {
            notify.send(Notice::Connect(ConnectNotice::Run { run, events, last })).await;
        }
        if last {
            let _ = std::fs::remove_file(&file);
            return;
        }
    }
}

/// The events `file` has after byte `at` (which moves on to its end); none
/// while it isn't there yet. At most 1 MiB a read.
fn read_more(file: &Path, at: &mut u64, lines: &mut EventLines) -> Vec<RunEvent> {
    use std::io::{Read as _, Seek as _, SeekFrom};
    let Ok(mut f) = std::fs::File::open(file) else { return Vec::new() };
    if f.seek(SeekFrom::Start(*at)).is_err() {
        return Vec::new();
    }
    let mut bytes = Vec::new();
    match f.take(1 << 20).read_to_end(&mut bytes) {
        Ok(n) => *at += n as u64,
        Err(_) => return Vec::new(),
    }
    lines.feed(&bytes)
}

/// The hosts of this machine's `~/.ssh/config` (at most
/// [`MAX_SSH_CONFIG`] of it), for suggestions; none without one.
fn read_ssh_config() -> Vec<String> {
    use std::io::Read as _;
    let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) else { return Vec::new() };
    let path = std::path::Path::new(&home).join(".ssh").join("config");
    let Ok(file) = std::fs::File::open(path) else { return Vec::new() };
    let mut text = String::new();
    if file.take(MAX_SSH_CONFIG).read_to_string(&mut text).is_err() {
        return Vec::new();
    }
    ssh_hosts(&text)
}

/// What a watch's `event` is to the card.
fn told(event: NearbyEvent) -> ConnectNotice {
    match event {
        NearbyEvent::Watching => ConnectNotice::NearbyWatching,
        NearbyEvent::Found(machine) => ConnectNotice::NearbyFound(machine),
        NearbyEvent::Gone(fingerprint) => ConnectNotice::NearbyGone(fingerprint),
        NearbyEvent::Away => ConnectNotice::NearbyAway,
        NearbyEvent::Ended(why) => ConnectNotice::NearbyEnded(NotLooking::told(why)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;

    #[test]
    fn a_watch_that_ended_says_why_and_one_away_is_said_so() {
        // A daemon that refused (`lan = false`): said as it came.
        let ended = NearbyEvent::Ended("lan = false".into());
        assert!(
            matches!(told(ended), ConnectNotice::NearbyEnded(why) if why.lan_off && why.why.in_english() == "lan = false")
        );
        assert!(matches!(told(NearbyEvent::Away), ConnectNotice::NearbyAway));
        assert!(matches!(told(NearbyEvent::Watching), ConnectNotice::NearbyWatching));
    }

    #[test]
    fn a_runs_file_is_read_as_it_grows_a_line_at_a_time() {
        let dir = std::env::temp_dir().join(format!("yori-app-follow-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("connect-1.events");
        let _ = std::fs::remove_file(&file);
        let (mut at, mut lines) = (0, EventLines::default());
        assert!(read_more(&file, &mut at, &mut lines).is_empty(), "not there yet");
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&file).unwrap();
        f.write_all(b"{\"event\":\"reaching\",\"dest\":\"deploy@build\",\"host\":\"build\",\"port\":22}\n{\"event\":\"question\",")
            .unwrap();
        f.flush().unwrap();
        assert_eq!(read_more(&file, &mut at, &mut lines), [RunEvent::Reaching { dest: "deploy@build".into() }]);
        assert!(read_more(&file, &mut at, &mut lines).is_empty(), "nothing new: the half line waits");
        f.write_all(b"\"id\":\"go-on\",\"text\":\"Go on?\"}\n").unwrap();
        f.flush().unwrap();
        assert_eq!(
            read_more(&file, &mut at, &mut lines),
            [RunEvent::Question { id: "go-on".into(), text: "Go on?".into() }]
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
