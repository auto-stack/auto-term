# PLAN-031 交付报告 · M3 C05 AutoTerm 指定目录启动与会话恢复（Spark）

- **计划**：[PLAN-031](../plans/archived/031-m3-terminal-installed-shell.md)
- **复审**：[docs/reviews/plan-031.md](../reviews/plan-031.md)（**pass**）
- **日期**：2026-12-21
- **主机**：Spark（Linux ARM64），私有 `Xvfb :20`

## 代码变更与构建身份

- `app/term.rs`：新增 `resolve_spawn_cwd_from` 并接入 `config_spawn_cwd`，确立 `--cwd <dir>` / `--cwd=<dir>` > `AUTOTERM_CWD` > profile `starting_directory` 优先级（原始路径透传，不拼接 shell）。
- `app/tests/verify_term_031.py`：新增 `V-01～V-04` 验证器（`term031-result.json` SHA-256 `d887a813770f643f743114a7cda4e6cc1c033122a21736a7d7e8ff96f3555420`）。
- 重建 `target/debug/libautoterm_core.so`：SHA-256 `09e998f6e5165a64e70774d76e13b6bcfad8407be7af272c13c3a22f4fab6068`（3.92s）。

## 验证结果

- `cargo test --locked --offline -p autoterm-core --test linux_pty --test pty_lifecycle -- --test-threads=1`：**7/7（0.50s）+ 1/1（0.02s）PASS**。
- `app/tests/linux_engine.py`：**6/6 PASS（0.307s）**。
- `app/tests/verify_term_031.py`：**V-01 / V-02 / V-03 全过**（`proof.txt` SHA-256 `2689367b…`、`stty size` `35 120`、`INT_RC=130`、`exit 37`、零孤儿、缺库拒绝）；**V-04** `av-independent` 两次均启动真实 `checked AV desktop`；`av-rq` 两次独立 `rqhost` 重开均为 `adopted: true, rc: 0, leftovers: 0`（注：首轮复用同一已退 `rqhost` 的 attempt 2 报 `os error 111`，改每轮独立宿主后干净复跑 2/2 通过）。
- `resolve_spawn_cwd_from` 单测：`cwd_precedence` **1/1 PASS（0.00s）**。
