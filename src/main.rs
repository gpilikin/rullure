use anyhow::Result;

mod cli;
mod generate;
mod model;
mod parser;
mod report;
mod watch;

fn main() -> Result<()> {
    cli::run()
}
