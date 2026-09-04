use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};

#[derive(Debug, Parser)]
#[command(
    name = "shortcut",
    about = "Resolve and manage directory aliases from aliases.jsonc",
    disable_help_subcommand = true
)]
pub struct Cli {
    /// Path to aliases file
    #[arg(long, global = true, env = "SHORTCUT_ALIASES_FILE", default_value = "aliases.jsonc")]
    pub aliases_file: PathBuf,
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Print resolved path for alias
    Get { alias: String },
    /// Print jump path (use with: cd \"$(shortcut jp <alias>)\")
    Jp { alias: String },
    /// Show aliases and resolved paths
    Show,
    /// Add or update an alias
    Add { alias: String, path: String },
    /// Remove an alias
    Remove { alias: String },
    /// Execute command with resolved path as last argument
    #[command(visible_alias = "source")]
    Op {
        #[arg(value_names = ["COMMAND", "ALIAS"], num_args = 2..=3)]
        args: Vec<String>,
    },
    /// Print shell completion script
    Completion { shell: Shell },
    /// Generate local zsh jp alias helper file
    SetupJpZsh {
        /// Output file path for the zsh helper script
        #[arg(long)]
        output: Option<PathBuf>,
    },
    /// Show help
    Help,
    #[command(name = "__complete-aliases", hide = true)]
    CompleteAliases,
}

#[derive(Debug, Clone, ValueEnum)]
pub enum Shell {
    Zsh,
    Powershell,
}
