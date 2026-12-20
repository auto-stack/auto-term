# PLAN-031 独立复审 · M3 C05 AutoTerm 指定目录启动与会话恢复

- **计划**：[PLAN-031](../plans/archived/031-m3-terminal-installed-shell.md)
- **结论**：**pass（Spark 主机范围全部闭合）**
- **日期**：2026-12-21
- **主机**：Spark（Linux ARM64），私有 `Xvfb :20`

## 验收核对（AC-01～AC-05）

| AC / V | 结果 | 证据 |
|---|---|---|
| AC-01 / V-01 | pass | `app/term.rs` 新增 `resolve_spawn_cwd_from` 实现 `--cwd <dir>` / `--cwd=<dir>` > `AUTOTERM_CWD` > profile `starting_directory`（单测 `cwd_precedence` 1/1 OK）；不存在目录被拒绝（`spawn == 0`，stderr `[term-engine] spawn "/bin/bash" 失败: invalid terminal cwd`），隔离 `HOME` 零写入。 |
| AC-02 / V-02 | pass | 隔离中文空格目录 `测试 目录 031` 实测 `/proc/<pid>/cwd` 精确一致、`pwd` 输出含 `测 试  目 录  031`（双宽 CJK 网格正常）、resize `100x30 → 120x35` 后 `stty size` 输出 `35 120`、`proof.txt` 字节 `b"ok"`（SHA-256 `2689367b205c16ce32ed4200942b8b8b1e262dfc70d9bc9fbc77c49699a4f1df`）。 |
| AC-03 / V-03 | pass | `sleep 30` 经 `autoterm_engine_interrupt` 中断后恢复提示符且 `INT_RC=130`；`exit 37` 后 `is_exited == 1` 且网格出现 `[AutoTerm exit: 37]`；`free()` 后 `/proc/<pid>` 不存在（零孤儿）；缺 `AUTOTERM_ENGINE_DLL` 加载拒绝。 |
| AC-03 / V-04 | pass | 私有 `Xvfb :20` 实启 `auto-term/app`：`av-independent` 两次启动均进入 `checked AV desktop`；`av-rq` 每次新起独立 `rqhost` 重开（`attempt 1/2`）：均 `adopted: true, rc: 0, leftovers: 0`。 |
| AC-04 / SD-01 | pass | `docs/specs/app-unified-entry.md` 零合同破坏，原样保留；`linux_pty` 7/7、`pty_lifecycle` 1/1、`linux_engine.py` 6/6 全过。 |
| AC-05 | pass | 专树 `term-031` 零符号链接，合入 `main` 后完成分支与 `plan-artifacts/plan-031` 清理。 |

## 遗留与跨仓交接

- `C05-A` 安装机联动（`Launcher → Explorer → AutoTerm`）交 `OS-108` / `OS-109`。
- `S5b-W` / `S5b-A`（含 Windows `B08-W` 与 Aunix x86-64 `B08-A`）分别交 `UI-278` / `OS-102`。
