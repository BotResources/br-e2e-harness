use std::path::{Path, PathBuf};

use assert_cmd::Command;
use conformance_passport::{ALL, locate_subject};

const WRONG_SEAL_KEY: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";

fn cli() -> Command {
    Command::cargo_bin("conformance-passport").expect("cargo bin")
}

#[tokio::test]
#[ignore = "real-infra: needs `nats-server` and the prebuilt `identity-passport` on PATH"]
async fn anchor_run_passes_every_scenario_against_the_go_reference_subject() {
    let stdout = tokio::task::spawn_blocking(|| {
        cli()
            .args(["run", "--anchor", "--format", "json"])
            .assert()
            .success()
            .get_output()
            .stdout
            .clone()
    })
    .await
    .expect("cli task");

    let stdout = String::from_utf8(stdout).expect("utf8 report");
    let report: serde_json::Value = serde_json::from_str(&stdout).expect("json report");
    assert_eq!(report["conformant"], serde_json::json!(true), "{stdout}");
    assert_eq!(report["passed"], serde_json::json!(ALL.len()), "{stdout}");
    assert_eq!(report["failed"], serde_json::json!(0), "{stdout}");
    assert_eq!(report["skipped"], serde_json::json!(0), "{stdout}");
    let checks: Vec<&str> = report["outcomes"]
        .as_array()
        .expect("outcomes")
        .iter()
        .map(|o| o["check"].as_str().expect("check"))
        .collect();
    assert_eq!(
        checks.last(),
        Some(&"p8"),
        "the destructive p8 runs last: {checks:?}"
    );
    assert_eq!(report["subject"], serde_json::json!("identity-passport"));
}

#[tokio::test]
#[ignore = "real-infra: needs `nats-server` and the prebuilt `identity-passport` on PATH"]
async fn spawn_run_writes_a_conformant_junit_report_for_a_subset_of_scenarios() {
    let anchor = locate_subject().await.expect("the anchor binary");
    let report_path = scratch().join("passport-junit.xml");
    std::fs::remove_file(&report_path).ok();

    let path = report_path.clone();
    tokio::task::spawn_blocking(move || {
        cli()
            .args([
                "run",
                "--spawn",
                &anchor.to_string_lossy(),
                "--scenarios",
                "p4,p1",
                "--subject-label",
                "ref-subject",
                "--format",
                "junit",
                "--output",
                &path.to_string_lossy(),
            ])
            .assert()
            .success()
            .stdout("");
    })
    .await
    .expect("cli task");

    let xml = std::fs::read_to_string(&report_path).expect("junit report written");
    assert!(
        xml.contains("<testsuite name=\"ref-subject\" tests=\"2\" failures=\"0\" skipped=\"0\">"),
        "{xml}"
    );
    assert!(
        xml.contains("name=\"p1\"") && xml.contains("name=\"p4\""),
        "{xml}"
    );
}

#[tokio::test]
#[ignore = "real-infra: needs `nats-server` and the prebuilt `identity-passport` on PATH"]
async fn a_subject_that_cannot_open_the_seal_is_non_conformant_with_exit_1() {
    let anchor = locate_subject().await.expect("the anchor binary");
    let twin = scratch().join("wrong-seal-key-twin.sh");
    write_script_from_a_child_process(
        &twin,
        &format!(
            "#!/bin/sh\nexport BEARER_SEAL_KEY={WRONG_SEAL_KEY}\nexec \"{}\"\n",
            anchor.display()
        ),
    );

    let stdout = tokio::task::spawn_blocking(move || {
        cli()
            .args([
                "run",
                "--spawn",
                &twin.to_string_lossy(),
                "--scenarios",
                "p1,p4",
                "--format",
                "human",
            ])
            .assert()
            .code(1)
            .get_output()
            .stdout
            .clone()
    })
    .await
    .expect("cli task");

    let stdout = String::from_utf8(stdout).expect("utf8 report");
    assert!(stdout.contains("[FAIL] p1"), "{stdout}");
    assert!(stdout.contains("[PASS] p4"), "{stdout}");
    assert!(stdout.contains("NON-CONFORMANT"), "{stdout}");
}

#[tokio::test]
#[ignore = "real-infra: needs `nats-server` on PATH"]
async fn a_subject_that_never_reports_ready_exits_2_with_the_readiness_sentence() {
    let script = scratch().join("never-ready.sh");
    write_script_from_a_child_process(&script, "#!/bin/sh\nexec sleep 30\n");

    let stderr = tokio::task::spawn_blocking(move || {
        cli()
            .args([
                "run",
                "--spawn",
                &script.to_string_lossy(),
                "--timeout",
                "500ms",
            ])
            .assert()
            .code(2)
            .get_output()
            .stderr
            .clone()
    })
    .await
    .expect("cli task");

    let stderr = String::from_utf8(stderr).expect("utf8 stderr");
    assert!(
        stderr.contains("timed out waiting for the passport subject to report /readyz=200"),
        "{stderr}"
    );
}

#[test]
#[ignore = "real-infra: needs `nats-server` and the prebuilt `identity-passport` on PATH"]
fn a_closed_stdout_exits_2_with_one_error_line_instead_of_a_silent_101() {
    let (reader, writer) = std::io::pipe().expect("pipe");
    let bin = assert_cmd::cargo::cargo_bin("conformance-passport");
    let mut child = std::process::Command::new(bin)
        .args(["run", "--anchor", "--scenarios", "p4", "--format", "json"])
        .stdout(writer)
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("spawn the cli");
    drop(reader);

    let mut stderr = String::new();
    std::io::Read::read_to_string(&mut child.stderr.take().expect("stderr"), &mut stderr)
        .expect("read stderr");
    let status = child.wait().expect("wait");

    assert_eq!(status.code(), Some(2), "{stderr}");
    assert!(
        stderr.starts_with("error: writing report to stdout"),
        "{stderr}"
    );
    assert_eq!(stderr.trim_end().lines().count(), 1, "{stderr}");
}

fn write_script_from_a_child_process(path: &Path, body: &str) {
    let written = std::process::Command::new("/bin/sh")
        .args([
            "-c",
            "printf '%s' \"$1\" > \"$2\" && chmod 755 \"$2\"",
            "sh",
            body,
        ])
        .arg(path)
        .status()
        .expect("run /bin/sh to write the script");
    assert!(written.success(), "writing the script: {written}");
}

fn scratch() -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("conformance-passport-cli");
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}
