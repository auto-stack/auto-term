//! Linux PTY integration. No user startup scripts or inherited interactive shell.
#![cfg(target_os = "linux")]

use autoterm_core::{Column, Line, Point, PtySession, SelectionType, Side};
use std::path::Path;
use std::time::{Duration, Instant};

fn bash(script: &str) -> PtySession {
    PtySession::spawn("/bin/bash", ["--noprofile", "--norc", "-c", script], 80, 12).unwrap()
}

fn until(session: &mut PtySession, mut test: impl FnMut(&mut PtySession) -> bool) {
    let start = Instant::now();
    loop {
        session.drain();
        if test(session) {
            return;
        }
        assert!(
            start.elapsed() < Duration::from_secs(2),
            "grid: {:?}",
            session.term.visible_lines()
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn line(session: &mut PtySession, expected: &str) {
    until(session, |s| {
        s.term.visible_lines().iter().any(|v| v == expected)
    });
}

#[test]
fn tty_io_resize_and_history() {
    // Signal readiness after the trap is installed. A local resize alone
    // cannot produce the WINCH marker or update stty's dimensions.
    let mut s = bash(
        r#"
        test -t 0 && test -t 1 && test -t 2 || exit 71
        trap 'printf "WINCH="; stty size' WINCH
        stty -echo
        echo READY
        read -r word
        printf 'answer=%s:%d\n' "$word" "$((19+23))"
        read -r _
        printf 'item-%02d\n' {1..40}
    "#,
    );
    line(&mut s, "READY");
    s.resize(92, 16);
    s.write_input("中文🙂\r".as_bytes());
    line(&mut s, "WINCH=16 92");
    until(&mut s, |s| {
        s.term
            .visible_lines()
            .iter()
            .any(|v| v.replace(' ', "") == "answer=中文🙂:42")
    });
    s.write_input(b"go\r");
    line(&mut s, "item-40");
    until(&mut s, |s| s.eof() && s.exited());
    assert!(s.wait().unwrap().success());
    assert!(s.term.history_size() > 20);
    s.term.scroll(10);
    let row = s
        .term
        .visible_lines()
        .iter()
        .position(|v| v == "item-20")
        .unwrap();
    let at = |col| Point::new(Line(row as i32 - 10), Column(col));
    s.term
        .begin_selection(SelectionType::Simple, at(0), Side::Left);
    s.term.update_selection(at(6), Side::Right);
    assert_eq!(s.term.selection_text().as_deref(), Some("item-20"));
    s.term.scroll_to_bottom();
    assert_eq!(s.term.display_offset(), 0);
}

#[test]
fn interrupt_foreground_and_reuse_shell() {
    let mut s = PtySession::spawn("/bin/bash", ["--noprofile", "--norc", "-i"], 100, 20).unwrap();
    let pid = s.shell_pid().unwrap();
    s.write_input(b"stty -echo; PS1=''; /bin/sleep 6\r");
    let children = format!("/proc/{pid}/task/{pid}/children");
    let mut job = None;
    until(&mut s, |_| {
        let current = std::fs::read_to_string(&children).unwrap_or_default();
        job = current.split_whitespace().find_map(|child| {
            let path = std::path::PathBuf::from(format!("/proc/{child}"));
            let exe = std::fs::read_link(path.join("exe")).ok()?;
            exe.ends_with("sleep").then_some(path)
        });
        job.is_some()
    });
    assert!(s.interrupt());
    s.write_input(b"printf '\\ninterrupt=%s alive=%s\\n' \"$?\" \"$$\"\r");
    line(&mut s, &format!("interrupt=130 alive={pid}"));
    assert!(!job.unwrap().exists());
    s.write_input(b"exit 37\r");
    until(&mut s, |s| s.exited());
    assert_eq!(s.wait().unwrap().exit_code(), 37);
    assert_eq!(s.shell_pid(), None);
    s.kill();
    assert_eq!(s.wait().unwrap().exit_code(), 37);
}

#[test]
fn bad_program_and_cwd_fail_without_substitution() {
    let err = PtySession::spawn("/nonexistent/autoterm-shell", ["-i"], 80, 24)
        .err()
        .unwrap();
    assert!(
        err.to_string()
            .contains("spawn /nonexistent/autoterm-shell")
    );
    let result = PtySession::spawn_in(
        "/bin/bash",
        ["-c", "exit"],
        Some(Path::new("/dev/null")),
        80,
        24,
    );
    assert!(
        result
            .err()
            .unwrap()
            .to_string()
            .contains("invalid terminal cwd")
    );
}

#[test]
fn close_live_session_and_reopen() {
    for _ in 0..3 {
        let mut s = bash("echo READY; read -r word");
        line(&mut s, "READY");
        let pid = s.shell_pid().unwrap();
        let proc = format!("/proc/{pid}");
        let slave = std::fs::read_link(format!("{proc}/fd/0")).unwrap();
        assert!(slave.starts_with("/dev/pts"));
        drop(s);
        assert!(!Path::new(&proc).exists());
        assert!(!slave.exists(), "PTY still allocated");
    }
}

#[test]
fn close_joins_reader_even_when_slave_is_held_open() {
    use std::os::unix::fs::OpenOptionsExt;
    let mut s = bash("echo READY; read -r word");
    line(&mut s, "READY");
    let pid = s.shell_pid().unwrap();
    let slave = std::fs::read_link(format!("/proc/{pid}/fd/0")).unwrap();
    let held = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOCTTY)
        .open(&slave)
        .unwrap();
    // Keeping a second slave fd open prevents a blocking master read from
    // returning EOF. The session must close *its* fds independently.
    let start = Instant::now();
    drop(s);
    assert!(start.elapsed() < Duration::from_secs(1));
    assert!(!Path::new(&format!("/proc/{pid}")).exists());
    assert!(!slave.exists(), "reader kept its master open");
    drop(held);
}
