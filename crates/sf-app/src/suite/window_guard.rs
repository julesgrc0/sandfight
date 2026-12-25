use crate::window_guard::exit_on_panic;
use std::process::Command;

const CHILD_VARIABLE: &str = "SF_WINDOW_GUARD_CHILD";
const TEST_NAME: &str = "suite::window_guard::panic_while_opening_the_window_exits_with_status_one";

#[test]
fn panic_while_opening_the_window_exits_with_status_one() {
    if std::env::var_os(CHILD_VARIABLE).is_some() {
        exit_on_panic(|| -> () { panic!("essai") });
        return;
    }
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", TEST_NAME, "--nocapture"])
        .env(CHILD_VARIABLE, "1")
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr.contains("n'a pas pu ouvrir sa fenêtre"));
    assert!(stderr.contains("essai"));
}
