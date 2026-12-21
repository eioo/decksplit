//! CLI entrypoint for DeckSplit's M5 session coordinator.

fn main() -> std::process::ExitCode {
    decksplit_runtime::session_cli::run_main()
}
