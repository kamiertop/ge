# ge

> git emoji

一个用于编写并执行 `git commit -m` 消息的 Git Emoji TUI 工具。

[English](README.md)

## 概览

![](./docs/1.png)
![](./docs/2.png)

## 安装

### 从源码安装

```bash
cargo install --path .
```

或编译发布版二进制文件：

```bash
cargo build --release --locked
# 产物位于 ./target/release/ge
```

### 预编译二进制

从 GitHub Releases 下载对应平台的便携压缩包（支持 Linux `x86_64`/`aarch64`、macOS `aarch64`/`x86_64`、Windows `x86_64`/`aarch64`），解压后即可直接得到 `ge`（或 `ge.exe`）二进制文件，放入 `PATH` 目录即可使用。

## 使用方法

先暂存需要提交的更改，然后在 Git 仓库目录下运行 `ge`：

```bash
git add .
ge                # 默认使用 gitmoji code 前缀（`:sparkles:`）
ge --icon         # 使用真实 emoji 图标前缀（`✨`）
ge --format icon  # 同 --icon（支持 `code` 或 `icon`）
ge --help         # 查看帮助与参数说明
```

## 工作流程

1. 选择或搜索一个 gitmoji（支持中英文多关键词检索与相关性排序）。
2. 随时按 `Tab` 切换前缀格式：gitmoji code（`:sparkles:`）或真实 emoji（`✨`）。
3. 输入 commit message。
4. 确认最终提交消息。
5. 执行 `git commit -m "<gitmoji> <message>"`。

## 快捷键

- `↑` / `↓` 或 `k` / `j`：移动选择项
- `PgUp` / `PgDn`、`Home` / `End`：快速翻页与跳转
- `/`：进入搜索模式
- `Tab`：切换提交前缀格式（`:code:` / `✨`）
- `Enter`：选择当前 emoji / 确认消息 / 提交
- `Esc`：返回上一步重新选择 / 清空搜索条件（不会误退出）
- `q`：在浏览模式退出
- `Ctrl-C`：立即退出

## TODO

- [x] 提交前检查是否存在已暂存的变更。
- [x] 增加提交前缀格式选项：真实 emoji（`✨`）或 gitmoji code（`:sparkles:`）。
- [x] 优化常见 Git 状态下的提交失败提示，例如未配置用户信息或没有暂存内容。
- [x] 增加安装和使用说明。
- [x] 增加过滤、消息确认、提交消息拼接的测试。

## 参考

- https://github.com/jeff-tian/gitmoji/
- https://github.com/carloscuesta/gitmoji
