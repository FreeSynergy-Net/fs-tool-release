//! Pattern: none (the binary: the words of the command line to [`fs_tool_samples::cli::run`], its answer to the exit code).

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let mut out = std::io::stdout();
    let code = match fs_tool_samples::cli::run(&words, &mut out) {
        Ok(code) => code,
        Err(message) => {
            eprintln!("error: {message}");
            2
        }
    };
    std::process::exit(code);
}
