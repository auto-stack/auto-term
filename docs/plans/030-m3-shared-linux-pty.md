---
plan_id: PLAN-030
status: drafting
feature_name: "M3 B08 · AutoTerm 与 Config 共用 Linux PTY"
author: [Codex]
created_at: 2026-12-20
updated_at: 2026-12-20
plan_revision: 1
supersedes_spec_components: [docs/specs/app-unified-entry.md]
new_spec_components: []
touched_goals: []
affects: [auto-term/pty]
current_step: 0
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

[联合排期](../../../auto-lang/docs/design/strategy/v06-m3-delivery-roadmap.md#wave-4) · [状态与执行顺序](../../../auto-lang/docs/design/strategy/v06-m3-m35-execution.md) · [当前合同](../specs/app-unified-entry.md)。规划时 auto-term 为 `0c649c08ad`，语言仓为 `00145dec1b`，UI 为 `8d42e2d4df`，AutoOS 为 `cddc39e38b`。开工时重新核对实际采用提交、依赖锁与活动写入者。

[TERM-029](archived/029-m35-spark-linux-terminal.md) 已验 `libautoterm_core.so`。 [UI-285 §5](../../../auto-ui/docs/reports/plan-285.md) 仅证实设置页缺引擎时拒绝。`libautoterm_engine.so` 的实际导出和 `AUTOTERM_ENGINE_DLL` 路径须追到加载者，不能以重命名替代。

**前置和交接。** B05 已交。可先探测两库和接口。[MAN-009 · B07](../../../auto-man/docs/plans/009-m3-public-av-a2r-rq.md) 提供公开路径后联调，向 [TERM-031 · C05](../../../auto-term/docs/plans/031-m3-terminal-installed-shell.md)、[Config-018 · C07](../../../auto-os-config/docs/plans/018-m3-settings-persistence-and-pty.md) 交共用协议和真实库的摘要。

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

- [ ] T-01 · work · 核 §4 前置，还原两库来源与接口对应表。 V-01，AC-01。
- [ ] T-02 · work · 接 T-01，在 PTY 及 FFI 测试补双会话正例。 V-02，AC-02。
- [ ] T-03 · work · 接 T-02，联调设置页与终端入口并加释放反控。 V-02、03，AC-02、03。
- [ ] T-04 · work · 接 T-03 和 §4 现场条件，在目标机重放并移交 C05、C07。 V-04，AC-03。
- [ ] T-05 · review · 接全部 work，独立核 §7，记录于 `docs/reviews/plan-030.md`。AC-04。
- [ ] T-06 · merge · 接 T-05，在冻结提交验证并交 `docs/reports/plan-030.md`，更新排期引用，归档和守卫清理。AC-05。

## 9. 复审记录

2026-12-20 · stage: new · r1 · outcome: pass · 仅完成规划。next: work，待执行授权。§1～8 以获准时本文件的 Git 版本为准。未开工，V-01～04 未执行。

## 10. 待澄清事项

由终端与 UI 负责人先核两库是否共享实现。若须新建 ABI 或新服务，冻结未通过项并回到设计。
