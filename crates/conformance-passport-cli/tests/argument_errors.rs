use assert_cmd::Command;

fn cli() -> Command {
    Command::cargo_bin("conformance-passport").expect("cargo bin")
}

fn stderr_of(assert: assert_cmd::assert::Assert) -> String {
    String::from_utf8(assert.get_output().stderr.clone()).expect("utf8 stderr")
}

#[test]
fn a_spawn_path_that_is_not_an_executable_file_exits_2_and_names_the_path() {
    let assert = cli()
        .args(["run", "--spawn", "/nonexistent/never-spawned"])
        .assert()
        .code(2);
    let stderr = stderr_of(assert);
    assert!(stderr.contains("/nonexistent/never-spawned"), "{stderr}");
    assert!(stderr.contains("not an executable file"), "{stderr}");
}

#[test]
fn a_bare_spawn_name_absent_from_path_exits_2_and_names_the_caller_binary() {
    let assert = cli()
        .env("PATH", "")
        .args(["run", "--spawn", "my-service"])
        .assert()
        .code(2);
    let stderr = stderr_of(assert);
    assert!(
        stderr.contains("`my-service` was not found on PATH"),
        "{stderr}"
    );
    assert!(!stderr.contains("identity-passport"), "{stderr}");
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
        stderr.contains("the `identity-passport` binary is not available"),
        "{stderr}"
    );
    assert!(stderr.contains("Put it on PATH"), "{stderr}");
}

#[test]
fn a_missing_nats_server_exits_2_with_one_error_line_and_no_panic_text() {
    let assert = cli()
        .env("PATH", "")
        .args(["run", "--spawn", "/bin/sh"])
        .assert()
        .code(2);
    let stderr = stderr_of(assert);
    assert!(stderr.contains("nats-server not found on PATH"), "{stderr}");
    assert!(stderr.starts_with("error: "), "{stderr}");
    assert!(!stderr.contains("panicked"), "{stderr}");
    assert!(!stderr.contains("RUST_BACKTRACE"), "{stderr}");
    assert_eq!(stderr.trim_end().lines().count(), 1, "{stderr}");
}

#[test]
fn an_overflowing_timeout_exits_2_instead_of_wrapping() {
    let assert = cli()
        .args(["run", "--anchor", "--timeout", "307445734561825861m"])
        .assert()
        .code(2);
    let stderr = stderr_of(assert);
    assert!(stderr.contains("value too large"), "{stderr}");
}

#[test]
fn a_timeout_the_clock_cannot_represent_exits_2_before_any_infra() {
    for timeout in [
        "18446744073709551615s",
        "9223372036854775807s",
        "200000000000000000m",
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
        assert!(
            !stderr.contains("not an executable file"),
            "{timeout}: {stderr}"
        );
        assert_eq!(stderr.trim_end().lines().count(), 1, "{stderr}");
    }
}

#[test]
fn an_unknown_scenario_exits_2_before_any_infra() {
    let assert = cli()
        .args([
            "run",
            "--spawn",
            "/nonexistent/never-spawned",
            "--scenarios",
            "p1,p42",
        ])
        .assert()
        .code(2);
    let stderr = stderr_of(assert);
    assert!(stderr.contains("unknown scenario \"p42\""), "{stderr}");
}

#[test]
fn the_offline_g4_check_is_not_a_selectable_scenario() {
    let assert = cli()
        .args(["run", "--anchor", "--scenarios", "g4"])
        .assert()
        .code(2);
    let stderr = stderr_of(assert);
    assert!(stderr.contains("unknown scenario \"g4\""), "{stderr}");
}

#[test]
fn a_bad_timeout_exits_2() {
    let assert = cli()
        .args(["run", "--anchor", "--timeout", "soon"])
        .assert()
        .code(2);
    let stderr = stderr_of(assert);
    assert!(stderr.contains("invalid duration"), "{stderr}");
}

#[test]
fn spawn_and_anchor_are_mutually_exclusive_and_one_is_required() {
    cli()
        .args(["run", "--anchor", "--spawn", "./svc"])
        .assert()
        .code(2);
    cli().args(["run"]).assert().code(2);
}

#[test]
fn help_names_the_modes_and_states_there_is_no_attach_mode() {
    let output = cli().args(["run", "--help"]).assert().success();
    let stdout = String::from_utf8(output.get_output().stdout.clone()).expect("utf8 help");
    assert!(stdout.contains("--spawn"), "{stdout}");
    assert!(stdout.contains("--anchor"), "{stdout}");
    assert!(!stdout.contains("--attach"), "{stdout}");
    let top = cli().arg("--help").assert().success();
    let top = String::from_utf8(top.get_output().stdout.clone()).expect("utf8 help");
    assert!(top.contains("no attach mode"), "{top}");
}
