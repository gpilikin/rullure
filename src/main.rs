use anyhow::Result;

mod cli;
mod generate;
mod model;
mod parser;
mod report;

fn main() -> Result<()> {
    cli::run()
}
