# ge

> git emoji

A Git Emoji TUI for composing and running `git commit -m` messages.

[简体中文](README.zh-CN.md)

## Overview

![](./docs/1.png)
![](./docs/2.png)

## Installation

### From source

```bash
cargo install --path .
```

Or build a release binary:

```bash
cargo build --release --locked
# binary at ./target/release/ge
```

### Prebuilt binaries

Download the portable archive for your platform from GitHub Releases (Linux `x86_64`/`aarch64`, macOS `aarch64`/`x86_64`, Windows `x86_64`/`aarch64`), extract the `ge` (or `ge.exe`) binary, and place it in your `PATH`.

## Usage

Stage your changes first, then run `ge` inside a Git repository:

```bash
git add .
ge                # default prefix format: gitmoji code (`:sparkles:`)
ge --icon         # use emoji icon prefix (`✨`)
ge --format icon  # same as --icon (`code` or `icon`)
ge --help         # show help and options
```

## Workflow

1. Select or search for a gitmoji (supports multi-keyword search in English and Chinese).
2. Press `Tab` at any time to switch between gitmoji code (`:sparkles:`) and emoji icon (`✨`).
3. Enter a commit message.
4. Review the final commit message.
5. Run `git commit -m "<gitmoji> <message>"`.

## Shortcuts

- `↑` / `↓` or `k` / `j`: move selection
- `PgUp` / `PgDn`, `Home` / `End`: jump through the list
- `/`: enter search mode
- `Tab`: toggle commit prefix format (`:code:` / `✨`)
- `Enter`: select current emoji / confirm message / commit
- `Esc`: go back to re-select / clear search filter (does not quit)
- `q`: quit from browse mode
- `Ctrl-C`: quit immediately

## TODO

- [x] Add a guard before commit to check whether staged changes exist.
- [x] Add an option to choose commit prefix format: emoji icon (`✨`) or gitmoji code (`:sparkles:`).
- [x] Improve commit failure messages for common Git states, such as missing user config or nothing staged.
- [x] Add install and usage instructions.
- [x] Add tests for filtering, message confirmation, and commit message composition.

## Reference

- https://github.com/jeff-tian/gitmoji/
- https://github.com/carloscuesta/gitmoji
