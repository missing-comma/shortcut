use crate::aliases::AliasStore;

const ZSH_SCRIPT: &str = r#"#compdef shortcut

_shortcut() {
  local -a commands
  commands=(
    'get:print resolved path'
    'jp:print jump path'
    'show:show aliases'
    'add:add alias and path'
    'remove:remove alias'
    'op:run command with alias path'
    'completion:print completion script'
    'help:show help'
  )

  local curcontext="$curcontext" state
  typeset -A opt_args

  if (( CURRENT == 2 )); then
    _describe 'command' commands
    return
  fi

  local cmd="${words[2]}"
  case "$cmd" in
    get|jp|remove)
      if (( CURRENT == 3 )); then
        local -a aliases
        aliases=(${(f)"$(shortcut __complete-aliases 2>/dev/null)"})
        _describe 'alias' aliases
      fi
      ;;
    op)
      if (( CURRENT == 4 )); then
        local -a aliases
        aliases=(${(f)"$(shortcut __complete-aliases 2>/dev/null)"})
        _describe 'alias' aliases
      fi
      ;;
    completion)
      if (( CURRENT == 3 )); then
        compadd zsh powershell
      fi
      ;;
  esac
}

compdef _shortcut shortcut
"#;

const POWERSHELL_SCRIPT: &str = r#"Register-ArgumentCompleter -Native -CommandName shortcut -ScriptBlock {
  param($wordToComplete, $commandAst, $cursorPosition)

  $tokens = $commandAst.CommandElements | ForEach-Object { $_.Value }
  if ($tokens.Count -le 1) {
    @('get','jp','show','add','remove','op','completion','help') |
      Where-Object { $_ -like "$wordToComplete*" } |
      ForEach-Object { [System.Management.Automation.CompletionResult]::new($_, $_, 'ParameterValue', $_) }
    return
  }

  $sub = $tokens[1]
  $needAlias = $false

  if ($sub -in @('get', 'jp', 'remove')) {
    $needAlias = ($tokens.Count -le 2)
  } elseif ($sub -eq 'op') {
    $needAlias = ($tokens.Count -le 3)
  } elseif ($sub -eq 'completion') {
    @('zsh','powershell') |
      Where-Object { $_ -like "$wordToComplete*" } |
      ForEach-Object { [System.Management.Automation.CompletionResult]::new($_, $_, 'ParameterValue', $_) }
    return
  }

  if ($needAlias) {
    $aliases = & shortcut __complete-aliases 2>$null
    $aliases |
      Where-Object { $_ -like "$wordToComplete*" } |
      ForEach-Object { [System.Management.Automation.CompletionResult]::new($_, $_, 'ParameterValue', $_) }
  }
}"#;

pub fn render(shell: &str) -> &'static str {
    match shell {
        "zsh" => ZSH_SCRIPT,
        "powershell" => POWERSHELL_SCRIPT,
        _ => "",
    }
}

pub fn print_aliases_for_completion(store: &AliasStore) {
    if let Ok(aliases) = store.load() {
        for name in aliases.keys() {
            println!("{name}");
        }
    }
}
