# xagit — Magit-style git TUI in Rust

xagit 是用 Rust 实现的终端 Git 界面，参考 [Magit](https://github.com/magit/magit) 的操作流程、快捷键和 transient 菜单。它结合 Git 命令行操作与 libgit2 只读后端，无需 Emacs 即可查看仓库状态并执行常用 Git 操作。

项目仓库：[sigmaxue/xagit](https://github.com/sigmaxue/xagit)。本项目不是 Magit 的完整替代，兼容范围与限制见下文。

## 目录
- [界面](#界面)
- [特性](#特性)
- [要求](#要求)
- [安装与构建](#安装与构建)
- [快速开始](#快速开始)
- [界面与终端](#界面与终端)
- [常用快捷键与多键解释](#常用快捷键与多键解释)
  - [本界面搜索（C-s）](#本界面搜索c-s)
- [测试与开发](#测试与开发)
  - [libgit2 只读查询层](#libgit2-只读查询层)
  - [git 诊断消息的语言](#git-诊断消息的语言)
- [Magit 兼容范围与已知限制](#magit-兼容范围与已知限制)
- [贡献](#贡献)
- [致谢](#致谢)
- [许可证](#许可证)

## 界面
<img width="1723" height="892" alt="image" src="https://github.com/user-attachments/assets/943a2818-0761-4e50-9b8a-7d57461ff78d" />

<img width="1721" height="888" alt="image" src="https://github.com/user-attachments/assets/16066043-1b13-4331-b503-f80d9b64d2f4" />

## 特性

- 状态视图支持 section（章节）、文件、hunk（差异块）及 region（选中区域）操作，包括暂存、取消暂存、丢弃、应用与反向应用。可用操作取决于当前视图及变更类型。
- 提供分支、提交、远端、fetch/pull/push、merge/rebase、tag、stash、reset、cherry-pick 与 revert 菜单；进行中操作按仓库状态提供 continue/skip/abort 等入口。
- 支持 diff、log、refs、blame、补全、历史选择及 transient 参数；支持多键序列与 Ctrl/Meta 按键。
- 包含 bisect、worktree、submodule、subtree、notes、patch/am 与分支配置功能，以及进程日志视图。
- 支持 `C-s` / `C-r` 在当前 buffer 内搜索并高亮所有匹配，输入查询后再按 `C-s` / `C-r` 即可直接搜索（不必按回车）并循环跳转，覆盖 status、refs、log 等 Magit 缓冲区。
  

  


## 要求

- Rust 工具链与 Cargo：项目使用 Rust 2021 edition，未声明最低 Rust 版本（MSRV）。建议使用当前稳定版。
- Git 命令行程序需位于 `PATH`；提交前需配置 Git 用户身份，远端操作需自行配置认证。
- 支持 Linux 与 macOS 的交互式终端（终端能力与配色见[界面与终端](#界面与终端)）；Windows 未验证。
- `git2` 依赖涉及本地 C 代码构建，需要可用的 C 编译工具链；当前配置关闭默认特性，不要求系统安装 libgit2/OpenSSL。
- `c` 菜单的提交消息在 **内建的 COMMIT_EDITMSG 缓冲区**里编辑（`c c` 创建、`c a` amend、`c w` reword 等）：普通字符直接输入，`RET` 换行，`DEL` 退格，`C-a`/`C-e` 行首/行尾、`C-b`/`C-f`/方向键移动字符，`C-n`/`C-p`/上下方向键在行间移动，`M-p`/`M-n`（`M-up`/`M-down`）按非注释块移动（跳过 git 的注释说明行，`C-u` 前缀可跨多个块），`C-d` 删除、`C-k` 删除整行（不看光标列）、`M-k` 删除整个非注释块（同样不看列）；`C-/`/`C-_` 撤销（连续输入算一步，可恢复删行/删块/换行等编辑及光标位置，最多保留 200 步）；mode line 以 `行:列/总行数` 显示输入位置，光标所在字符高亮、point 所在的非注释块整块加深；`C-c C-c` 提交，`C-c C-k` 取消，`?` 帮助。amend/reword 会预填 HEAD 消息，创建提交预填 MERGE_MSG/模板；以注释字符开头的说明行由 git 在提交时去除。`-C`/`-c`/`--fixup`/`--no-edit` 等不需要消息的参数直接提交，不打开缓冲区。rebase todo 也在内建缓冲区编辑。`git notes` 编辑、分支描述、`--cover-letter` 补丁封面也在**内建的文本缓冲区**里编辑（预填原内容，`C-c C-c` 写回、`C-c C-k` 取消，按键同 COMMIT_EDITMSG）。git 在序列执行中回调的消息编辑器也由**内建文本缓冲区**接管：rebase 的 reword/squash/edit 消息、`r w`、fixup `--edit`、cherry-pick/revert `--edit` 等（git 命令在后台运行、其编辑器脚本把 `COMMIT_EDITMSG` 交给 xagit，`C-c C-c` 写回并让序列继续、`C-c C-k` 取消该步，可连续处理多个消息）；这些消息缓冲区打开时光标优先落在非注释的正文块末尾（不再停在 git 的注释说明区），`M-p`/`M-n` 在非注释块之间移动、注释行变暗，位置显示与 COMMIT_EDITMSG 相同；gitk / git gui / `git mergetool` 等图形程序、`E s` 的 `git add -p`、`!` 运行的自定义命令仍按各自方式使用终端或外部程序。各 sequencer 的 `--continue`（`r r` / `A A` / `V V`）沿用 git 默认（全局 `-c core.editor=true`，静默）不弹编辑器。
- `r m`、`r k` 及部分 cherry 搬移操作使用 Perl 脚本改写 todo，需要 `perl`。

## 安装与构建

## 构建

从源码构建：

```bash
git clone https://github.com/sigmaxue/xagit.git
cd xagit
cargo build --release
```

构建产物为 `target/release/xagit`（Windows 通常为 `xagit.exe`）。如需安装到 Cargo 的可执行文件目录：

```bash
cargo install --path .
```

确保 Cargo 的可执行文件目录在 `PATH` 中后，可直接运行 `xagit`。

## 编辑器插件（浮动窗口）：Vim / Neovim / Emacs

仓库自带编辑器插件 `vim/`，在 **Vim 8.2+/9.x**（`+terminal +popupwin`）和 **Neovim 0.5+** 里都能用 `:Xagit` 或 `<leader>g` 于**浮动窗口**中打开 xagit，退出（`C-x C-c`）后自动关闭并回到编辑器。同一份 Vimscript 自动选择后端：Vim 用 `popup` + 隐藏终端，Neovim 用 `nvim_open_win()` 浮动窗口 + `termopen()`，命令与配置项一致。

```vim
" Vim (vim-plug)
Plug 'sigmaxue/xagit', { 'rtp': 'vim' }
" 或加入 runtimepath（Vim / Vim8 / Nvim packages 均可）
set runtimepath+=/path/to/xagit/vim
```

```lua
-- Neovim (lazy.nvim)：插件位于仓库的 vim/ 子目录
return { 'sigmaxue/xagit', init = function()
  vim.opt.rtp:append(vim.fn.stdpath('data') .. '/lazy/xagit/vim')
  vim.cmd('runtime! plugin/xagit.vim')
end }
```

xagit 不在 `PATH` 时设置 `g:xagit_cmd`；仓库目录默认取当前文件所在目录（xagit 会自行向上找到 git 根）。配置项、`<Plug>Xagit` 映射与排错见 [vim/README.md](vim/README.md) 及 `:help xagit`。

**Emacs**：`emacs/xagit.el`（零外部依赖，只需自带 `term.el`）用 `M-x xagit` 在浮动/独占窗口打开 xagit——GUI 下装了 `posframe` 用浮动 child frame，终端 Emacs（`-nw`）用近全屏独占窗口，退出（`C-x C-c`）后自动恢复窗口布局。term 的 escape 键从 `C-c` 挪到 `C-^`，从而把 xagit 的 `C-c C-c`/`C-c C-k`/`C-x C-c`/`C-g` 原样透传。

```elisp
(add-to-list 'load-path "/path/to/xagit/emacs")
(require 'xagit)
(global-set-key (kbd "C-c x g") #'xagit)
(setq xagit-executable "/path/to/xagit/target/release/xagit") ; 不在 PATH 时
```

配置项（`xagit-directory`/`xagit-width`/`xagit-height`/`xagit-posframe` 等）与排错见 [emacs/README.md](emacs/README.md)。

带候选项的 minibuffer 补全（分支、tag、远端、文件路径、commit 等）沿用 `TAB` 补全、`?` 列出候选的多列 *Completions* 网格（`N possible completions`）；只有 **Submodule (`o`)** 读取模块时用**单列列表**常驻显示在提示上方，`C-n`/`C-p`（或上下方向键）移动高亮、`RET` 选中，见下文。单列面板按统一的左侧栏对齐：当前项前是琥珀色 `▌`（ASCII 终端为 `>`）并以强调色加粗，候选中与输入匹配的部分用较淡的强调色标出；标题行右端显示 `当前/总数` 与键位提示。候选多于屏幕行数时窗口随高亮滚动，保证当前项始终可见；过长的候选以 `…` 收尾，无颜色终端改用粗体/下划线区分。

## 快速开始

在源码目录构建后：

```bash
./target/release/xagit                 # 查看当前目录（无仓库时显示提示）
./target/release/xagit /path/to/repo   # 查看指定目录
./target/release/xagit --help          # 查看命令行用法与常用按键
./target/release/xagit --version       # 查看版本（v2.0.0）
```

安装后可直接运行 `xagit`（当前目录）或 `xagit /path/to/repo`（指定目录）。**启动不要求目录是 Git 仓库**：找不到仓库时 TUI 照常启动，显示一个说明视图（`q` 关闭），按 `I` 初始化仓库或 `C` 克隆仓库后会自动打开新仓库（`I` 的默认目录、以及 `I`/`C` 输入的相对路径都以启动时指定的目录为基准，例如 `xagit ../test1` 后按 `I` 回车会在 `../test1` 初始化，而不是在进程当前目录），按 `g` 可随时刷新状态页；未找到仓库时不预构建状态页，因而不产生无用的 git 子进程。`I`/`C` 失败时会捕获 git 的 stdout/stderr，把完整诊断和针对性提示显示在运行详情视图（`n/p` 滚动、`q` 关闭），而不只是退出码；若失败是因为需要输入凭据 / 口令 / 确认 host key，则交还终端重跑一次以便交互。CLI 只读取第一个位置参数作为路径，省略时使用当前目录；`--help` 与 `--version` 可放在任意参数位置，它们在启动界面前把结果打印到标准输出并以退出码 0 结束，两者同时给出时以 `--help` 优先。`--version` 输出 `v2.0.0`，版本号取自 `Cargo.toml` 的 `CARGO_PKG_VERSION`（包版本同为 `2.0.0`），不是单独硬编码。

1. 按 `h` 或 `?` 查看按 Magit 分类的总菜单（菜单内再按 `h` 打开分类按键表），按 `n`/`p` 在章节间移动，方向键在行间移动。
2. 按 `TAB` 展开变更；在文件或 hunk 上按 `s` 暂存，按 `u` 取消暂存。
3. 依次按 `c c` 创建提交并在提示行输入消息；按 `g` 刷新。
4. 按 `q` 返回上一视图，状态页中按 `q` 不会退出；按 `C-x C-c` 退出程序。

注意：`k` 是丢弃变更，不是向上移动。涉及多个文件/条目的确认（如 `k` 选中多个文件、删除多个 stash/tag、purge wip refs）只在 minibuffer 显示一行带数量的问句（例如 `Discard unstaged changes in 3 files? (y or n)`），不逐个列出文件/条目。hard reset、强制推送、删除与历史改写等操作可能丢失数据，请检查目标、提示和参数，必要时先备份。

## 界面与终端

界面自上而下分为：标题栏（`xagit` 标记、当前视图，右侧为仓库名与 HEAD）、正文、transient 弹窗（以分隔线与正文隔开）、状态栏（视图模式、消息、光标位置）和按键提示栏（按宽度显示能放下的提示）。按键触发 git 命令时，状态栏左侧（消息之前）以暗色简述回显该命令（如 $ git add -- new.txt，形如 Emacs 的 echo area），不抢消息的视觉、也不会被长消息挤到行尾被截断：覆盖写入进程日志的改动类操作——同步命令、后台 fetch/pull/push（完成时回显）、直接启动 git 的 autosquash / temp-index reset、以及 ! 运行的 shell 命令、mergetool 等；打开数据视图时也回显其只读查询命令（l l 显示 git log ...、diff 显示 git diff ...、show 提交显示 git show ...、reflog/refs/stash 等），但状态页刷新的内部查询与纯移动不回显；消息文本与凭据被隐藏，回显按仓库隔离且过长时自动截断；完整命令与 stderr 仍在进程日志视图。

- 正文沿用 Magit 的语义配色：区块标题、hash、当前/本地/远程分支、标签、文件状态（modified/new file/deleted…）、hunk 头和增删行各有颜色；日志图按列着色。
- 光标所在行有背景和左侧光标条，光标所在 section 整体浅色高亮（magit-section-highlight），region 另有选区底色。
- 子 section 按层级缩进；`Head:`/`Merge:`/`Author:` 等头部信息保持表格对齐；远端分支被删除（或 `fetch --prune` 清掉跟踪分支）后，`Merge:`/`Rebase:` 头部与 refs 缓冲区的本地分支行会标出 `(gone)`，说明 upstream 配置仍在但远程关联已失效；若分支配置的 remote 根本不存在（没有 `remote.<name>` 段，git 此时不认为有 upstream），refs 缓冲区仍按配置显示 `<remote>/<分支> (gone)`；refs 缓冲区里失效的 upstream 一律整段（`<remote>/<分支> (gone)`）以红色标出。
- 中文、日文、韩文与 emoji 按两列宽计算：截断、右侧边栏（作者/时间）和弹窗多列都按显示宽度对齐；tab 按 8 列展开，控制字符显示为 `^M` 这类记法。
- 不覆盖终端自身的背景色和前景色，只给高亮、差异行和两条栏着色。每帧整行重绘并使用同步更新，避免闪烁；窗口大小变化后自动重新布局；程序异常退出时也会恢复终端。
- 操作不阻塞界面：每条命令后的缓冲区刷新在后台线程进行，按键立即生效，刷新完成后光标留在原 section；刷新期间仍可用 `n`/`p`/`C-n`/`C-p`/`M-n`/`M-p` 移动，其他命令会先等刷新完成，保证作用于最新内容。fetch/pull/push 等远程操作作为后台进程运行（不接管终端、不弹提示），状态栏显示转动的指示和正在运行的命令，完成后显示结果并刷新。若远程操作需要输入密码、口令或确认主机密钥，会交还终端后重新运行一次以便输入。有远程操作未结束时退出，会询问是否终止它们。

终端能力按环境变量自动检测，Linux 与 macOS 规则相同：

| 能力 | 检测 | 说明 |
| --- | --- | --- |
| 24 位真彩色 | `COLORTERM=truecolor`/`24bit`，或 iTerm2、WezTerm、kitty、Ghostty、Alacritty、foot、VS Code、VTE 系终端（GNOME Terminal 等） | 完整配色 |
| 256 色 | `TERM=*-256color`、`xterm*`、`screen*`/`tmux*`，以及 macOS 自带 Terminal.app | 颜色就近映射到 256 色 |
| 16 色 | Linux 控制台（`TERM=linux`）等 | 不使用背景底色，栏与选区改用反显 |
| 无色 | `NO_COLOR`（任意非空值）或 `TERM=dumb` | 只用粗体、反显、下划线区分 |

可用环境变量覆盖检测结果：

- `XAGIT_COLOR=truecolor|256|16|never`：指定色深（优先于 `NO_COLOR`）。
- `XAGIT_THEME=dark|light`：选择深色或浅色配色。未设置时依次参考 `COLORFGBG`；在 macOS Terminal.app 中跟随系统外观（其默认描述文件随系统深浅色切换）；否则使用深色。
- `XAGIT_ASCII=1`：使用 ASCII 字形（`>`、`v`、`|`、`-`）代替 `▸ ▾ ▌ ─`。Linux 控制台和 Linux 上非 UTF-8 的 locale（如 `LANG=C`）会自动使用 ASCII。

macOS 提示：Meta 键（如 `M-w`、`M-x`）需要终端把 Option 作为 Meta 发送。Terminal.app：设置 → 描述文件 → 键盘 → 勾选「将 Option 键用作 Meta 键」；iTerm2：Profiles → Keys → Left/Right Option key 设为 `Esc+`。在 tmux 中使用真彩色时，需要让 tmux 透传（如 `set -as terminal-features ",*:RGB"`），或设置 `XAGIT_COLOR=256`。

## 常用快捷键与多键解释

### 全局按键（magit-mode-map）

| 键 | 命令 | 说明 |
|----|------|------|
| `h` / `?` | magit-dispatch | 弹出按 Magit 分类的总菜单（Transient / Applying / Essential）；菜单内 `h` 打开分类按键表 |
| `g` | magit-refresh | 刷新状态缓冲区 |
| `q` / `Esc` | bury-buffer | 退出文本视图 / 返回上一视图；状态页不会退出（`C-u C-u q` 关闭其他所有视图，回到状态页） |
| `C-x C-c` | save-buffers-kill-terminal | 退出程序 |
| `C-s` / `C-r` | isearch-forward / -backward | 在当前 buffer 内搜索（详见 [本界面搜索](#本界面搜索c-s)） |
| `C-g` | keyboard-quit | 取消选区、清除搜索高亮 |
| `TAB` | toggle-section | 折叠/展开 section |
| `RET` | visit-thing | 查看光标处内容（diff / stash / 文件） |
| `n` / `p`；`C-n` / `C-p` / 方向键 | 移动 | 前者按 section 移动，后者按行移动（Magit 没有 vi 式移动：`k` 是 discard，`j` 是跳转） |
| `j` | status-jump | status 中打开 Jump to 菜单：`z` Stashes、`n` Untracked files、`u` Unstaged changes、`s` Staged changes、`fu` / `fp` Unpulled from upstream / push-remote、`pu`（无上游或 HEAD 已在上游中时显示 Recent commits，否则 Unmerged into upstream）/ `pp` Unpushed to upstream / push-remote（section 不存在时显示为括号内的不可用项，按下只提示 `Inapt command`；带 `C-u` 时同时展开该 section 并置于窗口顶部）、`j` Imenu（先选顶层 section，再选其中一项）。diff / revision buffer 中跳转到 diffstat 或 diff。dispatch 中的 `j` 在 status 里是 Jump to section，在其他 buffer 里是 Display status |
| `^` | section-up | 跳到所在 section 的标题行 |
| `s` / `u` | stage / unstage | 暂存 / 取消暂存光标处 section、文件、hunk 或选中 region |
| `S` / `U` | stage-modified / unstage-all | 全部暂存 / 全部取消暂存 |
| `k` | discard | 丢弃光标处变更（带确认） |
| `a` / `v` | apply / reverse | 把光标处变更（或 stash）应用到工作区 / 在工作区反向应用 |
| `K` | file-untrack | `git rm --cached` |
| `x` | reset-quickly | `git reset --mixed`（前缀参数为 --hard） |
| `:` / `Q` | git-command | 读取完整命令行（初始输入 `git `），在启动目录执行 |
| `!` | run 菜单 | `!`/`p` 在仓库根目录/启动目录运行 git 命令，`s`/`S` 运行任意 shell 命令，`k`/`a`/`b` 启动 gitk（默认/--all/--branches），`g` 启动 git gui，`m` 用 mergetool 解决冲突 |
| `$` | process-buffer | 显示最近执行的 git 命令（含退出码与 stderr，失败行以 `!` 开头；查询类命令不记录） |
| `B` / `Z` / `%` / `o` / `O` / `T` | bisect / worktree / worktree / submodule / subtree / notes | 对应菜单 |
| `e` / `E` | ediff dwim / ediff 菜单 | 有冲突时 `e` 打开内建冲突解决视图（见下，视图内 `*` 可切换按行选择）；否则显示文本 diff 视图。`E s` 用 `git add -p` 选择性暂存，`E m`/`E M` 用 `git mergetool` 解决冲突，`E t` 用 `git mergetool --gui`；`! m` 与 `E t` 相同 |
| `D` / `L` | diff-refresh / log-refresh | 修改当前 diff / log 视图的参数，`g` 按新参数重新显示 |
| `V` | revert 菜单 | `V` 生成 revert 提交、`v` 只在工作区反向应用 |
| `H` / `J` / `Y` | section info / display buffer / cherries | 当前行信息、状态缓冲区文本、cherry 视图 |
| `w` / `W` | am / patch 菜单 | `git am` 菜单；patch 菜单（创建 patch、应用 patch、保存 patch、request-pull） |
| `b C` / `l r` | branch configure / reflog | 分支配置菜单与 reflog 视图 |

### 本界面搜索（C-s）

`C-s` 在**当前显示的 buffer** 内搜索，覆盖 status、refs、log、diff、revision、blame、cherry 等 Magit 缓冲区（含右侧 author/age margin）：

- 第一次按 `C-s`（或 `C-r`）读取查询（默认值为上一次的查询），按大小写不敏感的子串匹配。输入查询时**不必按回车**：再按一次 `C-s` 就用当前已输入的内容开始向前搜索，`C-r` 则改为向后；`RET` 同样可以提交，`C-g` 取消。提交后所有匹配以醒目底色高亮，光标跳到当前位置之后（`C-r` 为之前）的第一个匹配，到底/到头时循环；底部按键提示切换为 `C-s next` / `C-r prev` / `C-g clear`。
- 再按 `C-s` 跳下一个匹配，`C-r` 跳上一个，到末尾循环；`C-g` 清除高亮，`C-u C-s` 重新输入查询。切换 buffer 时自动清除搜索状态；后台刷新后高亮按新内容重新计算，不会残留旧行号。
- 只搜索当前 buffer 里存在的**可见行**：折叠的 section、被 refs 过滤规则排除的 ref、超过文件列表上限或 log `-n` 限制而未列出的内容都不会命中，需要先展开或增加数量。纯文本视图（`$` 进程日志、`E` 文本 diff、`git show` 输出等）不是 Magit 缓冲区，按 `C-s` 会提示不支持。
- 某些终端把 `C-s` 用作 XOFF 流控键，导致按键发不到程序；可执行 `stty -ixon` 关闭（或在终端设置里禁用 flow control）。

### 总菜单与主要子菜单

总菜单照 Magit 的 `magit-dispatch` 分成 `Transient commands`（各子菜单）、`Applying changes`（暂存/丢弃等）、`Essential commands`（刷新/退出等）三段，三个段标题横排在同一行、以分组高亮色标出各自下方的列，所有命令排在标题行下面（弹窗只比不分组时高一行）；菜单内 `h` 打开的 "Key bindings" 页也按同样类别（另加 `Navigation and sections`）列出按键。其它 transient 菜单保持原来的列布局。

| 键 | 菜单 | 键 | 菜单 |
|----|------|----|------|
| `b` | Branch | `c` | Commit |
| `f` | Fetch | `F` | Pull |
| `P` | Push | `m` | Merge |
| `M` | Remote | `r` | Rebase |
| `t` | Tag | `z` | Stash |
| `X` | Reset | `i` | Ignore |
| `l` / `L` | Log / Log 参数 | `d` / `D` | Diff / Diff 参数 |
| `A` | Cherry-pick | `V` | Revert |
| `w` / `W` | Apply patches / Patch | `y` | Show refs |
| `I` / `C` | Init / Clone | `!` | Run |

子菜单参考 Magit transient 定义实现键位与参数开关。merge / rebase / cherry-pick / revert / am / bisect 菜单按仓库状态选择入口：操作进行中时显示 continue / skip / abort 等后缀，平时显示发起操作的后缀。例如：

- **Commit (`c`)**：`-a/-e/-v/-n/-R` 参数；`c` 提交、`e` Extend（--amend --no-edit）、`a` Amend、`w` Reword、`f` Fixup、`s` Squash、`F` Instant fixup、`S` Instant squash；level 0（默认不显示，可用 `transient-level magit-commit d 1` 打开）：`d` Reshelve（修改 HEAD 的提交者日期，自己是作者且未带 `C-u` 时同时修改作者日期；初始值为当前时间，`M-p` 取原日期）、`R` Reword past（同 `r w`）；level 6 的"Spread across commits"：`x` 用 `git-autofixup` 把改动分散为 fixup 提交（从 log 中选基准提交，初始停在与 upstream 的 merge-base；带 `C-u` 打开参数菜单 `-c` context、`-s` strict、`-v`(-vv，默认开)）、`X` 为每个已更新的子模块创建 `fixup! <最近修改它的提交>` 提交
- **Stash (`z`)**：与 Magit 一样不用 `git stash push`，而是用 `commit-tree` 构造 stash 提交后写入 `refs/stash`，再移除对应改动：`z` both、`i` index（只存暂存区改动，反向应用到暂存区和工作区，未暂存改动保留）、`w` worktree（暂存区保留，stash 的第一个父提交为 "pre-stash index"）、`x` keeping index；消息为空时使用 `On <分支>: <hash> <subject>`；`-u/-a` 或菜单内 `C-u`/`C-u C-u` 包含未跟踪/忽略文件（构造 stash 时 `update-index` 按每批 200 个路径分批执行，避免大仓库路径过多超出命令行参数上限导致 `Cannot save the current worktree state`；底层 git 失败时的真实 stderr 会附在错误消息里，而不是只显示笼统的 `Cannot save ...`）；merge 冲突中 stash both 会先确认；没有对应改动时提示 `No staged/unstaged/local changes to save`。`Z/I/W` snapshot（消息 `WIP on ...`，不移除改动）、`r` 提交到 wip ref；`P` push（level 5，子菜单 `git stash push`：`--` 限定文件（候选为已修改文件，逗号分隔）、`-u/-a/-k/-K`）；`a/p` apply/pop：先 `stash apply --index`，失败再不带 `--index`，仍失败时若相关文件有未暂存改动则询问 `[s]` 暂存后 `git apply --3way` / `[r]` `--reject` / `[c]` 取消；`k` drop；`l/v` list/show；`b` 新分支（`git stash branch`）、`B` 在当前分支处建分支并应用 stash、`f` 生成 `0001-<subject>.patch`
- **Reset (`X`)**：`b` 重置分支、`f` 从某个版本检出文件（候选含目录，如 `dir/`）；`m/s/h/k/i/w` mixed/soft/hard/keep/index/worktree
- **Tag (`t`)**：`t` 创建（名称可补全已有 tag，`C-u` 时加 `--annotate`，消息由编辑器输入）、`r` release（按 `v1.2`/`version-1.2`/`release/1.2` 等格式找出版本最高的 release tag：HEAD 的提交信息为 `Release version V` 时直接用 V，否则以上一个 tag 为初始输入读取；带 `-a/-s/-u` 时消息取上一个 release 的消息并替换版本号；第一个 release 加 `--edit`，完成后打开 refs 缓冲区）、`k` 删除（多选时逐个列出确认）、`p` prune（读取远端，分别确认删除只存在于本地的 tag 和只存在于远端的 tag）
- **Worktree (`Z` / `%`)**：`b` 在新 worktree 中 checkout（候选排除已在其他 worktree 检出的分支）、`c` 新建分支并放到新 worktree（同 `b c` 先读起点再读名称）；目录按 `magit-read-worktree-directory-function` 读取，默认 `-sibling`：初始值为当前 worktree 旁边的 `<名称前缀>_<分支，/ 换成 ->`，也可设为 `magit-read-worktree-directory`、`-nested`（当前 worktree 内）、`-offsite`（`magit-read-worktree-offsite-directory`，默认 `~/.local/share/wtrees/`）；创建后切换到新 worktree 的 status。`m` 移动（主 worktree 不可移动；移动当前 worktree 时 status 跟随过去）、`k` 删除（主 worktree、加锁的 worktree 拒绝；有未提交改动时按 danger 确认，可移到回收站）：把整个 worktree 目录移到回收站（Finder / `trash`、或跨卷复制）可能较慢，删除 + `git worktree prune` 放在后台线程执行，按键立即返回、状态栏显示转动的 busy 指示与 `Running trash worktree ...`，完成后再刷新并（若删的是当前 worktree）切换到主 worktree 的 status，不会卡住界面；删除期间仍可移动光标等，退出时会询问是否放弃未完成的后台任务。`g` 打开另一个 worktree 的 status。worktree 列表在 `y` 打开的 refs 视图里与 `Branches` 章节一起显示（对应 `git worktree list`）：每行显示分支（无分支时为缩写提交，bare 为 `(bare)`）和目录（相对路径，除非绝对路径更短），标出 locked / prunable。列表里光标处的 worktree 是 `RET`（打开其 status）、`k`（删除）以及 `Z m` / `Z k` / `Z g` 的默认值
- **Ignore (`i`)**：`t` 写入顶层 `.gitignore`、`s` 写入子目录的 `.gitignore`（先读取目录）、`p` 写入 `$GIT_DIR/info/exclude`、`g` 写入 `core.excludesFile`（描述中显示该文件）；规则候选为未跟踪文件/目录（`/path`）及其扩展名（`*.ext`、`dir/*.ext`），默认取当前文件；写入 `.gitignore` 后自动暂存。level 7：`w/W` skip-worktree、`u/U` assume-unchanged（只有一个候选时不询问）
- **Fetch (`f`)**：`-p` prune、`-t` 全部 tag、`-F` force（`-u --unshallow` 在 level 7）；`p` 从 pushRemote（未设置或无效时先读取并设置 `branch.<b>.pushRemote`）、`u` 从"当前"远端（upstream 的远端，否则唯一的远端，否则主远端；都没有时不显示）、`e` 其他远端、`a` 全部远端（`fetch --all`）、`o` 某远端或 url 的一个分支、`r` 显式 refspec（候选来自 `ls-remote`）、`m` submodules（`fetch --recurse-submodules --verbose --jobs=4`；带 `C-u` 时打开它的菜单）、`C` 配置。`p`/`u` 的描述随仓库状态变化，例如 `pushRemote, setting that`
- **Pull (`F`)**：`-f` ff-only、`-r` rebase（选项：true/merges/interactive/false）、`-F` force（`-A` autostash 在 level 7）；`p` 从 pushRemote、`u` 从 upstream（未设置时先读取并设置）、`e` 某个远程分支、`U`（level 7）把作为 upstream 的本地分支更新到它自己的 upstream、`r` `branch.<b>.rebase`（git 变量后缀，见下）、`C` 配置；detached HEAD 时不显示 `p/u/r`
- 与 Transient 的 `:incompatible` 一致，打开某个参数时会清除与它互斥的参数：pull 的 `--ff-only` 与 `--rebase=true|merges|interactive`、merge 的 `--ff-only` 与 `--no-ff`、cherry-pick 的 `--ff` 与 `-x`
- **Push (`P`)**：`-f` force-with-lease、`-F` force、`-h` no-verify、`-n` dry-run、`-u` set-upstream（level 5）、`-T` 全部 tag、`-t` follow-tags、`-o` push-options（level 5，可多值，用逗号分隔；候选来自 `magit-push-options`，默认 `skip-ci ci.skip`）；`p` 推到 pushRemote（未设置或无效时先读取并设置；`set-and-push` 不在 `magit-no-confirm` 中时还要确认）、`u` 推到 upstream（未设置时读取任意 `REMOTE/BRANCH`，以 `--set-upstream` 推送）、`e` 把当前分支推到某个 `REMOTE/BRANCH`、`o` 推送其他分支或提交、`r` 显式 refspec（逗号分隔多个）、`m` matching、`T` 推一个 tag、`t` 推全部 tag、`n` 推一个 notes ref（level 6）、`C` 配置；`p/u` 的描述随状态变化（如 `origin/topic, creating it`），detached HEAD 时不显示 `p/u/e`
- **Merge (`m`)**：`m` merge、`e` 编辑消息后合并（`--no-ff`）、`n` 不提交、`a` absorb（若 push 目标存在先 `--force-with-lease` 推送，再 `merge --no-edit`，然后删除分支；对主分支会先确认）、`p` 预览（`git merge-tree`，不改动工作区）、`s` squash、`d` dissolve（切到目标分支并 absorb 原分支）；`-X` strategy-option、`-b`/`-w` 忽略空白、`-A` diff 算法（`-Xdiff-algorithm=`）在 level 5；合并进行中：`m` 提交合并、`a` 放弃
- **Rebase (`r`)**：`-r` 为选项 `--rebase-merges=`（no-rebase-cousins / rebase-cousins）；level 7 的 `-s` strategy、`-X` strategy-option、`=X` diff 算法、`-f` force-rebase、`-x` exec；`p` onto pushRemote（同 pull 的规则）、`u` onto upstream（未设置时读取并设置）、`e` elsewhere（任意分支或提交）、`i` interactive、`s` subset（`rebase --onto <新基> <起点>^`）、`m` 修改某个提交（todo 中改为 `edit`）、`w` reword、`k` 删除某个提交、`f` autosquash、`t` 修改日期（level 6，`magit-reshelve-since`：从 log 中选一个提交，读取它的新日期（初始值使各提交到现在每个相隔一分钟，历史中有"父提交之后一分钟"），之后的提交依次晚一分钟，用 `git filter-branch` 改写作者与提交者日期；`magit-reshelve-since-committer-only` 为 `t` 时只改提交者日期；使用 rebase 菜单的 `--gpg-sign=` 签名；detached HEAD 时拒绝，已有 `refs/original` 备份时先确认）；会改写已发布提交（`origin/master`）或范围内含 merge 时，按当前实现先确认；status 的 `Rebasing … onto …`/`Cherry Picking`/`Reverting`/`Applying patches` 章节与 Magit 一致：每行的类型词使用对应颜色（pick 默认色、stop 绿、join/goal/same/work 金色、当前 HEAD 蓝、gone/void/drop 红、done/onto 哈希色），停下的提交按 Magit 判定为 stop/like（未改动/已有新提交）、join（有冲突）、goal（提交后树与原提交相同）、same（改动未变）、work（改动有增减）、void/gone（已执行/已消失）；rebase 进行中：`r` continue（同 `magit-rebase-continue`：不在 rebase 中提示 `No rebase in progress`，有未暂存改动（包括未解决冲突）时拒绝 `Cannot continue rebase with unstaged changes`；continue 是异步 sequencer 步骤，git 需要提交消息时（冲突解决后、reword/squash/edit）由内建 COMMIT_EDITMSG 缓冲区接管，`C-c C-c` 写回后序列继续，多个 commit 连续冲突可逐个 `r r` 处理，不会因 `core.editor=true` 静默跳过消息而卡住）、`s` skip、`e` 编辑 todo（`rebase --edit-todo`）、`a` abort；cherry-pick/revert 的 continue 在有未解决冲突时拒绝 `Cannot continue due to unresolved conflicts`；与 Magit 的 sequencer 一致，操作因冲突停住时不按命令失败报错：消息按进行中的操作给出对应键（rebase `r r`/`r s`/`r a`、cherry-pick `A A`、revert `V V`、am `w w`、merge `m m`/`m a`，无 sequencer 的 stash/apply 提示用 `e` 解决后暂存），状态页保持在前台，命令仍记入进程日志（`$`）
- **Cherry-pick (`A`)**：`h` harvest（把其他分支上的提交搬到当前分支，并从原分支移除）、`m` squash 合并、`d` donate（把当前分支上的提交搬到其他分支）、`n` spinout / `s` spinoff（用这些提交新建分支；spinoff 会切换过去）。被移走的提交是源分支 tip 时用 `update-ref` 回退源分支，否则用 `rebase -i` 删掉；进行中时 `A` continue、`s` skip、`a` abort
- 签名参数与 Magit 一致：commit、merge、rebase、cherry-pick、revert、am 都有 `-S --gpg-sign=`（level 5，描述随 `gpg.format` 变为 `Sign using ssh` 等）和 `+s --signoff`（level 6）；commit 另有 level 7 的 `-D --date=`。`-S` 与 tag 的 `-u --local-user=` 按 magit-read-gpg-signing-key 读取：`gpg.format` 不是 openpgp 时取空值；只有一个可签名的 secret key 或设置了 `magit-openpgp-default-signing-key` 时直接使用（带 `C-u` 时仍会询问）
- **Revert (`V`)**：进行中时 `V` continue、`s` skip、`a` abort
- **Apply patches (`w`)**：参数 `-3`（默认开启）、`-R`、`-p`（可为空）、`-c`、`-k`、`-b`、`-d`、`-t`、`-S`、`+s`；`m` 应用 mbox / maildir（`Apply mbox or Maildir: `）、`w` 应用 patch 文件（选中多个文件时直接使用，否则读取 `Apply patch (光标处文件): `，输入时按 `TAB` 补全、`?` 列出当前目录及子目录下的文件/目录候选，可搜索补丁文件而不必手打全路径，不要求匹配已有文件；`W a` 的 `Apply patch:`、`m` 的 `Apply mbox or Maildir:`、`W s` 的 `Write patch file:` 同样支持）、`a` 打开 Apply plain patch 菜单。`git am` 进行中：`w` 继续（有未暂存改动时拒绝）、`s` 跳过、`a` 中止
- **Patch (`W`)**：`c` Create patches、`w` Apply patches、`a` Apply plain patch、`s` 保存 diff 为 patch（`Write patch file: `，去掉 `--stat`，带 `C-u` 时保留 buffer 的所有参数）、`r` request pull（读取 `Remote`、`Start`（默认上游分支）、`End`，显示 `git request-pull` 的输出）
  - **Create patches**：参数键位与 Magit 相同，以 `C-m`（即 RET）开头：level 6 的 `C-m C-r` in-reply-to、`C-m s` thread（`[d]eep` / `[s]hallow`）、`C-m C-f` / `C-m C-t` / `C-m C-c` from / to / cc（从 HEAD 的作者中补全）；`C-m b` base（默认 `auto`）、`C-m v` reroll count、level 5 的 `C-m d i` interdiff、`C-m d r` range-diff、`C-m p` subject prefix、`C-m r` RFC（与 subject prefix 互斥）、`C-m l` cover letter、level 5 的 `C-m D` cover-from-description、`C-m n` notes、`C-m o` 输出目录（必须已存在）；diff 参数 `-U`、`-M`、`-C`、`-A`、`--`（从已跟踪文件中选）及 level 7 的 `-b`、`-w`。`c` 创建：选中多个提交时使用 `最后一个^..第一个`，否则读取 `Create patches for range or commit: `，单个提交只生成该提交的 patch（`C^..C`）。带 `--cover-letter` 时创建后在内建文本缓冲区打开 `[v<N>-]0000-cover-letter.patch`（`C-c C-c` 保存写回）
  - **Apply plain patch**：参数 `-i` --index、`-c` --cached、`-3` --3way；`a` 读取 `Apply patch: `（初始为光标处的文件）后执行 `git apply`
- **Notes (`T`)**：`c` / `d` 设置本仓库的 `core.notesRef` / `notes.displayRef`，`C` / `D` 设置全局的（菜单保持打开，描述显示当前值）；`core.notesRef` 未设置时从已有 notes ref 中读取（初始值为当前 `core.notesRef`，结果补全为 `refs/notes/...`），已设置时取消；`notes.displayRef` 用逗号分隔多个，当前值为初始输入。参数 `-n` dry run（prune）、`-r` 操作的 notes ref（edit / remove）、`-s` merge strategy；`T` 编辑（读取提交，默认为光标处的分支、提交或 stash，否则当前分支；在内建文本缓冲区编辑、预填现有 note，`C-c C-c` 写回）、`r` 删除、`m` 合并（`Merge reference`）、`p` prune（带 `-n` 时显示将删除的内容）。合并有冲突（`NOTES_MERGE_WORKTREE` 中有文件）时，菜单改为 `c` Commit merge、`a` Abort merge。与 Magit 一样，`-s` 不会传给 `git notes merge`
- **Bisect (`B`)**：未开始时：参数 `-n` --no-checkout、`-p` --first-parent（Bisect Rest 也只沿第一父提交），level 6 的 `=o` --term-old=、`=n` --term-new=；`B` 开始（region 选中两个提交或分支且一个是另一个的祖先时直接使用，否则读取 `Start bisect with bad revision` 和 `Good revision`，提示中的 bad/Good 随自定义术语变化；两者没有 merge-base 或有未提交改动时拒绝）、`s` 开始并运行脚本（`Bisect shell command: `，用 `$SHELL -c` 执行）。进行中：`B` bad、`g` good（按 `BISECT_TERMS` 中的术语标记 HEAD）、level 6 的 `m` 用 new/old 术语标记（`[n]ew` / `[o]ld`）、`k` skip、`r` reset（确认后删除保存的输出）、`s` 运行脚本。每步 `git bisect` 的输出保存在 `BISECT_CMD_OUTPUT`，显示在 status 的 bisect 输出区块中
- **Submodule (`o`)**：参数 `-f/-r/-N/-C/-R/-M/-U`，每个命令只取自己支持的参数（描述中方括号内的部分）。`a` 添加：依次读取远程 url、路径（初始值为 url 的最后一段，去掉 `.git`）和名称（默认为 `.gitmodules` 中该路径对应的名称，否则为路径），`.git/modules/<名称>` 已存在而路径不存在时可选 `u` 复用、`r` 改名（加 `-%F-%T` 后缀）、`t` 删除，添加后执行 `absorbgitdirs`。`r` 注册（`git submodule init`）、`p` populate（`update --init`，只列出没有工作区的模块）、`u` 更新、`s` 同步（只列出已 populate 的模块）、`d` unpopulate（`deinit`）都读取一个模块：可选模块以**单列列表**常驻显示在 minibuffer 上方，`C-n`/`C-p`（或上下方向键）上下移动高亮、`RET` 选中，不把长列表塞进单行提示。全量仍严格只通过 `C-u`（不改变 Magit 交互、不额外加全量候选项），带 `C-u` 时作用于所有符合条件的模块，并且总是先确认（单模块提示如 `Update module lib?`、多模块提示如 `Update 2 modules (lib, lib2)?`，都带模块名）。执行后的反馈也带上模块名：git 有 stdout 时用其首行，否则显示 `Update module lib` 之类的兜底消息（`u` 更新经常无 stdout），状态栏另有 `git submodule update ... -- lib` 的命令回显。`k` 删除：有未提交改动的模块会被跳过，带 `-f` 时确认后先在模块内 stash 再删除；带 `C-u` 或设置 `magit-submodule-remove-trash-gitdirs t` 时，确认后同时删除 `.git/modules/<名称>`。`l` 以表格列出模块（Path、Version、Branch、B<P、B<U、B>P、B>U、S、B 列），`f` fetch modules
- **Subtree (`O`)**：`i` Import、`e` Export 两个子菜单。Import：参数 `-P` prefix、`-m` message、`-s` squash；`a` 从仓库添加（读取远端或 url `From repository`，再从 `ls-remote` 的 ref 中读取 `Ref`）、`c` 添加某个提交、`m` 把提交合并进 subtree、`f` 从仓库 pull。Export：参数 `-P` prefix、`-a` annotate、`-b` branch、`-o` onto（读取版本，默认光标处的分支或提交，否则当前分支）、`-i` ignore joins、`-j` rejoin；`p` push 到仓库的某个 ref、`s` split（消息显示拆出的提交）。设置了 `-P` 时直接使用，否则以 `Add subtree: ` 等提示读取目录（相对于仓库根目录；绝对路径必须位于仓库内）。除 `--prefix=` 外的参数原样传给 `git subtree`
- **Branch (`b`)**：`b` checkout 分支/提交（远程分支、标签、提交会进入 detached HEAD）、`l` checkout 本地分支（选中远程分支时创建同名本地分支并跟踪它）、`c` 新建并 checkout（先读起点，光标处的远程分支为默认起点，再读名称）、`s` spin-off / `S` spin-out（未推送的提交移到新分支，当前分支重置到与 upstream 的分叉点；选中提交时重置到最旧选中提交的父提交）、`n` create、`m` rename、`k` delete（删当前检出的分支时按 `magit-read-char-case` 提示，`d` detach HEAD 后删除、`c` 先 checkout 目标分支（上游，否则主分支）再删除、`a` 放弃；**单个按键即生效，无需 RET**，无可用目标分支时只给 `d`/`a`）；与 Magit 一样按 transient level 隐藏 `w/W` 新建 worktree（level 5）、`o` orphan 和 `-m --merge`（6）、`h/H` shelve/unshelve 和 `-r --recurse-submodules`（7），可在选项文件用 `transient-level magit-branch 7` 等打开；`l` 选中远程分支创建本地分支时若有未提交改动会拒绝（对齐 Magit 的 `(magit-anything-modified-p t)`，忽略子模块改动），可用 `-m --merge` 绕过；与 Magit 默认的 `magit-branch-direct-configure` 一致，菜单里直接提供 `d/u/r/p/R/P/B` 配置键；`C` 配置菜单：`d` description（打开编辑器，菜单退出）、`u` upstream（`branch.<b>.merge` 与 `.remote`，未设置时读取并设置，已设置时取消）、`r` `branch.<b>.rebase`（true/merges/interactive/false）、`p` `branch.<b>.pushRemote`（候选为各远端）、`R` `pull.rebase`、`P` `remote.pushDefault`、`B` 更新默认分支（fetch 主远端并 `remote set-head --auto`，把本地旧默认分支改名，同时修改跟踪它的分支的 upstream）、`a m` `branch.autoSetupMerge`（always/true/false）、`a r` `branch.autoSetupRebase`（always/local/remote/never）
- **git 变量后缀**（`b`、`F r`、`b C`、`M`、`M C` 中的变量键，对应 Magit 的 `magit--git-variable`）：描述显示变量名和当前值（未设置时为 `unset`）；可选值类显示为 `[a|(b)|c|fallback]`，当前值加括号，最后一项依次取 `global:值`、后备变量（如 `pull.rebase:true`、`remote.pushDefault:origin`）或 `default:值`，变量未设置时它加括号。按键后设置变量，菜单保持打开并刷新描述：可选值从未设置开始依次切换，最后一个之后变回未设置；带 `C-u` 时从候选中选择（选后备项即取消设置）；单值变量未设置时读取、已设置时取消；多值变量（`remote.<r>.fetch`、url）用逗号分隔，当前值作为初始输入。`b`、`F` 的作用域是当前分支，`M` 是当前远端；没有作用域（如 detached HEAD）时这些键不显示。从 `b` 进入 `b C`、从 `M` 进入 `M C`，或者带 `C-u` 进入时，会先读取要配置的分支/远端（`Configure branch` / `Configure remote`）
- **Remote (`M`)**：变量组 `u` `remote.<r>.url`、`U` `.fetch`、`s` `.pushurl`、`S` `.push`、`O` `.tagOpt`（--no-tags/--tags）、`h` `.followRemoteHEAD`（create/always/warn）；url 与 pushurl 通过 `git remote set-url [--push] --add/--delete` 增删，二者共用输入历史。`-f` 默认打开（添加后 fetch）；`a` 添加（url 初始值由 origin 的 url 把 owner 换成新远端名得到；按 `magit-remote-add-set-remote.pushDefault` 决定是否设置 `remote.pushDefault`，默认 `ask-if-unset`，可设为 `ask`、`nil` 或某个远端名）、`r` 改名、`k` 删除（改名/删除会同步修改 `remote.pushDefault` 与各分支的 `pushRemote`）、`C` 配置菜单、`p` prune 失效的远程分支、`P` 清理失效的 refspec（连同它们创建的远程分支；全部失效时可选择换成默认 refspec 或删除远端）、`z` unshallow（level 7；唯一的非通配 refspec 会询问是否换成标准 refspec）、`d u` 更新默认分支

- **Run (`!`)**：`!`/`p` 读取完整命令行（初始输入 `git `），`s`/`S` 读取任意 shell 命令；`!`/`s` 在仓库根目录、`p`/`S` 在启动目录用 `$SHELL -c` 执行，`GIT_PAGER=cat`，输出显示在文本视图并记入 `$` 进程日志；`k`/`a`/`b`/`g` 在后台启动图形程序。
- **冲突解决（`e`，内建视图）**：rebase/merge/cherry-pick 等产生未解决冲突时，`e`（ediff dwim）以及 `E m`/`E M` 打开内建的冲突解决视图，替代 Emacs 中 `smerge-ediff`/`magit-ediff-resolve-rest` 的 Ediff 合并会话，按键与 Ediff 合并会话一致。视图只显示 A、B、C 三个页面，不列出进行中操作的序列；`Rebasing … onto …` 及 `pick`/`join`/`onto` 等信息仍只出现在 status 缓冲区。视图分上下两部分：上部两列显示**整个文件**，非冲突的公共行作为上下文在两列显示、不高亮；每个差异（冲突块）的 **A**（upper，HEAD 一侧）与 **B**（lower，被合并/挑选/变基的一侧）两列并排，列标题用具体名称：**rebase 时目标分支放右侧**，即 A（左）为正在变基的分支及当前提交（如 `topic (abc1234 subject)`）、B（右）为变基目标（如 `master`）；merge 时为当前分支与被合并分支，cherry-pick/revert 时为当前分支与该提交；下部 **C 窗口**显示合并结果（即保存后的文件内容），未决定的差异仍显示冲突标记，当前差异高亮；，按行号配对，不同的行在 A 列用新增色、B 列用删除色高亮（单色终端用下划线/斜体区分）。按键：`n`/`p` 下一个/上一个差异（行级模式下下一行/上一行），`j` 跳到第 N 个差异（数字前缀，如 `C-u 3 j`），`a`/`b` 把 A/B 拷入合并结果，`+` 合并两者（`d` 为别名），`r` 恢复该差异（保留冲突标记，`u` 为别名），`B` 保留 base（仅 diff3，xagit 扩展），`*` 切换**行级细化**（Ediff refine）：开启后 `n`/`p` 在并排的行之间移动，`a`/`b`/`d`/`r` 只作用于当前行，两列之间的分隔符显示该行选择（`A`/`B`/`+`/`?`），冲突标题显示当前行与已决定行数；`!` 从磁盘重新计算差异；与 Ediff 一样选择后光标停留在当前差异。整页可自由滚动：`SPC`/`DEL`（`C-v`/`M-v`、PgDn/PgUp）翻页，`up`/`down` 逐行；滚动或在 A/B 页移动行光标时，顶部固定两行——当前冲突的 `Conflict N/M [选择]`（行级模式下为行进度）和 `A: … │ B: …` 列标题——不随内容滚走，内容区中不再重复出现这两类行（A/B 页的行光标会跳过它们，进入 A/B 页时直接停在冲突的第一行）。`q` 退出并询问 `Conflict resolution finished; save FILE?`，回答 yes 写回文件，且文件中已无 `<<<<<<< ` 行时自动暂存（同 `magit-ediff-resolve-all`），之后用 `r r` 继续；`C-c C-c` 直接保存，`C-c C-k` 取消不保存。行级模式下只要还有未决定的行，保存时该冲突块仍保留完整冲突标记（不丢失任一侧内容）并提示剩余行数；所有行决定后才按逐行结果写出。冲突停止提示由统一入口按 `unmerged_files()` 与进行中的操作生成，rebase / merge / cherry-pick / revert / am / stash / apply 等留下 unmerged 条目的场景都不再显示 generic failed；无文本冲突标记（二进制、modify/delete、submodule、`.rej`）仍需 `E t`。**页面选择**：按 `C-x o` 进入页面选择页，此时仍按三栏结构展示（保留 A/B 双列的列标题与 `│` 分隔、以及下部 C 窗口的标题与规则线），但三个栏位里的文件内容分别只显示 `1`、`2`、`3`，不显示任何文件内容；按 `1` / `2` / `3` 分别选择 A、B、C 页面后，恢复三栏里的文件内容并把焦点放到所选页面（列标题与 C 标题上以 `*` 标记当前页，模式行显示页面名）。`C-g` 或 `q` 取消选择并保持原页面，其他按键提示未定义且仍停留在选择页；`C-x 0` 与 `C-x C-o` 不再用于页面选择。A/B 页出现行光标：`C-n`/`C-p`（`up`/`down`、`PgDn`/`PgUp`）移动，`M-m`（Alt-m）设置 mark、`C-g` 取消，`M-w`（或 `w`）复制 mark 到光标之间（无 mark 时为光标所在行）该页的文本行，`n`/`p`、`a`/`b`/`+`/`r` 等仍可用；本视图不再用 `C-SPC` 设置 mark（其他缓冲区仍是 `C-SPC`），C 页的 `RET` 仍是换行。C 页是可编辑的合并结果缓冲区，光标起始于当前差异（打开时置于窗口约三分之一处，移动时上下保留 2 行余量，像 Vim 的 `scrolloff`，不会贴在最后一行，小幅移动也不跳动窗口）：可直接输入、`RET`、`DEL`、`C-d`、`C-k`、`C-a`/`C-e`/`C-b`/`C-f`、`C-n`/`C-p`、`C-/` 撤销，`C-y` 粘贴从 A/B 页复制的行（一次撤销一步）；此时 `q`、`?` 等按字面输入（帮助用 `C-h`），`C-c C-c` 保存并以 C 的内容为准（C 标题显示 `[edited]`；仍含 `<<<<<<< ` 行则不暂存），`C-c C-k` 取消（有手动编辑时先确认）；手动编辑后再用 `a`/`b`/`+`/`r`/`B`/`!` 会先询问是否丢弃编辑。`##`、`|`、`$$` 等其他多窗口命令不支持。无冲突时 `e` 显示文本 diff；`E t` 使用外部 `git mergetool`。
- **冲突解决的 Vim 键位**：在 `~/.config/xagit/options` 写 `xagit-resolve-vim-keys t`，或用环境变量 `XAGIT_VIM_KEYS=1` 启动（Vim/Neovim 插件默认设置，`let g:xagit_vim_keys = 0` 关闭），冲突解决视图改用 Vim 键位；视图内 `C-c v` 随时在 Vim 键位与上面的 Ediff 键位之间切换，模式行显示 `VIM` / `-- INSERT --` / `-- VISUAL LINE --` 与待定的计数/前缀。总览与 A/B 页：`]c`/`[c` 下一个/上一个冲突（支持计数），`j`/`k` 逐行滚动（A/B 页移动行光标），`C-e`/`C-y` 逐行，`C-d`/`C-u` 半页（此时 `C-u` 不再是 universal-argument），`C-f`/`C-b` 整页，`gg`/`G` 首/末行，`NG` 或 `:N` 跳到第 N 个冲突；`a`/`b`/`+`/`r`/`B`/`*`/`!`/`n`/`p`/`q`/`?` 保持 Ediff 含义。`C-w h`/`C-w l` 选 A/B 页、`C-w j` 选 C 页、`C-w w` 轮换（Vim 插件把弹窗的 `termwinkey` 改为 `CTRL-_`，让 `CTRL-W` 传给 xagit）；A/B 页 `V` 开始/结束按行标记，`y` 复制标记的行（无标记时为当前行），`Esc` 取消。C 页为模态编辑：Normal 模式 `h j k l`、`w b e`、`0 ^ $`、`gg G`、`C-d C-u C-f C-b`（均支持计数），`x X`、`dd dj dk D d$ d0 dw`、`yy Y yj yk`、`p P`（A/B 页 `y` 的行也在同一寄存器）、`J`、`r{c}`、`~`、`u` 撤销；`i a I A o O s S cc C cw` 进入 Insert 模式，Insert 中可输入、`RET`、`DEL`/`C-h`、`C-w` 删词、`C-u` 删到行首、`C-r` 后任意键粘贴寄存器，`Esc` 回 Normal。保存/退出：`:w`、`:wq`、`:x`、`ZZ` 保存（无冲突标记时自动暂存），`:q` 在有改动时报 `E37` 拒绝，`:q!`、`:cq`、`ZQ` 不保存退出；`C-c C-c`/`C-c C-k` 仍可用。
- **Ediff (`E`)**：`E/u/i/w/c/r/z` 显示对应的文本 diff；`s` 用 `git add -p` 选择性暂存一个已跟踪文件；`m`/`M` 用 `git mergetool` 解决当前冲突；`t` 用 `git mergetool --gui`。`s` 在没有改动时、`m`/`M` 在没有未解决冲突时显示为括号内的 inapt 后缀（按下只提示 `Inapt command`）。
- **mergetool 参数**：在 `E`/`!` 菜单里先按 `C-u` 再按 `t`/`m` 时，打开 Magit 的 `magit-git-mergetool` 参数菜单：`-t` 覆盖 `--tool=`，`=t`/`=T` 设置全局 `merge.guitool`/`merge.tool`，`-r`/`-b`/`-k`/`-w` 切换全局 `mergetool.hideResolved`/`keepBackup`/`keepTemporaries`/`writeToTemp`，`SPC m`（先按空格键再按 `m`）执行 `git mergetool --gui ARGS -- FILE`。没有未解决冲突时提示 `There are no unresolved conflicts`。

菜单键按 Emacs `kbd` 的写法逐键输入：`-f` 是先按 `-` 再按 `f`，`a m` 是先按 `a` 再按 `m`（中间的空格只是记法分隔符）。mergetool 菜单的 `SPC m` 是例外：先按空格键，再按 `m`。只按了前缀时菜单会保持打开，等待后续按键；键序列没有定义时显示未绑定提示；`q` / `C-g` 退出菜单。

`r i` 和进行中的 `r e` 在 TUI 内打开 todo 编辑缓冲区（对应 Magit 的 `git-rebase-mode`）：`c` pick、`r`/`w` reword、`e`/`m` edit、`s` squash、`S` fixup -c、`f` fixup、`F`/`A` fixup -C、`d` drop、`k`/`C-k` 注释或取消注释，改完自动移到下一行；`p`/`n` 移动光标，`M-p`/`M-n` 上下移动行，`C-SPC` 选区后批量修改；`x` exec、`b` break、`z` noop、`l`/`t`/`u` label/reset/update-ref、`y` 插入提交，`C-/` 撤销，`RET` 查看提交，`?` 查看帮助。`C-c C-c` 执行 rebase，`C-c C-k` 取消（有修改时会先确认）。打开缓冲区时只读取 todo，不改动仓库；取消时 HEAD 和工作区保持不变。reword、squash、edit 的提交消息和 `r w` 也在内建文本缓冲区里编辑（`C-c C-c` 放行让 rebase 继续，多个消息依次打开），不再离开 TUI。`r m`、`r k` 和 cherry 搬移按当前实现，用 perl 脚本改写 todo，不需要手动编辑，所以系统里要有 `perl`。

### 按键记法与区域选择

- `RET` 是 Enter，`TAB` 是 Tab；大写字母与小写字母不同。`C-n` 表示同时按 Ctrl+n，`M-n` 表示 Alt/Meta+n。
- `c c`、`b C a m` 均逐键输入，不输入空格；`P - f` 表示打开 Push 菜单后依次按 `-`、`f`，切换 `--force-with-lease`，再次输入可关闭。
- `C-u` 是前缀参数，可接数字或重复输入；例如 `C-u x` 使用 quick reset 的 hard 模式，风险高于默认 mixed 模式。前缀参数并非每条命令都支持。
- `M-<` / `M->` 是全局按键，跳到当前缓冲区的最开始 / 最末尾：status、log、refs 等 Magit 缓冲区把光标移到首行 / 末行，文本视图滚到首行 / 末行，冲突解决视图滚到页面首行 / 末行，COMMIT_EDITMSG / 文本编辑 / rebase todo / 冲突解决的 C 页把 point 移到首行 / 末行。终端里也可按 `ESC <` / `ESC >` 发送该组合。
- `C-SPC`（或 `C-@`）设置 mark，再移动光标选择 region（冲突解决视图的 A/B 页改用 `M-m`）；`C-g` 取消选区或当前交互。在展开的 diff 中可选择部分变更行，再执行适用的 `s`、`u`、`k` 等操作。
- `TAB` 切换当前 section；`Shift+TAB` 全局循环折叠层级，`1`–`4` 设置显示层级；`M-n`/`M-p` 移动到同级 section。
- 文本、log、diff 等视图有各自上下文键位；以上主要描述状态视图，操作前可查看菜单。

## 测试与开发

### 架构

```
src/
├── main.rs            # 入口：--help / --version / 解析路径 → Git::discover → App
├── lib.rs             # 库入口；bin 与集成测试复用同一份 git/ui 实现
├── git/
│   ├── exec.rs        # git 进程封装（全局参数/进程内查询短路/进程日志）
│   ├── libgit2.rs     # libgit2 只读后端（git2 crate：仓库发现/HEAD/status/refs）
│   ├── query.rs       # libgit2 只读查询层（刷新作用域内的白名单查询）
│   ├── ops.rs         # Magit 风格操作（stage/commit/branch/... + 附加功能）
│   └── status.rs      # magit-status 缓冲区模型（porcelain -z 解析）
└── ui/
    ├── keys.rs        # 按键解析（Emacs 标记 ↔ 事件）
    ├── transient.rs   # 全部 transient 菜单（数据化，可测试）
    ├── view.rs        # 状态缓冲区渲染（Head/Push/Untracked/Unstaged/Staged/Stashes）
    ├── paint.rs       # 样式行、按行类型的语义着色、整行绘制
    ├── theme.rs       # face 与深/浅配色、终端色深/背景/字形探测与降级
    ├── width.rs       # 终端显示宽度（CJK/emoji/组合字符/tab）
    ├── app.rs         # App 状态、事件循环、类型定义与程序入口（约 1700 行）
    └── app/           # impl App 的分散实现，共 30 个子模块（见下方拆分约定）
        ├── render.rs   # 帧绘制：header / mode line / hints / 缓冲区正文
        ├── input.rs    # minibuffer、补全、历史与 yes/no 提问
        ├── commands.rs # 命令分派表 run_command 与 infix 参数读取
        ├── menus.rs    # transient 菜单、参数值 / 历史与扩展命令
        ├── views.rs    # diff / log 视图与 commit 相关命令
        ├── diffsel.rs  # diff selection：当前位置的 hunk / 文件范围
        ├── sections.rs # section 导航与可见性（magit-section）
        ├── apply.rs    # stage / unstage / discard / reverse
        ├── visit.rs    # 文件访问、blame 与 file-dispatch
        ├── refs.rs     # 分支 / 标签 / 远程读取与 push / fetch
        ├── buffers.rs  # 分支操作、buffer 切换与 visit
        ├── extra.rs    # rebase / absorb / cherry-pick 等扩展命令
        ├── jobs.rs     # 后台刷新与后台 git 进程；on_refresh_done 统一恢复 UI 状态
        ├── isearch.rs  # C-s/C-r 本界面搜索（匹配、跳转、查询状态）
        └── …           # gitvar / bisect / stash / tag / worktree 等功能子模块
```

`impl App` 分散在 `src/ui/app/*.rs`：子模块用 `use super::*;` 复用父模块的私有字段和 helper，反过来父模块或其它子模块要调用的方法显式写成 `pub(super)`（Rust 的私有项只对定义模块及其后代可见）。这些模块是纯代码位置调整，不改变行为；移动时原本的 `super::xxx`（指向 `ui`）要改成 `crate::ui::xxx`。`app.rs` 只保留状态、事件循环、类型定义与入口，约 1700 行。`run_command` 本身仍是一个较长的 `match` 分派表：其中的臂带 guard、内部宏和递归调用，按前缀拆成多个函数会改变语义，因此保持原样、只放在独立文件里。

### libgit2 只读查询层

状态、refs、log 缓冲区每次刷新都会重复问同一批只读问题（HEAD 分支名、上游、配置值、提交标题、ahead/behind、ref 列表等）。这些查询由 `src/git/query.rs` 在进程内用 libgit2 回答，不必为每条启动一个 git 子进程；其余命令仍交给 git CLI。

- 刷新开始时，构建缓冲区的线程用 `query::Scope` 打开一次仓库（thread-local，libgit2 的 `Repository` 不是 `Sync`）。作用域只覆盖这一次刷新，嵌套作用域复用外层的仓库句柄。打开 transient 菜单（只读：分支、remote、`gpg.format` 等动态描述）时主线程也进入一次作用域；执行命令时不进入，写操作之后的读取总是看到磁盘上的最新状态。
- 状态页的日志区段若是两点区间（如 `..@{upstream}`），且日志参数只做限制/排序/格式化，会先在进程内数区间内的提交，为 0 时直接省略该区段，不再运行 `git log`（结果与运行后得到空区段相同）。
- 只拦截参数形状完全匹配白名单的只读查询：`symbolic-ref --short [-q] HEAD`、`rev-parse`（`--verify`/`--short`/`--abbrev-ref`/`--quiet`/`-q`）、`config` 及 `config --get-all`/`--type=bool`、`rev-list --count` 与 `--left-right --count`、`log -1 --no-walk --format=...`（固定的几种格式）、`describe --long --tags`、`merge-base --is-ancestor`、`for-each-ref`（仅 `%(refname)`/`%(refname:short)`，且不带 `--contains`/`--points-at`/`--sort`/glob 等）、`remote`、`tag --list`、`stash list --format=%gd|%gs`。
- 其余情况一律回退 CLI：未知命令或参数、`diff`/`log --graph`/`blame`/`show` 等文本生成、带环境变量的调用（如 `GIT_INDEX_FILE`）、写操作、网络与凭据相关操作、编辑器和 hook，以及 libgit2 无法回答的查询（裸仓库、仓库打不开、解析不了的 rev 等）。查询失败时保留 CLI 的退出码语义，例如 `merge-base --is-ancestor` 返回非 0、`rev-parse --verify` 找不到对象时报失败。
- 能确定的“否定”答案也在进程内给出，不再为它起 CLI：分支存在但没有 `branch.<name>.merge` 时（或不带分支前缀且 HEAD 已分离）`rev-parse --abbrev-ref <b>@{u}` 直接失败；仓库没有任何 tag 时 `describe --long --tags` 和 `describe --contains <rev>` 直接失败。分支不存在、HEAD 未出生、有 tag 但不可达等不确定的情况仍交给 CLI。
- 已对齐的语义细节：`merge-base --is-ancestor A A` 成功，而 libgit2 不把提交视为自己的后代；上游已配置但远程跟踪分支不存在时 `rev-parse --abbrev-ref b@{u}` 失败，而不是返回由配置推出的名字；`@{u}`/`@{upstream}` 不带分支前缀时取当前分支的上游；`%at` 用作者时间、`%ct` 用提交者时间；`for-each-ref` 按完整 refname 排序（即便输出短名）。`src/git/query.rs` 的单测逐项与真实 git CLI 比对输出和退出码。
- `git status --porcelain` 仍由 CLI 生成：XY 状态码、重命名/复制的源路径、unmerged 冲突分类与 `## ` 分支头都由 git 负责，用 libgit2 复刻容易与 Magit 的状态显示产生偏差。`Status::load()` 只读一次 `status --porcelain=v1 -z --branch`，同一个输出同时用于分支头与文件章节。
- 查询是刷新开始时的仓库快照，作用域内的只读查询都来自这一次快照；作用域外的调用仍读实时状态。实测在 ffmpeg 与本项目仓库中，启动时的 git 子进程数由 66–70 降到 16–18，状态页 `g` 由 33–35 降到 7–8（其中只剩一条 `status --porcelain`）。
- 启动时先进入终端画出空界面，状态页在后台线程构建一次（读取 options 和 transient 保存值引起的刷新合并到这一次），构建完成后光标放到第一个 section（magit-status-initial-section）。在 2000 个已修改文件、无上游无 tag 的仓库中实测：首屏由约 820ms 降到约 20ms，状态页出现由约 830ms 降到约 350ms，启动时的 git 子进程由 22 个降到 5 个（`rev-parse --show-toplevel`、`status`、两次 `diff`、`log`）。

### git 诊断消息的语言

`git/exec.rs` 会检查 git 的 stderr 来给出针对性提示（`failure`），并判断后台命令是否因为无法向用户询问凭据 / 口令 / host key 而失败、需要重新在终端运行（`wants_terminal`）。这些判断针对英文文本，因此凡是会捕获 stderr 的 git 命令都固定诊断语言为 `LC_MESSAGES=C` 并清空 `LANGUAGE`（GNU gettext 里 `LANGUAGE` 优先级更高）。

- 不用 `LC_ALL=C`：它同时改变 `LC_CTYPE`/`LC_COLLATE`，会改变非 ASCII 路径的 quoting 和 ref 排序，而这些输出会被解析。这里只改消息语言，字符与排序行为保持用户设置。
- 把终端交给编辑器 / hook 的交互式命令（`git_interactive`、`git_with_editors`）保持用户 locale 不变，编辑器界面语言不受影响；这些命令失败时同样会捕获 git 的 stderr（经由 pty，git 仍认为 stderr 是终端、hook/编辑器照常工作）并在错误详情里显示 git 的原始诊断与针对性提示，而不是只有退出码（`revert --no-commit`、merge、checkout 等）。此时诊断按用户 locale 显示（可能为中文），不做英文固定，以免改变编辑器 / hook 的语言环境。pty 的 slave 描述符只在子进程里 dup2 到 stderr，父进程 spawn 后立即关闭，否则读线程等不到 EOF 会挂住事件循环（`git worktree prune` 曾因此卡界面）。
- 若用户显式设置了非 `C` 的 `LC_ALL`，按 POSIX 规则它会覆盖 `LC_MESSAGES`；这种情况下上述提示可能不显示，但命令行为不变。`wants_terminal` 匹配的都是 git credential 与 OpenSSH 的固定字符串（不经过 gettext 翻译），普通失败（push 被拒、主机不存在、仓库不存在）不会被误判为需要终端交互。

### 测试

```bash
cargo test
```

测试位于 `tests/`，通过临时 Git 仓库、命令结果与应用按键断言覆盖行为，例如：

- `keymaps.rs`、`sequence.rs`、`prefix_arg.rs`：菜单定义、多键序列、Ctrl 与前缀参数。
- `git_ops.rs`、`branch_delete.rs`、`discard_files.rs`：Git 操作及仓库状态变化。
- `status_buffer.rs`、`diff_buffer.rs`：章节、hunk、region、暂存/取消暂存、apply/reverse 与 diff 参数作用域。
- `log_buffer.rs`、`log_select.rs`、`refs_buffer.rs`、`blame.rs`、`smerge.rs`：日志、选择、引用、blame 与冲突交互。
- `completion.rs`、`history.rs`、`transient_args.rs`、`transient_values.rs`、`options.rs`、`wip.rs`：补全、历史、参数持久化、配置及 WIP 行为。
- `run.rs`、`status_jump.rs`：run/ediff/mergetool 命令与进程日志、状态跳转与 imenu。
- `help.rs`：命令行 `--help`/`--version` 的输出与退出码、优先级、路径参数不受影响，以及在非仓库目录启动时不再报 git 的 `rev-parse` 错误、首屏显示无仓库提示。
- `isearch.rs`：`C-s`/`C-r` 在 status/refs/log 内的匹配、跳转、循环、清除与切换 buffer 时的状态。

这里描述的是现有测试覆盖范围，不是对 Magit 全等的保证，也不代表所有平台已经验证。共享 fixture 与 `press`/`press_all` helper 集中在 `tests/common/mod.rs`，新增测试请直接复用；测试仓库由 `git_init()` 固定为 `master` 分支，不依赖机器的 `init.defaultBranch`。

## Magit 兼容范围与已知限制

xagit 参考 Magit 的键位、transient 菜单与 Git 参数语义；apply、多键参数、Ctrl 按键、`k` 丢弃、section/hunk/region 操作以及 bisect/worktree/submodule/notes/patch 均有实现，不应视为未支持占位。兼容不意味着 Emacs 界面和全部边界行为完全相同：

- `c` 菜单的提交消息用内建的 COMMIT_EDITMSG 缓冲区（C-n/C-p、C-c C-c）替代 Emacs 的 with-editor 会话；`git notes` 编辑、分支描述、patch 封面也在内建文本缓冲区里编辑并写回。rebase 的 reword/squash/edit 消息、`r w`、fixup/cherry-pick/revert `--edit` 等由 git 在序列执行中回调的编辑器也由内建缓冲区接管（类似 with-editor：git 命令在后台线程运行、输出捕获，编辑器脚本通过临时目录与 xagit 握手，事件循环非阻塞轮询，不占用终端），多个消息依次编辑；这些消息缓冲区与 `c` 菜单一样支持 `M-p`/`M-n` 按非注释块移动、`M-k` 删除整块（`C-k` 删除整行，均不看光标列）、`C-/`/`C-_` 撤销（连续输入算一步，最多保留 200 步），并以 `行:列/总行数` 显示、高亮输入位置与所在的非注释块。`m e` 的合并消息用提示行输入；各 sequencer 的 `--continue` 沿用 git 默认静默行为。rebase todo 在内建的 `git-rebase-mode` 缓冲区里编辑。编辑器退出后返回 TUI。
- `e` 在有未解决冲突时提供内建的 A/B/both 冲突解决视图（见上），其余情况用文本 diff 替代 Ediff，支持文件、暂存/未暂存、revision、commit、stash 等比较；`E s` 用 `git add -p` 替代 Ediff 的选择性暂存，`E m`/`E M`/`E t` 用 `git mergetool` 替代 Ediff 的冲突解决会话，效果取决于本机配置的 merge 工具，不等同于 Emacs 的三方 Ediff（内建视图只覆盖"选边/两者都留"，不做逐行合并编辑）。
- 部分命令用统一文本视图替代 Magit 专用 buffer，不能据此推断完全没有结构化视图：项目已有专门的 status、diff、log、refs、blame 等模块。`!` 的 shell 命令与 `E t` 的 `git mergetool --gui` 同步捕获输出显示在文本视图，而不是 Magit 的异步 process buffer；`E m`/`E M` 与 `E s` 会把终端交给 merge 工具或 `git add -p`，`gitk`、`git gui` 等图形程序只在后台启动，不会嵌入 TUI。
- refs 候选、最近提交列表及提示行输入与 Magit 的历史/log 选择交互不同。例如部分 rebase 操作从最近 30 个提交中选择，cherry 搬移可输入 commit 或 `A..B` 区间。
- `D`/`L` 用于当前视图参数调整，按 `g` 刷新；现有测试断言 diff/log 参数修改只影响所显示的 buffer，新视图仍使用默认参数。旧的"运行内所有 diff/log 共享参数"说明不适用于当前实现。
- stash 采用原生 `git stash`，而 Magit 有自己的 stash 构造逻辑；现有测试不能证明所有场景的净效果一致，尚未通过全面的真实差分验证。
- 状态视图的文件状态仍来自 `git status --porcelain` 的 CLI 输出，而不是 libgit2 的状态 API；只有高频只读查询走进程内查询层，差异/日志文本、写操作与远程操作仍由 git CLI 执行。

## 贡献

欢迎在 [Issues](https://github.com/sigmaxue/xagit/issues) 提交问题或通过 Pull Request 改进代码和文档。报告问题时请提供复现步骤、Git/Rust 版本、终端环境以及相关错误输出；不要附带凭据或私有仓库敏感信息。

代码改动请补充对应的 `tests/` 回归用例并运行 `cargo test`；涉及键位或行为的变更请同步更新 README。提交前可用 `git diff --check` 检查空白问题。

## 致谢

感谢 [Magit](https://github.com/magit/magit) 提供的操作设计与键位参考，以及 Rust、[crossterm](https://github.com/crossterm-rs/crossterm)、[git2-rs](https://github.com/rust-lang/git2-rs) 和 libgit2 社区。xagit 是独立实现，不是 Magit 官方项目。

## 许可证

`Cargo.toml` 声明许可证为 `GPL-3.0-or-later`（GNU GPL v3.0 或更高版本）。当前仓库未包含独立的 `LICENSE`/`COPYING` 许可证全文文件；此处记录已声明的元数据，不补造许可证文件。
