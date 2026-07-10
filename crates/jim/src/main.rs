mod cli;
mod help;

use anyhow::Result;
use clap::Parser;
use cli::{Cli, run};

fn main() {
    if let Err(err) = try_main() {
        jim_ui::error_line(format!("{err:#}"));
        std::process::exit(1);
    }
}

fn try_main() -> Result<()> {
    let cli = Cli::parse();
    run(cli)
}
