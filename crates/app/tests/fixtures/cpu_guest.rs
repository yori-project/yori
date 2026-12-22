//! Local CPU test executable. Not a package or an isolation probe.
use std::io::{self, BufRead, Write};

fn main() -> io::Result<()> {
    for line in io::stdin().lock().lines() {
        match line?.as_str() {
            #[cfg(target_os = "macos")]
            "exit" => {
                reply()?;
                std::thread::sleep(std::time::Duration::from_millis(5));
                return Ok(());
            }
            #[cfg(target_os = "macos")]
            "ignore" => {
                ignore_cpu_signal();
                reply()?;
            }
            #[cfg(target_os = "macos")]
            "large" => {
                io::stdout().write_all(&vec![b'a'; 1024 * 1024])?;
                io::stdout().write_all(b"\n")?;
                io::stdout().flush()?;
            }
            "active" => spin(),
            "idle" => {
                reply()?;
                spin();
            }
            "wait" => reply()?,
            "stall" => std::thread::park(),
            _ => return Err(io::ErrorKind::InvalidInput.into()),
        }
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn ignore_cpu_signal() {
    // This standalone fixture is compiled by rustc without any crates.
    const SIGXCPU: i32 = 24;
    const SIG_IGN: usize = 1;
    unsafe extern "C" {
        fn signal(sig: i32, disposition: usize) -> usize;
    }
    // SAFETY: the process changes only its own signal disposition before spinning.
    assert_ne!(unsafe { signal(SIGXCPU, SIG_IGN) }, usize::MAX);
}

fn reply() -> io::Result<()> {
    io::stdout().write_all(b"ready\n")?;
    io::stdout().flush()
}

fn spin() -> ! {
    loop {
        std::hint::spin_loop();
    }
}
