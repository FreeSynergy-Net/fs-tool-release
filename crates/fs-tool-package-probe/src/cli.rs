//! Pattern: Facade (`fs-tool-package-probe <repo folder> <out folder> <source date>`: writes the rpm and prints its file name and the sha256 of program.toml; exit 0 made, 1 refused).

use std::path::Path;

use crate::package;

/// Run on the arguments after the program name; the exit code.
#[must_use]
pub fn run(args: &[String]) -> i32 {
    let [repo, out, date] = args else {
        eprintln!("usage: fs-tool-package-probe <repo folder> <out folder> <source date, seconds>");
        return 2;
    };
    let Ok(date) = date.parse::<u32>() else {
        eprintln!("fs-tool-package-probe: the source date is not a number of seconds");
        return 2;
    };
    match package(Path::new(repo), date) {
        Ok(made) => match std::fs::write(Path::new(out).join(&made.file_name), &made.bytes) {
            Ok(()) => {
                println!(
                    "{} program.toml sha256 {}",
                    made.file_name, made.program_sha256
                );
                0
            }
            Err(error) => {
                eprintln!("fs-tool-package-probe: {error}");
                1
            }
        },
        Err(message) => {
            eprintln!("fs-tool-package-probe: {message}");
            1
        }
    }
}
