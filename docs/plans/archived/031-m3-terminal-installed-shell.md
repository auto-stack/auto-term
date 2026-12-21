---
plan_id: PLAN-031
status: archived
feature_name: "M3 C05 · AutoTerm 指定目录启动与会话恢复"
author: [Codex]
created_at: 2026-12-20
updated_at: 2026-12-21
plan_revision: 2
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-term/terminal]
current_step: 6
total_steps: 6
---

# PLAN-031 · M3 C05 · AutoTerm 指定目录启动与会话恢复

## 0. 变更摘要

**Spark 主办。** 用 TERM-029 的本机原生入口，核工作目录、终端侧车、退出和重新打开。

## 1. 目标

用公开参数在指定目录启动终端，用命令写入可核验文件，关闭后无进程泄漏。

## 2. 架构方案

从应用关联、`app/src/front/app.at` 和 `app/src/back/db.at` 追至原生 `PtySession::spawn_in`，核参数、cwd、终端窗口和子进程组。

## 3. 技术栈

AutoShell、Rust、Linux PTY、libautoterm_core.so、X11 与 RQ。Spark 使用 Linux ARM64 原生工具。开发包按实际架构、宿主及进程身份取证。

## 4. 需求分析与背景调查

[联合排期](../../../../auto-lang/docs/design/strategy/v06-m3-delivery-roadmap.md#wave-4) · [状态与执行顺序](../../../../auto-lang/docs/design/strategy/v06-m3-m35-execution.md) · [当前合同](../../specs/app-unified-entry.md)。规划时 auto-term 为 `0c649c08ad`，语言仓为 `00145dec1b`，UI 为 `8d42e2d4df`，AutoOS 为 `cddc39e38b`。开工时重新核对实际采用提交、依赖锁与活动写入者。

[TERM-029](../../reports/plan-029.md) 已验 Spark 的 AV 和 A2R 两种窗口。OS 采用 `a6a554bbc1`，产品基线 `0c649c08ad`。需确认实际被装载的核心库、打包配置与桌面启动目录。

**前置和交接。** 采用已归档 TERM-030 的核心库和 TERM-029 入口。独立使用目录参数即可起测，与 C04、C06 并行。桌面串联交 OS-108。

**本案归档边界**　按用户 2026-12-21 的分工，Spark 在 Linux/ARM64 完成本案实现与实际验证。涉及 Aunix/ARM64 的应用验收由 Spark 的 OS-105 集中执行（KVM/QEMU），按清单和适用范围收件。Windows/x86-64 和 Aunix/x86-64 分别由 Win 端验收。四种结果按系统与架构分列。

本案在 §9 或正式报告中给出提交、工具与依赖锁、可复建输入、命令、逐项预期和实测、首败与剩余项。核 [分平台交接表](../../../../auto-lang/docs/design/strategy/v06-m3-m35-execution.md#handoff) 中的接收计划和键后，可独立复审、合入及归档，无需下游运行或回签。缺少本机必验证据、真实失败未处置或未通过复审仍阻断本案。下游失败阻断对应验收和签收，具名回交修复并按同版重测。

- **C05-A** → [OS-108 · D06](../../../../auto-os/docs/plans/108-m3-release-candidate-freeze.md)、[OS-109 · J02](../../../../auto-os/docs/plans/109-m3-installed-system-acceptance.md)。Launcher → Explorer → AutoTerm 经真实关联传中文和空格目录，核 pwd、stty、写入 proof.txt 及 Explorer 读回，核中断、退出 37、缺库、重开和进程回收。
- 本产品阶段件交 [OS-105 · S5b](../../../../auto-os/docs/plans/archive/105-m35-spark-apps-acceptance.md) 核 ARM64 来宾（S5b-K），由 [UI-278 · W3a](../../../../auto-ui/docs/plans/278-m35-windows-ui-desktop-acceptance.md) 和 [OS-102 · W3b](../../../../auto-os/docs/plans/102-m35-aunix-wayland-acceptance.md) 分别验 S5b-W 与 S5b-A 的适用项。

## 5. 详细设计

1. 在临时中文目录分别核参数分隔、空格、真实 cwd 与配置优先级。以传参形式传目录，不拼接 shell 命令。
2. 核包内 `libautoterm_core.so` 路径、哈希、权限及缺库失败。旧主机覆盖变量不能掩盖安装错误。
3. 同一场景中切换焦点、调整列行、前台中断、执行下一条命令，检查退出值与进程回收。

### 规范增量

SD-01 · 沿用 `docs/specs/app-unified-entry.md`，本案验证既有合同，无新增公共行为。AC-02、03 的结果记入报告。若需要改变接口或扩大支持范围，先交责任仓复核并修订计划。

路线状态跟随实际证据更新，开发机、安装机及未执行项分列。历史归档保持原验收范围。

## 6. 测试设计

按 [Term-030 · B08](030-m3-shared-linux-pty.md) 核 ../lib/libautoterm_core.so 或显式绝对路径 AUTOTERM_ENGINE_DLL 的实际映射和哈希。缺库反控隔离环境覆盖。

执行记录见 §9。按原配置记录主机、命令、退出码、实际分母、耗时、原始失败、重放、排除、产物摘要与回收。无样本、缺件或未触达业务保持待验。

执行 `cargo test --locked --offline -p autoterm-core --test linux_pty --test pty_lifecycle -- --test-threads=1`，复用 TERM-029 的原生启动方法。以本机 AV 工程和 A2R 开发包分别跑独立窗与 RQ，逐格记录业务结果、进程、窗口和端点，阶段件随到随交 OS-105。

- **V-01**　记录实际启动程序、目录、profile 和映射。失效目录受控失败，不在用户默认目录意外写入。
- **V-02**　在直接传入的目录执行 `pwd`、`stty size`、`printf "ok" > proof.txt`，从隔离根独立核路径、内容和哈希。
- **V-03**　中断 `sleep 30` 后再次输入，`exit 37` 核状态。移除隔离副本的库后必须报错，无残留进程组。
- **V-04**　在 AV、A2R 两种窗口模式分别以指定 cwd 启动，关窗重开，核无旧事件、监听与孤儿 shell，交联动样本。

## 7. 验收标准

- AC-01 · work · V-01 核清来源、实际入口、依赖与原失败，具备可复建输入。
- AC-02 · work · V-02 路径、真实输入及磁盘结果可双向印证。
- AC-03 · work · V-03、04 真实目录、终端库、中断、非零退出、缺库和重开均可复核。
- AC-04 · review · 独立复核 Spark 实际生产与消费路径、差异、负控、SD-01 与移交的完整性。
- AC-05 · merge · 核本机冻结版本和影响集，合入后核报告、规范、交接清单、归档、材料与专树清理。

## 8. 执行步骤

复用独立 auto-term 开发检出，按产品仓规则维护唯一写入点，不在 AutoOS 组合子模块开发。材料登记到 `~/autostack/plan-artifacts/plan-031/auto-term/`，按机器和轮次隔离，原始日志不入库。禁止在树内建链接，清理前按仓规做归属与守卫检查。

- [x] T-01 · work · 核 §4 前置，对照本机采用版本和入口。 V-01，AC-01。
- [x] T-02 · work · 接 T-01，核应用参数、cwd 与本机库。 V-02，AC-02。
- [x] T-03 · work · 接 T-02，核尺寸、中断及回收。 V-02、03，AC-02、03。
- [x] T-04 · work · 接 T-03，完成本机真会话恢复并交参数和文件样本。V-04，AC-03。
- [x] T-05 · review · 接全部 work，独立核 §7，记录于 `docs/reviews/plan-031.md`。AC-04。
- [x] T-06 · merge · 接 T-05，在冻结提交验证并交 `docs/reports/plan-031.md`，更新排期引用，归档和守卫清理。AC-05。

## 9. 复审记录

### 修订前记录（以下旧排期按本节末尾的修订执行）

2026-12-20 · stage: new · r1 · outcome: pass · 仅完成规划。next: work，待执行授权。§1～8 以获准时本文件的 Git 版本为准。未开工，V-01～04 未执行。

### 2026-12-21 · stage: new · PLAN-031 · revision: 2 · outcome: pass（仅分工修订） · next: work（T-01）

用户确认两台主机、四种系统与架构组合。原计划 r1 文本 SHA-256 为 `38572b184d3daa1d69eb8586c8d7b7303be2429cea30ccd83308536e0f5d6210`。本次仅修订计划，未新增验证通过项。此前排期和等待条件保留作历史，当前按 §§4、6～8 及 [分平台交接表](../../../../auto-lang/docs/design/strategy/v06-m3-m35-execution.md#handoff) 执行。

TERM-030 已归档。T-01 先核实际采用版和终端库，T-02 用应用入口直接传 cwd，不能用手动 cd 代替。

采用版本、工具或场景变化时，原证据仅供对照，补验受影响项。本次修订不扩大执行、发布或环境操作授权。


### 2026-12-21 · stage: merge · PLAN-031 · outcome: **archived（Spark 6/6 完成）**

- **代码变更**：`app/term.rs` 新增 `resolve_spawn_cwd_from` 并接入 `config_spawn_cwd`（`--cwd` > `AUTOTERM_CWD` > profile `starting_directory`）；新增 `app/tests/verify_term_031.py`。
- **实测证据**：重建 `libautoterm_core.so`（SHA-256 `09e998f6…`）；`linux_pty` 7/7 + `pty_lifecycle` 1/1；`linux_engine.py` 6/6（0.307s）；`verify_term_031.py` V-01～03 全过（中文空格目录、`stty size 35 120`、`proof.txt` `2689367b…`、`INT_RC=130`、`exit 37`、零孤儿、缺库拒绝）；V-04 `av-independent` 2 次实启，`av-rq` 独立 `rqhost` 重开 2/2（`adopted: true, rc: 0, leftovers: 0`）；`cwd_precedence` 1/1 OK。
- **复审与报告**：[docs/reviews/plan-031.md](../../reviews/plan-031.md)（pass）· [docs/reports/plan-031.md](../../reports/plan-031.md)。SD-01 零变更；`C05-A` 交 `OS-108/109`，`S5b-W/A` 交 `UI-278/OS-102`。专树 `term-031`（零符号链接）、分支 `codex/term-031` 与 `plan-artifacts/plan-031` 已清理。

## 10. 待澄清事项

若宿主没有 cwd 传递接口，先给 AutoOS 交最小复现，不用手动 cd 代替入口验证。
