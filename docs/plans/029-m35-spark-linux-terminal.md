---
plan_id: PLAN-029
status: executing
feature_name: M3.5 S5b AutoTerm · Spark Linux ARM64 终端
author: [Codex]
created_at: 2026-12-20
updated_at: 2026-12-20
plan_revision: 1
current_step: 0
total_steps: 8
supersedes_spec_components:
  - docs/specs/app-unified-entry.md
  - docs/specs/terminal-mux-model.md
new_spec_components: []
touched_goals: []
---

# PLAN-029 · AutoTerm 在 Spark 上的原生终端与窗口验证

## 0. 变更摘要

由 auto-term 独立仓在 Spark 实施 TERM-029。只交 S5b 中的 C05。核同源原生库、真实 PTY、bash 与 AutoShell ash、受检 AV 和实际 A2R 开发包的独立窗及 RQ。逐项记录未覆盖项，五款首发和 S5b 仍由对应汇总方验收。

## 1. 目标

在隔离用户目录从指定 cwd 启动，能输入、看到中文和命令结果、改变网格、回滚、复制和中断。退出码可见，启动失败有诊断，关闭与重开无遗留。仅认真实执行链。维持已有 Windows ConPTY、配置和 FFI 调用者兼容性。

## 2. 架构方案

从 app/src/front/app.at 经 back/api.at、db.at 的 mux_init、spawn_pane_into_tab、get_lines 到 auto.term。分别追 AV provider 与生成的 A2R 消费者，检查实际调用 app/term.rs 的路径。引擎由 autoterm-core cdylib 提供，PtySession 持有 portable-pty master、子进程和读线程，TermSession 收取 VT。按最终消费者验证输入、显示、退出及资源释放。独立窗由客户端持有，RQ 由单独宿主持有，绑定客户端和实例。

## 3. 技术栈

Spark 原生 aarch64-unknown-linux-gnu、Rust/Cargo、libloading、portable-pty、alacritty_terminal、Python 3、/proc、readelf、AutoMan、AutoUI AV 与 emit-aunix-a2r-app、X11。单列真实 Fcitx5、字体、剪贴板和渲染设备。

## 4. 需求分析与背景调查

- [M3.5 §2](../../../auto-lang/docs/design/strategy/v06-m35-delivery-roadmap.md)、[Design 83 §§1、5、6](../../../auto-lang/docs/design/83-spark-native-linux-and-arm64.md)、[M3 B08/C05](../../../auto-lang/docs/design/strategy/v06-m3-delivery-roadmap.md)、[OS-101 §§5、9](../../../auto-os/docs/plans/archive/101-m35-linux-product-inventory.md)、[清单](../../../auto-os/docs/reports/m35-linux-product-inventory.md)、[四列规则](../../../auto-os/docs/specs/release/m35-linux-product-inventory.md)、[C01 §3 C05](../../../auto-os/docs/specs/release/m3-release-app-scope.md)。
- [AutoOS §§1、2.1](../../../auto-os/AGENTS.md) 规定独立 clone 的 main 单写。产品无 AGENTS、分号脚本或 .next-id，现有 docs/plans/archived/001～028，远端仅 main，空在途目录。取 029，按产品既有 archived/ 归档。主办树 ~/autostack/auto-term，独立 .git，无 alternates 或链接。AutoOS 6d4f16d 的组合目录为空，gitlink、官方 main、独立仓初始 HEAD 均为 a6a554bbc18b632db2fcdad2ff30608bd1303d34。登记 auto-term，apps/auto-term/app，17400/17401 预留，无 daemon，app/pac.at 为 vm、rust API、desktop_api av，入口 app/src/front/app.at。原 Cargo.lock SHA256 bc2d7d2eea9a6e9f609f314df69e70816066111667e0177aa6446528582c594f。
- [入口契约](../specs/app-unified-entry.md)、[mux](../specs/terminal-mux-model.md)、[债务 #8](../../DEBTS.md)、[025](archived/025-scroll-render-and-shell-profiles.md)、[028](archived/028-split-resize-chain-revival.md)。README 仅称 Windows 已验。现有 live_pty、pty_lifecycle 使用 cmd，app/tests/ace_acceptance.py 默认 Windows。不能据此认定 Linux 已可用。
- B08 现有可追路径为 crates/autoterm-core/src/{ffi,pty}.rs 的 spawn_ex → spawn_in → openpty/resize/try_wait，非 Windows 中断写 0x03。default_shell 仍 COMSPEC/cmd，退出仅 bool。autoterm-config 默认读 exe 旁，app/term.rs 预期 DLL。auto-lang@52ad00c 的 crates/auto-terminal-core/src/engine.rs 接 AUTOTERM_ENGINE_DLL，缺省只搜 DLL。auto-ui@c2234fe 的 terminal_provider.rs 配置查询返回空，av_backend/host/terminal.rs 委托 provider。优先以产品内兼容方式接既有协议，未发现 B08 跨产品共同验收，不签设置侧。
- [UI-277 §5](../../../auto-ui/docs/plans/archive/277-m35-spark-counter-four-modes.md) 和[窗口指南](../../../auto-ui/docs/guides/spark-counter-matrix.md)提供身份模板。[OS-100 §§1、5](../../../auto-os/docs/plans/100-m35-aunix-desktop-release-adoption.md) 的 H2/H3 面向 x64 Counter、Notes，不提供 AutoTerm ARM64 实包。AutoMan 初核 664b9ad。只读取依赖，未经对应授权不改框架、gitlink、系统配置或任何他案，不发布、不推送。
- 委派要求先呈示计划，获确认后实施。与 NOTES-009 错峰使用原生桌面，重编译避开 S3e 正式计量和其他繁忙窗口。OS-100、Lang-1406 分属其他会话。

## 5. 详细设计

1. 冻结仓、锁、编译器、工具、进程与实际映射。库从本案源码构建，校验 ELF64 AArch64、依赖、符号和映射摘要。开发覆盖仅显式传绝对受控库路径。包验须核随包只读库与加载来源，不能用外置覆盖冒充。禁止搜索任意 cwd 或混用其他计划二进制。
2. Linux 按显式配置与 XDG_CONFIG_HOME/autoos/autoterm/config.toml（缺省 HOME/.config）读取，沿用 profile 格式。显式程序、参数和目录按既有 SpawnSpec 传递，Linux 缺省 bash。配置缺失与不存在的 shell 区分，后者不换程序。AutoShell ash 须核身份，不替用同名系统程序。保留 Windows 分支和现有 FFI 符号，禁拼 shell 命令解析配置。
3. 以真实子进程状态区分运行、退出、异常，保留尾部输出及非零码。分别检查 reader、writer、master、子进程、session 及错误中途的所有权。中断以有前台作业且中断后同一 shell 可用为准。关窗、关 pane、RQ 失联与重开须查本案 PID/启动时间、读线程、fd 和窗口。只处理本案拥有的资源。
4. HOME、XDG、TMPDIR、测试 cwd、目标和临时项目镜像只在 ~/autostack/plan-artifacts/plan-029/auto-term 内，登记为 TERM-029。应用只用合成数据，不碰真实用户配置、shell、剪贴板内容或其他窗口。无解锁、空档或独立剪贴板条件就保留对应现场缺口。若生成器、共享服务或 ABI 确须改动，先交最小复现与消费者，再按责任仓授权和专树处理，继续其他独立项。

### 规范增量

| ID | 路径 | 原有行为与交付变化 | 验收 |
|---|---|---|---|
| SD-01 | docs/specs/app-unified-entry.md | 在 Windows DLL 与同目录配置基础上新增 Linux 同源 so、配置、shell 与诊断边界 | AC-01、02、04 |
| SD-02 | docs/specs/terminal-mux-model.md | 在现有 pane/退出态上明确 Linux 中断、退出码、释放和重开证据 | AC-02、03、04 |

按复审实际落地，不改其他仓路线和 S5b 总状态。

## 6. 测试设计

以下均为拟执行，先核占用、源码、工具和隔离目录。每轮记命令、耗时、退出、首败与重放、实际执行数及跳过。临时探针与原始证据只在登记区。限定本仓受影响组，不运行语言全量。

| ID | 入口与区分性预期 |
|---|---|
| V-01 | cargo build --locked -p autoterm-core --lib，readelf -h -d -Ws 及实际 libloading，核锁、AArch64、源摘要、映射。缺库、错文件独立新进程拒绝，不误用缓存 |
| V-02 | cargo test --locked -p autoterm-config 及 -p autoterm-core --lib，新增 linux_pty 集成组单线程。受控中文含空格 cwd，bash 无启动脚本，验证 tty、pwd、中文输入运算结果、stty size 与 WINCH、历史和选区内容。依赖在场实跑 AutoShell ash |
| V-03 | 新增 Linux 动态库测试或等价受检入口。真实 sleep 作业 Ctrl+C 后读 130 并再次执行，exit 0/37、异常退出、错误 shell、错误 cwd、受限子进程 fd 触发实际 openpty 失败。以网格及独立进程状态、/proc、释放后重开校验。执行期限失败不能算回收 |
| V-04 | 同源项目镜像 auto run -r av --av-window independent 或 rq。emit-aunix-a2r-app emit --package-target spark-arm64-dev --project <app> --app-id auto-term --workspace <UI> --out-crate <gen>，按真实生成锁与 bin 构建、finalize、verify、launch-dev --render-mode independent 或 rq。核包、外部 release、源、业务、ELF、配套库，错件拒绝 |
| V-05 | 原生 X11 逐格核窗口所有者、焦点、实际 PTY 与交互后可见结果。受控目录、中文/emoji 与 Fcitx5、缩放和滚屏、拖选复制、前台中断、非零退出、重开。记录双实例隔离、独有 AUTO_RQHOST_WELLKNOWN、无宿主拒绝、断连与新代。无头、trace、首帧均不能顶替 |
| V-06 | 冻结提交独立复查 AC 和 SD，重演有效与失败控制，核首次失败、条件、计数、警告、格式、临时输出、遗留进程、清理和交接 |

## 7. 验收标准

- AC-01 · work · V-01、04 可复核同源、真实加载、失败拒绝和安全边界。
- AC-02 · work · V-02、03 真实 shell、配置、PTY、屏幕内容、退出和负控逐项正确。
- AC-03 · work · V-03、05 关 pane、关窗和中断后释放及重开可复核，无本案孤儿。
- AC-04 · work · V-04、05 按真实产品逐格验收。无法执行的必验项具名阻塞，保留待验。
- AC-05 · work · 四列交接含实际版本、动作、结果、重验条件与回退。UI-278 接 Windows，OS-102 V-09/V-07 接 Aunix x64 非图形、Wayland、安装恢复。
- AC-06 · review · V-06 按冻结差异独立复核，缺项不签。
- AC-07 · merge · V-06 本地提交、规范、归档、清理和登记对账完成。

## 8. 执行步骤

- [ ] T-01 work · 确认后登记独立 main 和材料区，冻结来源，复现构建、加载与工具边界。V-01、04，AC-01。
- [ ] T-02 work · 接 T-01，改 crates/autoterm-config 和 autoterm-core/src/ffi.rs 的 Linux shell、目录与配置，实测 Linux 动态库和现有 ABI。V-01、02，AC-01、02。
- [ ] T-03 work · 接 T-02，核 pty.rs、ffi.rs 的退出、读线程、中断与失败清理，新增 tests/linux_pty.rs 及动态调用回归。V-02、03，AC-02、03。
- [ ] T-04 work · 接 T-01～03，沿 app/term.rs、app/src/back/db.at、app/src/front/app.at 核真实消费、加载诊断、退出显示和包路径，按需修产品。V-01、04，AC-01、04。
- [ ] T-05 work · 接 T-04，错峰原生四格核交互、失联和重开。V-05，AC-03、04。
- [ ] T-06 work · 按已验路径复跑受影响组，更新 README、DEBTS 和本案四列，冻结本地提交交复审。V-01～05，AC-05。
- [ ] T-07 review · 接 T-06，冻结写入，独立复核源码、契约、反例和真实窗口证据。V-06，AC-06。
- [ ] T-08 merge · 接 T-07，核冻结并集、沉淀 SD、归档至 docs/plans/archived/、对账并仅清理本案。V-06，AC-07。

## 9. 复审记录

2026-12-20 · stage: work · 用户明确确认 TERM-029 r1（291b1eb177546bb60fcdbb40ad1c9678da12252d §1～8）并要求实施、验证、独立复审和本地归档。核 main 唯一独立树与 §4 一致。材料按 §5 登记，不占用其他计划。

2026-12-20 · stage: new · PLAN-029 r1 · outcome: pass · next: 待委派方确认 §1～8 后 work。已授权查重、补建独立仓及立项，按委派要求呈示实施范围。未改产品代码、组合检出、计划计数器或外仓。尚未运行测试。

## 10. 待澄清事项

实施确认已收到。Spark 执行人核 AutoShell ash（初查 PATH 与兄弟仓未见）、Fcitx5、解锁排期和包能力。缺真实依赖的格单独列出，依赖到位复验。共享框架改动按 §5 第 4 项另行界定。
