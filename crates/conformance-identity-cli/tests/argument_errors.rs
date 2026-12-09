use std::path::{Path, PathBuf};

use assert_cmd::Command;

fn cli() -> Command {
    Command::cargo_bin("conformance-identity").expect("cargo bin")
}

fn stderr_of(assert: assert_cmd::assert::Assert) -> String {
    String::from_utf8(assert.get_output().stderr.clone()).expect("utf8 stderr")
}

fn scratch(label: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("conformance-identity-cli")
        .join(label);
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

fn copy_from_a_child_process(from: &Path, to: &Path) {
    let copied = std::process::Command::new("/bin/cp")
        .arg(from)
        .arg(to)
        .status()
        .expect("run /bin/cp to copy the executable");
    assert!(copied.success(), "copying the executable: {copied}");
}

#[test]
fn a_spawn_path_that_is_not_an_executable_file_exits_2_and_names_the_path() {
    let assert = cli()
        .args(["run", "--spawn", "/nonexistent/never-spawned"])
        .assert()
        .code(2);
    let stderr = stderr_of(assert);
    assert!(stderr.contains("/nonexistent/never-spawned"), "{stderr}");
    assert!(stderr.contains("is not executable"), "{stderr}");
}

#[test]
fn a_bare_spawn_name_absent_from_path_exits_2_and_names_the_caller_binary() {
    let assert = cli()
        .env("PATH", "")
        .args(["run", "--spawn", "my-acceptor"])
        .assert()
        .code(2);
    let stderr = stderr_of(assert);
    assert!(
        stderr.contains("the `my-acceptor` binary is not available"),
        "{stderr}"
    );
    assert!(stderr.contains("pass its path"), "{stderr}");
}

#[test]
fn a_missing_go_anchor_exits_2_with_the_typed_error() {
    let assert = cli()
        .env("PATH", "")
        .env_remove("HOME")
        .env_remove("XDG_CACHE_HOME")
        .args(["run", "--anchor"])
        .assert()
        .code(2);
    let stderr = stderr_of(assert);
    assert!(
        stderr.contains("the `identity-acceptor` binary is not available"),
        "{stderr}"
    );
    assert!(
        stderr.contains("Put it on an absolute PATH entry"),
        "{stderr}"
    );
}

#[test]
fn a_missing_fabric_nats_beside_the_executable_exits_2_with_one_error_line() {
    let dir = scratch("no-fabric-nats");
    let copy = dir.join("conformance-identity");
    copy_from_a_child_process(&assert_cmd::cargo::cargo_bin("conformance-identity"), &copy);
    let assert = Command::new(&copy)
        .args(["run", "--spawn", "/bin/sh"])
        .assert()
        .code(2);
    let stderr = stderr_of(assert);
    assert!(stderr.starts_with("error: "), "{stderr}");
    assert!(
        stderr.contains("fabric-nats must be built by the workspace"),
        "{stderr}"
    );
    assert!(!stderr.contains("panicked"), "{stderr}");
    assert_eq!(stderr.trim_end().lines().count(), 1, "{stderr}");
}

#[test]
fn a_timeout_the_clock_cannot_represent_exits_2_before_any_infra() {
    for timeout in [
        "18446744073709551615s",
        "9223372036854775807s",
        "200000000000000000m",
        "307445734561825861m",
    ] {
        let assert = cli()
            .args([
                "run",
                "--spawn",
                "/nonexistent/never-spawned",
                "--timeout",
                timeout,
            ])
            .assert()
            .code(2);
        let stderr = stderr_of(assert);
        assert!(stderr.contains("--timeout"), "{timeout}: {stderr}");
        assert!(stderr.contains("value too large"), "{timeout}: {stderr}");
        assert!(!stderr.contains("is not executable"), "{timeout}: {stderr}");
        assert_eq!(stderr.trim_end().lines().count(), 1, "{stderr}");
    }
}

#[test]
fn a_bad_timeout_exits_2() {
    let assert = cli()
        .args(["run", "--anchor", "--timeout", "soon"])
        .assert()
        .code(2);
    assert!(stderr_of(assert).contains("invalid duration"));
}

#[test]
fn an_unknown_scenario_exits_2_before_any_infra() {
    let assert = cli()
        .args([
            "run",
            "--spawn",
            "/nonexistent/never-spawned",
            "--scenarios",
            "a1,a42",
        ])
        .assert()
        .code(2);
    let stderr = stderr_of(assert);
    assert!(stderr.contains("unknown scenario \"a42\""), "{stderr}");
}

#[test]
fn exactly_one_mode_is_required() {
    cli().args(["run"]).assert().code(2);
    cli()
        .args(["run", "--anchor", "--spawn", "./acceptor"])
        .assert()
        .code(2);
    cli()
        .args([
            "run",
            "--anchor",
            "--attach",
            "--nats",
            "nats://127.0.0.1:1",
            "--readyz",
            "http://127.0.0.1:1/readyz",
        ])
        .assert()
        .code(2);
}

#[test]
fn attach_needs_both_urls_and_the_urls_need_attach() {
    cli().args(["run", "--attach"]).assert().code(2);
    cli()
        .args(["run", "--attach", "--nats", "nats://127.0.0.1:1"])
        .assert()
        .code(2);
    cli()
        .args(["run", "--anchor", "--nats", "nats://127.0.0.1:1"])
        .assert()
        .code(2);
}

#[test]
fn help_names_the_three_modes() {
    let output = cli().args(["run", "--help"]).assert().success();
    let stdout = String::from_utf8(output.get_output().stdout.clone()).expect("utf8 help");
    for flag in ["--spawn", "--anchor", "--attach", "--nats", "--readyz"] {
        assert!(stdout.contains(flag), "{flag}: {stdout}");
    }
}
