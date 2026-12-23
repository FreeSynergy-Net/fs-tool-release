//! Pattern: none (thin binary: hands the command line to the library and exits with its code).

fn main() {
    std::process::exit(fs_tool_ci::cli::main_with(std::env::args().collect()));
}
