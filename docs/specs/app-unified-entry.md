# app/ 唯一工程入口契约(三形态同源 + 桌面装载形态)

> 来源:PLAN-017(SD-01,2026-09-14 R3 复审通过)。交付锚定:auto-term
> `c157c80`(置换)/`e3095ec`(限定名切换)/`4346580`(R2 门复验)。
> 裁定:用户 2026-09-14 会话内明示(以 at-app 三形态工程置换 app/
> 桌面壳,未来统一 `app/` 为唯一工程入口)。

## 唯一入口契约

`app/` 是 AutoTerm **唯一工程入口**,三种装载形态同源单仓:

| 形态 | 命令 | 产物/宿主 |
|---|---|---|
| rust(独立入口) | `auto build -r rust`(cwd=app/) | `auto-term.exe`(用户日常独立入口) |
| vm(merged) | `auto run -r vm` | CLI 宿主进程内解释,backend in-process |
| vue(split) | `auto build/run -r vue` | front 17400 / back 17401 |

约束:

1. 新工作一律落 `app/`;双前端并存不再合法。`at-app/` 已退役删除,
   历史经 `git log --follow app/src/front/app.at` 可溯
   (`0770f3f` 013 T7 → `c157c80` 017 T-01 git mv)。
2. 三形态键同源 `app/pac.at`(api:rust / exe_name / rust_sidecar /
   window / theme);旧壳输入框+Send 形态已删除,交互=整窗 terminal
   点击直键入(014 形态)。

## 桌面装载形态

auto-os 桌面 launcher 指向 `../auto-term/app`(apps.manifest 行:
kind=repo、ports 17400/17401 占位、无 daemon、status=active),装载 =
**进程内动态编译 front + 本地 src/back merged 委托体 + auto.term
shims 进程内引擎**;`#[api]` 调用必须走**限定名形态**
(`use back.api` 模块导入 + `api.X()`)——裸名导入在 merged/桌面动态
编译路径落入 PLAN-053 no-op 桩(端到端死),限定名直落本地字节码为
唯一进程内可达形态(rust/vue 发射器限定名支持由 auto-lang PLAN-627
交付,master `3b2f7cf56`)。

Windows 引擎 FFI 由 `app/term.rs` 经 libloading 加载
`autoterm_core.dll`(解析序 env `AUTOTERM_ENGINE_DLL` → exe 同目录 →
exe 祖先 `target/{debug,release}`),色彩契约见
[engine-ffi-color-encoding.md](engine-ffi-color-encoding.md)。

## Linux ARM64 开发入口（TERM-029 SD-01）

Spark 上 AV 在 `app/` 执行 `auto run -r av --av-window independent` 或 `rq`。使用合并后端与绝对路径 `AUTOTERM_ENGINE_DLL` 选择本次构建的 `libautoterm_core.so`。RQ 要求同代宿主与匹配端点。此入口没有额外的后端 daemon。

A2R 以 `rust-ui` 发射 `spark-arm64-dev`。Linux 侧车默认由程序 `bin/` 的同级 `lib/` 加载只读 `libautoterm_core.so`，显式覆盖仅接受绝对路径。相对覆盖、缺库和缺少必需符号均应报错，禁止回退到工作目录。包验清除覆盖并核实际映射，除核源、ELF 和外部 release 外，须单独核对同源核心库摘要。Spark 开发包未签名，安装与恢复另验。

默认程序为 `/bin/bash`。仅当程序、参数及目录均为空时，Linux 引擎才读默认 profile 补齐 AV 的空 SpawnSpec。侧车在进程内缓存配置。显式程序或目录无效时启动失败，诊断写至 stderr，窗口提示恢复原路径后点 `+` 重试。不得在每次 tick 反复启动。加载失败可能已缓存，修复引擎库或改配置后重启程序。

### 双消费者共用 Linux PTY 契约（TERM-030 SD-01，PLAN-1445 SD-02 增补）

AutoTerm 与 Config 共用同一原生动态库 `libautoterm_core.so`（22 个 `autoterm_engine_*` C ABI 导出；不存在独立的 `libautoterm_engine.so` 构建目标）：

- **消费路径**：AutoTerm A2R 经 `app/src/back/db.at` → `app/term.rs` 侧车（`crate::term::*`）；Config A2R/AV 经 `auto-os-config/auto/src/front/autoterm_store.at` → `api.at`（`termSpawn`..`termIsExited`）→ `auto-ui-runtime/src/native_term.rs` → `TerminalUiProvider` → `auto-lang/crates/auto-terminal-core::EngineService`（与 AutoTerm AV 共用该引擎服务）。
- **目录解析优先级（PLAN-1445 SD-02）**：默认 shell 与显式程序在 AV 独立、A2R 独立与 A2R RQ 三窗均统一遵守 `--cwd` > `AUTOTERM_CWD` > profile `starting_directory`（`auto-terminal-core::provider` 与 `auto-ui-runtime::terminal_provider` 已补齐 AV `config_spawn_cwd`）。
- **随包侧车绑定与加载前拒绝（PLAN-1445 SD-02）**：Spark ARM64 制包态将 `lib/libautoterm_core.so` 的相对路径、目标架构/ABI 与 SHA-256 同时写入 `package-manifest.json`/`ReleaseIdentity` 及编译期 `.rodata` `AUTO_LINUX_NATIVE_LIBS`。产品直接启动与入口启动均在首次 `dlopen` 与产生 PTY 前执行 fail-closed 核验：同架构旧库替换、缺失、`AUTOTERM_ENGINE_DLL` 环境变量覆盖或连带伪造 `(package-manifest.json, .so)` 组合均返回 `rc=1`（零 `/proc/<pid>/maps` 映射、零 PTY 子进程）；仅在存在同级 `package-manifest.json` 的制包态强制绑定，不影响无侧车包、Config 与开发态绝对路径 `AUTOTERM_ENGINE_DLL`。恢复同版库后正常启动。
- **加载与失败边界**：两加载器均拒绝相对或空 `AUTOTERM_ENGINE_DLL`（无回退）、禁止搜索当前工作目录（CWD），并在首次装载时校验必需符号，缺库、错架构、非 ELF 或缺符号均返回失败哨兵（`spawn` 返回 `0`、诊断写 stderr、不 panic）。细微不对称：AutoTerm 侧车仅搜 `<exe>/../lib/libautoterm_core.so` 并核 16 个必需符号；`auto-lang` `EngineService` 依次搜 `<exe>/../lib/libautoterm_core.so` 与 `<exe>/libautoterm_core.so` 并核 15 个必需符号。
- **句柄生命周期与清理**：`app/term.rs::engine_free` 先从 `HANDLES`/`SNAPSHOTS` 移除句柄再调用 FFI `free`；`EngineService` 通过租约/退休闸门保证重复 `free` 返回 `false` 且无效/释放后句柄失败关闭。Linux `PtySession` 记录 `master_fd`/`session_id`/`last_fg_pgrp`，仅在 `getsid(pgid) == session_id` 时向自有进程组发信号（`kill()` 发 `SIGHUP`、`Drop` 在回收前执行有界 500ms `SIGKILL` 清扫，覆盖忽略 `SIGHUP` 的前台作业），关闭后释放从端与 FD。
- **可观察行为**：字符网格 `(cols, rows)` 随 `resize` 实时反映于 shell `stty size`；多会话中文工作目录、输出与输入互不串窗；前台作业中断后 shell 存活（`$? == 130`）；子进程退出后经 `is_exited` 与 `[AutoTerm exit: <code>]` 状态行可见（仅暴露退出布尔值的接口由父进程另核子退出码）。

## 配置文件与 profiles(PLAN-025 SD-02)

默认 shell 与 profile 集经 `config.toml` 定义,crate
`crates/autoterm-config` 单源解析，供 CLI、后端及 Linux 核心库使用。

- **位置** 优先使用非空 `AUTOTERM_CONFIG`。Linux 缺省使用绝对的 `$XDG_CONFIG_HOME/autoos/autoterm/config.toml`，无有效 XDG 根则使用绝对 HOME 下的 `.config/autoos/autoterm/config.toml`。Windows 缺省使用 exe 同目录的 `config.toml`。
- **Schema V1**(TOML):顶层 `default_profile = "<名>"`;`[[profiles]]`
  数组,每条 `name`(必)/`commandline`(必,引号包带空格路径)/
  `starting_directory`(可选,空 = 继承宿主)。`ctrl_c_mode` V1 不进
  schema(两轨 Ctrl+C 策略不同源,PLAN-025 §10.3 DEBT)。
- **降级语义(G6)**:文件缺席/解析失败 = 空 profile 集(行为等价无
  配置现状,spawn 采用平台缺省,不崩);单条 profile 字段
  非法 = 跳过该条 + stderr 告警;重名 = 后者覆盖 + 告警;
  `default_profile` 未命中名 = 忽略(不回落首个)。
- **解析优先级**:显式参数(`--shell`) > `--profile` > 配置文件
  `default_profile` > 轨道缺省(Windows app 轨 COMSPEC 兜底;CLI 维持既有
  pwsh 兼容缺省)。`--profile` 未命中 = 报错退出 1(信息含配置搜索
  路径)。
- **spawn 投递**:profile → `(program, argv, cwd)` 三元组
  (`Config::resolve` 拆分 commandline)→ 既有 SpawnSpec
  (`engine_spawn_ex` / `PtySession::spawn_in`)生效。
- **消费面**:back registry Init 期一次装载(term.rs sidecar
  `config_*` 函数族);HTTP 契约 `/api/term/profiles`
  ("name|commandline|cwd" 记录数组)与 `/api/term/profile-names`;
  vm/desktop 臂同契约后补(PLAN-025 非目标,§10.2)。

## 验收与回归

- 桌面门三面:整窗 terminal 形态 + 几何随动(快照 cols/rows ≠ 模型
  缺省 100×30)+ 色彩契约(整屏零 RGB(128,0,0);背景 #060709)。
  证据:`docs/plans/evidence/017/desktop-terminal-live-r2.png`
  (2026-09-14 R2 门,验收通道 AUTOUI_ACCEPTANCE=1)。
- **桌面门 mux 形态(PLAN-024 SD-02 升级)**:mux 形态(Tab 条/
  分屏槽位/分隔条/底部状态栏)+ 窗口尺寸面桌面轨语义(标定源 =
  该 App 虚拟窗内容区,shim override 读序,见
  terminal-mux-model.md "窗口尺寸面桌面轨语义")+ 滚动链(输出
  跟随贴底/增长漂移重绑/在途回声吞没)+ 圆角契约(pane 槽全方角;
  窗框左右下圆角由状态栏 `rounded-b-[15px]` 承担——窗框环 16、
  客户区内缩 1 的同心解;语言层 RoundedSize::Px 任意值刻度)。
  证据:`docs/plans/evidence/024/`(TRACE 滚动轨迹/状态栏/圆角
  序列,t00-decision.md 决策链)。
- 独立入口:`auto build -r rust` Finished 零错、exe 可运行
  (2026-09-14 基线复现,post-627 master CLI)。
- 单入口断言:`at-app/` 目录不存在;`git grep at-app` 功能残留为零
  (命中仅出处注记/DEBTS #14③ 冻结 oracle 字符串/史志文档——
  注记为 §5.1/5.2 git mv 保历史+并合表的计划自身要求,非残留)。

## 教训注记(防复发)

长驻桌面进程跨引擎 DLL 重建会保留**陈旧内存映像**(Windows 文件
替换不溯及已加载模块)——016 红底曾在门证据中以 RGB(128,0,0) 复现,
根因即此。桌面门取证前必须确认宿主进程启动时间晚于引擎 DLL 构建
时间,或重启桌面进程后再取证。
