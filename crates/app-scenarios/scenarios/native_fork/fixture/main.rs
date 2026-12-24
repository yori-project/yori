mod arguments;

use arguments::{Role, Shell};
use std::io::{self, BufRead as _, Write as _};
use std::os::unix::process::CommandExt as _;
use std::path::PathBuf;
use std::process::Command;

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(_) => {
            eprintln!("native fork fixture refused");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> io::Result<()> {
    let argv: Vec<String> = std::env::args().collect();
    let executable = PathBuf::from(&argv[0]);
    let name = executable.file_name().and_then(|name| name.to_str()).ok_or_else(refused)?;
    let arguments: Vec<&str> = argv[1..].iter().map(String::as_str).collect();
    if arguments::is_shell(name) {
        let home = PathBuf::from(std::env::var_os("YORI_HOME").ok_or_else(refused)?);
        return shell(arguments::shell(&arguments, &home).ok_or_else(refused)?);
    }
    let role = arguments::agent(name, &arguments).ok_or_else(refused)?;
    agent(role)
}

fn shell(mode: Shell) -> io::Result<()> {
    match mode {
        Shell::Capture => {
            std::fs::write(std::env::current_dir()?.join("capture-proof"), "exact login payload\n")?;
            Err(Command::new("/bin/sh")
                .args(["-c", arguments::CAPTURE])
                .env_remove("ENV")
                .env_remove("BASH_ENV")
                .exec())
        }
        Shell::Interactive => {
            println!("fixture shell ready");
            io::stdout().flush()?;
            let mut line = String::new();
            io::stdin().read_line(&mut line)?;
            let (name, argv) = arguments::source(line.trim_end()).ok_or_else(refused)?;
            let program = PathBuf::from(std::env::var_os("YORI_HOME").ok_or_else(refused)?).join(".bin").join(name);
            Err(Command::new(program).args(argv).env_remove("ENV").env_remove("BASH_ENV").exec())
        }
    }
}

fn agent(role: Role) -> io::Result<()> {
    let label = match role {
        Role::Source => "source",
        Role::Child => "child",
    };
    save_proof(label)?;
    println!("native {label} ready");
    io::stdout().flush()?;
    for line in io::stdin().lock().lines() {
        if line? != format!("{label}-ping") {
            return Err(refused());
        }
        println!("native {label} acknowledged");
        io::stdout().flush()?;
    }
    Ok(())
}

fn save_proof(label: &str) -> io::Result<()> {
    let folder = std::env::current_dir()?;
    let proof = format!("{}\n{}\n{}\n", std::process::id(), folder.display(), std::env::current_exe()?.display());
    let mut file =
        std::fs::OpenOptions::new().write(true).create_new(true).open(folder.join(format!("{label}-proof")))?;
    file.write_all(proof.as_bytes())
}

fn refused() -> io::Error {
    io::Error::other("fixture contract refused")
}
