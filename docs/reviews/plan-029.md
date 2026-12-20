# TERM-029 r1 独立复审

## 首轮部分复审

2026-12-20 · review_scope: internal · needs_fix

独立上下文 Codex shell_review 只读检查，实施会话记录。独立 /home/zpm/autostack/auto-term main，基线 a6a554bbc18b632db2fcdad2ff30608bd1303d34，契约 291b1eb §1～8，交接 b920c33，reviewed_commit 为 d758db8b58de30004230d4c8aa36d23eb2fe53d1。复审在报告首项发现后中断，未签其他项。依赖 UI-281 e421373d、语言 feeaa232c，实包 E2。同次物理交互仍待补验。

AC-02、SD-02 存在可复现的退出态错误。app/src/back/db.at 新建时只向 pane_exited 写入 false，更新了焦点 exited 却未同步并行表。mux_snapshot 对已经退出的 pane 固定报告 false。实施会话以 E2 发射原件副本附加 tests/linux_mux.rs，cargo test --locked --offline --test linux_mux --no-run 29.035s。真实双 PTY，第 2 个 shell 执行 exit 37，get_lines 使 term_exited 成立，切焦点并切到新标签。第 2 个 pane 的 JSON exited 实为 false，期望 true，0.151s。应按每个有效句柄采样，涵盖离焦和不可见状态，保留活 pane 对照。
