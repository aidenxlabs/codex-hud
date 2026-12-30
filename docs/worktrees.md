# Codex HUD 工作树展示设计

在同一仓库的多个工作树之间切换时，用户可以直接看到当前会话所在的目录、对应分支和其他工作树。此功能只读取 Git 元数据，不会创建、切换或清理工作树，也不改变会话接回规则。

## 面板效果

正常高度下，工作树列表位于版本信息之后、Context 之前。下例中会话位于 `hud-demo/src`，当前分支为 `worktree-hud-demo`。

```text
[GPT-6.3-Astra ◔ medium] │ /workspace/hud-demo/src git:(worktree-hud-demo)
Codex v0.179.0 │ out: 47.8 tok/s
Worktrees: demo (main) │ ⎇ hud-demo (worktree-hud-demo)
Context    ██░░░░░░░░ 20% (210k/1.05M)
```

| `gitStatus.showWorktree` | 行为 | 每轮额外 Git 查询 |
| --- | --- | --- |
| `"line"` 或未设置 | 有多个有效工作树时单独显示一行 | 先查列表，有多条记录时再定位当前项 |
| `true` | 在分支后显示 Codex 提供的 `⎇ 目录名` | 无 |
| `false` | 隐藏工作树信息 | 无 |

`gitStatus.enabled` 关闭时跳过所有 Git 查询。原有配置中的布尔值保持原义。新会话读取最新配置，重新接回会话时沿用它启动时保存的设置。

## 如何识别当前项

1. [采集器](../src/metrics.rs)在会话工作目录中运行 `git worktree list --porcelain -z`。按 NUL 分隔字段和记录，跳过 `bare` 和 `prunable`，保留已锁定的工作树。锁定原因不会传给面板。
2. 有多条记录时，运行 `git rev-parse --path-format=absolute --show-toplevel --absolute-git-dir --git-common-dir`。当 Git 目录与公共目录相同时，第一条记录为当前主工作树。否则，以工作树完整路径和会话顶层目录的原始字节匹配当前项。同名目录可以正确区分，从子目录或符号链接进入也能定位。
3. 只在匹配完成后提取目录末级名称。分支名去掉 `refs/heads/` 前缀，分离 HEAD 显示 7 位提交号。目录名与分支名相同则省略重复文本。清理终端控制字符，每个标签最多保留 24 个字素簇，超长时末尾显示省略号。

## 传输和布局

[Git 快照](../src/wire.rs) 的 `worktrees` 数组只携带 `name`、可选的 `branch` 和 `current`。按 Git 顺序保留前 5 项，当前项在第 5 项之后时替换第 5 项。其余数量计入 `more_worktrees`。空数组和零计数省略，缺少这些字段的旧快照仍可读取。

[面板](../src/panel.rs)使用 `git` 和 `gitBranch` 配色标记当前目录和分支，其他项使用 `track` 配色。宽度不足时从右侧逐项省略非当前工作树，把省略数累加到 `+N more`。极窄时优先保留当前标记和目录名。该行不换行，面板高度不足时首屏优先显示 Context 和 Usage。

## 性能与失败处理

列表和已有的分支、文件统计共用 3 秒刷新周期和 500 毫秒任务预算。先查询状态和文件统计，再用剩余时间查询工作树。每条命令的输出上限为 1 MiB。Git 不支持所需参数、命令超时或定位输出无法解析时，省略工作树行，保留已取得的 Git 状态和文件统计。刷新过程中沿用同一会话和目录的上一份结果。

## 验证

运行 `cargo test --locked --lib --test metrics --test panel worktree`。测试覆盖真实 Git 仓库、同名目录、子目录与符号链接、分离 HEAD、失效记录、超过 5 项、超时降级、配置兼容和面板分页。运行 `cargo test --locked` 可一并验证快照字段检查和其他功能。
