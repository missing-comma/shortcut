# shortcut

`shortcut` is a Rust CLI that resolves and manages path aliases from `aliases.jsonc`.

## Commands

- `shortcut get <alias>`: prints the resolved path.
- `shortcut jp <alias>`: prints the resolved path for shell jump helpers.
- `shortcut show`: shows all aliases and resolved paths.
- `shortcut add <alias> <path>`: adds/updates an alias.
- `shortcut remove <alias>`: removes an alias.
- `shortcut op <command> <alias>`: runs `<command> <resolved_path>`.
- `shortcut help`: shows command help.
- `shortcut completion <zsh|powershell>`: prints completion script.
- `shortcut setup-jp-zsh`: generates `~/.shortcut_jp_alias.zsh` with a local `jp` helper + completion.

## Path validation behavior

- Resolved paths are validated before command success.
- If a resolved path does not exist, the CLI returns an error.
- Error messages include similar path suggestions when available.

## Aliases file behavior

- Default aliases file: `./aliases.jsonc`
- Override path with `--aliases-file <path>` or `SHORTCUT_ALIASES_FILE`.
- If aliases file does not exist, it is created as `{}` on write operations.
- `add` and `remove` rewrite the file in normalized JSON format.

## Build

```bash
cargo build
```

Build release binary:

```bash
cargo build --release
```

## Install (macOS / zsh)

Install to Cargo's global bin directory:

```bash
cargo install --path .
```

Then ensure `~/.cargo/bin` is in your `PATH`:

```bash
echo 'export PATH="$HOME/.cargo/bin:$PATH"' >> ~/.zshrc
source ~/.zshrc
```

Verify installation:

```bash
shortcut help
```

Alternative (project-local binary):

```bash
cargo build --release
cp target/release/shortcut /usr/local/bin/shortcut
shortcut help
```

## Test

```bash
cargo test
```

## Jump helper (`jp`)

`jp` cannot change the parent shell directory by itself. Add a shell function:

### zsh

```bash
shortcut setup-jp-zsh
echo 'source ~/.shortcut_jp_alias.zsh' >> ~/.zshrc
source ~/.zshrc
```

This creates `~/.shortcut_jp_alias.zsh` using a portable template that exports
`SHORTCUT_ALIASES_FILE` and defines:
- a `jp` function (`cd "$(shortcut jp "$1")"`)
- alias completion for `jp`

You can also choose a custom output path:

```bash
shortcut setup-jp-zsh --output ~/.my_jp_alias.zsh
```

### PowerShell

```powershell
function jp($alias) {
  Set-Location (shortcut jp $alias)
}
```

## Autocomplete

Alias autocomplete is dynamic and reads aliases from your current `aliases.jsonc`.

### zsh

Generate and source:

```bash
shortcut completion zsh > ~/.shortcut.zsh
echo 'source ~/.shortcut.zsh' >> ~/.zshrc
source ~/.zshrc
```

### PowerShell

Generate and source from your profile:

```powershell
shortcut completion powershell > $HOME\\shortcut-completion.ps1
Add-Content $PROFILE '. "$HOME\\shortcut-completion.ps1"'
. $PROFILE
```
