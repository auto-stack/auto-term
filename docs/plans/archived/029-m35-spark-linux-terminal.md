---
plan_id: PLAN-029
status: archived
feature_name: M3.5 S5b AutoTerm · Spark Linux ARM64 终端
author: [Codex]
created_at: 2026-12-20
updated_at: 2026-12-20
plan_revision: 1
current_step: 8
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

- [M3.5 §2](../../../../auto-lang/docs/design/strategy/v06-m35-delivery-roadmap.md)、[Design 83 §§1、5、6](../../../../auto-lang/docs/design/83-spark-native-linux-and-arm64.md)、[M3 B08/C05](../../../../auto-lang/docs/design/strategy/v06-m3-delivery-roadmap.md)、[OS-101 §§5、9](../../../../auto-os/docs/plans/archive/101-m35-linux-product-inventory.md)、[清单](../../../../auto-os/docs/reports/m35-linux-product-inventory.md)、[四列规则](../../../../auto-os/docs/specs/release/m35-linux-product-inventory.md)、[C01 §3 C05](../../../../auto-os/docs/specs/release/m3-release-app-scope.md)。
- [AutoOS §§1、2.1](../../../../auto-os/AGENTS.md) 规定独立 clone 的 main 单写。产品无 AGENTS、分号脚本或 .next-id，现有 docs/plans/archived/001～028，远端仅 main，空在途目录。取 029，按产品既有 archived/ 归档。主办树 ~/autostack/auto-term，独立 .git，无 alternates 或链接。AutoOS 6d4f16d 的组合目录为空，gitlink、官方 main、独立仓初始 HEAD 均为 a6a554bbc18b632db2fcdad2ff30608bd1303d34。登记 auto-term，apps/auto-term/app，17400/17401 预留，无 daemon，app/pac.at 为 vm、rust API、desktop_api av，入口 app/src/front/app.at。原 Cargo.lock SHA256 bc2d7d2eea9a6e9f609f314df69e70816066111667e0177aa6446528582c594f。
- [入口契约](../../specs/app-unified-entry.md)、[mux](../../specs/terminal-mux-model.md)、[债务 #8](../../../DEBTS.md)、[025](./025-scroll-render-and-shell-profiles.md)、[028](./028-split-resize-chain-revival.md)。README 仅称 Windows 已验。现有 live_pty、pty_lifecycle 使用 cmd，app/tests/ace_acceptance.py 默认 Windows。不能据此认定 Linux 已可用。
- B08 现有可追路径为 crates/autoterm-core/src/{ffi,pty}.rs 的 spawn_ex → spawn_in → openpty/resize/try_wait，非 Windows 中断写 0x03。default_shell 仍 COMSPEC/cmd，退出仅 bool。autoterm-config 默认读 exe 旁，app/term.rs 预期 DLL。auto-lang@52ad00c 的 crates/auto-terminal-core/src/engine.rs 接 AUTOTERM_ENGINE_DLL，缺省只搜 DLL。auto-ui@c2234fe 的 terminal_provider.rs 配置查询返回空，av_backend/host/terminal.rs 委托 provider。优先以产品内兼容方式接既有协议，未发现 B08 跨产品共同验收，不签设置侧。
- [UI-277 §5](../../../../auto-ui/docs/plans/archive/277-m35-spark-counter-four-modes.md) 和[窗口指南](../../../../auto-ui/docs/guides/spark-counter-matrix.md)提供身份模板。[OS-100 §§1、5](../../../../auto-os/docs/plans/archive/100-m35-aunix-desktop-release-adoption.md) 的 H2/H3 面向 x64 Counter、Notes，不提供 AutoTerm ARM64 实包。AutoMan 初核 664b9ad。只读取依赖，未经对应授权不改框架、gitlink、系统配置或任何他案，不发布、不推送。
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

实际结果见 §9。以下为原设计，先核占用、源码、工具和隔离目录。每轮记命令、耗时、退出、首败与重放、实际执行数及跳过。临时探针与原始证据只在登记区。限定本仓受影响组，不运行语言全量。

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

- [✅] T-01 work · 确认后登记独立 main 和材料区，冻结来源，复现构建、加载与工具边界。V-01、04，AC-01。
- [✅] T-02 work · 接 T-01，改 crates/autoterm-config 和 autoterm-core/src/ffi.rs 的 Linux shell、目录与配置，实测 Linux 动态库和现有 ABI。V-01、02，AC-01、02。
- [✅] T-03 work · 接 T-02，核 pty.rs、ffi.rs 的退出、读线程、中断与失败清理，新增 tests/linux_pty.rs 及动态调用回归。V-02、03，AC-02、03。
- [✅] T-04 work · 接 T-01～03，沿 app/term.rs、app/src/back/db.at、app/src/front/app.at 核真实消费、加载诊断、退出显示和包路径，按需修产品。V-01、04，AC-01、04。
- [✅] T-05 work · 接 T-04，错峰原生四格核交互、失联和重开。V-05，AC-03、04。
- [✅] T-06 work · 按已验路径复跑受影响组，更新 README、DEBTS 和本案四列，冻结本地提交交复审。V-01～05，AC-05。
- [✅] T-07 review · 接 T-06，冻结写入，独立复核源码、契约、反例和真实窗口证据。V-06，AC-06。
- [✅] T-08 merge · 接 T-07，核冻结并集、沉淀 SD、归档至 docs/plans/archived/、对账并仅清理本案。V-06，AC-07。

## 9. 复审记录

2026-12-20 · stage: merge · archived、cleaned · pass · ef108f3344ae0998992c4394a0841d8423851a87 归档 8/8。独立 clone 仅 main，无产品工作树或开发分支待移除。对账 plan-artifacts/plan-029/auto-term 的 src、rt、target、host、merged、back-cache、replay、final-replay、local、run 和同根的隔离 HOME、XDG、窗口、探针及日志。八件 E4 末次校验通过，无活动映射、工作目录、打开文件或套接字监听。删除 86157 个普通文件，按文件长度求和 28599786255 字节，移除私有 RQ 目录下 111 个无监听的 socket 节点及 local 解包内 52 个链接，未跟随链接。无其他本案输出或保留，登记已更新。PLAN-1410 独立在途材料由语言仓保护。

2026-12-20 · stage: merge · prepared、landed、canonical_verified · 独立 main 单树。722a6d9 至 416bed1e6e5fe143e60188797784159c4d07649b 除文档外零差异，复用冻结受影响并集。SD-01 SHA256 46a491185020a06cb3112a34fe12e350fed7fc43a5f1b53b73fca135186ebaf8，SD-02 SHA256 81521d237e8f35b9476815daaedf640c53327f3079f4c9e2122f430cd1a7942c，Git 与落盘一致。[本地交付报告](../../reports/plan-029.md)。

2026-12-20 · stage: review · final pass · 722a6d9，AC-01～06、SD-01 和 SD-02 通过。见[最终定向复审](../../reviews/plan-029.md)。AC-07 交本地收尾。

2026-12-20 · stage: work · repair pass · 722a6d991ed0900c2cd9250b2c5a556e6fcb9c8f。AC-04、05 与 SD-01。失败提示使用主题 text-sm text-foreground，区分恢复原路径后点 + 与库或配置变更后重启。DEBTS #8 分开实体桌面与隔离输入。rustfmt --check 覆盖新文件、侧车、配置、核心和改动的 PTY 组，ash_integration 的既有整文件格式差异保留。git diff --check 干净。

- E4 是最终开发包。只读抽取 UI 9f0a153c、Lang feeaa232c、Down 48cd962、Web 10db131 到本案 rt 下，使用相同已核工具、核心库与原样 app。V-04 发射 1.441s，专用目标离线锁定编译 132.141s，finalize 16.183s，verify 5.332s，均退出 0。对 E3 的 3342 行发射代码逐行核对，只有第 799 行不同，含失败提示和六组快捷键顺序。按每组 13/4/4/4/4/4 个唯一键排序比较，动作映射相同，排除提示后全文一致。源码 8 项同摘要，仅前端相对 E3 变化。生成锁不变，保留生成器既有 330 项警告、依赖告警及 themes 内联跳过记录，未改生成物。正常态四格实机沿用 E3 与同版 AV 实测，不将 E4 记为重复的实体桌面测试。
- 源 bce475d06e1a2984225759e6a4ab1d6b8882285badffb97086ded5a6a3c13505，生成 main.rs e6b6702ae072bb92ccb29591a19cb8e5ccbdb34aba95e1c6ee113ffb94681157，AArch64 ELF 7595175afffa5fd3bcdf9f91abe11b0a6a5b17d33ce6447d0690a1a3cda48f8c，manifest 7ad4027a92dd3a8f167ddeca42276c6f1fe154a2b0dc6877472be134c85ce68e，release c9318a35655cbd8a956452628a8198522bd4d6cdbbe86639fc61aeef530b5195。随包库模式 0444，inode 28599915，哈希同 V-01。final-e4.sha256 清单 183ea64a508daebc05c144a4d0fab6cd1509a6de46f3ab5a1439f5a77605d7f3，8 件全过。旧 release、错 ELF、缺库、改库 5.381、5.317、0.002、0.002s 按原门分别退出 1。
- 私有 X11 的 end1～4 依次 AV 错 shell、AV 缺显式库、A2R 错 shell、直接启动仅复制相同 ELF 的隔离缺库反例。反例不算验包通过。各 4.302、3.636、7.342、1.876s，均未起 shell，正常关闭诊断窗口退出 0。两侧各一次错误程序尝试，缺库时没有 spawn。客户区底部状态栏上方 24px 高区域对照，E3 错 shell 是黑字 583 像素，背景 RGB(9,14,26)。E4 与 AV 同区各有 RGB(247,249,251) 文字 250 像素，逐图可读。
- end5、6 独立窗各先以错误 cwd 启动失败一次。仅在本案原路径建目录，手动动作点 + 后各成功一次。AV 与 E4 的真实 bash 分别为 671930、672559，回显 1234，总计 7.401、11.058s，客户退出 0，均无残留。首次调度器 143 止于这六项后，未计尚未启动的正控。再独立执行 end7、8，E4 RQ 宿主/消费者/shell 为 672941/673006/673007，AV RQ 为 673468/673513/673522，均完成 cwd、调整、前台中断、427 与退出 37。23.635、20.059s，宿主与客户退出 0，无残留。退出截图 SHA256 分别 5c66e0dd80aed528ddf01860c3ba223284243c0ff1d83b66bbad93b411c99767、a463d786ba3f906381f9db1c9788de5351d2605f204416e821594c22e054c9a2，与 re4 和 re2 对应一致。E4 之外的旧证据仅复用未改路径。

2026-12-20 · stage: review · final needs_fix · ae4bba6，[第二轮](../../reviews/plan-029.md)。AC-04、05 和 SD-01 重开 T-04、06。隔离 ef1～4 补核同版的拼音、复制 1234、滚屏回底、切标签和原 shell 继续输入，22.611、23.926、26.292、27.373s。E3 错误 shell 的 efbad 7.212s 确认文字过暗。

2026-12-20 · stage: work · pass · T-05、06，AC-01～05。以下补测更新前文锁屏记录。ae4bba6 代码冻结，UI-281 已合入，本轮四列的产品输入为 E3，最终提示修订见 E4。V-05 成立范围为 Spark 实机四格基础交互和独立 X11 显示器上的其余交互。清理前可从 plan-artifacts/plan-029/auto-term 查 live2、3、6、5 和 final-replay/e3。Windows、Aunix、安装、语言 AC-04 均未代签。

- 复查 NOTES-009 已归档，Xorg 会话 9776，Active=yes、LockedHint=no，空闲超过 25s（后两格提高至 45s），无其他 auto-ui-tool。只对自有焦点窗口逐键验 PID、前台、可见、锁状态，应用进程 XMODIFIERS=@im=none，GTK_IM_MODULE=xim。客户端截图只取本案窗口，不改变系统输入法，不访问实体桌面剪贴板。首次 live4 失焦保护中止，PID 641698、641786、641822 和 pts/3 均消失。空档重跑 live6 通过。
- AV 独立 live2 的窗口所有者、映射进程和 bash 分别 636118、636118、636149。AV RQ live3 为 638991、639058、639145。A2R 独立 live6 为 643485、643485、643486。A2R RQ live5 为 645950、646158、646159。每轮新实例，XID 102760450 顺序复用，按本代进程及 PTY 核身，RQ 端点 term029-live3 和 term029-live5 验监听。每格执行 echo 1234、pwd，确认「测 试」，两次 stty size 分别 26×82 → 17×51、26×82 → 17×51、38×103 → 16×51、39×103 → 17×51。sleep 20 真实 PID 637554、640276、644682、646421，中断后同 shell 回显 427 和退出 37，关窗后宿主、客户均退出 0，shell、tty 和自有 XID 均消失。全程 20.469、21.442、23.845、25.327s。只在私有 X11 核拼音中文、emoji、剪贴板、滚动与双实例，实机桌面的系统输入法和剪贴板未验。

2026-12-20 · stage: work · repair · ae4bba6c8d9fae3486c81c5ad129ebf50b775548。app/src/back/db.at 移除只写 false 的 pane_exited 和专属删除函数，mux_snapshot 按各自引擎句柄采样。新增 app/tests/linux_mux.rs，emit 后另取工程副本，将本文件放到 tests/，设置绝对 AUTOTERM_ENGINE_DLL 与 AUTOTERM_CONFIG 指向隔离 bash profile，cargo test --locked --offline -j4 --test linux_mux --no-run 后执行测试二进制 --test-threads=1。E2 双 pane 反例见首轮，E3 同一断言制备 25.529s，执行 1/1 0.154s，退出 0。活/退、切焦点、切标签、释放均通过。crates、核心库及配置、侧车、前端、UI 工具未变，沿用 V-01～03 与 UI 证据。

- E3 以 ae4bba6 的 git archive 重新执行 V-04，发射 1.529s、原样编译 24.764s、finalize 16.172s、verify 5.320s，均退出 0。8 个源条目与版本逐项同摘要，只有 db.at 和 E2 不同。生成 main.rs SHA256 21a9681fc4c76d09fed7e5918e38210c1369bba672d29e326a3bdd22d285d522，生成锁 cb4bc3e537ae02c18a507d168b01a683b69c1f117858c2dd412bf262dd8251e3 未变。生成器既有命名、未用等 330 项告警两版相同，不改发射物。source 89c4183a4903bdb2ec3f4d63cfbad0bd717052629e5f5bbb1b16dfea618c821b，ELF 0a076c24b07cbd9df89bd0d5b2b00e3340f39eb1952e539c2e1e9680d8257b86，manifest e69c9d42c9b3c8846a46f1d8fc8fa8a29f4cb4edf309181ee99daee8836cf528，release 5b856aa2ab7fe0e95e34855eb56ae533d9c8756bd86370579a5ee18c802dd38e。只读库仍为 decd2294。错 release、改 ELF、缺库、错库均拒绝，5.315、5.330、0.001、0.002s。E3 工具包 8 件清单 SHA256 27a21bca6fc1044d1546957a36bcbe1c2dfad1c392fd8497f6bca3f105dcd2ac，复制前后逐项校验。UI-281 等价合回 9f0a153c。
- 退出快照修正前在 UI-281 加 d758db8 下，重新跑 E2 和 AV 的双实例。首个排队等空档的命令退出 143，未启动窗口，复跑两组独立端点 t029fv 和 t029fa。无宿主 6.909、10.408s 退出 1。故障世代 456260、461896 各双客户 HostLost 后清场，11.961、19.384s。同名新世代 458609、462280 重连成功，15.371、22.399s。独立窗成对 459971/460585、463899/464322 输入隔离，14.400、21.751s。仅快照查询变更，不触达这些宿主协议和进程路径。

2026-12-20 · stage: review · internal needs_fix · d758db8，见[首轮部分复审](../../reviews/plan-029.md)。AC-02、SD-02 双 pane 退出快照未通过，重开 T-04、06。

### 实施记录

用户已批准修复 C05 所需的独立 AutoUI、AutoShell 和 A2R 上游。未动组合仓。TERM-029 main ec8812a5ada6283ca1df568d2581ea1af985eddb 与滚动修订 d758db8b58de30004230d4c8aa36d23eb2fe53d1。锁 SHA256 7fc636da91df3a0bcff49b56c0d2698bf6e719a86a358d04776daa6fcdeffb49。Spark aarch64-unknown-linux-gnu，rustc 1.100.1。使用隔离 HOME、XDG、临时目录、独立测试 PTY 和 X11，只操作本案自有窗口。S3e 活跃期间先核进程并错开重编译和统一测试。其余证据以本节摘要为准。

**V-01、02、03。** 原 cdylib 5.923s 构建，既有 3 项告警，空参数默认 cmd 失败，错误 cwd 静默回退。修复后 cargo build --locked --offline -p autoterm-core --lib，readelf -h -d、nm -D，ELF64 AArch64，NEEDED libgcc_s.so.1、libm.so.6、libc.so.6，22 个 autoterm_engine_ 符号。真实 /proc 映射验证。cargo test --locked --offline --no-run --message-format=json 后逐项 --list、--exact 单线程。早期通配误传 .d 过滤成 0 不计，首轮 3/4 因 Bash 阻塞 read 时尚未处理 WINCH，解阻后确认 WINCH=16 92，未削减断言。初次脚本忘导出材料变量的空等已终止，正确环境复跑。

- d758db8 的库 SHA256 decd2294be854ed38801fe1b2b9c6791ef1cfd56fe1ae7af9fd2b17674275c7e。热构建 1.122s，测试制备 1.498s，rustc --edition=2021 对真实 app/tests/linux_sidecar.rs 及同源 rlib 编译 16.952s。无产品新增编译警告。Rust 41/41。config 11、core 5、ffi_concurrency_serialization 1、linux_pty 5、live_pty 1、pty_lifecycle 1、resize_guard 3、sim_regression 14。含发现和退出清场分别 0.026/0.006/6.061/0.280/0.025/0.026/0.015/0.022s。tty 中文🙂 计算 42，resize、WINCH、历史与选区、前台 sleep Ctrl+C 后同一 shell 返回 130、坏程序/目录、重开、从端未闭时释放 reader。未通过超时判成功。
- app/tests/linux_engine.py ctypes 独立进程 6/6，0.485s，含 HOME/XDG、显式覆盖、exit 0/37、signal、RLIMIT_NOFILE=3 触发 openpty 后恢复、错误配置及动态滚动。检查 PID、cwd、fd 计数与网格。滚动预取旧版三次读行 85/85/85，修复后不另取 dirty 即 85/82/85，0.096s。侧车 6/6，0.068s，缺件、包相对、显式绝对覆盖、缺覆盖文件、libm 缺符号、相对覆盖，旧包不掩盖错路径。以上 53 项共 7.034s，退出 0。
- AutoShell SHELL-102 独立 main 2a6f707，已归档，修复 ARM64 的 std::ffi::c_char 两处类型。沙箱策略未改。ash SHA256 af69ccccb8b0ba7670a1c7815435d18790ac83e5a41a5e72b1455c094e90ee63，AUTOTERM_ASH_BIN 指定。ash_integration 初次 6/7，19.625s，横幅早于提示符，Linux 等待后定向 0.86s，整组 7/7 10.304s，使用同哈希副本 7/7 10.365s。只排除 Windows ctrl_c_event_effect_on_ash。该组 Ctrl+C 覆盖空闲输入行，前台作业由 bash 单独验证。未改 ash 内建中断承诺。

**V-04、05。** 配置目录下写入受控 test profile，/bin/bash --noprofile --norc -i，cwd 名为「测 试」。AutoMan 664b9ad，auto-ui 1a7dbaed 等价落主线 4c78e917，auto-lang feeaa232c，auto-web 10db131，auto-down 48cd962。AV 经 auto run -r av --av-window independent 或 rq，merged 进程内后端、零 TCP，不拉起外部伪服务。指定 AUTOTERM_ENGINE_DLL 的绝对路径。原工具拒绝 --json-out，锁差 rustix 边。重建工具 109.276s、AutoMan 48.484s。默认 checked 解析拒绝 model，显式 rust-ui 原先侧车在 Cargo.toml 之前读取，随后 447 个编译错误。UI-280 接发射、窗口和输入，语言 PLAN-1410 接列表/作用域，产品侧车接受 String 与借用字符串，静态通知按 pane 键排空。两案交接与本案签收分开。

- 发射命令 emit-aunix-a2r-app emit --package-target spark-arm64-dev --project <镜像>/app --app-id auto-term --workspace <UI> --out-crate <镜像>/app/rust-workspace/auto-term --emitter rust-ui，保留锁与原始生成代码。cargo build --locked --offline --bin autonix-auto-term，strip --strip-debug，finalize、verify、launch-dev --render-mode independent 或 rq。C8 阶段 1.435/23.489/15.896s，未签名，release SHA256 dd581a7344b7a737d1677f5148b119b52f779df21584e03bd9ed5e9757f4fe59，ELF b0351f0827ae929d1d60ace07c74ec973b645c4645d768ea133c75c0d45e4373，source a4ebfb75e2276b0da77de1b335c24b2e2244025b395fdcaa1286fe0c83638227。pkg/lib/libautoterm_core.so 模式 0444，初版库 SHA256 95824ce6bfd72c5909cc727274863adde40cafc9fe6fed1095f2de57e8cb47c1。独立于外部 release，用 sha256sum -c 同时核两件。错 release、修改 ELF 各被 CLI 拒绝，缺库、改库各被独立摘要拒绝，原件通过。运行时未传库覆盖，核进程、实际路径和 inode。C8 窗口结果供对比，最终滚动修复另列。
- 依赖通过现有 Ubuntu 源下载 16 个 deb 共 45.9MB，仅解包至本案目录。私有 Xvfb 与 D-Bus、Fcitx5 拼音、xsel，未改系统配置。只截自有客户区，逐次核可见 XID、_NET_WM_PID、焦点与父子关系。早前空白、跨拍丢字、过长 socket、首帧出口和 RQ 事件积压均保留为首败，见 UI-280。v12 AV 独立 PID 244877，shell 245137，vnew RQ 宿主 225531、客户 225581，shell 225636。f1 A2R 独立 PID 260968、shell 260969，f2 RQ 宿主 261871、客户 262200、shell 262201。四组同一场内 pwd、stty 两次、sleep 20、Ctrl+C、echo 427 及 exit 37 可见，18.013/19.047/22.527/23.617s。中文通过 Fcitx 实际提交，拖选 Ctrl+Shift+C 独立进程精确读回 1234。坏 shell 原来 22/35 次重复尝试，改为一次并提示检查库、Shell 和 cwd 后点 +。vbad2、vlib2、fb 未起 shell。长输出切回读到重复行，已另交 UI-281 与产品 d758db8，未把初版滚动计为通过。
- 私有 X11 四组双开，分别输入 1234、8787，关闭第二个后第一个继续 6565。vp2 AV 独立 293037/296190，ap2 A2R 独立 302940/303499。vr2 AV 两客户 287142/289279，同宿主 287033，ar5 A2R 两客户 305254/306014，同宿主 304958。每组 XID、shell、pts 不同，末窗退出均无残留。tt29v、tt29a 同名端点分别先拒绝无宿主 1，再由核过 /proc/net/unix 监听的 284486 和 304363 采纳双客户，向自有宿主 SIGTERM，均为 -15，双客户逐一 HostLost 且退出，shell 和 PTY 消失，监听消失，同名新代如上。AV 初次短时探针及物理桌面首轮控制器超时，核身份后以 pidfd 清理自有遗留，未计通过。
- 物理桌面首轮 live1 自有窗口 1604×964，输入法截获按键，未进入 sleep，随即关窗。后续 loginctl 显示 Active=yes、Type=x11、LockedHint=yes，未解锁、未触及用户剪贴板，不能用上述私有 X11 代签解锁桌面。

### 最终受检组合与四列交接

2026-12-20 · stage: work · T-06。四格以下均依次为 AV 独立、AV RQ、A2R 独立、A2R RQ。UI-281 e421373d、TERM-029 d758db8、语言生成 feeaa232c（PLAN-1410 固定组 597 过、66 个 Windows 依赖失败，已复审，尚未合回语言主线）。其余来源同前。ui 工具 SHA256 9fc86a4a470e3459c0b1cfe288266910d9fa9d1bae0a78569296a8392c0ac995，打包器 04ff172eb7f415df046a5776156d181d0379c09698f6e303a8c5fe192ba4c150。

- E2 由 git archive 同源 app 重新发射。相同 V-04 命令，发射、离线 debug 编译、去调试信息后 finalize、verify 各 1.476、24.109、16.133、5.366s，均为 0。source 与 C8 相同，ELF SHA256 7ed5aaa103a90432bf4c88ff4f95186cc3e6b5a1b82d366f63dbdca1354309d1，manifest 75184c348e18a4082f3f4de28695a2602aca437ff23907e9b16054feb0c83a2f，外部 release c106992cb3592a752c7731b1390bdbf98090396776605fb5f1c7ac2c2ef64ccd，随包只读库与 V-01 一致。无额外 daemon。旧 release 和错 ELF 验包分别 5.326、5.322s 退出 1，丢库和改库由产品配套 sha256sum -c 分别 0.002s 拒绝，原件前后通过。工具和包 8 件复制到本案 final-replay，清单 SHA256 df4ea615e81ef8dfa8eb8b74947eec4e1abcc2c657218e193a1ee8faf5645ef1，源与副本逐件校验通过。
- re1～4 私有 X11 真实窗口所有者/映射进程/bash 分别为 418292/418292/418572、423391/423558/424494、429370/429370/429373、432576/433869/433870。18.949、20.436、22.572、23.628s 含启动、输入和收尾。逐图确认 pwd 指向受控「测 试」，stty size 依次从 26×82 到 37×103、26×82 到 37×103、38×103 到 36×103、39×103 到 37×103，sleep 20 经 Ctrl+C 后同一 shell 回显 427，[AutoTerm exit: 37] 可见，shell 消失，客户及宿主退出 0。
- ok1、2、7、8 经 UI-281 对齐底锚和 d758db8 更新行快照，seq 1 90 位于底部，滚轮上翻后回底截图逐对同摘要，再执行 991。13.464、14.478、17.017、18.070s。ok3、4、9、10 私有 Fcitx5 拼音提交中文，拖选后 Ctrl+Shift+C，xsel 精确读回 1234。新 tab 新 PID 和不同 tty，777 回显，关后原 shell 回显 991，第二 shell 和 tty 消失，所属进程 fd 数回基线，线程总数有动态波动。22.591、23.595、26.181、27.483s。emojiV、VR、A、R 通过 Fcitx5 Ctrl+Shift+U 1f642 和回车，VT 含 🙂，10.269、11.460、13.859、14.923s。每次均关闭自有窗口、检查客户、宿主和子进程。旧选区高亮在后续输出后仍可能停在原屏幕坐标，未签跨输出选区跟随。
- rj1～4 在 sleep 15 活跃时 WM_DELETE_WINDOW，作业 415272、415942、417324、418134 与 shell、tty 消失，7.884、9.131、11.596、12.740s，含关窗后 350ms 检查。另用 PR_SET_CHILD_SUBREAPER 检查退场。最初 jc 只收作业时发现探针收养了已退出的 shell，补齐 waitpid。ok5、6、11、12 探针观察二者均 SIGHUP 并完成收养回收，7.857、9.147、11.594、12.725s。未把探针回收写作应用主动 wait。真实窗口长流程分段核进程与内容，时长含启动、按键节拍与显式等帧。新增自动断言单项均小于 10 秒。

| 平台与接收方 | 构建、启动和交互 | 安装、恢复、进程与重验条件 |
|---|---|---|
| spark_native · Spark aarch64 Linux X11 · AutoTerm、AutoUI | 上述版本的同源构建、PTY、AV 和未签名 A2R 开发包已验。私有 X11 四格实跑如上。物理首窗交互首败，解锁后 live2、3、6、5 四格基础交互通过 | 未安装，未改系统，无安装恢复结果。重验原生桌面需已授权、解锁、空闲且与其他案错峰，逐格核焦点、输入、交互和关窗，不读写用户剪贴板 |
| aunix_ssh · Aunix x86_64 SSH · OS-102 V-09 | 同版本重建 x64 引擎与 ELF，核来源、依赖、bash/ash、PTY 和失败恢复。构建、启动、交互未验，进程与摘要为空 | 安装和恢复未验。等待对应 x64 环境，SSH 仅验非图形路径 |
| windows_native · Windows x64 ConPTY · UI-278 | 同版本重建 DLL 与辅助程序，核配置、独立窗、RQ、Ctrl+C 和退出。本轮构建、启动、交互未验，进程与摘要为空 | 安装和恢复未验。由 Windows 本机补验同版 UI、语言生成器、终端与工具 |
| aunix_wayland · Aunix x86_64 COSMIC · OS-102 V-07 | 同版 x64 整包与只读库，构建、启动、输入法、选中复制、四格交互未验，进程与摘要为空 | 待真实安装、采用与回滚环境，核前后版本、窗口所有者和清场。OS-100 Counter/Notes 不覆盖本品 |

spark_weston、arm_guest 实验项未跑。换源码、锁、工具、库、包或显示后端均重验受影响格。异常时停本案客户与宿主，撤销开发覆盖，恢复先前验证过的同组程序与库，重启再核版本和映射。无可回退的 Linux 已安装包时保持未采用。未改 AutoOS gitlink，未认领 OS-100、B08 共同验收、五款或 S5b 总签。

2026-12-20 · stage: work · 用户明确确认 TERM-029 r1（291b1eb177546bb60fcdbb40ad1c9678da12252d §1～8）并要求实施、验证、独立复审和本地归档。核 main 唯一独立树与 §4 一致。材料按 §5 登记，不占用其他计划。

2026-12-20 · stage: new · PLAN-029 r1 · outcome: pass · next: 待委派方确认 §1～8 后 work。已授权查重、补建独立仓及立项，按委派要求呈示实施范围。未改产品代码、组合检出、计划计数器或外仓。尚未运行测试。

## 10. 待澄清事项

AutoShell 与 Fcitx5 已具备。已完成解锁时段的自有窗口补测，私有 X11 的隔离输入与复制单列。PLAN-1410 的 Windows 门独立交接。
