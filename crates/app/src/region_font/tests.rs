use super::fetch::fetch_within;
use super::*;
use crate::language::messages::extensions as says;
use crate::language::messages::settings::font_not_expected as not_expected;
use std::io::{Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

const FONT: &[u8] = include_bytes!("../../tests/fixtures/fonts/variable-japanese.ttf");
const SILENCE: Duration = Duration::from_millis(500);

/// The font on offer from a server that answers one request with `answer`.
fn from_a_server(answer: impl FnOnce(TcpStream) + Send + 'static) -> Offered {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let from = format!("http://{}", server.local_addr().unwrap());
    std::thread::spawn(move || {
        let (mut asked, _) = server.accept().unwrap();
        let mut request = [0; 4096];
        let n = asked.read(&mut request).unwrap();
        assert!(request[..n].starts_with(b"GET /variable-japanese.ttf "));
        answer(asked);
    });
    Offered::for_tests(from)
}

fn ok_with(font: Vec<u8>, says_length: usize) -> impl FnOnce(TcpStream) + Send + 'static {
    move |mut to| {
        write!(to, "HTTP/1.1 200 OK\r\nContent-Length: {says_length}\r\nConnection: close\r\n\r\n").unwrap();
        // The app may have hung up on a font that isn't the one.
        let _ = to.write_all(&font);
    }
}

fn fetched(offered: &Offered) -> Result<Vec<u8>, crate::language::Message> {
    fetch_within(offered, SILENCE, |_| true)
}

#[test]
fn a_font_is_fetched_and_says_how_far_it_is() {
    let mut told = 0;
    let offered = from_a_server(ok_with(FONT.to_vec(), FONT.len()));
    let font = fetch_within(&offered, SILENCE, |bytes| {
        told = bytes;
        true
    });
    assert_eq!(font.unwrap(), FONT);
    assert_eq!(told, offered.bytes);
}

#[test]
fn other_bytes_are_never_the_font() {
    let mut altered = FONT.to_vec();
    altered[100] ^= 1;
    assert_eq!(fetched(&from_a_server(ok_with(altered, FONT.len()))), Err(not_expected()));
    let longer = [FONT, b"more"].concat();
    let length = longer.len();
    assert_eq!(fetched(&from_a_server(ok_with(longer, length))), Err(not_expected()));
}

#[test]
fn a_download_cut_short_or_silent_or_refused_fails() {
    let short = from_a_server(ok_with(FONT[..500].to_vec(), FONT.len()));
    assert_eq!(fetched(&short), Err(says::not_downloaded()));
    let silent = from_a_server(|mut to| {
        write!(to, "HTTP/1.1 200 OK\r\nContent-Length: 1192\r\n\r\nstart").unwrap();
        std::thread::sleep(SILENCE * 4);
    });
    assert_eq!(fetched(&silent), Err(says::not_downloaded()));
    let elsewhere = from_a_server(|mut to| {
        write!(to, "HTTP/1.1 302 Found\r\nLocation: https://example.invalid/font\r\nContent-Length: 0\r\n\r\n")
            .unwrap();
    });
    assert_eq!(fetched(&elsewhere), Err(says::not_downloaded()));
    let gone = from_a_server(|mut to| write!(to, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n").unwrap());
    assert_eq!(fetched(&gone), Err(says::not_downloaded()));
}

#[test]
fn a_download_nobody_wants_any_more_ends() {
    let offered = from_a_server(ok_with(FONT.to_vec(), FONT.len()));
    assert_eq!(fetch_within(&offered, SILENCE, |_| false), Err(says::not_downloaded()));
}

#[test]
fn a_kept_font_is_used_only_while_it_is_whole() {
    let home = std::env::temp_dir().join(format!("yori-kept-font-{}", std::process::id()));
    let offered = Offered::for_tests(String::new());
    assert_eq!(kept(&home, &offered), None);
    keep(&home, &offered, FONT).unwrap();
    assert_eq!(kept(&home, &offered).as_deref(), Some(FONT));
    keep(&home, &offered, &FONT[..1000]).unwrap();
    assert_eq!(kept(&home, &offered), None);
    std::fs::remove_dir_all(&home).unwrap();
}
