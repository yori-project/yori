//! Hostile modules inside the real sandbox, with the runner this build embeds.
use super::super::{Sandbox, cpu_tests::reaped};
use super::*;
use std::time::Duration;

const FOREVER: &[u8] = &[0x03, 0x40, 0x0c, 0, 0x0b];
/// Read one request into the buffer the data segment describes.
const READ: &[u8] = &[0x41, 0, 0x41, 0, 0x41, 1, 0x41, 16, 0x10, 0, 0x1a];
/// Send back exactly the bytes read.
const ECHO: &[u8] = &[0x41, 12, 0x41, 16, 0x28, 2, 0, 0x36, 2, 0, 0x41, 1, 0x41, 8, 0x41, 1, 0x41, 20, 0x10, 1, 0x1a];
const GROW_TO_64_MIB: &[u8] = &[0x41, 0x80, 0x08, 0x40, 0, 0x1a];

fn section(id: u8, body: &[u8]) -> Vec<u8> {
    let size = u8::try_from(body.len()).ok().filter(|n| *n < 128).expect("a one-byte length");
    [&[id, size], body].concat()
}

fn import(name: &str, kind: u8) -> Vec<u8> {
    let module = "wasi_snapshot_preview1";
    [&[module.len() as u8], module.as_bytes(), &[name.len() as u8], name.as_bytes(), &[0, kind]].concat()
}

fn module(second_import: &str, start: &[&[u8]]) -> Vec<u8> {
    let code = [&[0], start.concat().as_slice(), &[0x0b]].concat();
    [
        b"\0asm\x01\0\0\0".to_vec(),
        section(1, &[2, 0x60, 4, 0x7f, 0x7f, 0x7f, 0x7f, 1, 0x7f, 0x60, 0, 0]),
        section(2, &[vec![2], import("fd_read", 0), import(second_import, 0)].concat()),
        section(3, &[1, 1]),
        section(5, &[1, 0, 1]),
        section(7, &[&[2, 6][..], b"memory", &[2, 0, 6], b"_start", &[0, 2]].concat()),
        section(10, &[&[1, code.len() as u8], code.as_slice()].concat()),
        section(11, &[1, 0, 0x41, 0, 0x0b, 12, 32, 0, 0, 0, 64, 0, 0, 0, 32, 0, 0, 0]),
    ]
    .concat()
}

fn guest(start: &[&[u8]]) -> Sandbox {
    launch(&frame(&module("fd_write", start)).unwrap()).unwrap()
}

fn ask(guest: &mut Sandbox) -> std::io::Result<Vec<u8>> {
    guest.exchange(b"hello\n", Instant::now() + WITHIN)
}

#[test]
#[ignore = "needs a build with an embedded runner"]
fn an_endless_or_greedy_guest_is_stopped_and_reaped() {
    for (name, start) in [
        ("before reading", vec![FOREVER]),
        ("during a turn", vec![READ, FOREVER]),
        ("growing memory", vec![READ, GROW_TO_64_MIB, ECHO]),
        ("reading twice", vec![READ, READ, ECHO]),
    ] {
        let mut guest = guest(&start);
        let asked = Instant::now();
        assert!(ask(&mut guest).is_err(), "{name}");
        assert!(asked.elapsed() < WITHIN + Duration::from_secs(1), "{name} took {:?}", asked.elapsed());
        reaped(guest);
    }
}

#[test]
#[ignore = "needs a build with an embedded runner"]
fn a_guest_that_works_after_replying_is_stopped() {
    let mut guest = guest(&[READ, ECHO, FOREVER]);
    assert_eq!(ask(&mut guest).unwrap(), b"hello");
    let replied = Instant::now();
    while !guest.stopped() {
        assert!(replied.elapsed() < Duration::from_secs(2), "still running after its reply");
        std::thread::sleep(Duration::from_millis(10));
    }
    reaped(guest);
}

#[test]
#[ignore = "needs a build with an embedded runner"]
fn a_guest_asking_for_files_or_sockets_never_starts() {
    for wanted in ["path_open", "sock_send", "random_get", "clock_time_get"] {
        let refused = launch(&frame(&module(wanted, &[READ])).unwrap());
        assert!(refused.is_err(), "{wanted}");
    }
}
