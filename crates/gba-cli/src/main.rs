//! `gba-cli` — point d'entrée binaire (ADR-002).
//!
//! Enveloppe mince : toute la logique vit dans [`gba_cli::run`], ce qui la
//! rend testable sans processus depuis `tests/cli_headless.rs`.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = gba_cli::run(&args, &mut std::io::stdout(), &mut std::io::stderr());
    std::process::exit(code);
}
