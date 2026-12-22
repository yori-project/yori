//! The helper must reject hostile inputs before exposing a guest to panel state.
use std::{
    io::Write,
    process::{Command, Output, Stdio},
};

fn invoke(bytes: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_panel-runner"))
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(bytes).unwrap();
    child.wait_with_output().unwrap()
}

fn framed(text: &str) -> Vec<u8> {
    let module = wat::parse_str(text).unwrap();
    [(module.len() as u32).to_le_bytes().as_slice(), &module].concat()
}

#[test]
fn ready_only_after_linking_a_bounded_wasi_command() {
    let reply = invoke(&framed(r#"(module (memory (export "memory") 1) (func (export "_start")))"#));
    assert_eq!(reply.stdout, b"ready\n");
    assert!(reply.status.success());
}

#[test]
fn refuses_before_ready() {
    for bytes in [
        vec![1, 0],
        u32::MAX.to_le_bytes().to_vec(),
        vec![8, 0, 0, 0, 0, 97, 115, 109],
        vec![1, 0, 0, 0, 0],
        framed(r#"(module (memory (export "memory") 1))"#),
        framed(r#"(module (func (export "_start")))"#),
        framed(r#"(module (memory (export "memory") 1) (func (export "_start") (param i32)))"#),
        framed(r#"(module (memory (export "memory") 1) (func $s (export "_start")) (start $s))"#),
        framed(r#"(module (memory (export "memory") 1024) (func (export "_start")))"#),
        framed(r#"(module (memory (export "memory") 1) (table 65536 funcref) (func (export "_start")))"#),
        framed(
            r#"(module (import "wasi_snapshot_preview1" "path_open" (func)) (memory (export "memory") 1) (func (export "_start")))"#,
        ),
    ] {
        let reply = invoke(&bytes);
        assert!(reply.stdout.is_empty());
        assert!(!reply.status.success());
    }
}

fn command(entry: &str, request: &[u8]) -> Output {
    let module = format!(
        r#"(module
        (import "wasi_snapshot_preview1" "fd_read" (func $read (param i32 i32 i32 i32) (result i32)))
        (import "wasi_snapshot_preview1" "fd_write" (func $write (param i32 i32 i32 i32) (result i32)))
        (import "wasi_snapshot_preview1" "environ_sizes_get" (func $sizes (param i32 i32) (result i32)))
        (memory (export "memory") 1)
        (func $receive
            (drop (call $read (i32.const 0) (i32.const 0) (i32.const 1) (i32.const 4))))
        (func $send
            (drop (call $write (i32.const 1) (i32.const 0) (i32.const 1) (i32.const 12))))
        (func (export "_start")
            (i32.store (i32.const 0) (i32.const 32))
            (i32.store (i32.const 4) (i32.const 64))
            {entry}
        ))"#
    );
    let mut framed = framed(&module);
    framed.extend_from_slice(request);
    invoke(&framed)
}

#[test]
fn two_turns_receive_separate_frames_and_an_empty_environment() {
    let reply = command(
        r#"
        (i32.store (i32.const 12) (i32.const 1))
        (i32.store (i32.const 16) (i32.const 1))
        (drop (call $sizes (i32.const 12) (i32.const 16)))
        (if (i32.or (i32.load (i32.const 12)) (i32.load (i32.const 16))) (then unreachable))
        call $receive call $send call $receive call $send
    "#,
        b"first\nnext\n",
    );
    assert!(reply.status.success());
    assert_eq!(reply.stdout, b"ready\nfirst\nnext\n");
}

#[test]
fn traps_growth_and_malformed_or_unrequested_io() {
    for entry in [
        "(drop (memory.grow (i32.const 1024)))",
        "(i32.store (i32.const 0) (i32.const -1)) call $receive",
        "(i32.store (i32.const 4) (i32.const -1)) call $receive",
        "call $receive call $receive",
        "call $send",
        "call $receive (drop (call $write (i32.const 1) (i32.const 0) (i32.const 1) (i32.const -1)))",
        "(drop (call $read (i32.const 3) (i32.const 0) (i32.const 1) (i32.const 4)))",
        "call $receive (drop (call $write (i32.const 2) (i32.const 0) (i32.const 1) (i32.const 4)))",
        "(drop (call $read (i32.const 0) (i32.const 0) (i32.const -1) (i32.const 4)))",
        "(drop (call $read (i32.const 0) (i32.const -1) (i32.const 1) (i32.const 4)))",
    ] {
        let reply = command(entry, b"test\n");
        assert!(!reply.status.success(), "{entry}");
        assert_eq!(reply.stdout, b"ready\n", "{entry}");
    }
    assert!(!command("call $receive", b"unfinished").status.success());
}
