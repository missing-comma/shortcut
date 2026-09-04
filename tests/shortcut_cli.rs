use std::fs;

use assert_cmd::Command;
use predicates::prelude::*;
use tempfile::tempdir;

#[test]
fn add_creates_missing_aliases_file() {
    let temp = tempdir().expect("tempdir");
    let aliases_file = temp.path().join("aliases.jsonc");
    let path = temp.path().join("workspace");
    fs::create_dir_all(&path).expect("mkdir");

    Command::cargo_bin("shortcut")
        .expect("binary")
        .args([
            "--aliases-file",
            aliases_file.to_str().expect("utf8"),
            "add",
            "work",
            path.to_str().expect("utf8"),
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("Added alias 'work'"));

    let content = fs::read_to_string(&aliases_file).expect("aliases content");
    assert!(content.contains("\"work\""));
}

#[test]
fn get_reports_missing_path_with_suggestions() {
    let temp = tempdir().expect("tempdir");
    let aliases_file = temp.path().join("aliases.jsonc");
    let existing = temp.path().join("projects");
    fs::create_dir_all(&existing).expect("mkdir");
    fs::write(
        &aliases_file,
        format!(
            r#"{{"proj":"{}","bad":"{}/projets"}}"#,
            temp.path().display(),
            temp.path().display()
        ),
    )
    .expect("write aliases");

    Command::cargo_bin("shortcut")
        .expect("binary")
        .args([
            "--aliases-file",
            aliases_file.to_str().expect("utf8"),
            "get",
            "bad",
        ])
        .assert()
        .failure()
        .stderr(predicate::str::contains("similar paths"));
}

#[test]
fn op_executes_command_with_resolved_alias() {
    let temp = tempdir().expect("tempdir");
    let aliases_file = temp.path().join("aliases.jsonc");
    let target = temp.path().join("target_dir");
    fs::create_dir_all(&target).expect("mkdir");
    fs::write(&aliases_file, format!(r#"{{"t":"{}"}}"#, target.display())).expect("write aliases");

    Command::cargo_bin("shortcut")
        .expect("binary")
        .args([
            "--aliases-file",
            aliases_file.to_str().expect("utf8"),
            "op",
            "echo",
            "t",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            target.to_string_lossy().to_string(),
        ));
}

#[test]
fn source_alias_executes_like_op() {
    let temp = tempdir().expect("tempdir");
    let aliases_file = temp.path().join("aliases.jsonc");
    let target = temp.path().join("target_dir");
    fs::create_dir_all(&target).expect("mkdir");
    fs::write(&aliases_file, format!(r#"{{"t":"{}"}}"#, target.display())).expect("write aliases");

    Command::cargo_bin("shortcut")
        .expect("binary")
        .args([
            "--aliases-file",
            aliases_file.to_str().expect("utf8"),
            "source",
            "echo",
            "t",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            target.to_string_lossy().to_string(),
        ));
}

#[test]
fn source_operate_expanded_form_executes_like_op() {
    let temp = tempdir().expect("tempdir");
    let aliases_file = temp.path().join("aliases.jsonc");
    let target = temp.path().join("target_dir");
    fs::create_dir_all(&target).expect("mkdir");
    fs::write(&aliases_file, format!(r#"{{"t":"{}"}}"#, target.display())).expect("write aliases");

    Command::cargo_bin("shortcut")
        .expect("binary")
        .args([
            "--aliases-file",
            aliases_file.to_str().expect("utf8"),
            "source",
            "_operate",
            "echo",
            "t",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            target.to_string_lossy().to_string(),
        ));
}

#[test]
fn show_prints_valid_sorted_by_path_and_errors_at_end() {
    let temp = tempdir().expect("tempdir");
    let aliases_file = temp.path().join("aliases.jsonc");

    let codes = temp.path().join("Documents").join("Codes");
    let git = codes.join("Git");
    let proj = temp.path().join("Projects");
    let src = temp.path().join(".sources");
    let nvs = temp.path().join(".nvs");
    let estratz = temp.path().join("Work").join("estratz");

    fs::create_dir_all(&codes).expect("mkdir codes");
    fs::create_dir_all(&git).expect("mkdir git");
    fs::create_dir_all(&proj).expect("mkdir proj");
    fs::create_dir_all(&src).expect("mkdir src");
    fs::create_dir_all(&nvs).expect("mkdir nvs");
    fs::create_dir_all(&estratz).expect("mkdir estratz");

    fs::write(
        &aliases_file,
        format!(
            r#"{{
  "src": "{}",
  "codes": "{}",
  "git": "{}",
  "nvs": "{}",
  "proj": "{}",
  "estratz": "{}",
  "ikigai": "$IKIGAI_DIR",
  "ppc": "{{ikigai}}/planetapontocom"
}}"#,
            src.display(),
            codes.display(),
            git.display(),
            nvs.display(),
            proj.display(),
            estratz.display()
        ),
    )
    .expect("write aliases");

    let output = Command::cargo_bin("shortcut")
        .expect("binary")
        .args([
            "--aliases-file",
            aliases_file.to_str().expect("utf8"),
            "show",
        ])
        .env_remove("IKIGAI_DIR")
        .output()
        .expect("run show");

    assert!(output.status.success(), "show should succeed");
    let stdout = String::from_utf8(output.stdout).expect("stdout utf8");

    let idx_nvs = stdout.find("nvs").expect("nvs");
    let idx_src = stdout.find("src").expect("src");
    let idx_codes = stdout.find("codes").expect("codes");
    let idx_git = stdout.find("git").expect("git");
    let idx_proj = stdout.find("proj").expect("proj");
    let idx_estratz = stdout.find("estratz").expect("estratz");
    let idx_ikigai = stdout.find("ikigai").expect("ikigai");
    let idx_ppc = stdout.find("ppc").expect("ppc");

    assert!(idx_nvs < idx_src);
    assert!(idx_src < idx_codes);
    assert!(idx_codes < idx_git);
    assert!(idx_git < idx_proj);
    assert!(idx_proj < idx_estratz);
    assert!(idx_estratz < idx_ikigai);
    assert!(idx_ikigai < idx_ppc);

    assert!(stdout.contains("ikigai"));
    assert!(stdout.contains("ppc"));
}

#[test]
fn setup_jp_zsh_generates_helper_template() {
    let temp = tempdir().expect("tempdir");
    let home = temp.path().join("home");
    fs::create_dir_all(&home).expect("home");
    let aliases = home.join("Projects").join("shortcut").join("aliases.jsonc");
    fs::create_dir_all(aliases.parent().expect("parent")).expect("aliases parent");

    Command::cargo_bin("shortcut")
        .expect("binary")
        .env("HOME", home.to_str().expect("utf8"))
        .args(["--aliases-file", aliases.to_str().expect("utf8"), "setup-jp-zsh"])
        .assert()
        .success();

    let script = home.join(".shortcut_jp_alias.zsh");
    let content = fs::read_to_string(&script).expect("script content");
    assert!(content.contains("export SHORTCUT_ALIASES_FILE=\"$HOME/Projects/shortcut/aliases.jsonc\""));
    assert!(content.contains("jp() {"));
    assert!(content.contains("compdef _jp_shortcut jp"));
}
