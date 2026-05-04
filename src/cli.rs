use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand, ValueEnum};

use crate::generate::{GenerateOptions, generate_report};

#[derive(Debug, Parser)]
#[command(name = "testlens")]
#[command(about = "Generate fast static reports from allure-results")]
pub struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    Generate(GenerateArgs),
}

#[derive(Clone, Debug, ValueEnum)]
pub enum ViewArg {
    Failures,
    Overview,
    Auto,
}

#[derive(Clone, Debug, ValueEnum)]
pub enum ThemeArg {
    Light,
    Dark,
    Auto,
}

#[derive(Debug, Parser)]
struct GenerateArgs {
    results_dir: PathBuf,

    #[arg(short, long)]
    output: PathBuf,

    #[arg(long, value_enum, default_value_t = ViewArg::Auto)]
    view: ViewArg,

    #[arg(long)]
    single_file: bool,

    #[arg(long, default_value = "TestLens Report")]
    title: String,

    #[arg(long, value_enum, default_value_t = ThemeArg::Auto)]
    theme: ThemeArg,

    #[arg(long)]
    no_passed_attachments: bool,

    #[arg(long)]
    only_failures: bool,

    #[arg(long)]
    history: Option<PathBuf>,

    #[arg(long)]
    summary_json: Option<PathBuf>,

    #[arg(long)]
    summary_md: Option<PathBuf>,
}

pub fn run() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Generate(args) => generate_report(GenerateOptions {
            results_dir: args.results_dir,
            output: args.output,
            view: args.view.into(),
            single_file: args.single_file,
            title: args.title,
            theme: args.theme.into(),
            no_passed_attachments: args.no_passed_attachments,
            only_failures: args.only_failures,
            history: args.history,
            summary_json: args.summary_json,
            summary_md: args.summary_md,
        }),
    }
}

impl From<ViewArg> for crate::model::ReportView {
    fn from(value: ViewArg) -> Self {
        match value {
            ViewArg::Failures => Self::Failures,
            ViewArg::Overview => Self::Overview,
            ViewArg::Auto => Self::Auto,
        }
    }
}

impl From<ThemeArg> for crate::model::Theme {
    fn from(value: ThemeArg) -> Self {
        match value {
            ThemeArg::Light => Self::Light,
            ThemeArg::Dark => Self::Dark,
            ThemeArg::Auto => Self::Auto,
        }
    }
}
