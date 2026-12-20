# PLAN-030 独立最终复审

2026-12-20 · `review_scope: final` · **verdict: `pass`**（Spark ARM64 范围；Aunix x86-64 V-04 与 Windows 原生回归显式留交后续平台回验）

- **复审者**：独立只读上下文 `Independent Plan Reviewer`（`research` subagent，实施会话落盘）
- **冻结基线（三仓工作树均干净）**：
  - `auto-term`：基线 `d16d37407acc75b5e0e1ce14e60ffd4099d01361`，实现 `d75a00baaa7e2b8013624f24aa99d9248e085a8a`，`reviewed_commit` `b9f6fc03afc8b17a98f12579ed33260f9c90454a`（仅文档回执）
  - `auto-lang`：基线 `7ae8a0a427c43ff0245056e43a5890012b963f35`，修复 `0d6835774a1a26f4eeffaea262021c57662bf2e0`
  - `auto-ui`：基线 `fc1a16224852ed55216e3c70af1c8052f8f5d4dd`，修复 `bc918b217b74835d6efe08ebe3365e37eedec91a`、`2533efae5467470f8f93a3bd20b5226f4e6eaf1f`
  - 锁与工具：`auto-term/Cargo.lock` SHA-256 `7fc636da91df3a0bcff49b56c0d2698bf6e719a86a358d04776daa6fcdeffb49`；`emit-aunix-a2r-app` SHA-256 `85f8ed232b302a64729f976a8fc06e041799b998df8e0e8185436636fbf4fbba`

## 验收与契约映射

- **AC-01（V-01）— PASS**：跨 `auto-term`/`auto-lang`/`auto-ui` 核查确认不存在 `libautoterm_engine` Cargo 构建目标或 `.so`（仅 `plan285_native_api.rs:159` 注释引用）。独立复算 `auto-term/target/debug/libautoterm_core.so`、`stage-at/lib/libautoterm_core.so`（`0444`）、`stage-cfg/lib/libautoterm_core.so`（`0444`）SHA-256 均为 `de5be7681f6f13f576be475d9afd7b74d0705de384dc3f4b54f9f27e8e625c07`；`readelf -h` 为 ELF64 / LE / DYN / AArch64；`nm -D` 核实 22 个唯一 `autoterm_engine_*` 导出。两消费端 `build-record.json` 可追溯（AutoTerm `a2r_lib_rs_sha256` `7b276c21...`、`term.rs` 与 `app/term.rs` 逐字节一致；Config 与 `consumer-config-recheck` 均为 `47fe3c6b...`）。
- **AC-02（V-02）— PASS**：
  - Consumer A（`auto-term/app` → `app/term.rs`）：`at-pos-env-abs.log`（0.20s）、`at-pos-staged-lib.log`（0.20s）验证 `/proc/self/maps` 映射、双中文目录 `cwd` 隔离、`stty size`（`24 80`/`16 92` 及 resize `30 100`）、UTF-8 不串窗、前台 `sleep 30` 中断返回 `130`、`exit 37`（`is_exited` + `[AutoTerm exit: 37]`）与顺序重开无旧串；`at-linux-mux.log`（0.15s）通过 `pane_exit_is_independent_of_focus`。
  - Consumer B（`auto-os-config/auto` → `api_impl::term*` → `native_term.rs` → `TerminalUiProvider` → `EngineService`）：`cfg-pos-env-abs.log`（0.19s）、`cfg-pos-staged-lib.log`（0.19s）在同一真实库上完成同款矩阵及 `/proc/self/maps` 校验。
  - Core/FFI：`linux_pty.rs:224` 与 `engine_ffi_integration.rs:486` 覆盖双会话与生命周期。
- **AC-03（V-03、V-04）— PASS（Spark ARM64）；V-04 显式移交**：
  - `app/term.rs:261-334` 拒绝相对 `AUTOTERM_ENGINE_DLL`、校验 16 个必需符号；`auto-terminal-core/src/engine.rs:892-1000` 拒绝相对/空覆盖、无覆盖时依次搜 `<exe>/../lib/libautoterm_core.so` 与 `<exe>/libautoterm_core.so`（禁搜 CWD）、校验全部 15 个无条件调用符号且无 panic。两消费端负控（unset/missing/relative/libc.so.6/non-elf）均失败关闭通过。
  - `app/term.rs:1255-1272` 先从 `HANDLES`/`SNAPSHOTS` 移除再调 FFI `free`；`EngineService` 由既有租约/退休闸门保证重复 `free` 返回 `false`。
  - `pty.rs:481-578` 校验 `getsid(pgid) == session_id` 后 `kill()` 发 `SIGHUP`、`Drop` 有界 500ms `SIGKILL` 清扫；实测忽略 `SIGHUP` 的 `sleep 30`、shell、`/dev/pts/*` 全消失且 FD 回到基线。
  - V-04（Aunix x86-64）诚实标为未执行并交 Windows/Aunix 侧回验。
- **测试纪律 — PASS**：所有新增用例实测 `0.0022s`–`0.2139s`（远低于 `10.000s`）；无测试体内隐式 `cargo`/`rustc` 调用；全部构建日志均为 `dev`/`test` 调试配置（零 `--release`）；`auto-ui-compiler --lib` 1208/1208（14.17s）、`plan285_native_api` 5/5（0.30s）；并发等待约 215s 已单独记录。
- **SD-01（`docs/specs/app-unified-entry.md`）— PASS**：复审期间未改规范；合并落盘时须写明两加载器的细微不对称（AutoTerm 侧车仅搜 `<exe>/../lib/`、核 16 符号；`auto-lang` `EngineService` 搜 `<exe>/../lib/` 后搜 `<exe>/`、核 15 符号；两者均拒绝相对覆盖并禁搜 CWD）。

## 发现与遗留限制

- **阻断项**：0。
- **未验/遗留限制**：
  1. Aunix x86-64（V-04）：未在 Spark（`aarch64`）执行，需同版重建 `x86_64-unknown-linux-gnu` `libautoterm_core.so` 并重放 `linux_pty`、`pty_lifecycle`、`autoterm-engine-ffi-tests` 与双消费者探针（另由父进程核 `exit 37` 退出码）。
  2. Windows 原生回归：未在 Spark 执行；`engine_ffi_integration.rs` 的 4 个 `#[cfg(windows)]` 用例留交 Windows 侧回归。

## 非阻断观察

1. Plan §9 原先写“Windows 3 例 cfg 排除”，实际 `engine_ffi_integration.rs` 有 **4** 个 `#[cfg(windows)]` 用例（`ffi_echo_resize_interrupt_round_trip`、`spawn_ex_cwd_takes_effect`、`spawn_ex_argv_takes_effect`、`spawn_ex_two_handles_isolated`），另有 3 个跨平台调色板用例 + 2 个新 Linux 用例（Linux 执行 5 例）。归档报告中同步勘误。
2. Plan §9 原先写 `HANDLES` 为 `BTreeMap/HashMap`，实际 `app/term.rs:46` 为 `HashMap<i64, SessionState>`。
3. `cfg-*.log` 默认捕获了 stdout 未捕获 stderr（实施会话已另以 `--nocapture` 验证 stderr 诊断文本），`engine.rs:907,968,987,996` 源码确含完整 `eprintln!`。
4. `auto-terminal-core`/`autoterm-config`/`autoterm-core`/`autoterm-engine-ffi-tests` 结果摘要记于 Plan §9，未单独保存独立 `.log` 文件。
5. `pty.rs:495-573` 后续可进一步加固：① `getsid(pgid)` 对组长先退出的管道存活子进程返回 `-1`；② `Drop` 中先 `SIGKILL` 再 `wait()` 回收组长（或使用 `pidfd`）可消除极端 PID 复用窗口。
6. `app/term.rs` 的 `engine_free` 防止并发/重复 double-free，但不同于 `EngineService` 未持每柄租约锁防并发 `resize`/`write_input` 与 `free` 竞态。
7. `auto-ui/crates/auto-ui-tools/tests/plan285_native_api.rs:159` 注释仍提及 `libautoterm_engine.so`，后续顺手清理即可。
