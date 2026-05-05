use std::path::PathBuf;
use std::time::Duration;

use anyhow::Result;
use clap::{Parser, Subcommand, ValueEnum};

use crate::generate::{GenerateOptions, generate_report};
use crate::watch::{WatchOptions, watch_results};

#[derive(Debug, Parser)]
#[command(name = "rullure")]
#[command(about = "Generate fast static reports from allure-results")]
pub struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    Generate(GenerateArgs),
    Watch(WatchArgs),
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

    #[arg(long, default_value = "rullure Report")]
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

#[derive(Debug, Parser)]
struct WatchArgs {
    results_dir: PathBuf,

    #[arg(short, long)]
    output: PathBuf,

    #[arg(long, value_enum, default_value_t = ViewArg::Auto)]
    view: ViewArg,

    #[arg(long)]
    single_file: bool,

    #[arg(long, default_value = "rullure Report")]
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

    #[arg(long, default_value_t = 1500)]
    debounce_ms: u64,

    #[arg(long, default_value_t = 5000)]
    max_wait_ms: u64,

    #[arg(long)]
    skip_initial: bool,
}

pub fn run() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Generate(args) => generate_report(build_generate_options(args)),
        Commands::Watch(args) => watch_results(WatchOptions {
            generate: build_generate_options(GenerateArgs {
                results_dir: args.results_dir,
                output: args.output,
                view: args.view,
                single_file: args.single_file,
                title: args.title,
                theme: args.theme,
                no_passed_attachments: args.no_passed_attachments,
                only_failures: args.only_failures,
                history: args.history,
                summary_json: args.summary_json,
                summary_md: args.summary_md,
            }),
            debounce: Duration::from_millis(args.debounce_ms),
            max_wait: Duration::from_millis(args.max_wait_ms),
            skip_initial: args.skip_initial,
        }),
    }
}

fn build_generate_options(args: GenerateArgs) -> GenerateOptions {
    GenerateOptions {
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
