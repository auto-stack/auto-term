//! PLAN-009 T7: 独立进程集成测试——libloading 加载 `autoterm_core.dll`
//! 跑 echo 往返 + resize + interrupt 全链(008 语义:中断杀命令不杀终端)。
//!
//! 这就是 Auto 侧未来消费形态的预演:面对的只有本文件的 FFI 签名 +
//! DLL 文件,不触及 autoterm-core rlib 面。
//!
//! 运行:`cargo test -p autoterm-engine-ffi-tests`(构建顺序由 crate 依赖
//! 保证:autoterm-core 先出 cdylib 产物)。

use std::ffi::{c_char, c_int, CString};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use libloading::{Library, Symbol};

// DLL 面(与 crates/autoterm-core/src/ffi.rs 的 C ABI 一一对应)。
type Spawn = unsafe extern "C" fn(c_int, c_int, *const c_char) -> *mut core::ffi::c_void;
type SpawnEx = unsafe extern "C" fn(
    *const c_char,
    *const *const c_char,
    c_int,
    *const c_char,
    c_int,
    c_int,
) -> *mut core::ffi::c_void;
type WriteInput = unsafe extern "C" fn(*mut core::ffi::c_void, *const u8, usize);
type FeedReady = unsafe extern "C" fn(*mut core::ffi::c_void) -> c_int;
type TakeDirtyRows = unsafe extern "C" fn(*mut core::ffi::c_void, *mut c_int, c_int) -> c_int;
type RowText = unsafe extern "C" fn(*mut core::ffi::c_void, c_int, *mut c_char, c_int) -> c_int;
type Resize = unsafe extern "C" fn(*mut core::ffi::c_void, c_int, c_int);
type Interrupt = unsafe extern "C" fn(*mut core::ffi::c_void) -> c_int;
type IsExited = unsafe extern "C" fn(*mut core::ffi::c_void) -> c_int;
type Free = unsafe extern "C" fn(*mut core::ffi::c_void);

struct Engine {
    lib: Library,
    handle: *mut core::ffi::c_void,
    spawn: Symbol<'static, Spawn>,
    write_input: Symbol<'static, WriteInput>,
    feed_ready: Symbol<'static, FeedReady>,
    take_dirty_rows: Symbol<'static, TakeDirtyRows>,
    row_text: Symbol<'static, RowText>,
    resize: Symbol<'static, Resize>,
    interrupt: Symbol<'static, Interrupt>,
    is_exited: Symbol<'static, IsExited>,
    free: Symbol<'static, Free>,
}

// SAFETY: DLL 面本身是单线程消费约定(与 Auto 侧一致);句柄仅本线程使用。
unsafe impl Send for Engine {}

impl Engine {
    fn load() -> Self {
        Self::load_inner(|lib| unsafe {
            let spawn: Symbol<'static, Spawn> = std::mem::transmute(
                lib.get::<unsafe extern "C" fn(c_int, c_int, *const c_char) -> *mut core::ffi::c_void>(
                    b"autoterm_engine_spawn\0",
                )
                .unwrap(),
            );
            let handle = spawn(80, 24, std::ptr::null());
            (spawn, handle)
        })
    }

    /// PLAN-018 D2:经 `autoterm_engine_spawn_ex` spawn(program/argv/cwd)。
    /// cwd 传 None = NULL(继承宿主)。
    fn load_ex(program: &str, args: &[&str], cwd: Option<&std::path::Path>) -> Self {
        let prog = CString::new(program).unwrap();
        let c_args: Vec<CString> = args.iter().map(|a| CString::new(*a).unwrap()).collect();
        let cwd_buf = cwd.map(|p| CString::new(p.to_str().unwrap()).unwrap());
        Self::load_inner(move |lib| {
            // argv 指针数组须在 move 后的缓冲上取址(悬垂防御)。
            let argv: Vec<*const c_char> = c_args.iter().map(|a| a.as_ptr()).collect();
            let (argv_ptr, argc) = if argv.is_empty() {
                (std::ptr::null(), 0)
            } else {
                (argv.as_ptr(), argv.len() as c_int)
            };
            let cwd_ptr = cwd_buf.as_ref().map(|c| c.as_ptr()).unwrap_or(std::ptr::null());
            unsafe {
                let spawn_ex: Symbol<'static, SpawnEx> = std::mem::transmute(
                    lib.get::<SpawnEx>(b"autoterm_engine_spawn_ex\0").unwrap(),
                );
                let handle = (spawn_ex)(prog.as_ptr(), argv_ptr, argc, cwd_ptr, 80, 24);
                let spawn: Symbol<'static, Spawn> = std::mem::transmute(
                    lib.get::<unsafe extern "C" fn(c_int, c_int, *const c_char) -> *mut core::ffi::c_void>(
                        b"autoterm_engine_spawn\0",
                    )
                    .unwrap(),
                );
                (spawn, handle)
            }
        })
    }

    fn load_inner<F>(get_handle: F) -> Self
    where
        F: FnOnce(
            &Library,
        ) -> (
            Symbol<'static, Spawn>,
            *mut core::ffi::c_void,
        ),
    {
        let dll = dll_path();
        unsafe {
            let lib = Library::new(&dll)
                .unwrap_or_else(|e| panic!("加载 cdylib 失败({}): {e}", dll.display()));
            // libloading 惯用姿势:Symbol 的借用期拉平为 'static——Library
            // 本体保存在 Self 里同生共死,实际安全(官方文档认可的转写)。
            let (spawn, handle) = get_handle(&lib);
            assert!(!handle.is_null(), "spawn 返回 NULL");
            Self {
                handle,
                spawn,
                write_input: std::mem::transmute(
                    lib.get::<unsafe extern "C" fn(*mut core::ffi::c_void, *const u8, usize)>(b"autoterm_engine_write_input\0").unwrap(),
                ),
                feed_ready: std::mem::transmute(
                    lib.get::<unsafe extern "C" fn(*mut core::ffi::c_void) -> c_int>(b"autoterm_engine_feed_ready\0").unwrap(),
                ),
                take_dirty_rows: std::mem::transmute(
                    lib.get::<unsafe extern "C" fn(*mut core::ffi::c_void, *mut c_int, c_int) -> c_int>(b"autoterm_engine_take_dirty_rows\0").unwrap(),
                ),
                row_text: std::mem::transmute(
                    lib.get::<unsafe extern "C" fn(*mut core::ffi::c_void, c_int, *mut c_char, c_int) -> c_int>(b"autoterm_engine_row_text\0").unwrap(),
                ),
                resize: std::mem::transmute(
                    lib.get::<unsafe extern "C" fn(*mut core::ffi::c_void, c_int, c_int)>(b"autoterm_engine_resize\0").unwrap(),
                ),
                interrupt: std::mem::transmute(
                    lib.get::<unsafe extern "C" fn(*mut core::ffi::c_void) -> c_int>(b"autoterm_engine_interrupt\0").unwrap(),
                ),
                is_exited: std::mem::transmute(
                    lib.get::<unsafe extern "C" fn(*mut core::ffi::c_void) -> c_int>(b"autoterm_engine_is_exited\0").unwrap(),
                ),
                free: std::mem::transmute(
                    lib.get::<unsafe extern "C" fn(*mut core::ffi::c_void)>(b"autoterm_engine_free\0").unwrap(),
                ),
                lib,
            }
        }
    }

    fn write(&mut self, s: &str) {
        let bytes = s.as_bytes();
        unsafe { (self.write_input)(self.handle, bytes.as_ptr(), bytes.len()) };
    }

    fn feed(&mut self) -> c_int {
        unsafe { (self.feed_ready)(self.handle) }
    }

    /// 当前全屏快照(仅取文本;样式面由 row_style 符号承担,见 T8/T9)。
    fn snapshot(&mut self) -> Vec<String> {
        let mut rows = [0 as c_int; 64];
        let n = unsafe { (self.take_dirty_rows)(self.handle, rows.as_mut_ptr(), 64) };
        let _ = n;
        let mut out = Vec::new();
        for r in 0..40 {
            let mut buf = [0 as c_char; 512];
            let need =
                unsafe { (self.row_text)(self.handle, r, buf.as_mut_ptr(), 512) };
            if need < 0 {
                break;
            }
            let bytes: Vec<u8> = buf
                .iter()
                .take(need as usize - 1)
                .filter(|&&c| c != 0)
                .map(|&c| c as u8)
                .collect();
            out.push(String::from_utf8_lossy(&bytes).into_owned());
        }
        out
    }

    fn exited(&mut self) -> c_int {
        unsafe { (self.is_exited)(self.handle) }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        unsafe { (self.free)(self.handle) };
    }
}

#[cfg(windows)]
fn dll_path() -> PathBuf {
    if let Ok(p) = std::env::var("AUTOTERM_ENGINE_DLL") {
        return PathBuf::from(p);
    }
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("target/debug/autoterm_core.dll")
}

#[cfg(target_os = "linux")]
fn dll_path() -> PathBuf {
    if let Ok(p) = std::env::var("AUTOTERM_ENGINE_DLL") {
        return PathBuf::from(p);
    }
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("target/debug/libautoterm_core.so")
}

/// 轮询直到快照任一行包含 needle 或超时(500ms 步进; Linux 测试另用快速 poll)。
fn wait_for_text(engine: &mut Engine, needle: &str, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        engine.feed();
        if engine.snapshot().iter().any(|l| l.contains(needle)) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    false
}

#[cfg(target_os = "linux")]
fn wait_for_text_fast(engine: &mut Engine, needle: &str, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        engine.feed();
        if engine.snapshot().iter().any(|l| l.contains(needle)) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    false
}

#[cfg(windows)]
#[test]
fn ffi_echo_resize_interrupt_round_trip() {
    let mut engine = Engine::load();

    // —— echo 往返:写入命令 → 提示符/回显出现在网格文本 ——
    engine.write("echo autoterm_ffi_ok\r\n");
    assert!(
        wait_for_text(&mut engine, "autoterm_ffi_ok", Duration::from_secs(20)),
        "echo 往返:20s 内未在网格文本看到回显"
    );

    // —— resize:80×24 → 100×30,全量脏 + 第 29 行可读 ——
    unsafe { (engine.resize)(engine.handle, 100, 30) };
    engine.feed();
    let mut rows = [0 as c_int; 64];
    let dirty = unsafe { (engine.take_dirty_rows)(engine.handle, rows.as_mut_ptr(), 64) };
    assert_eq!(dirty, -1, "resize 后应报告 Full 损伤");
    let mut buf = [0 as c_char; 256];
    let need =
        unsafe { (engine.row_text)(engine.handle, 29, buf.as_mut_ptr(), 256) };
    assert!(need >= 0, "resize 后第 29 行(0 基)应可读");
    engine.write("echo resize_after_ok\r\n");
    assert!(
        wait_for_text(&mut engine, "resize_after_ok", Duration::from_secs(20)),
        "resize 后会话仍可用(echo 往返)"
    );

    // —— interrupt(008 双投递):长命令可中断,终端存活 ——
    // 主体用 timeout(008 对拍矩阵同款);ping 对 CTRL_BREAK 特殊处理
    // 不死(helper 头注明言),不能作中断主体。
    engine.write("timeout /t 60\r\n");
    assert!(
        wait_for_text(&mut engine, "60", Duration::from_secs(10)),
        "timeout 未进入等待态"
    );
    let ret = unsafe { (engine.interrupt)(engine.handle) };
    eprintln!("[diag] interrupt ret = {ret}");
    assert!(
        ret == 0 || ret == 1,
        "interrupt 返回值异常: {ret}(预期 1=事件广播/0=降级字节路径)"
    );
    // 终端未死:shell 仍在。
    assert_eq!(engine.exited(), 0, "中断只杀前台命令,不得杀终端会话");
    // shell 存活证据:中断后 echo 依旧往返(timeout 被杀、提示符回归)。
    engine.write("echo alive_after_interrupt\r\n");
    let ok = wait_for_text(&mut engine, "alive_after_interrupt", Duration::from_secs(20));
    if !ok {
        engine.feed();
        for (i, l) in engine.snapshot().iter().enumerate() {
            eprintln!("[diag] row {i:02}: {l:?}");
        }
        panic!("中断后 shell 无响应——008 语义破坏");
    }
}

// ============================================================================
// PLAN-018 D2 SpawnSpec face(spawn_ex)三用例
// ============================================================================

/// cwd 生效:`cmd /c cd` 回显的目录 = spawn_ex 传入的 cwd(非宿主 cwd)。
#[cfg(windows)]
#[test]
fn spawn_ex_cwd_takes_effect() {
    let dir = std::env::temp_dir().join(format!("at_spawn_ex_cwd_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut engine = Engine::load_ex("cmd", &["/c", "cd"], Some(&dir));
    let marker = "at_spawn_ex_cwd";
    assert!(
        wait_for_text(&mut engine, marker, Duration::from_secs(20)),
        "20s 内未在网格看到 cwd 目录回显(cmd /c cd)"
    );
    // 回显路径必须指向注入的目录而非宿主工作目录(小写对拍,分隔符无关)。
    engine.feed();
    let hit = engine
        .snapshot()
        .iter()
        .any(|l| l.to_ascii_lowercase().contains(&dir.to_string_lossy().to_ascii_lowercase()));
    assert!(hit, "回显中未见注入的 cwd 路径: {dir:?}");
    let _ = std::fs::remove_dir(&dir);
}

/// argv 生效:`cmd /c echo <marker>`——argv 未透传时 cmd 只会开交互
/// shell,marker 永不出现。
#[cfg(windows)]
#[test]
fn spawn_ex_argv_takes_effect() {
    let mut engine = Engine::load_ex("cmd", &["/c", "echo", "argv_ok_marker"], None);
    assert!(
        wait_for_text(&mut engine, "argv_ok_marker", Duration::from_secs(20)),
        "20s 内未见 argv 透传的 echo 回显"
    );
}

/// 双柄隔离:spawn_ex 两个会话,A 写入的回显不得串进 B 的网格,反之亦然
/// (AC-02 多会话并存互不干扰)。
#[cfg(windows)]
#[test]
fn spawn_ex_two_handles_isolated() {
    let mut a = Engine::load_ex("cmd", &[], None);
    let mut b = Engine::load_ex("cmd", &[], None);
    a.write("echo isolate_alpha_only\r\n");
    assert!(
        wait_for_text(&mut a, "isolate_alpha_only", Duration::from_secs(20)),
        "A 会话未收到自己的回显"
    );
    b.feed();
    assert!(
        !b.snapshot().iter().any(|l| l.contains("isolate_alpha_only")),
        "A 的键入回显串进了 B 的网格——会话隔离破坏"
    );
    b.write("echo isolate_beta_only\r\n");
    assert!(
        wait_for_text(&mut b, "isolate_beta_only", Duration::from_secs(20)),
        "B 会话未收到自己的回显"
    );
    a.feed();
    assert!(
        !a.snapshot().iter().any(|l| l.contains("isolate_beta_only")),
        "B 的键入回显串进了 A 的网格——会话隔离破坏"
    );
}

// ============================================================================
// PLAN-018 D9(rev2)配色方案面(set_palette / palette_color)用例
// ============================================================================

type SetPalette = unsafe extern "C" fn(*mut core::ffi::c_void, c_int) -> c_int;
type PaletteColor = unsafe extern "C" fn(c_int, c_int, c_int) -> u32;

/// classic-dark(0)与现行为逐字节一致:18 槽全查 = 冻结渲染常量
/// (def fg e8e8e8 / def bg 060709 / xterm 标准 base16)。
#[test]
fn palette_classic_dark_matches_current_behavior() {
    let dll = dll_path();
    let lib = unsafe { Library::new(&dll).unwrap() };
    unsafe {
        let color: Symbol<'static, PaletteColor> = std::mem::transmute(
            lib.get::<PaletteColor>(b"autoterm_engine_palette_color\0").unwrap(),
        );
        let expect: [u32; 18] = [
            0xE8E8E8, 0x060709, 0x000000, 0x800000, 0x008000, 0x808000, 0x000080, 0x800080,
            0x008080, 0xC0C0C0, 0x808080, 0xFF0000, 0x00FF00, 0xFFFF00, 0x0000FF, 0xFF00FF,
            0x00FFFF, 0xFFFFFF,
        ];
        for (slot, &want) in expect.iter().enumerate() {
            assert_eq!((color)(0, slot as c_int, 1), want, "classic-dark slot {slot} 漂移");
        }
    }
}

/// light(1):def-bg 浅色、def-fg 深字(浅色桌面可用的核心断言)。
#[test]
fn palette_light_scheme_is_light() {
    let dll = dll_path();
    let lib = unsafe { Library::new(&dll).unwrap() };
    unsafe {
        let color: Symbol<'static, PaletteColor> = std::mem::transmute(
            lib.get::<PaletteColor>(b"autoterm_engine_palette_color\0").unwrap(),
        );
        let bg = (color)(1, 1, 0);
        let fg = (color)(1, 0, 1);
        let lum = |c: u32| {
            0.2126 * ((c >> 16) & 0xFF) as f32
                + 0.7152 * ((c >> 8) & 0xFF) as f32
                + 0.0722 * (c & 0xFF) as f32
        };
        assert!(lum(bg) > 200.0, "light def-bg 应浅色: {bg:06X}");
        assert!(lum(fg) < 150.0, "light def-fg 应深字: {fg:06X}");
        // 非法面:未知方案/槽位越界 → 哨兵 0xFFFFFFFF。
        assert_eq!((color)(99, 1, 0), 0xFFFF_FFFF);
        assert_eq!((color)(1, 18, 0), 0xFFFF_FFFF);
    }
}

/// set_palette per-handle:合法柄成功、未知方案 -2、空句柄 -1;方案查询
/// 为纯函数不随柄态漂移(classic-dark 仍是 classic-dark)。
#[test]
fn set_palette_per_handle_contract() {
    let mut engine = Engine::load();
    let dll = dll_path();
    let lib = unsafe { Library::new(&dll).unwrap() };
    unsafe {
        let set: Symbol<'static, SetPalette> = std::mem::transmute(
            lib.get::<SetPalette>(b"autoterm_engine_set_palette\0").unwrap(),
        );
        let color: Symbol<'static, PaletteColor> = std::mem::transmute(
            lib.get::<PaletteColor>(b"autoterm_engine_palette_color\0").unwrap(),
        );
        assert_eq!((set)(engine.handle, 1), 0, "合法柄设 light 应成功");
        assert_eq!((set)(engine.handle, 99), -2, "未知方案应 -2");
        assert_eq!((set)(std::ptr::null_mut(), 1), -1, "空句柄应 -1");
        // 纯函数查询不随 set_palette 漂移(单源只读)。
        assert_eq!((color)(0, 1, 0), 0x060709, "scheme 0 查询不受柄态影响");
        // 会话仍存活且可交互(设置未扰动会话)。
        engine.write("echo palette_set_ok\r\n");
        assert!(
            wait_for_text(&mut engine, "palette_set_ok", Duration::from_secs(20)),
            "set_palette 后会话失效"
        );
    }
}

// ============================================================================
// PLAN-030 (M3 B08): Linux libautoterm_core.so FFI dual-session & negative tests
// ============================================================================

#[cfg(target_os = "linux")]
mod linux_ffi {
    use super::*;

    type ShellPid = unsafe extern "C" fn(*mut core::ffi::c_void) -> c_int;

    fn open_fd_count() -> usize {
        std::fs::read_dir("/proc/self/fd").unwrap().count()
    }

    fn find_sleep_in_session(session_pid: u32) -> Option<u32> {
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
            if fields.get(3).and_then(|s| s.parse::<u32>().ok()) == Some(session_pid) {
                return Some(pid);
            }
        }
        None
    }

    #[test]
    fn linux_ffi_dual_sessions_cwd_resize_utf8_interrupt_exit37_and_reopen() {
        let base = std::env::temp_dir().join(format!("autoterm_ffi_dual_{}", std::process::id()));
        let dir_a = base.join("终端甲 dir");
        let dir_b = base.join("终端乙 dir");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&dir_a).unwrap();
        std::fs::create_dir_all(&dir_b).unwrap();

        let dll = dll_path();
        let mut a = Engine::load_ex("/bin/bash", &["--noprofile", "--norc", "-i"], Some(&dir_a));
        let mut b = Engine::load_ex("/bin/bash", &["--noprofile", "--norc", "-i"], Some(&dir_b));

        // Verify the exact selected library is mapped in /proc/self/maps.
        let maps = std::fs::read_to_string("/proc/self/maps").unwrap();
        let canon = std::fs::canonicalize(&dll).unwrap();
        assert!(
            maps.contains(&canon.to_string_lossy().into_owned()),
            "expected mapped library {:?} in /proc/self/maps",
            canon
        );

        let shell_pid_fn: Symbol<ShellPid> =
            unsafe { a.lib.get(b"autoterm_engine_shell_pid\0").unwrap() };
        let pid_a = unsafe { shell_pid_fn(a.handle) } as u32;
        assert!(pid_a > 0);

        // Two distinct sizes read back via `stty size`, plus UTF-8 markers & isolated pwd.
        unsafe { (a.resize)(a.handle, 100, 30) };
        unsafe { (b.resize)(b.handle, 92, 16) };
        a.write("stty -echo; PS1=''; pwd; stty size; printf 'FFI_A=中文甲\\n'\r");
        b.write("stty -echo; PS1=''; pwd; stty size; printf 'FFI_B=中文乙\\n'\r");

        assert!(wait_for_text_fast(&mut a, "30 100", Duration::from_secs(3)));
        assert!(wait_for_text_fast(&mut b, "16 92", Duration::from_secs(3)));
        // alacritty_terminal inserts a spacer cell after each wide CJK glyph.
        let wait_compact = |e: &mut Engine, needle: &str| {
            let deadline = Instant::now() + Duration::from_secs(3);
            while Instant::now() < deadline {
                e.feed();
                if e.snapshot().iter().any(|l| l.replace(' ', "").contains(needle)) {
                    return true;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            false
        };
        assert!(wait_compact(&mut a, "FFI_A=中文甲"));
        assert!(wait_compact(&mut b, "FFI_B=中文乙"));

        let snap_a = a.snapshot().join("\n").replace(' ', "");
        let snap_b = b.snapshot().join("\n").replace(' ', "");
        assert!(snap_a.contains("终端甲") && !snap_a.contains("FFI_B") && !snap_a.contains("终端乙"));
        assert!(snap_b.contains("终端乙") && !snap_b.contains("FFI_A") && !snap_b.contains("终端甲"));

        // Foreground sleep 30 + interrupt -> sleep dies, shell survives with status 130.
        a.write("/bin/sleep 30\r");
        let deadline = Instant::now() + Duration::from_secs(3);
        let sleep_pid = loop {
            if let Some(pid) = find_sleep_in_session(pid_a) {
                break pid;
            }
            assert!(Instant::now() < deadline, "sleep 30 did not start");
            std::thread::sleep(Duration::from_millis(10));
        };
        let intr = unsafe { (a.interrupt)(a.handle) };
        assert_eq!(intr, 1);
        a.write("printf '\\nINT_RC=%s ALIVE=%s\\n' \"$?\" \"$$\"\r");
        assert!(wait_for_text_fast(&mut a, &format!("INT_RC=130 ALIVE={pid_a}"), Duration::from_secs(3)));
        assert!(!std::path::Path::new(&format!("/proc/{sleep_pid}")).exists());

        // exit 37 visible in Linux status line and is_exited == 1.
        a.write("exit 37\r");
        let exit_deadline = Instant::now() + Duration::from_secs(3);
        while a.exited() != 1 {
            a.feed();
            assert!(Instant::now() < exit_deadline, "session A did not exit");
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(wait_for_text_fast(&mut a, "[AutoTerm exit: 37]", Duration::from_secs(3)));

        // Sequential destroy and reopen must contain no old markers.
        drop(a);
        let mut c = Engine::load_ex("/bin/bash", &["--noprofile", "--norc", "-i"], Some(&dir_a));
        c.write("stty -echo; PS1=''; printf 'FFI_C=fresh\\n'\r");
        assert!(wait_for_text_fast(&mut c, "FFI_C=fresh", Duration::from_secs(3)));
        let snap_c = c.snapshot().join("\n");
        assert!(!snap_c.contains("FFI_A") && !snap_c.contains("FFI_B") && !snap_c.contains("exit: 37"));

        drop(b);
        drop(c);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn linux_ffi_negative_controls_and_fg_job_cleanup() {
        let dll = dll_path();
        let lib = unsafe { Library::new(&dll).unwrap() };
        unsafe {
            let spawn_ex: Symbol<SpawnEx> = lib.get(b"autoterm_engine_spawn_ex\0").unwrap();
            let write_input: Symbol<WriteInput> = lib.get(b"autoterm_engine_write_input\0").unwrap();
            let is_exited: Symbol<IsExited> = lib.get(b"autoterm_engine_is_exited\0").unwrap();
            let interrupt: Symbol<Interrupt> = lib.get(b"autoterm_engine_interrupt\0").unwrap();
            let shell_pid: Symbol<ShellPid> = lib.get(b"autoterm_engine_shell_pid\0").unwrap();
            let free: Symbol<Free> = lib.get(b"autoterm_engine_free\0").unwrap();

            // Null-handle sentinels.
            assert_eq!(is_exited(std::ptr::null_mut()), -1);
            assert_eq!(interrupt(std::ptr::null_mut()), -1);
            assert_eq!(shell_pid(std::ptr::null_mut()), -1);
            free(std::ptr::null_mut());

            // Bad program and bad cwd fail closed returning NULL.
            let bad_prog = CString::new("/nonexistent/term030-shell").unwrap();
            assert!(spawn_ex(bad_prog.as_ptr(), std::ptr::null(), 0, std::ptr::null(), 80, 24).is_null());
            let bash = CString::new("/bin/bash").unwrap();
            let bad_cwd = CString::new("/dev/null").unwrap();
            assert!(spawn_ex(bash.as_ptr(), std::ptr::null(), 0, bad_cwd.as_ptr(), 80, 24).is_null());

            // Active HUP-ignoring foreground sleep 30 cleaned on free; FD count returns to baseline.
            let baseline_fds = open_fd_count();
            let args = [
                CString::new("--noprofile").unwrap(),
                CString::new("--norc").unwrap(),
                CString::new("-i").unwrap(),
            ];
            let argv: Vec<*const c_char> = args.iter().map(|s| s.as_ptr()).collect();
            let h = spawn_ex(bash.as_ptr(), argv.as_ptr(), argv.len() as c_int, std::ptr::null(), 80, 24);
            assert!(!h.is_null());
            let pid = shell_pid(h) as u32;
            let slave = std::fs::read_link(format!("/proc/{pid}/fd/0")).unwrap();
            let cmd = b"stty -echo; PS1=''; (trap '' HUP; exec /bin/sleep 30)\r";
            write_input(h, cmd.as_ptr(), cmd.len());

            let deadline = Instant::now() + Duration::from_secs(3);
            let sleep_pid = loop {
                if let Some(sp) = find_sleep_in_session(pid) {
                    break sp;
                }
                assert!(Instant::now() < deadline, "HUP-ignoring sleep did not start");
                std::thread::sleep(Duration::from_millis(10));
            };
            free(h);
            assert!(!std::path::Path::new(&format!("/proc/{pid}")).exists());
            assert!(!std::path::Path::new(&format!("/proc/{sleep_pid}")).exists());
            assert!(!slave.exists());
            assert!(
                open_fd_count() <= baseline_fds,
                "fd count leaked: baseline={baseline_fds} after={}",
                open_fd_count()
            );
        }
    }
}
