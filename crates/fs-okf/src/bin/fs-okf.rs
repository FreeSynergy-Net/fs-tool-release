//! Pattern: Command – the program only reads the arguments, calls `fs_okf::cli::run` and prints; the exit code is the outcome's.

use fs_okf::cli::{run, Args};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let outcome = match Args::parse(&args) {
        Ok(a) => run(&a),
        Err(usage) => {
            eprintln!("{usage}");
            std::process::exit(2);
        }
    };
    for line in &outcome.lines {
        println!("{line}");
    }
    std::process::exit(outcome.code);
}
