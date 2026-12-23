//! `yori-app-languages`: what `just languages` runs. For each language pack
//! built into the app it prints the texts that show in English because the
//! pack lacks them, and what can't be used in it. It is never installed, and
//! always succeeds: a pack may be behind.

fn main() {
    let reports = yori_app::language::reports();
    if reports.is_empty() {
        println!("English is the only language pack built in");
    }
    for report in reports {
        print!("{report}");
    }
}
