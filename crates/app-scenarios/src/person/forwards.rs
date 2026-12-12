//! Forwards in the app (S-161 to S-164): a web server a person's agent runs
//! in a terminal, the port chips on its pane's bar, the forwards this
//! device's daemon holds as the app shows them (`state`'s `forwards`), and
//! the person's browser opening what the app asked it to open
//! (`links.last`) and being shown the page.
//!
//! Every machine of a run is on this host: a run's forwards listen at
//! [`forwards_listen_at`], so the browser here reaches a forward there,
//! while a server of this machine's own is at `127.0.0.1`.

use super::at_app::pane_of;
use crate::person::at_app::AppExpecting as _;
use crate::person::at_app::TheirApp as _;
use anyhow::{Context as _, Result, anyhow, bail};
use serde_json::{Value, json};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpStream;
use yori_scenario::{Expect, Machine, Person, Terminal, forwards_listen_at};

/// How long the browser waits for a page.
const PAGE_WAIT: Duration = Duration::from_secs(20);

/// How long a connection a forward was carrying may take to end once the
/// forward is stopped: at once, well under any idle timeout.
const ENDS_AT_ONCE: Duration = Duration::from_secs(5);

/// The web server's file, in its machine's home.
const WEB_SERVER: &str = "web-server.pl";

/// A web server an agent runs: it listens on a free port of `127.0.0.1`,
/// says so with its name (`web server <name> listening on
/// 127.0.0.1:<port>`), and answers each request with `hello from <name>
/// at <path>`, the path as asked, query included. A connection ended
/// under it doesn't end it, as it ends no real server: a forward stopped
/// ends the connection it was serving (S-162), and its answer then meets
/// a closed socket. Perl, which every system the scenarios run on has.
const WEB_SERVER_SCRIPT: &str = r#"use IO::Socket::INET;
$SIG{PIPE} = 'IGNORE';
my $name = shift;
my $s = IO::Socket::INET->new(LocalAddr => "127.0.0.1", LocalPort => 0, Listen => 5) or die "web server: $!\n";
$| = 1;
print "web server $name listening on 127.0.0.1:", $s->sockport, "\n";
while (my $c = $s->accept) {
    my $line = <$c>;
    my ($path) = (defined $line && $line =~ m{^GET (\S+)}) ? ($1) : ("");
    while (my $h = <$c>) { last if $h =~ /^\r?\n$/ }
    print $c "HTTP/1.0 200 OK\r\nContent-Type: text/plain\r\n\r\nhello from $name at $path\n";
    close $c;
}
"#;

/// A web server started in a terminal, as it said itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebServerInPane {
    /// Its name: what its page says it is.
    pub name: String,
    /// The port it listens at, on `127.0.0.1`.
    pub port: u16,
}

impl WebServerInPane {
    /// Its page at `path`, as it answers.
    pub fn page_at(&self, path: &str) -> String {
        format!("hello from {} at {path}", self.name)
    }
}

/// A person at a machine and the forwards the app opens for them.
pub trait ForwardSteps {
    /// Their agent starts a web server named `name` in the background in
    /// `t`, a shell on `machine` they are attached to: the server, once it
    /// says it listens.
    fn starts_a_web_server_in(
        &self,
        machine: &Machine,
        t: &Terminal,
        name: &str,
    ) -> impl Future<Output = Result<WebServerInPane>> + Send;

    /// The bar of the pane that shows `t` draws exactly the port chips
    /// `chips` (`"3000 ↗"`, `"3000 → 3001 ↗"`), then `more` (`"+2"`), or
    /// no more.
    fn sees_port_chips(&self, t: &Terminal, chips: &[String], more: Option<&str>) -> Expect<'_>;

    /// The app shows exactly `forwards`, in any order, each as `(machine,
    /// port, whether it listened there when last tried)`; and
    /// returns where each listens here, in that order.
    fn sees_forwards_in_the_app(&self, forwards: &[(&Machine, u16, bool)]) -> Expect<'_, Vec<u16>>;

    /// What the app said last of `machine`'s forwards on its card is
    /// `text`, a refusal or not.
    fn sees_the_card_say_of_forwards(&self, machine: &Machine, text: &str, refused: bool) -> Expect<'_>;

    /// Their browser opens what the app asked it to open last, a page
    /// here at `localhost` through a forward, and is shown `page`.
    fn is_shown_through_the_forward(&self, page: &str) -> impl Future<Output = Result<()>> + Send;

    /// Their browser opens what the app asked it to open last, a page of
    /// this machine's own at `localhost`, and is shown `page`.
    fn is_shown_from_this_machine(&self, page: &str) -> impl Future<Output = Result<()>> + Send;

    /// Their browser opens `localhost:<local>` by itself, the app or
    /// not, and is shown `page` through the forward there.
    fn is_shown_at(&self, local: u16, page: &str) -> impl Future<Output = Result<()>> + Send;

    /// Their browser opens a page here at `local`, through a forward, and
    /// holds the connection open without asking for anything.
    fn holds_a_connection_at(&self, local: u16) -> impl Future<Output = Result<TcpStream>> + Send;

    /// The connection held is ended by this device, at once.
    fn sees_the_held_connection_end(&self, held: TcpStream) -> impl Future<Output = Result<()>> + Send;

    /// Nothing listens at `local` here, where a forward was: a connection
    /// to it is refused.
    fn finds_nothing_listening_here_at(&self, local: u16) -> impl Future<Output = Result<()>> + Send;
}

impl ForwardSteps for Person {
    async fn starts_a_web_server_in(&self, machine: &Machine, t: &Terminal, name: &str) -> Result<WebServerInPane> {
        self.writes_file(machine, WEB_SERVER, WEB_SERVER_SCRIPT.as_bytes()).await?;
        self.types(t, &format!("perl \"$HOME/{WEB_SERVER}\" {name} &\n")).await?;
        let said = format!("web server {name} listening on 127.0.0.1:");
        self.sees(t, &said).await?;
        let screen = self.screen(t).unwrap_or_default();
        self.step(format!("reads the port of web server {name} in {t}"), async {
            let port = port_after(&screen, &said).with_context(|| format!("{t} shows:\n{screen}"))?;
            Ok(WebServerInPane { name: name.to_string(), port })
        })
        .await
    }

    fn sees_port_chips(&self, t: &Terminal, chips: &[String], more: Option<&str>) -> Expect<'_> {
        let t = t.clone();
        let (chips, more) = (chips.to_vec(), more.map(str::to_string));
        self.app_expect(format!("sees the port chips {chips:?} and {more:?} on {t}'s bar"), move |s| {
            let bar = &pane_of(s, &t)?["bar"];
            let dropped_ports = bar["dropped"].as_array().is_some_and(|d| d.iter().any(|p| p == "ports"));
            if !chips.is_empty() && dropped_ports {
                return None;
            }
            let drawn: Vec<&str> = bar["ports"]
                .as_array()?
                .iter()
                .filter(|p| p["in_menu"] == false)
                .filter_map(|p| p["text"].as_str())
                .collect();
            (drawn == chips && bar["more_ports"] == json!(more)).then_some(())
        })
    }

    fn sees_forwards_in_the_app(&self, forwards: &[(&Machine, u16, bool)]) -> Expect<'_, Vec<u16>> {
        let wanted: Vec<(String, u16, bool)> =
            forwards.iter().map(|(m, p, l)| (m.name().to_string(), *p, *l)).collect();
        self.app_expect(format!("sees the forwards {wanted:?}"), move |s| {
            let list = s["forwards"]["list"].as_array()?;
            if list.len() != wanted.len() {
                return None;
            }
            wanted.iter().map(|(machine, port, listening)| local_of(list, machine, *port, *listening)).collect()
        })
    }

    fn sees_the_card_say_of_forwards(&self, machine: &Machine, text: &str, refused: bool) -> Expect<'_> {
        let (name, text) = (machine.name().to_string(), text.to_string());
        self.app_expect(format!("sees {name}'s card say of its forwards: {text}"), move |s| {
            let said = s["forwards"]["said"].as_array()?.iter().find(|said| said["machine_name"] == name.as_str())?;
            (said["text"] == text.as_str() && said["refused"] == refused).then_some(())
        })
    }

    async fn is_shown_through_the_forward(&self, page: &str) -> Result<()> {
        let what = format!("opens the page the app opened, through its forward, and sees {page:?}");
        self.step(what, shown(self, forwards_listen_at().into(), page)).await
    }

    async fn is_shown_from_this_machine(&self, page: &str) -> Result<()> {
        let what = format!("opens the page the app opened, on this machine, and sees {page:?}");
        self.step(what, shown(self, Ipv4Addr::LOCALHOST.into(), page)).await
    }

    async fn is_shown_at(&self, local: u16, page: &str) -> Result<()> {
        let what = format!("opens localhost:{local} in their browser and sees {page:?}");
        self.step(what, shows(SocketAddr::new(forwards_listen_at().into(), local), "/", page)).await
    }

    async fn holds_a_connection_at(&self, local: u16) -> Result<TcpStream> {
        self.step(format!("opens localhost:{local} and holds the connection"), async {
            Ok(TcpStream::connect(SocketAddr::new(forwards_listen_at().into(), local)).await?)
        })
        .await
    }

    async fn sees_the_held_connection_end(&self, mut held: TcpStream) -> Result<()> {
        self.step("sees the connection held end".to_string(), async {
            let mut byte = [0u8; 1];
            let ended = tokio::time::timeout(ENDS_AT_ONCE, held.read(&mut byte)).await;
            match ended.with_context(|| format!("not ended within {}", yori_scenario::secs(ENDS_AT_ONCE)))? {
                Ok(0) => Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::ConnectionReset => Ok(()),
                other => bail!("the connection held came to {other:?}, not its end"),
            }
        })
        .await
    }

    async fn finds_nothing_listening_here_at(&self, local: u16) -> Result<()> {
        self.step(format!("finds nothing listening at localhost:{local}"), async {
            match TcpStream::connect(SocketAddr::new(forwards_listen_at().into(), local)).await {
                Err(e) if e.kind() == std::io::ErrorKind::ConnectionRefused => Ok(()),
                other => bail!("connecting to localhost:{local} came to {other:?}"),
            }
        })
        .await
    }
}

/// The page `person`'s app opened last (`http://localhost:<port><path>`),
/// asked of `ip` at its port, shows `page`.
async fn shown(person: &Person, ip: IpAddr, page: &str) -> Result<()> {
    let app = person.app()?;
    let s = app.state().await?;
    let opened = s["links"]["last"].as_str().ok_or_else(|| anyhow!("the app opened nothing: {}", s["links"]))?;
    let (port, path) = local_page(opened)?;
    shows(SocketAddr::new(ip, port), &path, page).await.with_context(|| format!("opening {opened}"))
}

/// What a browser is shown at `at` for `path`, within [`PAGE_WAIT`],
/// holds `page`.
async fn shows(at: SocketAddr, path: &str, page: &str) -> Result<()> {
    let shown = tokio::time::timeout(PAGE_WAIT, fetched(at, path)).await;
    let shown = shown.with_context(|| format!("no page within {}", yori_scenario::secs(PAGE_WAIT)))??;
    if !shown.contains(page) {
        bail!("{at}{path} showed:\n{shown}");
    }
    Ok(())
}

/// The port after the first `said` in `screen`.
fn port_after(screen: &str, said: &str) -> Option<u16> {
    let at = screen.find(said)? + said.len();
    screen[at..].chars().take_while(char::is_ascii_digit).collect::<String>().parse().ok()
}

/// Where the forward of `machine`'s `port` listens here, if `list` (the
/// app's `forwards.list`) has it, listening as said.
fn local_of(list: &[Value], machine: &str, port: u16, listening: bool) -> Option<u16> {
    let f = list.iter().find(|f| f["machine_name"] == machine && f["port"] == port && f["listening"] == listening)?;
    u16::try_from(f["local"].as_u64()?).ok()
}

/// The port and the path of `url`, a page here: `http://localhost:<port>`
/// and what follows it, but the fragment, which a browser never sends.
fn local_page(url: &str) -> Result<(u16, String)> {
    let rest = url.strip_prefix("http://localhost:").ok_or_else(|| anyhow!("{url} isn't a page at localhost"))?;
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    let port = digits.parse().with_context(|| format!("{url} has no port"))?;
    let path = rest[digits.len()..].split('#').next().unwrap_or_default();
    Ok((port, if path.is_empty() { "/".to_string() } else { path.to_string() }))
}

/// What a browser is shown at `at` for `path`.
async fn fetched(at: SocketAddr, path: &str) -> Result<String> {
    let mut tcp = TcpStream::connect(at).await?;
    tcp.write_all(format!("GET {path} HTTP/1.0\r\nHost: localhost\r\n\r\n").as_bytes()).await?;
    let mut page = Vec::new();
    tcp.read_to_end(&mut page).await?;
    Ok(String::from_utf8_lossy(&page).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_here_is_its_port_and_its_path_with_its_query() {
        assert_eq!(local_page("http://localhost:3000").unwrap(), (3000, "/".into()));
        assert_eq!(local_page("http://localhost:3001/docs?x=1#top").unwrap(), (3001, "/docs?x=1".into()));
        assert!(local_page("https://example.com/").is_err());
    }

    #[test]
    fn a_servers_port_is_read_after_what_it_says() {
        let screen = "$ perl web-server.pl one &\nweb server one listening on 127.0.0.1:40123\n$ ";
        assert_eq!(port_after(screen, "web server one listening on 127.0.0.1:"), Some(40123));
        assert_eq!(port_after(screen, "web server two listening on 127.0.0.1:"), None);
    }
}
