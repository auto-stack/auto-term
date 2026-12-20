# TERM-029 r1 独立复审

## 首轮部分复审

2026-12-20 · review_scope: internal · needs_fix

独立上下文 Codex shell_review 只读检查，实施会话记录。独立 /home/zpm/autostack/auto-term main，基线 a6a554bbc18b632db2fcdad2ff30608bd1303d34，契约 291b1eb §1～8，交接 b920c33，reviewed_commit 为 d758db8b58de30004230d4c8aa36d23eb2fe53d1。复审在报告首项发现后中断，未签其他项。依赖 UI-281 e421373d、语言 feeaa232c，实包 E2。同次物理交互仍待补验。

AC-02、SD-02 存在可复现的退出态错误。app/src/back/db.at 新建时只向 pane_exited 写入 false，更新了焦点 exited 却未同步并行表。mux_snapshot 对已经退出的 pane 固定报告 false。实施会话以 E2 发射原件副本附加 tests/linux_mux.rs，cargo test --locked --offline --test linux_mux --no-run 29.035s。真实双 PTY，第 2 个 shell 执行 exit 37，get_lines 使 term_exited 成立，切焦点并切到新标签。第 2 个 pane 的 JSON exited 实为 false，期望 true，0.151s。应按每个有效句柄采样，涵盖离焦和不可见状态，保留活 pane 对照。

## 第二轮最终复审

2026-12-20 · review_scope: final · needs_fix

Codex shell_review 独立只读复核，由实施会话记录。基线、专树与 r1 合同同前。reviewed_commit 为 ae4bba6c8d9fae3486c81c5ad129ebf50b775548，交接 b241104，干净。未重跑窗口。UI-281 9f0a153c、语言 feeaa232c。

- AC-01 通过。E3 八条源摘要、复演八件一致，22 导出、库只读、inode 28581868 与实际映射相符。两类错件由验包拒绝，库缺改由独立摘要拒绝。AV 仅确认受控绝对覆盖。
- AC-02、SD-02 已关闭首轮。E2 反例 0.151s，E3 逐柄采样，活 pane、切焦点、隐藏均通过 0.154s。53 项 7.034s，ash 7 项 10.365s，排除 Windows 专项。中断 130、坏目录、错误程序、openpty 和恢复有证。
- AC-03 通过。读线程、fd、关 pane、活跃作业、中断后复用、双客户 HostLost 和新代成立。未混淆收养者和应用的 wait。
- AC-04、SD-01 需修。app/src/front/app.at 的裸提示在 A2R fb/open.png 为黑色贴 RGB(9,14,26)，AV 对照为 RGB(247,249,251)。E3 仍为 View::text，实施会话 efbad 再现。侧车与 AV 均缓存失败，缺库恢复不能只提示点 +。应明确颜色与恢复方式。正常路径核 live2、3、6、5 及 live4 失焦中止，真机输入法、剪贴板未测。AC-05 四列符合，DEBTS #8 需更新。
- AC-06 未签，AC-07 待归档。重发并核新摘要，检查正控、缺库和错误 shell 的可读性与重试次数。无需重跑未受影响的引擎。git diff --check 通过，生成器告警和主题转译既有边界保留。
