//! Prints `CARRY` or `NOT-CARRIED <reason>` for a rebased head (see `fs_tool_checks::land::shadow`). Decides nothing itself; the land script only prints it.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    println!("{}", fs_tool_checks::land::shadow::report(&args));
}
