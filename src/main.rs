//! The `magvault` binary: see `magvault --help` and the library (`src/lib.rs`).

fn main() -> std::process::ExitCode {
    magvault::cli::main()
}
