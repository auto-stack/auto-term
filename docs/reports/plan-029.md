# TERM-029 · Spark 上的 AutoTerm

2026-12-20 独立 main 的产品实现为 `722a6d9`。本案只覆盖 M3.5 S5b 的 C05。AutoOS 仍钉 `a6a554b`，没有安装、推送或发布。详见[计划与版本记录](../plans/archived/029-m35-spark-linux-terminal.md)和[独立复审](../reviews/plan-029.md)。

## 运行条件

从同一版本构建 AArch64 `libautoterm_core.so`。AV 传受控的绝对覆盖路径，A2R 开发包装配 `bin/` 同级的只读 `lib/`，清除覆盖并单独核库摘要。RQ 需要配套宿主。入口、配置与恢复见[应用契约](../specs/app-unified-entry.md)，退出、滚动与资源归属见[会话契约](../specs/terminal-mux-model.md)。

依赖 AutoShell SHELL-102、AutoUI UI-280/281 和 AutoLang PLAN-1410 的 Web 后端修订。受检语言代码 `feeaa232c`，对应专树 `48c40fb2b`。语言固定组在 Spark 实跑 663 项，597 通过，66 个 Windows 依赖失败点另交语言仓。本案不签语言仓合入，使用未含该修订的语言主线不能据此宣称可复建。

## 验证结果

- 真实 core 和配置 41 项，动态库与侧车各 6 项，7.034 秒。AutoShell ash 7 项通过，10.365 秒，另有 1 项 Windows 专用。双 pane 反例 1 项由红转绿，0.154 秒。合计 61 项通过。
- 物理 X11 的 AV、A2R 独立窗和 RQ 均完成受控目录、调整大小、前台中断、继续操作、退出 37 和清场。失焦时保护中止，随后在空档重放通过。物理窗口使用 E3 对应版本，E4 仅改变失败提示。
- 私有 X11 上还核对真实 Fcitx5 中文和 emoji、拖选复制、长输出、切换标签、双实例、宿主失联和重开。E4 在此重验错误程序、缺库、恢复目录后点 + 和 RQ 正控。最终包编译 132.141 秒，未签名，主题模块内联跳过和生成代码告警保留。未核跨输出选区跟随。
- 未操作用户剪贴板，系统桌面的输入法和复制仍未验证。Windows 由 UI-278 补测，Aunix x64 SSH、COSMIC、实际安装与恢复交 OS-102。未验项与 S5b 整体状态分开。
