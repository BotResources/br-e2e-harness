use std::path::{Path, PathBuf};

use assert_cmd::Command;
use conformance_directory::locate_anchor;

fn cli() -> Command {
    Command::cargo_bin("conformance-directory").expect("cargo bin")
}

fn stderr_of(assert: assert_cmd::assert::Assert) -> String {
    String::from_utf8(assert.get_output().stderr.clone()).expect("utf8 stderr")
}

fn scratch(label: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("conformance-directory-cli")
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
#[ignore = "real-infra: needs `nats-server` and the prebuilt `identity-directory` on PATH"]
fn a_missing_fabric_nats_exits_2_with_one_error_line_and_no_panic_text() {
    let anchor = locate_anchor_blocking();
    let dir = scratch("no-fabric-nats");
    let copy = dir.join("conformance-directory");
    copy_from_a_child_process(
        &assert_cmd::cargo::cargo_bin("conformance-directory"),
        &copy,
    );
    let assert = Command::new(&copy)
        .args([
            "run",
            "--anchor-binary",
            &anchor.to_string_lossy(),
            "--checks",
            "p1",
        ])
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
#[ignore = "real-infra: needs the prebuilt `identity-directory` on PATH and `fabric-nats` built in the same target directory"]
fn a_missing_nats_server_exits_2_with_one_error_line_and_no_panic_text() {
    let anchor = locate_anchor_blocking();
    let only_sh = scratch("only-sh");
    std::os::unix::fs::symlink("/bin/sh", only_sh.join("sh")).expect("link sh");
    let assert = cli()
        .env("PATH", &only_sh)
        .args([
            "run",
            "--anchor-binary",
            &anchor.to_string_lossy(),
            "--checks",
            "p1",
        ])
        .assert()
        .code(2);
    let stderr = stderr_of(assert);
    assert!(stderr.starts_with("error: "), "{stderr}");
    assert!(stderr.contains("nats-server"), "{stderr}");
    assert!(!stderr.contains("panicked"), "{stderr}");
    assert_eq!(stderr.trim_end().lines().count(), 1, "{stderr}");
}

fn locate_anchor_blocking() -> PathBuf {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime")
        .block_on(locate_anchor())
        .expect("the anchor binary")
}
