---
plan_id: PLAN-030
status: archived
feature_name: "M3 B08 · AutoTerm 与 Config 共用 Linux PTY"
author: [Codex]
created_at: 2026-12-20
updated_at: 2026-12-20
plan_revision: 1
supersedes_spec_components: [docs/specs/app-unified-entry.md]
new_spec_components: []
touched_goals: []
affects: [auto-term/pty]
current_step: 6
total_steps: 6
---

# PLAN-030 · M3 B08 · AutoTerm 与 Config 共用 Linux PTY

## 0. 变更摘要

**Spark 主办。** 用同一套 PTY 行为要求验证终端和设置页，重点核实 UI-285 接入的引擎在真机上是否实际可用。

## 1. 目标

两种消费者均能创建可交互终端，调整尺寸、打断前台任务、观察退出并释放资源。

## 2. 架构方案

从 `crates/autoterm-core/src/pty.rs` 追踪 shell 与主从端，分别核对 AutoTerm 侧车和 Config 的 Term.engine_* → AutoUI `native_term.rs` → provider。复用实现，明确两种动态库的部署差别。

## 3. 技术栈

Rust、portable-pty、原生动态库、AutoUI TerminalHostProvider。Spark 使用 Linux ARM64 原生工具。涉及目标系统时，由 Windows 侧在 Aunix x86-64 上单独回验，记录两端的来源差额。

## 4. 需求分析与背景调查

[联合排期](../../../../auto-lang/docs/design/strategy/v06-m3-delivery-roadmap.md#wave-4) · [状态与执行顺序](../../../../auto-lang/docs/design/strategy/v06-m3-m35-execution.md) · [当前合同](../../specs/app-unified-entry.md)。规划时 auto-term 为 `0c649c08ad`，语言仓为 `00145dec1b`，UI 为 `8d42e2d4df`，AutoOS 为 `cddc39e38b`。开工时重新核对实际采用提交、依赖锁与活动写入者。

[TERM-029](029-m35-spark-linux-terminal.md) 已验 `libautoterm_core.so`。 [UI-285 §5](../../../../auto-ui/docs/reports/plan-285.md) 仅证实设置页缺引擎时拒绝。`libautoterm_engine.so` 的实际导出和 `AUTOTERM_ENGINE_DLL` 路径须追到加载者，不能以重命名替代。

**前置和交接。** B05 已交。可先探测两库和接口。[MAN-009 · B07](../../../../auto-man/docs/plans/009-m3-public-av-a2r-rq.md) 提供公开路径后联调，向 [TERM-031 · C05](../../../../auto-term/docs/plans/031-m3-terminal-installed-shell.md)、[Config-018 · C07](../../../../auto-os-config/docs/plans/018-m3-settings-persistence-and-pty.md) 交共用协议和真实库的摘要。

## 5. 详细设计

1. 列出两端的调用、句柄归属、尺寸单位、退出码与错误通道。核对 Config `auto/src/back/api.at` 与 `auto-ui-runtime/src/native_term.rs` 的 spawn、write_line、rows、resize、interrupt、is_exited、free。
2. 缺库、错架构和不兼容符号均禁止返回可用句柄。每个会话拥有自己的进程组和文件描述符，关闭和迟到回调不得污染新实例。
3. 用两个隔离目录和不同标记串，按顺序销毁一个实例再开另一个。记录 PTY、进程组、FD 和实际装载路径。

### 规范增量

SD-01 · 修改 `docs/specs/app-unified-entry.md`。在现有 AutoTerm 入口规则下补充两消费者已验的 PTY 生命周期、引擎装配和失败边界。 对应 AC-02、03。仅在独立复审确认后沉淀。

路线状态跟随实际证据更新，开发机、安装机及未执行项分列。历史归档保持原验收范围。

## 6. 测试设计

均待执行。按原配置记录主机、命令、退出码、实际分母、耗时、原始失败、重放、排除、产物摘要与回收。无样本、缺件或未触达业务保持待验。

运行 `cargo test --locked --offline -p autoterm-core --test linux_pty --test pty_lifecycle -- --test-threads=1`，核 `crates/autoterm-engine-ffi-tests/tests/engine_ffi_integration.rs` 的真实库条件。以 `readelf -h` 和进程映射比对选中库，在两个真实入口分别执行 `pwd`、`stty size`、`sleep 30`、Ctrl+C、`exit 37`。

- **V-01**　缺库复现创建失败，装入正确库后确认子进程和 PTY 真正存在。
- **V-02**　两个不同尺寸均由 shell 读回，中文和标记不会串窗。中断后仍可接受输入，退出 37 在支持该值的层可见。
- **V-03**　错库、无效句柄、重复 free、关闭时仍有前台任务，均验证进程和 FD 回到基线。
- **V-04**　Aunix 复核两端会话的中断、退出、重开及实际库。对仅支持退出布尔值的接口另由父进程核退出状态。

## 7. 验收标准

- AC-01 · work · V-01 核清来源、实际入口、依赖与原失败，具备可复建输入。
- AC-02 · work · V-02 两端真实 PTY 与同一行为合同一致。
- AC-03 · work · V-03、04 错误可见、资源回收且新会话无旧消息。
- AC-04 · review · 独立复核实际生产与消费路径、差异、负控和 SD-01。未解决的必验缺口保持开放。
- AC-05 · merge · 复核冻结版本与受影响验证集。合入后核对报告、规范影响、交接、归档及本案材料和专树清理。

## 8. 执行步骤

复用独立 auto-term 开发检出，按产品仓规则维护唯一写入点，不在 AutoOS 组合子模块开发。材料登记到 `~/autostack/plan-artifacts/plan-030/auto-term/`，按机器和轮次隔离，原始日志不入库。禁止在树内建链接，清理前按仓规做归属与守卫检查。

- [x] T-01 · work · 核 §4 前置，还原两库来源与接口对应表。 V-01，AC-01。
- [x] T-02 · work · 接 T-01，在 PTY 及 FFI 测试补双会话正例。 V-02，AC-02。
- [x] T-03 · work · 接 T-02，联调设置页与终端入口并加释放反控。 V-02、03，AC-02、03。
- [x] T-04 · work · 接 T-03 和 §4 现场条件，在目标机重放并移交 C05、C07。 V-04，AC-03。（注：Spark ARM64 全部实测完成；Aunix x86-64 目标机重放按 §3 留交 Windows/Aunix 侧回验。）
- [x] T-05 · review · 接全部 work，独立核 §7，记录于 `docs/reviews/plan-030.md`。AC-04。
- [x] T-06 · merge · 接 T-05，在冻结提交验证并交 `docs/reports/plan-030.md`，更新排期引用，归档和守卫清理。AC-05。

## 9. 复审记录

2026-12-20 · stage: merge · cleaned · outcome: pass · 归档提交 `1704037297926dac7d2e07ae11c8fc58db570ccf`；0 符号链接、0 活跃进程句柄，已删除 `/home/zpm/autostack/plan-artifacts/plan-030/`（70,659 文件，49,722,929,360 字节，耗时 `4.9713s`）并回写 `.retention/policy.json` 为 `deleted`。SD-01 SHA-256 `111c29ca...`，Review `0926faf4...`，Report `6323051a...`。`auto-lang`/`auto-ui` 专树均已移除且工作树干净。

2026-12-20 · stage: merge · prepared、landed、canonical_verified、archived · outcome: pass（Spark ARM64 已落地归档；cleanup 待执行）· 独立 `main` 单树快进无冲突；代码已落 `auto-term` `d75a00ba`、`auto-lang` `0d6835774`、`auto-ui` `2533efae`（`reviewed_commit` `b9f6fc03`，复审提交 `7f94112`）。已沉淀 `SD-01` 至 [app-unified-entry.md](../../specs/app-unified-entry.md#双消费者共用-linux-pty-契约term-030-sd-01)，发布[交付报告](../../reports/plan-030.md)。

2026-12-20 · stage: review · r1 · scope: final · outcome: pass（Spark ARM64 范围；0 阻断项）· 独立只读复审 `reviewed_commit` `b9f6fc03afc8b17a98f12579ed33260f9c90454a`（实现 `d75a00ba`，`auto-lang` `0d6835774`，`auto-ui` `2533efae`）。AC-01～03、SD-01、测试纪律均通过；Aunix x86-64（V-04）与 Windows 4 例原生回归显式留交后续平台。详见[独立最终复审](../../reviews/plan-030.md)。next: merge（T-06 沉淀 SD-01、交付报告、归档、守卫清理与路线同步）。

2026-12-20 · stage: work · r1 · outcome: execution_done (Spark ARM64 verified; Aunix x86-64 V-04 handed off) · 交付提交：`auto-term` `d75a00baaa7e2b8013624f24aa99d9248e085a8a`（基线 `d16d37407a`，`Cargo.lock` SHA-256 `7fc636da91df3a0bcff49b56c0d2698bf6e719a86a358d04776daa6fcdeffb49`）、`auto-lang` `0d6835774a1a26f4eeffaea262021c57662bf2e0`、`auto-ui` `2533efae5467470f8f93a3bd20b5226f4e6eaf1f`（含 `bc918b21`）。只读参考：`auto-os` `050f4388f3`、`auto-os-config` `c2cc4e4145`、`auto-man` `eb785624d0`。

**§10 结论与两库来源对账（无新 ABI、无新服务）。** 全仓不存在 `libautoterm_engine.so` 构建目标（UI-285 报告与测试注释仅作口语引用）。两消费者共用同一 `autoterm-core` `cdylib`（Linux 为 `libautoterm_core.so`，Windows 为 `autoterm_core.dll`）与同一 22 个 `autoterm_engine_*` 导出符号（最终库 SHA-256 `de5be7681f6f13f576be475d9afd7b74d0705de384dc3f4b54f9f27e8e625c07`，`readelf -h`: ELF64 / LE / DYN / AArch64；22 个唯一 GLOBAL DEFAULT FUNC 导出）。

| 维度 | AutoTerm A2R（`app/src/back/db.at` → `app/term.rs`） | Config A2R / AV（`autoterm_store.at` → `api.at` → `native_term.rs` → `TerminalUiProvider` → `auto_terminal_core::EngineService`） |
|---|---|---|
| 实际库路径 | 绝对 `AUTOTERM_ENGINE_DLL`（相对/缺件拒）→ `<exe>/../lib/libautoterm_core.so`；禁搜 CWD | 修复后（`auto-lang@0d6835774`）：绝对 `AUTOTERM_ENGINE_DLL`（相对/缺件拒）→ `<exe>/../lib/libautoterm_core.so` → `<exe>/libautoterm_core.so`；禁搜 CWD |
| 符号校验 | 启动前逐一核 16 符号，缺符号返回 `None` | 修复后启动前核 15 必需符号，缺符号返回 `None`（消除 `.expect` panic） |
| 句柄归属 | `HANDLES` `HashMap<i64, SessionState>`；修复 `engine_free` 先移除表项再调 FFI `free` | `native_term::STATE` + `EngineService::SessionTable` 租约/退休闸门，重复 `free` 幂等返回 `false` |
| 尺寸与退出 | 字符网格 `(cols, rows)`；`engine_is_exited` 返回 `bool`；退出 37 在 `[AutoTerm exit: 37]` 行可见 | 字符网格 `(cols, rows)`；`termIsExited` 返回 `bool`；退出 37 在 `termRows` 的 `[AutoTerm exit: 37]` 行可见（Aunix 另由父进程核子退出码） |
| 错误通道 | `engine_spawn` 失败返回 `0`，stderr 诊断，无效/释放后句柄失败关闭 | `termSpawn` 失败返回 `0`，stderr 诊断，无效/释放后句柄失败关闭（`false`/`-1`/`[]`/`true`） |
| 前台作业回收 | `crates/autoterm-core/src/pty.rs` 修复：Linux 记 `master_fd`/`session_id`/`last_fg_pgrp`，经 `getsid(pgid) == session_id` 校验后 `kill()` 发 `SIGHUP`、`Drop` 有界 500ms `SIGKILL` 清扫 | 同左（共用 `libautoterm_core.so`） |

**原失败复现（V-01、V-03）。** ① 基线 `autoterm-engine-ffi-tests` 在 Linux 0/7 失败（硬编码 `autoterm_core.dll`）；② `auto-terminal-core/src/engine.rs` 硬编码 DLL 且未校验符号，错库（如 `libc.so.6`）在 `spawn()` 处 panic；③ 忽略 `SIGHUP` 的前台作业（`trap '' HUP; exec /bin/sleep 30`）在基线 `autoterm_engine_free(h)` 后 `shell_alive=False, sleep_alive=True` 泄漏；④ 预构建 `emit-aunix-a2r-app` 早于 `PLAN-1410` 且 `auto-ui@fc1a1622` 含 `rust.rs` `is_val_arith` 对已强转 `__at_idx` 误包 `__at_num`（已在 `auto-ui@2533efae` 根修）。

**本轮验证（全部 debug/dev 增量配置，无测试内隐式编译；并发占用累计等待约 215s：`man-009` 与 `ui-286`）。**

| 模块 / 实际范围 | 结果（执行/排除） | 制备/构建 | 发现 | 测试 | 清理 | 总墙钟 |
|---|---|---|---|---|---|---|
| `autoterm-core` `--lib` 基线构建（`decd2294...`） | pass | 4.812s | — | — | — | 4.812s |
| `autoterm-core` `linux_pty` + `pty_lifecycle` 基线 | 6/6 pass | 0.674s | — | 0.32s | — | 1.103s |
| `autoterm-engine-ffi-tests` 基线（复现） | 0/7 fail | 0.53s | — | 0.00s | — | 0.659s |
| `auto-terminal-core` 修复后单测（`0d6835774`） | 9/9 pass | 0.862s | — | 0.11s | — | 1.151s |
| `autoterm-core` cdylib 重建（`de5be768...`） | pass | 0.657s | — | — | — | 0.657s |
| `autoterm-config` 单测 | 11/11 pass | 3.34s | — | 0.00s | — | 3.34s |
| `autoterm-core` `--lib` 单测 | 5/5 pass | 0.05s | — | 0.00s | — | 0.05s |
| `autoterm-core` `linux_pty` + `pty_lifecycle`（修复后） | 8/8 pass | 0.50s | — | 0.52s | — | 1.101s |
| `autoterm-engine-ffi-tests`（修复后，Linux；Windows 4 例 cfg 排除） | 5/5 pass | 0.32s | — | 0.79s | — | 1.187s |
| `auto-ui-compiler` `--lib`（`2533efae`） | 1208/1208 pass（2 既有 ignored） | 32.668s | — | 14.17s | — | 47.132s |
| `auto-ui-tools` `plan285_native_api`（`bc918b21`） | 5/5 pass | 43.039s | — | 0.30s | — | 43.736s |
| `emit-aunix-a2r-app` 最终构建（SHA `85f8ed23...`） | pass | 67.742s | — | — | — | 67.742s |
| Consumer B (`auto-os-config/auto`, `main.rs` `47fe3c6b...`) 7 隔离进程 | 7/7 pass | 22.550s | — | 0.4192s | — | 22.969s |
| Consumer A (`auto-term/app`) 7 隔离进程 + `linux_mux` | 8/8 pass | 34.245s | — | 0.6082s | — | 34.853s |

**新增用例逐项计时（≤10.000s 门禁，均 `dev`/`test` 配置）：**

| 新增用例 ID | 行为与断言 | Profile | 实测耗时(s) | 结论 |
|---|---|---|---|---|
| `auto-terminal-core::engine::tests::linux_rejects_incompatible_shared_library_without_panic` | 传真实 `libc.so.6`，`has_library()==false` 且 `spawn()==0` 无 panic | test | 0.0040 | pass |
| `auto-terminal-core::engine::tests::linux_search_rejects_relative_env_without_fallback` | 相对/空覆盖返回空，绝对覆盖单候补，`None` 走 `../lib` 与同目录 | test | 0.0022 | pass |
| `autoterm-core::linux_pty::close_with_active_foreground_job_cleans_pgrp_and_fds` | 忽略 `SIGHUP` 的 `sleep 30`，`drop` 后 shell/sleep/pts 全消失且 FD 回基线 | test | 0.0704 | pass |
| `autoterm-core::linux_pty::dual_sessions_isolated_cwd_resize_and_sequential_reopen` | 双中文目录、双尺寸 `stty size`、UTF-8 隔离、顺序重开无旧串 | test | 0.1727 | pass |
| `autoterm-engine-ffi-tests::linux_ffi::linux_ffi_dual_sessions_cwd_resize_utf8_interrupt_exit37_and_reopen` | `/proc/self/maps` 核映射、双目录/尺寸/UTF-8、中断 `130`、`exit 37`、重开 | test | 0.1611 | pass |
| `autoterm-engine-ffi-tests::linux_ffi::linux_ffi_negative_controls_and_fg_job_cleanup` | 空柄哨兵、坏程序/cwd 返回 NULL、忽略 HUP `sleep 30` 释放及 FD 基线 | test | 0.0778 | pass |
| `auto-ui-compiler::ui_gen::rust::plan039_a2r_gap_codegen_tests::typed_int_list_index_arith_does_not_wrap_in_at_num` | 链式 `.ns[2] - .tabH - .tabH`、`.ns[14] * h / 1000` 不再错包 `__at_num` | test | 0.0273 | pass |
| Consumer B `term030_config_consumer`（unset/missing/relative/libc/non-elf/env-abs/staged-lib） | 缺/相对/错库/非 ELF 失败关闭且 stderr 可见；实库及 `../lib` 0444 布局全链通过 | test | 0.0052 / 0.0040 / 0.0047 / 0.0042 / 0.0052 / 0.1977 / 0.1962 | pass |
| Consumer A `term030_autoterm_consumer`（unset/missing/relative/libc/non-elf/env-abs/staged-lib）+ `linux_mux` | 同上 7 隔离进程 + `pane_exit_is_independent_of_focus` 全过 | test | 0.0096 / 0.0064 / 0.0048 / 0.0045 / 0.0063 / 0.2139 / 0.2056 / 0.1571 | pass |

**下游交接与未验边界。**
- 向 **C05（TERM-031）** 交付：`libautoterm_core.so`（`de5be768...`）、前台作业进程组回收修复、`app/term.rs` `engine_free` 防重入修正、以及 `auto-ui@2533efae` 对 `auto-term/app` A2R 发射的修复。
- 向 **C07（Config-018）** 交付：`auto-lang@0d6835774` Linux 库发现与符号校验修复（无需 `libautoterm_engine.so`，直接部署 `../lib/libautoterm_core.so` 或绝对 `AUTOTERM_ENGINE_DLL`）、以及经实证的 `api_impl::termSpawn..termFree` 全链契约（7/7 过）。
- **未执行 / 留交 Windows 与 Aunix x86-64（V-04）**：Spark 为 `aarch64`，未在 Aunix x86-64 目标机重放两端会话、亦未跑 Windows 原生 `cmd`/`timeout` 回归。目标机回验需在同版源码构建 `x86_64-unknown-linux-gnu` 的 `libautoterm_core.so`，依次复跑 `cargo test --locked --offline -p autoterm-core --test linux_pty --test pty_lifecycle -- --test-threads=1`、`cargo test --locked --offline -p autoterm-engine-ffi-tests -- --test-threads=1` 及双消费者 A2R 探针（含父进程核 `exit 37` 退出码）。
- next: review（T-05 独立复审，冻结 `auto-term` HEAD、`auto-lang@0d6835774`、`auto-ui@2533efae`）。

2026-12-20 · stage: new · r1 · outcome: pass · 仅完成规划。next: work，待执行授权。§1～8 以获准时本文件的 Git 版本为准。未开工，V-01～04 未执行。

## 10. 待澄清事项

由终端与 UI 负责人先核两库是否共享实现。若须新建 ABI 或新服务，冻结未通过项并回到设计。
