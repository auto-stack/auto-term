//! Direct consumer of the product sidecar. Build separately with the same
//! runtime crates as the Linux package, then run each library case in a new process.
#![cfg(target_os = "linux")]

#[path = "../term.rs"]
#[allow(dead_code)]
mod term;

fn main() {
    let mode = std::env::args().nth(1).expect("expected accept or reject");
    assert!(matches!(mode.as_str(), "accept" | "reject"));
    let handle = term::engine_spawn_ex(
        "/bin/bash",
        vec!["--noprofile".into(), "--norc".into()],
        "",
        80,
        24,
    );
    if mode == "reject" {
        assert_eq!(handle, 0, "unexpected fallback engine");
        return;
    }
    assert!(handle > 0);
    term::engine_write_raw(handle, "printf '\\nanswer=%d\\n' $((3*14)); exit 37\r");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    loop {
        let rows = term::engine_rows(handle);
        if rows.iter().any(|r| r.trim() == "[AutoTerm exit: 37]") {
            assert!(rows.iter().any(|r| r.trim() == "answer=42"));
            break;
        }
        assert!(std::time::Instant::now() < deadline, "{rows:?}");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(term::engine_is_exited(handle));
    term::engine_free(handle);
}
