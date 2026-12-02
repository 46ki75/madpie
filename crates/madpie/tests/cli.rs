//! CLI behavior across separate processes and isolated databases.

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use tempfile::TempDir;

struct Sandbox(TempDir);

impl Sandbox {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("create CLI sandbox");
        fs::create_dir(dir.path().join("home")).expect("create sandbox home");
        Self(dir)
    }

    fn path(&self) -> &Path {
        self.0.path()
    }

    fn db_path(&self) -> PathBuf {
        self.path().join("explicit db.sqlite3")
    }

    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_madpie"));
        command
            .env_clear()
            .current_dir(self.path())
            .env("HOME", self.path().join("home"))
            .env("XDG_DATA_HOME", self.path().join("xdg"))
            .env("USERPROFILE", self.path().join("home"))
            .env("LOCALAPPDATA", self.path().join("appdata"))
            .env("TMPDIR", self.path())
            .env("TEMP", self.path())
            .env("TMP", self.path());
        command
    }

    fn with_db(&self) -> Command {
        let mut command = self.command();
        command.arg("--db").arg(self.db_path());
        command
    }
}

fn run(command: &mut Command, success: bool) -> String {
    let output = command.output().expect("run madpie");
    assert_eq!(
        output.status.success(),
        success,
        "{command:?} exited with {}\nstdout: {}\nstderr: {}",
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    String::from_utf8(if success {
        output.stdout
    } else {
        output.stderr
    })
    .expect("UTF-8 CLI output")
}

fn ok(command: &mut Command) -> String {
    run(command, true)
}

fn error(command: &mut Command) -> String {
    let stderr = run(command, false);
    assert!(
        !stderr.trim().is_empty(),
        "missing diagnostic for {command:?}"
    );
    stderr
}

fn contains(output: &str, expected: &[&str]) {
    for &token in expected {
        assert!(output.contains(token), "missing {token:?} in {output:?}");
    }
}

fn has_word(output: &str, word: &str) -> bool {
    output
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|part| part.eq_ignore_ascii_case(word))
}

#[test]
fn tasks_persist_and_lists_filter_by_status() {
    let cli = Sandbox::new();
    let open = ["Draft proposal", "Prepare slides"];
    let resolved = ["Book venue", "Send invitation", "Reserve equipment"];
    let statuses = ["cancel", "duplicate", "done"];

    ok(cli.with_db().args(["add", open[0]]));
    ok(cli
        .with_db()
        .args(["add", open[1], "--status", "in-progress"]));
    for (title, status) in resolved.into_iter().zip(statuses) {
        ok(cli.with_db().args(["add", title, "--status", status]));
    }
    contains(&ok(cli.with_db().args(["show", "1"])), &[open[0]]);

    let all = [open.as_slice(), resolved.as_slice()].concat();
    let check_list = |flags: &[&str], expected: &[&str]| {
        let output = ok(cli.with_db().arg("list").args(flags));
        for &title in &all {
            assert_eq!(
                output.contains(title),
                expected.contains(&title),
                "list {flags:?}: {title:?} in {output:?}"
            );
        }
    };
    check_list(&[], &open);
    check_list(&["--resolved"], &resolved);
    check_list(&["--all"], &all);
    check_list(&["--status", "inbox"], &open[..1]);
    for (title, status) in resolved.into_iter().zip(statuses) {
        check_list(&["--status", status], &[title]);
    }

    ok(cli.with_db().args(["edit", "1", "--status", "done"]));
    check_list(&[], &open[1..]);
    check_list(&["--status", "done"], &[open[0], resolved[2]]);
}

#[test]
fn edits_preserve_omitted_fields_and_deadline_precision() {
    let cli = Sandbox::new();
    let date = "2032-02-29";
    let show = || ok(cli.with_db().args(["show", "1"]));
    ok(cli.with_db().args([
        "add",
        "Write outline",
        "--description",
        "Keep this note",
        "--priority",
        "high",
        "--status",
        "done",
        "--due",
        date,
    ]));
    ok(cli.with_db().args(["edit", "1", "--title", "Write draft"]));
    let task = show();
    contains(&task, &["Write draft", "Keep this note", date]);
    assert!(has_word(&task, "high") && has_word(&task, "done"), "{task}");
    assert!(
        !task.contains("Write outline") && !task.contains("2032-02-29T"),
        "{task}"
    );

    // A timestamp that lands at UTC midnight must still be a timestamp after an unrelated edit.
    ok(cli.with_db().args([
        "edit",
        "1",
        "--description",
        "Revised note",
        "--priority",
        "low",
        "--status",
        "duplicate",
        "--due",
        "2032-02-29T19:00:00-05:00",
    ]));
    ok(cli
        .with_db()
        .args(["edit", "1", "--title", "Write final draft"]));
    let task = show();
    contains(&task, &["Write final draft", "Revised note"]);
    assert!(
        has_word(&task, "low") && has_word(&task, "duplicate"),
        "{task}"
    );
    contains(&task, &["2032-03-01T00:00:00Z"]);

    ok(cli.with_db().args(["edit", "1", "--clear-due"]));
    let task = show();
    contains(&task, &["Write final draft", "Revised note"]);
    assert!(
        has_word(&task, "low") && has_word(&task, "duplicate"),
        "{task}"
    );
    assert!(
        !task.contains("2032-03-01") && !task.contains(date),
        "{task}"
    );
}

#[test]
fn invalid_arguments_are_rejected_without_changing_tasks() {
    let cli = Sandbox::new();
    ok(cli.with_db().args(["add", "Original task"]));
    let invalid: &[&[&str]] = &[
        &["add", "  "],
        &["add", "Invalid task", "--priority", "invalid"],
        &["add", "Invalid task", "--status", "invalid"],
        &["add", "Invalid task", "--due", "2033-02-29"],
        &["add", "Invalid task", "--due", "2032-02-29T19:00:00"],
        &["edit", "1", "--title", "  "],
        &["edit", "1", "--title", "Invalid task", "--due", "invalid"],
        &["edit", "1", "--due", "2032-02-29", "--clear-due"],
        &["list", "--status", "invalid"],
        &["list", "--resolved", "--all"],
        &["list", "--resolved", "--status", "done"],
        &["list", "--all", "--status", "done"],
    ];
    for args in invalid {
        error(cli.with_db().args(*args));
    }
    contains(&ok(cli.with_db().args(["show", "1"])), &["Original task"]);
    error(cli.with_db().args(["show", "2"]));
}

#[test]
fn missing_task_errors_identify_the_requested_id() {
    let cli = Sandbox::new();
    let id = "91827";
    for args in [&["show", id][..], &["edit", id, "--title", "Missing task"]] {
        let stderr = error(cli.with_db().args(args));
        assert!(has_word(&stderr, id), "missing ID in {stderr:?}");
        let diagnostic = stderr.to_ascii_lowercase();
        assert!(
            ["not found", "no task", "does not exist", "unknown task"]
                .into_iter()
                .any(|reason| diagnostic.contains(reason)),
            "missing not-found reason in {stderr:?}"
        );
    }
}

#[test]
fn db_flag_overrides_environment_and_environment_overrides_default() {
    let cli = Sandbox::new();
    let env_db = cli.path().join("environment db.sqlite3");
    ok(cli
        .with_db()
        .env("MADPIE_DB", &env_db)
        .args(["add", "Flag database task"]));
    assert!(cli.db_path().is_file());
    assert!(!env_db.exists());

    ok(cli
        .command()
        .env("MADPIE_DB", &env_db)
        .args(["add", "Environment database task"]));
    assert!(env_db.is_file());
    #[cfg(unix)]
    assert!(!cli.path().join("xdg/madpie/tasks.sqlite3").exists());
    contains(
        &ok(cli.with_db().args(["show", "1"])),
        &["Flag database task"],
    );
    contains(
        &ok(cli.command().env("MADPIE_DB", &env_db).args(["show", "1"])),
        &["Environment database task"],
    );
}

#[cfg(unix)]
#[test]
fn unix_default_db_uses_only_absolute_xdg_data_home() {
    let cli = Sandbox::new();
    ok(cli.command().args(["add", "XDG task"]));
    assert!(cli.path().join("xdg/madpie/tasks.sqlite3").is_file());
    assert!(
        !cli.path()
            .join("home/.local/share/madpie/tasks.sqlite3")
            .exists()
    );

    for xdg in [None, Some(""), Some("relative-xdg")] {
        let cli = Sandbox::new();
        let mut command = cli.command();
        match xdg {
            Some(path) => command.env("XDG_DATA_HOME", path),
            None => command.env_remove("XDG_DATA_HOME"),
        };
        ok(command.args(["add", "Fallback task"]));
        assert!(
            cli.path()
                .join("home/.local/share/madpie/tasks.sqlite3")
                .is_file(),
            "XDG_DATA_HOME={xdg:?}"
        );
        assert!(
            !cli.path()
                .join("relative-xdg/madpie/tasks.sqlite3")
                .exists()
        );
    }
}

#[test]
fn piped_list_preserves_tsv_and_only_colors_on_request() {
    let cli = Sandbox::new();
    ok(cli.with_db().args([
        "add",
        "Review\tthis\ntask",
        "--status",
        "blocked",
        "--priority",
        "urgent",
    ]));
    let expected = "ID\tSTATUS\tPRIORITY\tDUE\tTITLE\n1\tblocked\turgent\t-\tReview this task\n";
    assert_eq!(ok(cli.with_db().arg("list")), expected);
    assert_eq!(
        ok(cli.with_db().args(["list", "--color", "never"])),
        expected
    );
    let forced = ok(cli
        .with_db()
        .env("NO_COLOR", "1")
        .args(["list", "--color", "always"]));
    assert!(forced.contains("\x1b["));
    assert!(forced.ends_with("\t-\tReview this task\n"));
}

#[test]
fn only_unresolved_deadlines_are_highlighted_as_overdue() {
    let cli = Sandbox::new();
    ok(cli
        .with_db()
        .args(["add", "Open task", "--due", "2000-01-01"]));
    ok(cli.with_db().args([
        "add",
        "Closed task",
        "--due",
        "2000-01-01",
        "--status",
        "done",
    ]));
    let output = ok(cli.with_db().args(["list", "--all", "--color", "always"]));
    let due_fields: Vec<_> = output
        .lines()
        .skip(1)
        .filter_map(|row| row.split('\t').nth(3))
        .collect();
    assert_eq!(due_fields.len(), 2);
    assert!(due_fields[0].contains("\x1b[") && due_fields[0].contains("2000-01-01"));
    assert_eq!(due_fields[1], "2000-01-01");
}

#[test]
fn markdown_round_trip_creates_tasks_and_preserves_the_body() {
    let cli = Sandbox::new();
    let file = cli.path().join("task.md");
    let body = "\n# Résumé\r\n\r\n---\r\n**no trailing newline**";
    fs::write(&file, format!("---\r\ntitle: 'Docs: review'\r\nstatus: in-progress\r\npriority: urgent\r\ndue: '2032-02-29T19:00:00-05:00'\r\n---\r\n{body}")).expect("write document");
    ok(cli.with_db().arg("import").arg(&file));
    let exported = ok(cli.with_db().args(["export", "1"]));
    assert!(exported.starts_with("---\n") && exported.ends_with(body));
    fs::write(&file, &exported).expect("write exported document");
    ok(cli
        .with_db()
        .args(["import", "-"])
        .stdin(fs::File::open(&file).expect("open document")));
    assert_eq!(ok(cli.with_db().args(["export", "2"])), exported);
    contains(
        &ok(cli.with_db().args(["show", "2"])),
        &[
            "Docs: review",
            "in-progress",
            "urgent",
            "2032-03-01T00:00:00Z",
            body,
        ],
    );
}

#[test]
fn editor_errors_do_not_apply_any_part_of_the_edit() {
    let cli = Sandbox::new();
    ok(cli
        .with_db()
        .args(["add", "Original", "--description", "some notes"]));
    let before = ok(cli.with_db().args(["show", "1"]));
    contains(
        &error(
            cli.with_db()
                .args(["edit", "1", "--editor", "--title", "Changed"]),
        ),
        &["VISUAL", "EDITOR"],
    );
    for other in [&["--description", "oops"][..], &["--clear-description"]] {
        let diagnostic = error(cli.with_db().args(["edit", "1", "--editor"]).args(other));
        contains(&diagnostic, &["--editor", other[0]]);
    }
    assert_eq!(ok(cli.with_db().args(["show", "1"])), before);
}

#[cfg(unix)]
#[test]
fn editor_edits_raw_markdown_and_supports_save_by_rename() {
    use std::os::unix::fs::PermissionsExt;
    let cli = Sandbox::new();
    ok(cli.with_db().args([
        "add",
        "Original",
        "--description",
        "old notes",
        "--status",
        "blocked",
    ]));
    let script = cli.path().join("my editor");
    fs::write(
        &script,
        r#"#!/bin/sh
set -eu
case "$2" in *.md) ;; *) exit 1 ;; esac
case "$1" in
  save) test "$(/bin/cat "$2")" = 'old notes'
    "$MADPIE_BIN" edit 1 --priority high >/dev/null
    printf '%s' '---
status: done
---
**new notes**' > "$2.new"; /bin/mv "$2.new" "$2" ;;
  cancel) echo broken > "$2"; exit 7 ;;
  unchanged) : ;;
  clear) : > "$2" ;;
  *) exit 1 ;;
esac
"#,
    )
    .expect("write editor");
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700))
        .expect("make editor executable");
    let editor = |mode| format!("\"{}\" {mode}", script.display());
    let edit = |mode| {
        let mut cmd = cli.with_db();
        cmd.args(["edit", "1", "--editor"])
            .env("MADPIE_BIN", env!("CARGO_BIN_EXE_madpie"))
            .env("MADPIE_DB", cli.db_path())
            .env("VISUAL", editor(mode))
            .env("EDITOR", "missing-editor");
        cmd
    };
    ok(&mut edit("save"));
    let changed = ok(cli.with_db().args(["show", "1"]));
    contains(
        &changed,
        &[
            "Status: blocked",
            "Priority: high",
            "Description: ---\nstatus: done\n---\n**new notes**",
        ],
    );
    error(edit("cancel").args(["--title", "Lost title"]));
    ok(&mut edit("unchanged"));
    assert_eq!(ok(cli.with_db().args(["show", "1"])), changed);
    ok(cli
        .with_db()
        .args(["edit", "1", "--editor"])
        .env("EDITOR", editor("clear")));
    assert!(!ok(cli.with_db().args(["show", "1"])).contains("new notes"));
}

#[test]
fn enabling_trace_logging_does_not_change_stdout() {
    let cli = Sandbox::new();
    ok(cli.with_db().args(["add", "Send agenda"]));
    for args in [&["list"][..], &["show", "1"]] {
        let plain = ok(cli.with_db().env("RUST_LOG", "off").args(args));
        contains(&plain, &["Send agenda"]);
        let traced = ok(cli.with_db().env("RUST_LOG", "trace").args(args));
        assert_eq!(traced, plain, "trace logging changed stdout for {args:?}");
    }
}

#[test]
fn version_and_help_do_not_open_a_database() {
    let cli = Sandbox::new();
    contains(
        &ok(cli.with_db().arg("--version")),
        &["madpie", env!("CARGO_PKG_VERSION")],
    );
    assert!(!cli.db_path().exists());
    let help = ok(cli.with_db().arg("--help"));
    for token in ["add", "edit", "list", "show"] {
        assert!(has_word(&help, token), "missing {token:?} in {help:?}");
    }
    assert!(!cli.db_path().exists());
}
