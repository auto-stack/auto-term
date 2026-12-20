//! autoterm-core::pty — PTY 会话:spawn、reader 线程、答案回写、
//! resize、kill/wait 生命周期。
//!
// SPDX-License-Identifier: Apache-2.0
//! 约定(继承 PLAN-001 结论,docs/designs/001):
//! - reader 线程独占主端读句柄,经 channel 送字节块;空 Vec 是 EOF 哨兵;
//! - DSR/DA 应答必须回写主端(`Event::PtyWrite`),否则 shell 不画提示符;
//! - resize 先仿真核心后 ConPTY。
//!
//! **ConPTY 平台事实(PLAN-002 T2 实测)**:主端读流在会话持活期间
//! **不会得到 EOF**——conhost 在输入写端/master 句柄关闭前不终止,
//! 输出管道保持打开(Unix PTY 在子进程退出后即 EOF,两者语义不同)。
//! 因此子进程退出检测一律走 `Child::try_wait`(见 `exited()`),
//! `eof()` 仅在 teardown 后才有意义。

use std::ffi::OsStr;
use std::io::{Read, Write};
use std::path::Path;
#[cfg(windows)]
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::thread;
#[cfg(windows)]
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use portable_pty::{Child, CommandBuilder, MasterPty, PtySize};

use crate::term::TermSession;

/// 一条完整的终端会话:PTY 子进程 + 仿真核心,一对一绑定。
pub struct PtySession {
    /// 仿真核心(网格/回滚/颜色);公开供渲染层快照。
    pub term: TermSession,
    master: Option<Box<dyn MasterPty + Send>>,
    status: Option<portable_pty::ExitStatus>,
    reader: Option<thread::JoinHandle<()>>,
    stopping: std::sync::Arc<std::sync::atomic::AtomicBool>,
    #[cfg(target_os = "linux")]
    master_fd: libc::c_int,
    #[cfg(target_os = "linux")]
    session_id: Option<libc::pid_t>,
    #[cfg(target_os = "linux")]
    last_fg_pgrp: Option<libc::pid_t>,
    child: Option<Box<dyn Child + Send + Sync>>,
    /// 014:reader→drain **环形缓冲**(512 块 ≈ ≤8MB;满则丢最旧并计
    /// 数)——结构性内存上限,替代无界 mpsc(内存暴涨冲死系统的直接
    /// 路径)。溢出计数经 `overflow_dropped()` 暴露(预警/取证)。
    ring: std::sync::Arc<std::sync::Mutex<crate::ring::RingBuffer<Vec<u8>>>>,
    /// reader 侧 EOF(reader 置位;drain 读到即进入退出态——环内空块
    /// 哨兵可能被挤掉,EOF 不能走数据面)。
    reader_eof: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// 累计被环挤掉的块数(预警/取证;reader 侧维护)。
    overflow_dropped: std::sync::Arc<std::sync::atomic::AtomicU64>,
    writer: Option<Box<dyn Write + Send>>,
    eof: bool,
    /// 累计喂入仿真核心的字节数(取证/诊断)。
    bytes_fed: u64,
    /// reader→drain 之间的未消费积压字节(014 泄漏探针:1GB/s 暴涨
    /// 嫌疑盲区;Arc 与 reader 线程共享)。
    pending_bytes: std::sync::Arc<std::sync::atomic::AtomicU64>,
    /// reader 是否因积压超限暂停读取(反压中;014 报警面:UI 经
    /// `autoterm_engine_backlog_paused` 回读,横幅告知用户)。
    backpressured: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// reader 唤醒通道接收端(UI 事件驱动订阅用;取走后由订阅持有)。
    notify_rx: Option<Receiver<()>>,
    /// spawn 的程序名(UI 侧 Ctrl+C auto 模式按 shell 判定用)。
    program: String,
    /// shell 进程 ID(CTRL_C_EVENT 注入目标;child 持有期内有效)。
    shell_pid: Option<u32>,
}

impl PtySession {
    /// 申请 PTY 并 spawn 子进程;TERM 按真彩终端声明(alacritty/truecolor)。
    pub fn spawn<I, S>(program: &str, args: I, cols: usize, rows: usize) -> Result<Self>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        Self::spawn_in(program, args, None, cols, rows)
    }

    /// PLAN-018 D1 SpawnSpec:带工作目录的 spawn 变体。`cwd` 为 None 或
    /// 空路径 = 继承宿主进程工作目录(portable-pty `CommandBuilder::cwd`
    /// 既有能力接线;多 Pane 各带静态 cwd 的引擎面基础)。
    pub fn spawn_in<I, S>(
        program: &str,
        args: I,
        cwd: Option<&Path>,
        cols: usize,
        rows: usize,
    ) -> Result<Self>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        #[cfg(target_os = "linux")]
        let cwd = {
            // portable-pty otherwise silently substitutes HOME for both a
            // missing and a nonexistent directory. Preserve host cwd explicitly.
            let path = match cwd.filter(|p| !p.as_os_str().is_empty()) {
                Some(dir) => dir.to_path_buf(),
                None => std::env::current_dir().context("get terminal cwd")?,
            };
            anyhow::ensure!(path.is_dir(), "invalid terminal cwd: {}", path.display());
            Some(path)
        };
        #[cfg(target_os = "linux")]
        let cwd = cwd.as_deref();
        let pty_system = portable_pty::native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows: rows as u16,
                cols: cols as u16,
                ..Default::default()
            })
            .context("openpty: 基座 PTY 申请失败")?;

        let mut cmd = CommandBuilder::new(program);
        for arg in args {
            cmd.arg(arg);
        }
        if let Some(dir) = cwd.filter(|p| !p.as_os_str().is_empty()) {
            cmd.cwd(dir);
        }
        // 不继承宿主终端的能力声明;AutoTerm 即终端,自报家门。
        cmd.env_remove("TERM");
        cmd.env("TERM", "alacritty");
        cmd.env("COLORTERM", "truecolor");

        #[cfg(target_os = "linux")]
        let master_fd = pair.master.as_raw_fd().context("missing PTY master fd")?;
        // Acquire fallible handles before launching the child. A failed dup
        // must not strand a live shell without a session owner.
        let reader = pair.master.try_clone_reader().context("take reader")?;
        let writer = pair.master.take_writer().context("take writer")?;
        let mut child = pair
            .slave
            .spawn_command(cmd)
            .with_context(|| format!("spawn {program} 失败"))?;
        let shell_pid = child.process_id();
        #[cfg(target_os = "linux")]
        let session_id = shell_pid.and_then(|pid| {
            // SAFETY: query session id of the just-spawned PTY child.
            let sid = unsafe { libc::getsid(pid as libc::pid_t) };
            (sid > 0).then_some(sid)
        });
        // 从端句柄用后即弃:保留会阻止 EOF 传播。
        drop(pair.slave);

        let master = pair.master;

        // 014:reader→drain 积压字节计数(reader 入账、drain 销账)。
        let pending_bytes = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
        let reader_pending = std::sync::Arc::clone(&pending_bytes);
        // 014 报警面:反压暂停态(reader 置位/复位,宿主经 FFI 回读)。
        let backpressured = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let reader_backpressured = std::sync::Arc::clone(&backpressured);
        // 014:结构性上限——环形缓冲(512 块 × ≤16KB ≈ ≤8MB),满则丢
        // 最旧并计数。反压(sleep)是第一道流控;环是反压失效时的兜底。
        let ring = std::sync::Arc::new(std::sync::Mutex::new(crate::ring::RingBuffer::new(512)));
        let reader_ring = std::sync::Arc::clone(&ring);
        let reader_overflow = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
        let reader_overflow_writer = std::sync::Arc::clone(&reader_overflow);
        let reader_eof = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let reader_eof_writer = std::sync::Arc::clone(&reader_eof);
        // 每块字节后发一次唤醒:UI 订阅据此即时 drain(事件驱动,
        // 替换 spike 的 16ms 轮询)。发送端只活在 reader 线程——
        // 线程结束时通道断开,UI 侧订阅随之安静。
        let (tx_notify, notify_rx) = channel::<()>();
        let stopping = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stop_reader = std::sync::Arc::clone(&stopping);
        let reader_thread =
            thread::Builder::new()
                .name("autoterm-reader".into())
                .spawn(move || {
                    let mut reader = reader;
                    let mut buf = [0u8; 16384];
                    // 014 积压上限:超过即暂停读取(ConPTY 管道天然反压 child)。
                    // 无界 channel 是 at-app.exe 内存暴涨冲死系统的直接路径
                    // (UI 线程卡住时 reader 独自堆积,GB/s 级);环是第二道兜底。
                    const BACKLOG_CAP: u64 = 8 * 1024 * 1024;
                    loop {
                        while reader_pending.load(std::sync::atomic::Ordering::Relaxed)
                            > BACKLOG_CAP
                        {
                            #[cfg(target_os = "linux")]
                            if stop_reader.load(std::sync::atomic::Ordering::Acquire) {
                                return;
                            }
                            #[cfg(not(target_os = "linux"))]
                            if stop_reader.load(std::sync::atomic::Ordering::Acquire) {
                                break;
                            }
                            reader_backpressured.store(true, std::sync::atomic::Ordering::Relaxed);
                            std::thread::sleep(std::time::Duration::from_millis(5));
                        }
                        reader_backpressured.store(false, std::sync::atomic::Ordering::Relaxed);
                        #[cfg(target_os = "linux")]
                        {
                            if stop_reader.load(std::sync::atomic::Ordering::Acquire) {
                                break;
                            }
                            // A descendant can retain the slave after the shell exits.
                            // Poll the master so Drop can join even without EOF.
                            let mut pfd = libc::pollfd {
                                fd: master_fd,
                                events: libc::POLLIN,
                                revents: 0,
                            };
                            // SAFETY: Drop joins before closing master, and pfd is one live entry.
                            let n = unsafe { libc::poll(&mut pfd, 1, 50) };
                            if n == 0
                                || (n < 0
                                    && std::io::Error::last_os_error().kind()
                                        == std::io::ErrorKind::Interrupted)
                            {
                                continue;
                            }
                            if n < 0 {
                                break;
                            }
                        }
                        match reader.read(&mut buf) {
                            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                            Ok(0) | Err(_) => {
                                reader_eof_writer.store(true, std::sync::atomic::Ordering::Relaxed);
                                let _ = tx_notify.send(());
                                break;
                            }
                            Ok(n) => {
                                if stop_reader.load(std::sync::atomic::Ordering::Acquire) {
                                    continue;
                                }
                                reader_pending
                                    .fetch_add(n as u64, std::sync::atomic::Ordering::Relaxed);
                                let chunk = buf[..n].to_vec();
                                let evicted = if let Ok(mut r) = reader_ring.lock() {
                                    r.push(chunk)
                                } else {
                                    None
                                };
                                if let Some(evicted) = evicted {
                                    reader_overflow_writer
                                        .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                                    // 014 记账修复:被挤块也要销账——否则 pending
                                    // 虚高累计越过上限,reader 永久反压休眠(假死)。
                                    reader_pending.fetch_sub(
                                        evicted.len() as u64,
                                        std::sync::atomic::Ordering::Relaxed,
                                    );
                                }
                                let _ = tx_notify.send(());
                            }
                        }
                    }
                });
        let reader_thread = match reader_thread {
            Ok(handle) => handle,
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(error).context("spawn terminal reader");
            }
        };

        Ok(Self {
            status: None,
            reader: Some(reader_thread),
            stopping,
            #[cfg(target_os = "linux")]
            master_fd,
            #[cfg(target_os = "linux")]
            session_id,
            #[cfg(target_os = "linux")]
            last_fg_pgrp: None,
            term: TermSession::new(cols, rows),
            master: Some(master),
            child: Some(child),
            ring,
            reader_eof,
            overflow_dropped: reader_overflow,
            writer: Some(writer),
            eof: false,
            bytes_fed: 0,
            pending_bytes,
            backpressured,
            notify_rx: Some(notify_rx),
            program: program.to_string(),
            shell_pid,
        })
    }

    /// 取走 reader 唤醒接收端(供 UI 事件驱动订阅;仅首次有效)。
    pub fn take_notify_receiver(&mut self) -> Option<Receiver<()>> {
        self.notify_rx.take()
    }

    /// 收割 reader 环形缓冲积压字节:喂仿真核心,DSR/DA 应答回写主端。
    /// 返回是否喂到了字节(调用方据此决定重绘)。
    pub fn drain(&mut self) -> bool {
        let mut fed = false;
        // 014:EOF 经 reader_eof 标志位(环内空块哨兵可能被挤掉,EOF
        // 不能走数据面)。
        if self.reader_eof.load(std::sync::atomic::Ordering::Relaxed) {
            self.eof = true;
        }
        let chunks = if let Ok(mut ring) = self.ring.lock() {
            Some(ring.take_all())
        } else {
            None
        };
        if let Some(chunks) = chunks {
            for chunk in chunks {
                if chunk.is_empty() {
                    continue;
                }
                self.bytes_fed += chunk.len() as u64;
                self.pending_bytes
                    .fetch_sub(chunk.len() as u64, std::sync::atomic::Ordering::Relaxed);
                self.term.feed(&chunk);
                fed = true;
            }
        }
        let answers = self.term.pump();
        if !answers.is_empty() {
            if let Some(writer) = self.writer.as_mut() {
                let _ = writer.write_all(&answers);
            }
        }
        fed
    }

    /// 累计喂入仿真核心的字节数。
    pub fn bytes_fed(&self) -> u64 {
        self.bytes_fed
    }

    /// reader→drain 之间的未消费积压字节(014 泄漏定位:正常应稳定在
    /// 单 tick 输出量级;若随时间无界增长 = 消费侧跟不上产出侧)。
    pub fn pending_bytes(&self) -> u64 {
        self.pending_bytes
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    /// reader 是否处于反压暂停(积压超上限,暂停读 ConPTY;014 报警面)。
    pub fn backpressure_engaged(&self) -> bool {
        self.backpressured
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    /// 014:被环挤掉的输出块数(溢出预警/取证;0 = 未溢出)。
    pub fn overflow_dropped(&self) -> u64 {
        self.overflow_dropped
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    /// shell 子进程 PID(014 内存哨兵冻结挂钩:宿主挂起产出侧用)。
    pub fn shell_pid(&self) -> Option<u32> {
        self.shell_pid
    }

    /// 键盘输入等宿主→子进程字节。
    pub fn write_input(&mut self, bytes: &[u8]) {
        if let Some(writer) = self.writer.as_mut() {
            let _ = writer.write_all(bytes);
        }
    }

    /// spawn 的程序名(Ctrl+C auto 模式的 shell 判定等)。
    pub fn program(&self) -> &str {
        &self.program
    }

    /// Ctrl+C 中断注入(PLAN-008,DEBTS #12/F2):Windows 经辅助进程
    /// `autoterm-ctrlc.exe` 挂进 shell 所在 ConPTY 控制台,双发
    /// CTRL_C→CTRL_BREAK 广播,使**运行中**的命令真正可中断(裸 0x03
    /// 字节做不到,007 F2 坐实;26200 实测 C 被吞、Break 可达,健康
    /// build 上 C 承担规范语义——见 bin/autoterm-ctrlc.rs 头注)。
    /// helper 缺失/失败一律降级为纯字节路径(修复前行为),绝不
    /// panic。返回事件是否广播成功。
    ///
    /// 诊断走 stderr 而非 log:core 保持零日志依赖(计划验收#5,
    /// Cargo.toml 零 diff)。
    #[cfg(windows)]
    pub fn interrupt(&mut self) -> bool {
        use std::os::windows::process::CommandExt;
        use std::process::Command;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let Some(pid) = self.shell_pid else {
            return false;
        };
        let fallback = |s: &mut Self, why: &str| {
            eprintln!("autoterm: interrupt 降级 0x03 字节路径({why})");
            s.write_input(&[0x03]);
            false
        };
        let Some(helper) = resolve_helper_bin() else {
            return fallback(self, "autoterm-ctrlc.exe 未找到(拷贝部署需与主程序同目录)");
        };
        let mut child = match Command::new(&helper)
            .arg(pid.to_string())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
        {
            Ok(c) => c,
            Err(e) => return fallback(self, &format!("helper spawn 失败: {e}")),
        };
        // 有界等待 ≤3s(50ms 步进自旋,不引 wait-timeout 依赖)。
        // exit 码判定:0 = 干净完成;0xC000013A(STATUS_CONTROL_C_EXIT,
        // i32 = -1073741510)= helper 被自己广播的事件杀死——conhost
        // 向 AttachConsole 进程派发 handler 存在时序竞态(注册了
        // 免疫 handler 仍偶发走默认 handler)。被事件杀死 ⇒ 事件必然
        // 已广播(且 helper 先发 Break,见 bin/autoterm-ctrlc.rs),
        // 故同判成功。
        const STATUS_CONTROL_C_EXIT: i32 = -1073741510;
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    let code = status.code().unwrap_or(-1);
                    if code == 0 || code == STATUS_CONTROL_C_EXIT {
                        return true;
                    }
                    return fallback(self, &format!("autoterm-ctrlc exit={code}"));
                }
                Ok(None) if Instant::now() < deadline => {
                    thread::sleep(Duration::from_millis(50));
                }
                Ok(None) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return fallback(self, "helper 3s 未返回");
                }
                Err(e) => return fallback(self, &format!("helper wait 失败: {e}")),
            }
        }
    }

    /// The tty line discipline dispatches VINTR to its foreground job.
    /// A raw-mode program receives the byte itself.
    #[cfg(not(windows))]
    pub fn interrupt(&mut self) -> bool {
        self.write_input(&[0x03]);
        true
    }

    /// resize:先仿真核心后 ConPTY(spike 验证过的顺序)。
    pub fn resize(&mut self, cols: usize, rows: usize) {
        if !(2..=u16::MAX as usize).contains(&cols) || !(1..=u16::MAX as usize).contains(&rows) {
            return;
        }
        self.term.resize(cols, rows);
        if let Some(master) = self.master.as_ref() {
            let _ = master.resize(PtySize {
                rows: rows as u16,
                cols: cols as u16,
                ..Default::default()
            });
        }
    }

    /// 子进程输出流是否已结束(EOF 哨兵已到)。
    pub fn eof(&self) -> bool {
        self.eof
    }

    /// 子进程是否确已退出(try_wait 轮询,不依赖 EOF——见模块头
    /// ConPTY 平台事实)。
    pub fn exited(&mut self) -> bool {
        if let Some(child) = self.child.as_mut() {
            if let Ok(Some(status)) = child.try_wait() {
                self.reaped(status);
            }
        }
        self.status.is_some()
    }

    fn reaped(&mut self, status: portable_pty::ExitStatus) {
        self.status = Some(status);
        self.child = None;
        self.shell_pid = None;
    }

    #[cfg(target_os = "linux")]
    fn capture_fg_pgrp(&mut self) -> Option<libc::pid_t> {
        let sid = self.session_id?;
        // SAFETY: master_fd remains open for the lifetime of PtySession.
        let pgid = unsafe { libc::tcgetpgrp(self.master_fd) };
        if pgid > 0 && unsafe { libc::getsid(pgid) } == sid {
            self.last_fg_pgrp = Some(pgid);
            Some(pgid)
        } else {
            None
        }
    }

    #[cfg(target_os = "linux")]
    fn signal_owned_pgrp(pgid: libc::pid_t, session_id: libc::pid_t, sig: libc::c_int) -> bool {
        if pgid <= 0 || session_id <= 0 {
            return false;
        }
        // SAFETY: only signal a process group verified to belong to this PTY session.
        if unsafe { libc::getsid(pgid) } != session_id {
            return false;
        }
        unsafe { libc::kill(-pgid, sig) == 0 }
    }

    /// Never signal an already reaped PID. portable-pty sends SIGHUP by
    /// numeric PID on Unix, where a later child could reuse it.
    pub fn kill(&mut self) {
        if !self.exited() {
            #[cfg(target_os = "linux")]
            if let (Some(pid), Some(sid)) = (self.shell_pid, self.session_id) {
                if let Some(fg) = self.capture_fg_pgrp() {
                    if fg != pid as libc::pid_t {
                        Self::signal_owned_pgrp(fg, sid, libc::SIGHUP);
                    }
                }
                Self::signal_owned_pgrp(pid as libc::pid_t, sid, libc::SIGHUP);
            }
            if let Some(child) = self.child.as_mut() {
                let _ = child.kill();
                self.exited();
            }
        }
    }

    pub fn wait(&mut self) -> Result<portable_pty::ExitStatus> {
        if let Some(status) = &self.status {
            return Ok(status.clone());
        }
        let child = self.child.as_mut().context("missing child")?;
        let status = child.wait().context("wait child")?;
        self.reaped(status.clone());
        Ok(status)
    }
}

impl Drop for PtySession {
    fn drop(&mut self) {
        // 安全网:窗口关闭语义(T8)之外,任何析构路径都不留孤儿进程。
        self.stopping
            .store(true, std::sync::atomic::Ordering::Release);
        #[cfg(target_os = "linux")]
        let fg_before = self.capture_fg_pgrp();
        self.kill();
        let _ = self.wait();
        #[cfg(target_os = "linux")]
        if let Some(sid) = self.session_id {
            let mut pgrps = Vec::new();
            for candidate in [fg_before, self.last_fg_pgrp, Some(sid)]
                .into_iter()
                .flatten()
            {
                if candidate > 0 && !pgrps.contains(&candidate) {
                    pgrps.push(candidate);
                }
            }
            let deadline = std::time::Instant::now() + std::time::Duration::from_millis(500);
            for pgid in &pgrps {
                if Self::signal_owned_pgrp(*pgid, sid, 0) {
                    Self::signal_owned_pgrp(*pgid, sid, libc::SIGKILL);
                }
            }
            while std::time::Instant::now() < deadline {
                let any_alive = pgrps
                    .iter()
                    .any(|pgid| Self::signal_owned_pgrp(*pgid, sid, 0));
                if !any_alive {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }
        #[cfg(target_os = "linux")]
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
        #[cfg(not(target_os = "linux"))]
        {
            drop(self.writer.take());
            drop(self.master.take());
            if let Some(reader) = self.reader.take() {
                let _ = reader.join();
            }
        }
    }
}

/// 辅助进程定位(三级,与 007 ash_bin 同风格):
/// ① env `CARGO_BIN_EXE_AUTOTERM_CTRLC`(cargo 为本 crate 集成测试
///    注入,直指 build 产物);
/// ② env `AUTOTERM_CTRLC_BIN`(人工/部署覆盖);
/// ③ 当前 exe 向上 ≤3 级父目录(测试布局 target/*/deps → target/*,
///    安装布局同目录/上一级)。
#[cfg(windows)]
fn resolve_helper_bin() -> Option<PathBuf> {
    for var in ["CARGO_BIN_EXE_AUTOTERM_CTRLC", "AUTOTERM_CTRLC_BIN"] {
        if let Ok(p) = std::env::var(var) {
            let p = PathBuf::from(p);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    std::env::current_exe()
        .ok()
        .and_then(|exe| resolve_helper_bin_from(&exe))
}

/// 纯函数:exe 所在目录起,自身 + 向上至多 3 级父目录内找
/// `autoterm-ctrlc.exe`。
#[cfg(windows)]
fn resolve_helper_bin_from(exe: &Path) -> Option<PathBuf> {
    exe.parent().and_then(|dir| {
        dir.ancestors().take(4).find_map(|d| {
            d.join("autoterm-ctrlc.exe")
                .is_file()
                .then(|| d.join("autoterm-ctrlc.exe"))
        })
    })
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    /// T2 路径走查:target/{debug}/deps 布局向上命中;3 级之外不可达。
    /// (纯函数,临时目录自建布局,零新依赖;清理尽力而为。)
    #[test]
    fn resolve_helper_bin_walks_up_max_three_levels() {
        let base = std::env::temp_dir().join(format!("at_ctrlc_{}", std::process::id()));
        let deps = base.join("target").join("debug").join("deps");
        let bin = base.join("target").join("debug");
        std::fs::create_dir_all(&deps).unwrap();
        std::fs::write(deps.join("autoterm.exe"), b"").unwrap();
        std::fs::write(bin.join("autoterm-ctrlc.exe"), b"").unwrap();
        let found = resolve_helper_bin_from(&deps.join("autoterm.exe")).unwrap();
        assert_eq!(found, bin.join("autoterm-ctrlc.exe"));
        // helper 距 exe 4 级(3 级上限之外)→ None
        let far = base.join("a").join("b").join("c").join("d");
        std::fs::create_dir_all(&far).unwrap();
        std::fs::write(base.join("autoterm-ctrlc.exe"), b"").unwrap();
        assert_eq!(resolve_helper_bin_from(&far.join("x.exe")), None);
        let _ = std::fs::remove_dir_all(&base);
    }
}
