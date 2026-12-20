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

fn open_fd_count() -> usize {
    std::fs::read_dir("/proc/self/fd").unwrap().count()
}

fn find_child_sleep_in_session(session_pid: u32) -> Option<u32> {
    let entries = std::fs::read_dir("/proc").ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(pid_str) = name.to_str() else { continue };
        let Ok(pid) = pid_str.parse::<u32>() else { continue };
        let exe = std::fs::read_link(entry.path().join("exe")).ok();
        if !exe.is_some_and(|p| p.ends_with("sleep")) {
            continue;
        }
        let Ok(stat) = std::fs::read_to_string(entry.path().join("stat")) else {
            continue;
        };
        let Some(after) = stat.rsplit(") ").next() else {
            continue;
        };
        let fields: Vec<&str> = after.split_whitespace().collect();
        // Field index 3 after ") " is session id (pid, comm, state, ppid, pgrp, session).
        if fields.get(3).and_then(|s| s.parse::<u32>().ok()) == Some(session_pid) {
            return Some(pid);
        }
    }
    None
}

#[test]
fn close_with_active_foreground_job_cleans_pgrp_and_fds() {
    let baseline_fds = open_fd_count();
    let mut s = PtySession::spawn("/bin/bash", ["--noprofile", "--norc", "-i"], 80, 24).unwrap();
    let shell_pid = s.shell_pid().unwrap();
    let slave = std::fs::read_link(format!("/proc/{shell_pid}/fd/0")).unwrap();
    // Ignore SIGHUP so cleanup must actually terminate the owned foreground pgrp.
    s.write_input(b"stty -echo; PS1=''; (trap '' HUP; exec /bin/sleep 30)\r");
    let mut sleep_pid = None;
    until(&mut s, |_| {
        sleep_pid = find_child_sleep_in_session(shell_pid);
        sleep_pid.is_some()
    });
    let sleep_pid = sleep_pid.unwrap();
    assert!(Path::new(&format!("/proc/{sleep_pid}")).exists());
    let start = Instant::now();
    drop(s);
    assert!(start.elapsed() < Duration::from_secs(2));
    assert!(!Path::new(&format!("/proc/{shell_pid}")).exists(), "shell leaked");
    assert!(!Path::new(&format!("/proc/{sleep_pid}")).exists(), "foreground HUP-ignoring job leaked");
    assert!(!slave.exists(), "PTY slave still allocated");
    assert!(
        open_fd_count() <= baseline_fds,
        "fd count grew: baseline={baseline_fds} after={}",
        open_fd_count()
    );
}

#[test]
fn dual_sessions_isolated_cwd_resize_and_sequential_reopen() {
    let base = std::env::temp_dir().join(format!("autoterm_dual_pty_{}", std::process::id()));
    let dir_a = base.join("会话甲 dir");
    let dir_b = base.join("会话乙 dir");
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&dir_a).unwrap();
    std::fs::create_dir_all(&dir_b).unwrap();

    let mut a = PtySession::spawn_in(
        "/bin/bash",
        ["--noprofile", "--norc", "-i"],
        Some(&dir_a),
        84,
        18,
    )
    .unwrap();
    let mut b = PtySession::spawn_in(
        "/bin/bash",
        ["--noprofile", "--norc", "-i"],
        Some(&dir_b),
        96,
        22,
    )
    .unwrap();
    a.write_input("stty -echo; PS1=''; pwd; stty size; printf 'MARK_A=中文甲\\n'\r".as_bytes());
    b.write_input("stty -echo; PS1=''; pwd; stty size; printf 'MARK_B=中文乙\\n'\r".as_bytes());
    line(&mut a, "18 84");
    line(&mut b, "22 96");
    until(&mut a, |s| {
        s.term.visible_lines().iter().any(|l| l.replace(' ', "") == "MARK_A=中文甲")
    });
    until(&mut b, |s| {
        s.term.visible_lines().iter().any(|l| l.replace(' ', "") == "MARK_B=中文乙")
    });
    let a_text = a.term.visible_lines().join("\n").replace(' ', "");
    let b_text = b.term.visible_lines().join("\n").replace(' ', "");
    assert!(a_text.contains("会话甲") && !a_text.contains("MARK_B") && !a_text.contains("会话乙"));
    assert!(b_text.contains("会话乙") && !b_text.contains("MARK_A") && !b_text.contains("会话甲"));

    // Destroy first session, then open a third session and confirm zero stale text.
    drop(a);
    let mut c = PtySession::spawn_in(
        "/bin/bash",
        ["--noprofile", "--norc", "-i"],
        Some(&dir_a),
        80,
        24,
    )
    .unwrap();
    c.write_input(b"stty -echo; PS1=''; printf 'MARK_C=fresh\\n'\r");
    line(&mut c, "MARK_C=fresh");
    let c_text = c.term.visible_lines().join("\n");
    assert!(!c_text.contains("MARK_A") && !c_text.contains("MARK_B"));
    drop(b);
    drop(c);
    let _ = std::fs::remove_dir_all(&base);
}
