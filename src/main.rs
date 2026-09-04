mod aliases;
mod cli;
mod completion;

use std::process::{Command as ProcessCommand, ExitCode, Stdio};
use std::{env, fs, path::Path, path::PathBuf};

use aliases::{AliasMap, AliasStore, Resolver, ensure_path_exists};
use anyhow::{Context, Result, anyhow, bail};
use clap::{CommandFactory, Parser};
use cli::{Cli, Commands, Shell};

fn main() -> ExitCode {
    match run() {
        Ok(_) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err:#}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<()> {
    let cli = Cli::parse();
    let store = AliasStore::new(cli.aliases_file.clone());

    if !matches!(
        cli.command,
        Commands::Help | Commands::Completion { .. } | Commands::SetupJpZsh { .. }
    ) {
        store.ensure_exists()?;
    }

    match cli.command {
        Commands::Get { alias } | Commands::Jp { alias } => {
            let aliases = store.load()?;
            let resolved = resolve_alias_and_validate(&aliases, &alias)?;
            println!("{resolved}");
        }
        Commands::Show => {
            let aliases = store.load()?;
            show_aliases(&aliases)?;
        }
        Commands::Add { alias, path } => {
            add_alias(&store, alias, path)?;
        }
        Commands::Remove { alias } => {
            remove_alias(&store, &alias)?;
        }
        Commands::Op { args } => {
            let (command, alias) = parse_op_args(&args)?;
            let aliases = store.load()?;
            let resolved = resolve_alias_and_validate(&aliases, alias)?;
            run_op(command, &resolved)?;
        }
        Commands::Completion { shell } => {
            let text = match shell {
                Shell::Zsh => completion::render("zsh"),
                Shell::Powershell => completion::render("powershell"),
            };
            println!("{text}");
        }
        Commands::SetupJpZsh { output } => {
            let target = output.unwrap_or_else(default_jp_alias_script_path);
            write_jp_alias_script(&target, &cli.aliases_file)?;
            println!(
                "Created zsh jp helper at {}. Add 'source {}' to ~/.zshrc",
                target.display(),
                target.display()
            );
        }
        Commands::Help => {
            let mut cmd = Cli::command();
            cmd.print_help().context("failed to print help")?;
            println!();
        }
        Commands::CompleteAliases => completion::print_aliases_for_completion(&store),
    }

    Ok(())
}

fn resolve_alias_and_validate(aliases: &AliasMap, alias: &str) -> Result<String> {
    let resolver = Resolver::new(aliases)?;
    let resolved = resolver.resolve_alias(alias)?;
    ensure_path_exists(&resolved).with_context(|| {
        format!(
            "alias '{}' resolves to '{}' but it does not exist",
            alias, resolved
        )
    })?;
    Ok(resolved)
}

fn show_aliases(aliases: &AliasMap) -> Result<()> {
    if aliases.is_empty() {
        println!("No aliases configured.");
        return Ok(());
    }

    let resolver = Resolver::new(aliases)?;
    let mut valid_rows = Vec::<(String, String)>::new();
    let mut error_rows = Vec::<(String, String)>::new();
    let width = aliases.keys().map(|k| k.len()).max().unwrap_or(0) + 2;

    for alias in aliases.keys() {
        match resolver.resolve_alias(alias) {
            Ok(resolved) => {
                if std::path::Path::new(&resolved).exists() {
                    valid_rows.push((alias.clone(), resolved));
                } else {
                    let suggestions = aliases::suggest_paths(&resolved);
                    let message = if suggestions.is_empty() {
                        format!(
                            "error: alias '{}' resolves to '{}' but the path does not exist",
                            alias, resolved
                        )
                    } else {
                        format!(
                            "error: alias '{}' resolves to '{}' but the path does not exist. similar paths: {}",
                            alias,
                            resolved,
                            suggestions.join(", ")
                        )
                    };
                    error_rows.push((alias.clone(), message));
                }
            }
            Err(err) => {
                let configured = aliases
                    .get(alias)
                    .map(String::as_str)
                    .unwrap_or("<missing>");
                error_rows.push((
                    alias.clone(),
                    format!("{} | error: {}", configured, err).replace("environment variable ", ""),
                ));
            }
        }
    }

    valid_rows.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));

    for (alias, value) in valid_rows {
        println!("{alias:<width$}{value}");
    }

    if !error_rows.is_empty() {
        if !aliases.is_empty() {
            println!();
        }
        for (alias, message) in error_rows {
            println!("{alias:<width$}\x1b[31m{message}\x1b[0m");
        }
    }

    Ok(())
}

fn add_alias(store: &AliasStore, alias: String, path: String) -> Result<()> {
    let mut aliases = store.load()?;
    aliases.insert(alias.clone(), path.clone());

    let resolved = resolve_alias_and_validate(&aliases, &alias).with_context(|| {
        format!(
            "cannot add alias '{}' with value '{}' because it resolves to an invalid path",
            alias, path
        )
    })?;

    store.save(&aliases)?;
    println!("Added alias '{alias}' -> {path} (resolved: {resolved})");
    Ok(())
}

fn remove_alias(store: &AliasStore, alias: &str) -> Result<()> {
    if !store.path().exists() {
        store.ensure_exists()?;
    }
    let mut aliases = store.load()?;
    let Some(raw) = aliases.remove(alias) else {
        return Err(anyhow!("alias '{}' does not exist", alias));
    };
    store.save(&aliases)?;
    println!("Removed alias '{alias}' (previous value: {raw})");
    Ok(())
}

fn run_op(command: &str, resolved_path: &str) -> Result<()> {
    let status = ProcessCommand::new(command)
        .arg(resolved_path)
        .stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .status()
        .with_context(|| format!("failed to execute '{}'", command))?;

    if status.success() {
        Ok(())
    } else {
        Err(anyhow!(
            "command '{}' failed with status {:?}",
            command,
            status.code()
        ))
    }
}

fn parse_op_args(args: &[String]) -> Result<(&str, &str)> {
    match args {
        [command, alias] => Ok((command.as_str(), alias.as_str())),
        [prefix, command, alias] if prefix == "_operate" => Ok((command.as_str(), alias.as_str())),
        _ => bail!(
            "invalid op arguments. expected 'op <command> <alias>' or expanded shell form 'source _operate <command> <alias>'"
        ),
    }
}

fn default_jp_alias_script_path() -> PathBuf {
    match env::var("HOME") {
        Ok(home) => Path::new(&home).join(".shortcut_jp_alias.zsh"),
        Err(_) => PathBuf::from(".shortcut_jp_alias.zsh"),
    }
}

fn write_jp_alias_script(target: &Path, aliases_file: &Path) -> Result<()> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }

    let aliases_value = aliases_file_for_zsh_export(aliases_file);
    let content = format!(
        "# Generated by shortcut setup-jp-zsh\n\
export SHORTCUT_ALIASES_FILE=\"{aliases_value}\"\n\
\n\
jp() {{\n\
  local target\n\
  target=\"$(shortcut jp \"$1\")\" || return 1\n\
  cd \"$target\" || return 1\n\
}}\n\
\n\
_jp_shortcut() {{\n\
  local -a aliases\n\
  aliases=(${{(f)\"$(shortcut __complete-aliases 2>/dev/null)\"}})\n\
  compadd -- $aliases\n\
}}\n\
\n\
compdef _jp_shortcut jp\n"
    );

    fs::write(target, content).with_context(|| format!("failed to write {}", target.display()))?;
    Ok(())
}

fn aliases_file_for_zsh_export(path: &Path) -> String {
    let raw = if path.is_absolute() {
        path.to_path_buf()
    } else {
        env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(path)
    };
    let display = raw.display().to_string();
    if let Ok(home) = env::var("HOME") {
        if display == home {
            return "$HOME".to_string();
        }
        let prefix = format!("{home}/");
        if display.starts_with(&prefix) {
            return format!("$HOME/{}", &display[prefix.len()..]);
        }
    }
    display
}
