//! CLI entrypoint for DeckSplit's extracted runtime (M4).

fn main() -> std::process::ExitCode {
    decksplit_runtime::cli::run_main()
}
