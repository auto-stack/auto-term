---
plan_id: PLAN-031
status: drafting
feature_name: "M3 C05 · AutoTerm 指定目录启动与安装态会话恢复"
author: [Codex]
created_at: 2026-12-20
updated_at: 2026-12-20
plan_revision: 1
supersedes_spec_components: []
new_spec_components: []
touched_goals: []
affects: [auto-term/terminal]
current_step: 0
total_steps: 6
---

# PLAN-031 · M3 C05 · AutoTerm 指定目录启动与安装态会话恢复

## 0. 变更摘要

**Spark 主办。** 把 TERM-029 的真实终端操作交给安装态，核工作目录、终端侧车、退出和重新打开。

## 1. 目标

从 Explorer 打开指定目录中的终端，用命令写入可核验文件，关闭后无进程泄漏。

## 2. 架构方案

从应用关联、`app/src/front/app.at` 和 `app/src/back/db.at` 追至原生 `PtySession::spawn_in`，核参数、cwd、终端窗口和子进程组。

## 3. 技术栈

AutoShell、Rust、Linux PTY、libautoterm_core.so、X11 与 RQ。Spark 使用 Linux ARM64 原生工具。涉及目标系统时，由 Windows 侧在 Aunix x86-64 上单独回验，记录两端的来源差额。

## 4. 需求分析与背景调查

[联合排期](../../../auto-lang/docs/design/strategy/v06-m3-delivery-roadmap.md#wave-4) · [状态与执行顺序](../../../auto-lang/docs/design/strategy/v06-m3-m35-execution.md) · [当前合同](../specs/app-unified-entry.md)。规划时 auto-term 为 `0c649c08ad`，语言仓为 `00145dec1b`，UI 为 `8d42e2d4df`，AutoOS 为 `cddc39e38b`。开工时重新核对实际采用提交、依赖锁与活动写入者。

[TERM-029](../reports/plan-029.md) 已验 Spark 的 AV 和 A2R 两种窗口。OS 采用 `a6a554bbc1`，产品基线 `0c649c08ad`。需确认实际被装载的核心库、打包配置与桌面启动目录。

**前置和交接。** 由 [TERM-030 · B08](../../../auto-term/docs/plans/030-m3-shared-linux-pty.md) 先交协议。W3 四格和 [EXPLORER-009 · C04](../../../auto-explorer/docs/plans/009-m3-explorer-a2r-file-flows.md) 的目录输入就绪后与 [LAUNCHER-005 · C06](../../../auto-launcher/docs/plans/005-m3-launcher-activation-and-refresh.md) 串联。与 TERM-030 共用 PTY 文件时后写，避免两个写入者。

## 5. 详细设计

1. 在临时中文目录分别核参数分隔、空格、真实 cwd 与配置优先级。以传参形式传目录，不拼接 shell 命令。
2. 核包内 `libautoterm_core.so` 路径、哈希、权限及缺库失败。旧主机覆盖变量不能掩盖安装错误。
3. 同一场景中切换焦点、调整列行、前台中断、执行下一条命令，检查退出值与进程回收。

### 规范增量

SD-01 · 沿用 `docs/specs/app-unified-entry.md`，本案验证既有合同，无新增公共行为。AC-02、03 的结果记入报告。若需要改变接口或扩大支持范围，先交责任仓复核并修订计划。

路线状态跟随实际证据更新，开发机、安装机及未执行项分列。历史归档保持原验收范围。

## 6. 测试设计

均待执行。按原配置记录主机、命令、退出码、实际分母、耗时、原始失败、重放、排除、产物摘要与回收。无样本、缺件或未触达业务保持待验。

执行 `cargo test --locked --offline -p autoterm-core --test linux_pty --test pty_lifecycle -- --test-threads=1`，复用 TERM-029 的原生启动方法。Spark 的真实开发窗口结果先交 [OS-105 · S5b](../../../auto-os/docs/plans/105-m35-spark-apps-acceptance.md)。M3 安装态另按[应用启动合同](../../../auto-os/docs/specs/release/linux-app-launch.md)在 Aunix 普通账户用菜单和 `ui-desktop --launch-installed <id> --render-mode <independent 或 rq>` 核同版只读包，AV 从工程入口运行。分别记录业务状态、进程、窗口和 RQ 端点。

- **V-01**　记录实际启动程序、目录、profile 和映射。失效目录受控失败，不在用户默认目录意外写入。
- **V-02**　在桌面选定目录执行 `pwd`、`stty size`、`printf "ok" > proof.txt`，回到 Explorer 查看并读回。
- **V-03**　中断 `sleep 30` 后再次输入，`exit 37` 核状态。移除隔离副本的库后必须报错，无残留进程组。
- **V-04**　安装后由 Launcher → Explorer → AutoTerm 在两种窗口重演，重开无旧事件和孤儿 shell。

## 7. 验收标准

- AC-01 · work · V-01 核清来源、实际入口、依赖与原失败，具备可复建输入。
- AC-02 · work · V-02 路径、真实输入及磁盘结果可双向印证。
- AC-03 · work · V-03、04 中断、非零退出、缺库及重开结果有据。
- AC-04 · review · 独立复核实际生产与消费路径、差异、负控和 SD-01。未解决的必验缺口保持开放。
- AC-05 · merge · 复核冻结版本与受影响验证集。合入后核对报告、规范影响、交接、归档及本案材料和专树清理。

## 8. 执行步骤

复用独立 auto-term 开发检出，按产品仓规则维护唯一写入点，不在 AutoOS 组合子模块开发。材料登记到 `~/autostack/plan-artifacts/plan-031/auto-term/`，按机器和轮次隔离，原始日志不入库。禁止在树内建链接，清理前按仓规做归属与守卫检查。

- [ ] T-01 · work · 核 §4 前置，对照两端采用版本和入口。 V-01，AC-01。
- [ ] T-02 · work · 接 T-01，核应用参数、cwd 与安装库。 V-02，AC-02。
- [ ] T-03 · work · 接 T-02，核尺寸、中断及回收。 V-02、03，AC-02、03。
- [ ] T-04 · work · 接 T-03 和 §4 现场条件，联同 Explorer 和 Launcher 验证交互。 V-04，AC-03。
- [ ] T-05 · review · 接全部 work，独立核 §7，记录于 `docs/reviews/plan-031.md`。AC-04。
- [ ] T-06 · merge · 接 T-05，在冻结提交验证并交 `docs/reports/plan-031.md`，更新排期引用，归档和守卫清理。AC-05。

## 9. 复审记录

2026-12-20 · stage: new · r1 · outcome: pass · 仅完成规划。next: work，待执行授权。§1～8 以获准时本文件的 Git 版本为准。未开工，V-01～04 未执行。

## 10. 待澄清事项

若宿主没有 cwd 传递接口，先给 AutoOS 交最小复现，不用手动 cd 代替入口验证。
