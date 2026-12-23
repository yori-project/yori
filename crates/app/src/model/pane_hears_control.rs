//! A pane hearing who has control from a daemon the test plays: the
//! scripts `yori attach` hears in its own
//! test (`yori_client::fake::control_script`), asserted as the same
//! literal sequences there, and how the pane names its terminal in that
//! news, which those scripts don't show. Beside the pane's model rather
//! than in it, which is already long.

use super::layout::PaneId;
use super::pane::Pane;
use crate::language::InEnglish as _;
use yori_client::fake::control_script::{self, as_the_asker, as_the_driver};
use yori_client::fake::proto;
use yori_client::{ControlHow, ControlMove, Event, Person, Role, Size};

/// What one pane came to, hearing a daemon play a control script.
struct Heard {
    /// What it said of control, in order.
    news: Vec<String>,
    /// Each list of askers its card showed, in order.
    askers: Vec<Vec<String>>,
    pane: Pane,
}

/// `steps` played by a daemon, heard by a pane of `pair`.
async fn heard(steps: Vec<Vec<proto::ServerMsg>>) -> Heard {
    let mut pane = Pane::new(PaneId(1), Size::new(80, 24));
    pane.address = Some("pair".into());
    let (mut news, mut askers) = (Vec::new(), Vec::new());
    control_script::play(proto::PROTOCOL_VERSION, steps, |event| {
        let announced = pane.announced.clone();
        pane.apply(event.clone());
        if control_script::is_control_news(event) && pane.announced != announced {
            news.push(pane.announced.as_ref().map(|a| a.says.whole().in_english()).unwrap_or_default());
        }
        let names: Vec<String> = pane.askers().into_iter().map(|m| m.name.clone()).collect();
        if !names.is_empty() {
            askers.push(names);
        }
    })
    .await;
    Heard { news, askers, pane }
}

/// The pane's own naming of the terminal: before it is listed, it has no
/// address, and its news calls it "this terminal".
#[test]
fn a_pane_without_an_address_names_its_terminal_this_terminal() {
    let mut pane = Pane::new(PaneId(1), Size::new(80, 24));
    let kai = Person { name: "kai".into(), fingerprint: None, is_you: false, is_this_device: false };
    pane.apply(Event::ControlMoved(ControlMove { from: Some(kai), to: None, how: ControlHow::Released }));
    assert_eq!(pane.announced.map(|a| a.says.whole()).in_english().as_deref(), Some("nobody drives this terminal now"));
}

/// The driver's side: the same askers and news as `yori attach` says (its
/// `attach::tests`). The daemon says who is you, the order of asks and how
/// control moved.
#[tokio::test]
async fn a_pane_hears_who_has_control_as_the_driver() {
    let heard = heard(as_the_driver()).await;
    let first = heard.askers.first().map(|a| a.iter().map(String::as_str).collect::<Vec<_>>());
    assert_eq!(first.as_deref(), Some(&["mia", "kai"][..]));
    assert_eq!(heard.news, ["kai handed back: you drive", "mia asked to drive: no answer, so the ask ended"]);
    let you = heard.pane.presence.watchers.iter().filter(|m| m.is_you).count();
    assert_eq!(you, 1, "alice alone is you");
    assert!(heard.pane.is_driving());
}

/// The asker's side, and control moved every way: the same news as `yori
/// attach` says (its `attach::tests`). Who isn't known is "someone".
#[tokio::test]
async fn a_pane_hears_who_has_control_as_the_asker() {
    let heard = heard(as_the_asker()).await;
    let expected = [
        "kai said not now",
        "kai didn't answer",
        "mia drives now: you asked them instead",
        "mia handed you control: your keys go here",
        "kai took control",
        "nobody drives pair now",
        "someone said not now",
        "someone asked to drive: no answer, so the ask ended",
        "kai made you a viewer: you watch pair",
    ];
    assert_eq!(heard.news, expected);
    assert!(!heard.pane.is_driving() && heard.pane.presence.role() == Some(Role::Viewer));
}
