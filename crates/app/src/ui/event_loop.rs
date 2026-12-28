//! Running the app: the paths and config read once, the client thread,
//! the fonts and the window opened, then winit's event loop until the last
//! window closes. Its own module as the app's one way in.

use super::frame_pacing::FRAME;
use super::settings_apply::font_missing;
use super::text::{Fonts, Installed};
use super::user_event::UserEvent;
use super::{
    App, chosen_theme, echo, input, link_opener, notify, platform, reopen, scene, sound, system_sounds, terminal, text,
    usage, windows,
};
use crate::automation;
use crate::bridge::Bridge;
use crate::config::{self, Config};
use crate::language::Languages;
use crate::language::Said;
use crate::language::messages::refusals;
use crate::model::keymap::Platform;
use crate::model::persist;
use crate::model::viewer::SvgFonts;
use crate::model::workspace::{AgentSounds, Workspace};
use crate::paths::Paths;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use winit::event_loop::{ControlFlow, EventLoop, EventLoopProxy};
use yori_vt::{KeyEncoder, MouseEncoder};

/// Run the app until its window closes. The error says why it couldn't.
pub fn run() -> Result<(), String> {
    let paths = Paths::from_env();
    paths.make_app_home().map_err(|e| format!("making {}: {e}", paths.app_home.display()))?;
    let platform = Platform::current();
    // The config folder, read once before the window opens; from then on
    // its own thread watches it (`config.rs`).
    let loaded = config::load(&paths, platform, &config::Last::default());
    let settings = loaded.settings.clone();
    let (theme, theme_problems) = chosen_theme::resolve(&settings.theme, None, &loaded.themes);
    for p in loaded.problems.iter().chain(&theme_problems) {
        eprintln!("yori-app: {}", Languages::english(p));
    }
    let mut fonts = Fonts::load(&settings.terminal_font)?;
    let font_problem = (!fonts.family(text::Face::Mono).eq_ignore_ascii_case(&settings.terminal_font))
        .then(|| font_missing(&settings.terminal_font));
    let cell = fonts.cell(settings.terminal_font_size, scene::size::LINE_HEIGHT);
    let (lock, persist::Opened { store, saved, said: mut launch_problems }) = open_state(&paths)?;
    let mut workspace = Workspace::new(loaded.keymap.clone(), saved, platform::machine_name(), paths.home.clone());
    note_test_started(&mut workspace);
    super::language_font::start_in(loaded.languages.clone(), &mut workspace, &mut fonts, &paths.app_home);
    workspace.snippets.list = loaded.snippets.clone();
    workspace.quick_actions.file = loaded.quick_actions.clone();
    workspace.quick_actions.icons = loaded.action_icons.clone();
    apply_initial_settings(&mut workspace, &settings);
    offer_system_choices(&mut workspace);
    // An SSH run's events file goes in the app's own state folder.
    workspace.connect.events_dir = Some(paths.app_home.clone());
    load_catalog(&mut workspace, &mut launch_problems);
    // The release a harness build is tested with, compared with its
    // machines in place of its own version.
    let release = std::env::var_os(crate::model::workspace::TEST_APP_RELEASE);
    if let Some(release) = crate::model::workspace::test_app_release(release) {
        eprintln!("yori-app: compares machines with release {release} (YORI_TEST_APP_RELEASE, for tests only)");
        workspace.machine_settings.compared_as = Some(release);
    }
    // Marks of the person's own, over the catalog's.
    workspace.own_icons = crate::model::own_icons::OwnIcons::new(paths.config.join(crate::model::own_icons::FOLDER));
    let (_, problems) = workspace.own_icons.apply(&mut workspace.catalog);
    for why in problems {
        eprintln!("yori-app: {}", Languages::english(&why));
        launch_problems.push(why);
    }
    // What each machine last said, shown dimmed until it answers.
    let machines = crate::model::cache::folder(&paths.app_home);
    workspace.show_cached(crate::model::cache::load(&machines));
    let cache =
        crate::model::cache::Writer::start(machines).map_err(|e| format!("starting the cache's writer: {e}"))?;
    let key_encoder = KeyEncoder::new().map_err(|e| format!("starting the key encoder: {e}"))?;
    let mouse_encoder = MouseEncoder::new().map_err(|e| format!("starting the mouse encoder: {e}"))?;

    let background = std::env::var_os("YORI_APP_BACKGROUND").is_some_and(|v| v == "1");
    let event_loop = build_event_loop(background)?;
    let proxy = Arc::new(Mutex::new(event_loop.create_proxy()));
    let saver = start_saver(store, &proxy)?;
    let server = start_automation(&paths, &proxy)?;
    wake_for_fonts(&mut fonts, &proxy);
    let config = start_config(&paths, platform, loaded.last(), &proxy)?;
    let settings_file = config_file_shown(&paths, "settings.toml");
    let snippets_file = config_file_shown(&paths, crate::model::snippets::FILE);
    let quick_actions_file = config_file_shown(&paths, crate::model::quick_actions::FILE);
    let bridge = start_bridge(&paths, Installed::of(&fonts).for_svg(), &proxy)?;
    let notifier = notifier_to(proxy.clone());
    let reporting = usage::Reporting::start(proxy.clone(), &paths, &settings);
    // The cursor stops blinking this long after the last output or input:
    // `blink_for` in the timer table (30 s).
    let blink_for = yori_proto::timers::get().blink_for;
    let workspace_current = workspace.layout.current();
    let mut app = App {
        workspace,
        theme,
        settings,
        fonts,
        cell,
        platform,
        browser_host: super::browser_host::BrowserHost::new(paths.app_home.clone(), proxy.clone()),
        paths,
        bridge,
        instance: None,
        gpu: None,
        modifiers: input::ModifierState::default(),
        locks: None,
        app_keys: HashSet::new(),
        key_encoder,
        mouse_encoder,
        // Opened with the window, on the display it's on.
        clipboard: Err(refusals::needs_window().into()),
        sound: sound::Sound::default(),
        links: link_opener::LinkOpener::default(),
        reopen: reopen::Reopen::new(crate::install::Exe::current().as_ref().map(|e| e.path())),
        notifier,
        proxy: proxy.clone(),
        paste_reading: false,
        focus_reported: None,
        bell_due: None,
        voice: echo::Voice::default(),
        echo_due: None,
        mic_capture: None,
        mic_capture_gen: 0,
        _mic_power: {
            let p = proxy.clone();
            super::mic::power::PowerWatcher::start(move || {
                send(&p, UserEvent::Mic(super::mic::MicUiEvent::SystemSleepOrLock));
            })
        },
        automation_request: false,
        seen_due: None,
        age_due: None,
        window_due: None,
        spin_due: None,
        edge_due: None,
        edge_at: None,
        copy_pending: None,
        last_copy: None,
        copy_due: None,
        frames: 0,
        asks: 0,
        asks_noted: 0,
        asked_by: Vec::new(),
        asked_drawn: false,
        frame_causes: VecDeque::new(),
        frame_ms: VecDeque::new(),
        wakes_at: None,
        save_due: None,
        last_save: None,
        background,
        shots: 0,
        quitting: false,
        saver,
        cache,
        refusal_due: None,
        note_due: None,
        shooting: Vec::new(),
        panel_workers: Default::default(),
        terminals: terminal::Terminals::default(),
        refresh: FRAME,
        typed: None,
        keys: VecDeque::new(),
        key_ms: VecDeque::new(),
        predicted_keys: VecDeque::new(),
        predicted_ms: VecDeque::new(),
        guess_due: None,
        resizes: std::collections::BTreeMap::new(),
        resizes_sent: 0,
        blink_epoch: Instant::now(),
        activity: Instant::now(),
        blink_due: None,
        hold_due: None,
        provisional: false,
        wheel_keys: input::Budget::default(),
        blink_for,
        exe: crate::install::Exe::current(),
        config,
        reporting,
        user_themes: Vec::new(),
        system_dark: None,
        told_option_as_alt: None,
        saving: 0,
        settings_status: None,
        font_field: None,
        theme_pick: None,
        mono_loading: false,
        launch_problems,
        saving_problem: None,
        config_problems: Vec::new(),
        theme_problems,
        font_problem,
        settings_file,
        snippets_file,
        quick_actions_file,
        snippet_press: None,
        snippet_clicks: None,
        _automation: server,
        ui_current: workspace_current,
        wins: std::collections::BTreeMap::from([(workspace_current, windows::WinUi::default())]),
        winit_ids: HashMap::new(),
        reviews: super::handover::ReviewWindows::default(),
        quit_asked: false,
        quit_since: None,
        quit_menu: None,
        titled: None,
        browser_pointer: super::browser_input::BrowserPointerState::default(),
        viewer_surfaces: HashSet::new(),
    };
    // Every pane's screen gets the theme's look, the cursor's default and
    // the answers to programs' queries.
    app.apply_config(loaded);
    app.discover_mic_devices();
    event_loop.set_control_flow(ControlFlow::Wait);
    let result = event_loop.run_app(&mut app);
    shutdown(app, result, lock)
}

/// The agent catalog, and the harness's test catalog after it (only a harness
/// build reads it). What is wrong in that is added to `launch_problems`.
fn load_catalog(workspace: &mut Workspace, launch_problems: &mut Vec<Said>) {
    let test_catalog = crate::model::catalog::test_catalog(std::env::var_os(crate::model::catalog::TEST_CATALOG));
    let (catalog, problems) = crate::model::catalog::Catalog::load(test_catalog.as_deref());
    for why in problems {
        eprintln!("yori-app: the test catalog: {why}");
        launch_problems.push(Said::AsSent(format!("the test catalog: {why}")));
    }
    workspace.catalog = catalog;
}

fn build_event_loop(background: bool) -> Result<EventLoop<UserEvent>, String> {
    let mut event_loop = EventLoop::<UserEvent>::with_user_event();
    platform::in_background(&mut event_loop, background);
    event_loop.build().map_err(|e| format!("no display: {e}"))
}

/// The saved state, once it is this app's alone: no other writes either of
/// its files from here until the lock is let go.
fn open_state(paths: &Paths) -> Result<(persist::StateLock, persist::Opened), String> {
    let lock =
        persist::StateLock::take(&paths.app_home, persist::CLOSES_WITHIN).map_err(|elsewhere| elsewhere.to_string())?;
    let opened = persist::Store::open(&paths.app_home);
    for why in &opened.said {
        eprintln!("yori-app: {}", Languages::english(why));
    }
    Ok((lock, opened))
}

/// The state's saver, telling the window what is wrong with saving.
fn start_saver(store: persist::Store, proxy: &Arc<Mutex<EventLoopProxy<UserEvent>>>) -> Result<persist::Saver, String> {
    let heard = proxy.clone();
    persist::Saver::start(store, move |problem| {
        send(&heard, UserEvent::Saving(problem));
    })
    .map_err(|e| format!("starting the saver: {e}"))
}

fn shutdown(
    mut app: App,
    result: Result<(), winit::error::EventLoopError>,
    lock: persist::StateLock,
) -> Result<(), String> {
    app.workspace.mic_turn_off(None);
    app.sync_mic();
    app.save_now();
    for thread in app.shooting.drain(..) {
        let _ = thread.join();
    }
    // Dropping the app writes the last save, stops the socket's threads
    // and removes it, and ends the client thread (every terminal keeps running).
    let reopen = std::mem::take(&mut app.reopen);
    let workers = std::mem::take(&mut app.panel_workers);
    drop(app);
    workers.finish();
    // Last of all, and before "Reopen Yori" starts the new app: it reads the
    // state, answers at the socket and runs the extensions in this one's
    // place, so nothing of this one's may be left once it has the lock.
    drop(lock);
    result.map_err(|e| format!("the window's event loop: {e}"))?;
    reopen.start_if_asked()
}

/// Where `name` is in the config folder, as the settings tab says it: from
/// `~` in the person's home folder.
fn config_file_shown(paths: &Paths, name: &str) -> String {
    let file = paths.config.join(name).display().to_string();
    match paths.home.as_ref().map(|h| h.display().to_string()).filter(|h| !h.is_empty()) {
        Some(home) if file.starts_with(&format!("{home}/")) => format!("~{}", &file[home.len()..]),
        _ => file,
    }
}

/// Only an app a test started (`YORI_TEST_STARTED`) lets a test hold its
/// listings aside.
fn note_test_started(workspace: &mut Workspace) {
    if std::env::var_os(yori_proto::test_started::TEST_STARTED_VAR).is_some() {
        workspace.started_by_a_test();
    }
}

/// What the settings tab's drop-down lists offer from the system, asked
/// once on this thread before the first window: Echo's voices and the system
/// sounds. A harness build has its own of each, so a check never depends on
/// what a machine has.
fn offer_system_choices(workspace: &mut Workspace) {
    workspace.echo.set_voices(if !workspace.echo_available() {
        Vec::new()
    } else if cfg!(feature = "harness") {
        vec![("harness.voice.one".into(), "Harness One".into()), ("harness.voice.two".into(), "Harness Two".into())]
    } else {
        echo::voices()
    });
    workspace.set_system_sounds(if cfg!(feature = "harness") {
        vec!["harness-chime".into(), "harness-ping".into()]
    } else {
        system_sounds::read()
    });
}

/// The desktop's notifications, telling the window through `proxy` when
/// one is clicked.
fn notifier_to(proxy: Arc<Mutex<EventLoopProxy<UserEvent>>>) -> notify::Notifier {
    notify::Notifier::new(Arc::new(move |heard| {
        send(&proxy, UserEvent::Notification(heard));
    }))
}

fn start_automation(
    paths: &Paths,
    proxy: &Arc<Mutex<EventLoopProxy<UserEvent>>>,
) -> Result<automation::Server, String> {
    let deliver = proxy.clone();
    automation::serve(&paths.socket(), move |request| send(&deliver, UserEvent::Automation(request)))
        .map_err(|e| e.to_string())
}

fn start_config(
    paths: &Paths,
    platform: Platform,
    last: config::Last,
    proxy: &Arc<Mutex<EventLoopProxy<UserEvent>>>,
) -> Result<Config, String> {
    let heard = proxy.clone();
    Config::start(paths.clone(), platform, last, move |notice| {
        send(&heard, UserEvent::Config(notice));
    })
    .map_err(|e| format!("watching {}: {e}", paths.config.display()))
}

/// Have a font read in the background wake the window it is for.
fn wake_for_fonts(fonts: &mut Fonts, proxy: &Arc<Mutex<EventLoopProxy<UserEvent>>>) {
    let fonts_ready = proxy.clone();
    fonts.set_wake(move || {
        send(&fonts_ready, UserEvent::Fonts);
    });
}

fn start_bridge(
    paths: &Paths,
    svg_fonts: SvgFonts,
    proxy: &Arc<Mutex<EventLoopProxy<UserEvent>>>,
) -> Result<Bridge, String> {
    let notify = proxy.clone();
    // The `yori` its launcher names, read once; that variable and YORI_BIN
    // are kept from the daemon and so from every terminal.
    let options = crate::paths::client_options(&paths.yori_home, std::env::vars_os(), crate::paths::app_dials());
    Bridge::start(options, svg_fonts, move || {
        send(&notify, UserEvent::Wake);
    })
    .map_err(|e| format!("starting the client thread: {e}"))
}

pub(super) fn send(proxy: &Mutex<EventLoopProxy<UserEvent>>, event: UserEvent) -> bool {
    proxy.lock().unwrap().send_event(event).is_ok()
}

fn apply_initial_settings(workspace: &mut Workspace, settings: &crate::model::settings::Settings) {
    workspace.local_echo = settings.local_echo;
    workspace.keep_terminals = settings.keep_terminals;
    workspace.open_links_in = settings.open_links_in;
    workspace.editor = settings.editor.clone();
    workspace.agent = settings.agent.clone();
    workspace.bell_sound = settings.bell();
    workspace.echo.voice = settings.echo_voice.clone();
    workspace.mic.device = settings.mic_device.clone();
    workspace.sounds.choices.follow(settings);
    workspace.agent_sounds = AgentSounds::from(settings);
    workspace.set_notify(settings.notify);
}
