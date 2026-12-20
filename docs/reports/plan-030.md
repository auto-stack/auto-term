# TERM-030 · AutoTerm 与 Config 共用 Linux PTY 交付报告

- **计划**：[030-m3-shared-linux-pty.md](../plans/archived/030-m3-shared-linux-pty.md)（6/6，`archived`；Spark ARM64 已验，Aunix x86-64 V-04 显式移交）
- **独立复审**：[plan-030.md](../reviews/plan-030.md)（`review_scope: final`，`pass`，0 阻断项）
- **规范增量**：`SD-01` → [app-unified-entry.md](../specs/app-unified-entry.md#双消费者共用-linux-pty-契约term-030-sd-01)

## 1. 交付提交与产物身份

| 仓库 / 产物 | 提交 / SHA-256 | 说明 |
|---|---|---|
| `auto-term`（实施） | `d75a00baaa7e2b8013624f24aa99d9248e085a8a`（基线 `d16d37407a`） | `pty.rs` 自有前台进程组回收、`app/term.rs` `engine_free` 先删表再释放、Linux `linux_pty` 与 `engine_ffi_integration` 双会话/负控测试 |
| `auto-term`（回执/复审） | `b9f6fc03afc8b17a98f12579ed33260f9c90454a`（`reviewed_commit`）→ `7f94112`（复审） | 文档回执与正式复审记录 |
| `auto-lang` | `0d6835774a1a26f4eeffaea262021c57662bf2e0`（基线 `7ae8a0a42`） | `auto-terminal-core/src/engine.rs` Linux 库发现（绝对覆盖 / `../lib` / 同目录、禁 CWD）与 15 个必需符号前置校验 |
| `auto-ui` | `bc918b217b74835d6efe08ebe3365e37eedec91a`、`2533efae5467470f8f93a3bd20b5226f4e6eaf1f`（基线 `fc1a1622`） | 修复 `rust.rs` `is_val_arith` 对已强转 `__at_idx` 表达式误包 `__at_num`，恢复 `auto-term/app` A2R 编译 |
| `libautoterm_core.so` | `de5be7681f6f13f576be475d9afd7b74d0705de384dc3f4b54f9f27e8e625c07` | ELF64 / LE / DYN / AArch64，22 个唯一 `autoterm_engine_*` 导出（`auto-term/Cargo.lock` `7fc636da...`） |
| `emit-aunix-a2r-app` | `85f8ed232b302a64729f976a8fc06e041799b998df8e0e8185436636fbf4fbba` | Spark 隔离调试构建工具 |

只读参考版本：`auto-os` `050f4388f3`、`auto-os-config` `c2cc4e4145`、`auto-man` `eb785624d0`。

## 2. 关键结论（§10 已关闭）

- 全仓**不存在** `libautoterm_engine.so` 构建目标（仅 `plan285_native_api.rs:159` 注释引用）；无需新建 ABI 或新服务。
- AutoTerm A2R（`app/term.rs`）与 Config A2R/AV（`api.at` → `native_term.rs` → `TerminalUiProvider` → `auto_terminal_core::EngineService`）共用同一 `libautoterm_core.so` 与 22 符号 C ABI。

## 3. 验证汇总（全部 debug/dev 增量配置）

并发构建占用累计等待约 215s（`man-009` 与 `ui-286`），与下列测试耗时分列。

| 模块 / 实际范围 | 结果（执行/排除） | 制备/构建 | 测试 | 总墙钟 |
|---|---|---|---|---|
| `autoterm-core` `--lib` 基线构建（`decd2294...`） | pass | 4.812s | — | 4.812s |
| `autoterm-core` `linux_pty` + `pty_lifecycle` 基线 | 6/6 pass | 0.674s | 0.32s | 1.103s |
| `autoterm-engine-ffi-tests` 基线（复现） | 0/7 fail | 0.53s | 0.00s | 0.659s |
| `auto-terminal-core` 修复后单测（`0d6835774`） | 9/9 pass | 0.862s | 0.11s | 1.151s |
| `autoterm-core` cdylib 重建（`de5be768...`） | pass | 0.657s | — | 0.657s |
| `autoterm-config` 单测 | 11/11 pass | 3.34s | 0.00s | 3.34s |
| `autoterm-core` `--lib` 单测 | 5/5 pass | 0.05s | 0.00s | 0.05s |
| `autoterm-core` `linux_pty` + `pty_lifecycle`（修复后） | 8/8 pass | 0.50s | 0.52s | 1.101s |
| `autoterm-engine-ffi-tests`（Linux；Windows 4 例 cfg 排除） | 5/5 pass | 0.32s | 0.79s | 1.187s |
| `auto-ui-compiler` `--lib`（`2533efae`） | 1208/1208 pass（2 既有 ignored） | 32.668s | 14.17s | 47.132s |
| `auto-ui-tools` `plan285_native_api`（`bc918b21`） | 5/5 pass | 43.039s | 0.30s | 43.736s |
| `emit-aunix-a2r-app` 最终构建（`85f8ed23...`） | pass | 67.742s | — | 67.742s |
| Consumer B (`auto-os-config/auto`, `47fe3c6b...`) 7 隔离进程 | 7/7 pass | 22.550s | 0.4192s | 22.969s |
| Consumer A (`auto-term/app`) 7 隔离进程 + `linux_mux` | 8/8 pass | 34.245s | 0.6082s | 34.853s |

**新增用例逐项计时（≤10.000s 门禁）：**

| 用例 ID | 实测(s) | 结论 |
|---|---|---|
| `auto-terminal-core::engine::tests::linux_rejects_incompatible_shared_library_without_panic` | 0.0040 | pass |
| `auto-terminal-core::engine::tests::linux_search_rejects_relative_env_without_fallback` | 0.0022 | pass |
| `autoterm-core::linux_pty::close_with_active_foreground_job_cleans_pgrp_and_fds` | 0.0704 | pass |
| `autoterm-core::linux_pty::dual_sessions_isolated_cwd_resize_and_sequential_reopen` | 0.1727 | pass |
| `autoterm-engine-ffi-tests::linux_ffi::linux_ffi_dual_sessions_cwd_resize_utf8_interrupt_exit37_and_reopen` | 0.1611 | pass |
| `autoterm-engine-ffi-tests::linux_ffi::linux_ffi_negative_controls_and_fg_job_cleanup` | 0.0778 | pass |
| `auto-ui-compiler::ui_gen::rust::plan039_a2r_gap_codegen_tests::typed_int_list_index_arith_does_not_wrap_in_at_num` | 0.0273 | pass |
| Consumer B `term030_config_consumer`（unset / missing / relative / libc / non-elf / env-abs / staged-lib） | 0.0052 / 0.0040 / 0.0047 / 0.0042 / 0.0052 / 0.1977 / 0.1962 | pass |
| Consumer A `term030_autoterm_consumer`（unset / missing / relative / libc / non-elf / env-abs / staged-lib）+ `linux_mux` | 0.0096 / 0.0064 / 0.0048 / 0.0045 / 0.0063 / 0.2139 / 0.2056 / 0.1571 | pass |

## 4. 下游交接与未验范围

- **C05（TERM-031）**：使用 `libautoterm_core.so`（`de5be768...`）、前台作业回收修复、`app/term.rs` `engine_free` 顺序修正及 `auto-ui@2533efae` 编译修复。
- **C07（Config-018）**：部署 `../lib/libautoterm_core.so`（或绝对 `AUTOTERM_ENGINE_DLL`），依赖 `auto-lang@0d6835774`（无需 `libautoterm_engine.so`）。
- **未执行 / 移交**：
  1. **Aunix x86-64（V-04）**：Spark 为 `aarch64`，未在目标机执行。需同版构建 `x86_64-unknown-linux-gnu` `libautoterm_core.so` 并重放 `linux_pty`、`pty_lifecycle`、`autoterm-engine-ffi-tests` 与双消费者探针（另由父进程核 `exit 37`）。
  2. **Windows 原生回归**：`engine_ffi_integration.rs` 的 4 个 `#[cfg(windows)]` 用例未在 Spark 执行，留交 Windows 侧回归。
- **非阻断后续项**：详见[独立复审](../reviews/plan-030.md#非阻断观察)（`pty.rs` 管道组长先退与 `pidfd`/先杀再 `wait`、`app/term.rs` 每柄租约锁、`plan285_native_api.rs:159` 陈旧注释）。
