# coclock

`coclock` 是一个使用 Rust 和 [Ratatui](https://ratatui.rs/) 编写的动态终端时钟。
六位数字中的每一位都由 4×6 个微型模拟时钟组成。为了保证终端内的可读性，
画面省略圆形钟面，只保留 144 个指针单元、288 根会转动的指针。

灵感来自 Hyperplexed 的视频
[It's literally a clock made of tiny clocks](https://www.youtube.com/watch?v=VUSCH7nQGIM)，
以及视频中展示的 [EntropyReversed 原作](https://codepen.io/EntropyReversed/pen/QwybYEJ)。

## 功能

- 当前时间，支持 12 / 24 小时制
- 从 `00:00:00` 开始的正计时器
- 可调预设时间的倒计时器
- 使用 `z` 切换、仅隐藏标题与界面提示的专注模式
- 可置于时钟上方或下方的文学时钟
- 支持 IANA 时区和夏令时的世界时钟栏
- 可持久保存的轻量 TODO 面板
- 可绑定 TODO、自动进入休息并累计专注次数的番茄钟
- 番茄钟开始、休息和整轮完成提示音
- 平滑、仅顺时针的指针动画
- 支持五档粗细的 Braille 点阵指针
- 秒数、渲染器、数字间距和非活动指针显示设置
- 五个内置主题及 JSON 自定义主题
- 用户级 JSON 配置及运行时设置自动保存
- 自动适配终端大小的紧凑线稿模式

## 运行

需要 Rust 1.85 或更新版本：

```console
cargo run --release
```

常用启动方式：

```console
# 从正计时模式启动
cargo run --release -- --mode stopwatch

# 从 25 分钟倒计时启动
cargo run --release -- --mode countdown --countdown 25m

# 把番茄钟临时改为专注 50 分钟、休息 10 分钟
cargo run --release -- --pomodoro 50m --pomodoro-break 10m

# 本次运行关闭番茄钟提示音
cargo run --release -- --no-sound

# 使用自定义主题；加载成功后会自动启用
cargo run --release -- --theme-file themes/example.json

# 使用最粗的点阵指针启动（可选 1–5，默认 1）
cargo run --release -- --hand-thickness 5

# 开启文学时钟，放在上方，每 15 秒轮换一次摘录
cargo run --release -- --literary-clock --literary-position top --literary-refresh 15s

# 开启世界时钟并放在主时钟上方
cargo run --release -- --world-clock --world-clock-position top

# 隐藏秒数，强制使用紧凑模式和宽间距
cargo run --release -- --hide-seconds --renderer compact --digit-spacing wide

# 使用指定配置文件，或完全禁用配置加载与自动保存
cargo run --release -- --config ./coclock.json
cargo run --release -- --no-config
```

倒计时参数支持 `90s`、`5m30s`、`1h30m`、`25:00` 和 `01:30:00` 等格式，
最大值为 `99:59:59`。

## 快捷键

| 按键 | 操作 |
| --- | --- |
| `m` | 循环切换时钟、正计时、倒计时、番茄钟 |
| `1` / `2` / `3` / `4` | 直接切换至时钟 / 正计时 / 倒计时 / 番茄钟 |
| `Space` | 暂停或继续当前模式 |
| `r` | 重置计时器；时钟模式下重播开场动画 |
| `n` | 开关番茄钟提示音 |
| `←` / `→` | 倒计时停止时移动六位数字编辑光标 |
| `↑` / `↓` | 按当前选中位的权重增加 / 减少 1 |
| `z` | 开关专注模式 |
| `x` | 打开 TODO 面板 |
| `c` | 快速完成主界面当前展示的 TODO |
| `a` | 开关指针动画 |
| `b` | 循环切换点阵指针粗细（1–5 档） |
| `s` | 显示 / 隐藏时钟模式的秒数 |
| `v` | 循环切换自动 / Braille / 紧凑渲染器 |
| `d` | 循环切换紧密 / 普通 / 宽数字间距 |
| `i` | 显示 / 隐藏非活动指针 |
| `f` | 切换 12 / 24 小时制 |
| `t` | 切换主题 |
| `w` | 开关世界时钟 |
| `o` | 把世界时钟切换到上方 / 下方 |
| `l` | 开关文学时钟 |
| `p` | 把文学摘录切换到时钟上方 / 下方 |
| `[` / `]` | 降低 / 提高文学摘录的刷新间隔档位 |
| `?` | 显示帮助 |
| `q` / `Esc` | 退出 |

专注模式只精简显示内容，不会屏蔽快捷键。进入后仍可用 `x` 打开 TODO 面板，或用
`l`、`w` 等按键开关文学时钟和世界时钟；再次按 `z` 才会恢复完整界面。

切换模式时，尚未完成的计时器会自动暂停并保留进度。倒计时到达零后停在
`00:00:00`，按 `Space` 可按原预设重新开始，按 `r` 可恢复预设但不启动。
倒计时停止时会高亮当前编辑位；默认选中分钟个位，左右键在 `HH:MM:SS` 六位
之间循环移动，上下键修改所选位置。

## 全局配置与自动保存

首次正常启动时，程序会自动创建用户级 JSON 配置文件：

- Windows：`%APPDATA%\coclock\config.json`
- macOS：`~/Library/Application Support/coclock/config.json`
- Linux：`$XDG_CONFIG_HOME/coclock/config.json`，未设置时使用
  `~/.config/coclock/config.json`

也可以使用 `--config <路径>` 加载另一个配置文件；文件不存在时会自动生成。
`--no-config` 会在本次运行中忽略全局配置并关闭自动保存。配置、CLI 与内置默认值
的优先级为：`CLI 参数 > JSON 配置 > 内置默认值`。CLI 覆盖默认只对本次运行有效；
如果随后通过快捷键修改了同一个设置，则快捷键产生的新值会写入配置。

默认配置如下，字段可以省略，省略的字段使用内置默认值：

```json
{
  "twelve_hour": false,
  "animation": true,
  "hand_thickness": 1,
  "theme": "tokyo-night",
  "theme_file": null,
  "use_custom_theme": false,
  "mode": "clock",
  "countdown_seconds": 300,
  "pomodoro_seconds": 1500,
  "pomodoro_break_seconds": 300,
  "sound_enabled": true,
  "literary_clock": false,
  "literary_position": "bottom",
  "literary_refresh_seconds": 30,
  "literary_source": null,
  "world_clock": {
    "enabled": false,
    "position": "bottom",
    "zones": [
      { "label": "HONG KONG", "timezone": "Asia/Hong_Kong" },
      { "label": "TOKYO", "timezone": "Asia/Tokyo" },
      { "label": "LONDON", "timezone": "Europe/London" },
      { "label": "NEW YORK", "timezone": "America/New_York" }
    ]
  },
  "layout": {
    "show_seconds": true,
    "renderer": "auto",
    "digit_spacing": "normal",
    "show_inactive_hands": true
  },
  "todos": [],
  "fps": 30
}
```

`theme_file` 和 `literary_source` 可以使用绝对路径，也可以使用相对于配置文件所在
目录的路径。启用 `use_custom_theme` 时必须同时提供 `theme_file`。程序会严格检查
未知字段以及时间、帧率和指针粗细的取值范围，并在进入 TUI 前报告错误。

运行期间，以下更改会立即自动保存：时间制、动画、指针粗细、主题、显示模式、音效、
倒计时预设、TODO 列表、世界时钟的开关和位置、全部显示布局选项，以及文学时钟
的开关、位置和刷新频率。计时器当前进度、暂停状态、专注模式和帮助面板不会保存。

## TODO

按 `x` 打开轻量 TODO 面板。任务直接保存在全局配置的 `todos` 数组中，新增、完成、
恢复或删除后都会立即写入磁盘。主界面底部会展示第一项未完成任务和剩余数量；任务
完成后会记录本地完成时间并自动移出活动列表，按 `Tab` 可切换到归档视图查看。

无需打开面板也可以按 `c` 直接完成摘要中展示的任务。完成后会自动展示下一项；如果
已经没有未完成任务，则该按键不会执行任何操作。

| TODO 面板按键 | 操作 |
| --- | --- |
| `a` | 开始输入新任务 |
| `f` | 为所选任务立即开始番茄钟 |
| `Tab` | 切换进行中 / 归档视图 |
| `Enter` | 保存正在输入的任务 |
| `Esc` | 取消输入；未输入时关闭面板 |
| `↑` / `↓` 或 `k` / `j` | 循环选择任务 |
| `Space` | 完成活动任务；归档视图中恢复所选任务 |
| `d` / `Delete` | 删除所选任务 |
| `x` | 关闭面板 |

最多可以保存 100 项任务，每项不超过 80 个字符。输入任务时，字符按键由 TODO
编辑器独占，不会误触发主题、布局或退出等全局快捷键。

每项任务还会保存累计番茄次数，例如：

```json
{
  "text": "完成 coclock 文档",
  "done": true,
  "pomodoros": 3,
  "completed_at": "2026-08-16T18:30:00+08:00"
}
```

`completed_at` 使用带时区的 RFC 3339 格式。旧配置中没有 `pomodoros` 字段的任务
会自动从 `0` 开始；原有已完成任务即使没有完成时间也能正常进入归档，并显示为
时间不可用。

## TODO 番茄钟

在 TODO 面板中选中一项未完成任务并按 `f`，程序会关闭面板、切换到番茄钟模式并
立即开始计时。标题区域会显示当前阶段和绑定的任务名称；`Space` 暂停或继续，`r`
恢复到完整专注时长但不自动启动。正在运行专注或休息倒计时的绑定任务不能被删除；
此时按删除会在 TODO 面板底部显示操作提示。暂停或重置后可以删除，删除时会同时
解除番茄钟绑定。

一轮番茄钟依次经过以下阶段：

1. 开始专注时播放确认音。
2. 默认 25 分钟专注归零后累计一次 `pomodoros`，播放休息音并自动开始 5 分钟休息。
3. 休息归零后播放完成音并停在 `00:00:00`；按 `Space` 可开始下一轮。

专注和休息时长分别由 `pomodoro_seconds`、`pomodoro_break_seconds` 控制，也可以用
`--pomodoro 25m --pomodoro-break 5m` 临时覆盖。番茄次数会立即写入配置，但任务不会
被自动标记为完成。按 `n` 可以开关声音并自动保存，也可用 `--sound` / `--no-sound`
覆盖本次运行设置；音频设备不可用时程序会静默继续运行。

三段 OGG 音效来自 Kenney 的 [Interface Sounds](https://www.kenney.nl/assets/interface-sounds)：
`confirmation_001` 用于开始、`open_003` 用于休息、`bong_001` 用于结束。资源采用
[CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/)，原始许可说明保存在
[`assets/sounds/LICENSE-KENNEY.txt`](assets/sounds/LICENSE-KENNEY.txt)。

## 世界时钟

世界时钟默认关闭，按 `w` 开关、按 `o` 切换到主时钟上方或下方。启动时也可以
使用 `--world-clock`、`--no-world-clock` 和 `--world-clock-position top|bottom`
临时覆盖配置。

城市列表在全局配置的 `world_clock.zones` 中设置，最多支持 8 项：

```json
"world_clock": {
  "enabled": true,
  "position": "bottom",
  "zones": [
    { "label": "SHANGHAI", "timezone": "Asia/Shanghai" },
    { "label": "BERLIN", "timezone": "Europe/Berlin" },
    { "label": "LOS ANGELES", "timezone": "America/Los_Angeles" }
  ]
}
```

`timezone` 使用 IANA 时区名称，因此伦敦、纽约等地区会按照对应日期自动处理夏令时，
不需要手动修改 UTC 偏移。世界时钟沿用主时钟的 12/24 小时制及秒数显示设置；日期
同时显示，便于识别跨日时区。专注模式会保留已经启用的世界时钟。

## 显示布局

布局设置可以通过快捷键即时修改并自动保存：

- `show_seconds`：时钟模式使用四位 `HH:MM` 或六位 `HH:MM:SS`；计时器始终保留秒数
- `renderer`：`auto` 根据终端尺寸选择，`braille` 或 `compact` 强制指定渲染方式
- `digit_spacing`：`tight`、`normal` 或 `wide`
- `show_inactive_hands`：显示或隐藏数字轮廓之外的待机指针

对应的 CLI 参数为 `--show-seconds` / `--hide-seconds`、
`--renderer auto|braille|compact`、`--digit-spacing tight|normal|wide`，以及
`--show-inactive-hands` / `--hide-inactive-hands`。

## 主题

内置主题：

- `tokyo-night`（默认）
- `catppuccin-mocha`
- `gruvbox`
- `nord`
- `dracula`

可通过 `--theme <名称>` 指定内置主题，或使用 `--theme-file <路径>` 加载 JSON
主题。自定义主题会自动成为启动主题，并加入运行时的 `t` 主题循环。

JSON 中的颜色必须使用 `#RRGGBB` 格式，字段不可缺少或拼错：

```json
{
  "name": "Sakura Dusk",
  "background": "#18141f",
  "inactive": "#493d57",
  "primary": "#f29ab2",
  "secondary": "#c3a6ff",
  "foreground": "#f4eaf2",
  "muted": "#88778f",
  "accent": "#ffc4d6"
}
```

字段含义：

- `background`：终端背景
- `inactive`：不参与当前数字的指针
- `primary` / `secondary`：两根活动指针
- `foreground`：主要文字
- `muted`：次要文字
- `accent`：标题和紧凑模式强调色

仓库提供了可直接使用的 [`themes/example.json`](themes/example.json)。无效配置会在
进入 TUI 前给出包含文件路径和字段名的错误。

## 文学时钟

文学时钟默认关闭。启用后，它会根据当前本地时间选择一段明确提到该时刻的文学
摘录，同时显示作品名和作者；时间短语使用当前主题的强调色文字和粗体进行高亮。
如果标注短语无法在正文中直接匹配，它会作为高亮标签显示在摘录前。专注模式只
隐藏界面提示，不会隐藏已经启用的文学摘录。

内置语料来自 [`litclock_annotated.md`](litclock_annotated.md)，包含 3626 条摘录，
覆盖 1432 个分钟。缺少精确语料的 8 个分钟不会借用相邻时间，而是显示不含时间的
占位句“此刻，书页暂时保持沉默。”。刷新间隔决定同一分钟存在多条摘录时多久轮换
一次。

启动配置：

```console
# 默认显示在下方，每 30 秒轮换
cargo run --release -- --literary-clock

# 显示在上方，每分钟轮换
cargo run --release -- --literary-clock --literary-position top --literary-refresh 1m

# 使用另一份同格式语料
cargo run --release -- --literary-clock --literary-source path/to/quotes.md
```

外部语料每行使用六个管道分隔字段：

```text
HH:MM|时间短语|摘录|作品名|作者|分级
```

程序会忽略空行和非数据说明行；格式错误、无有效条目或刷新间隔为零时，会在进入
TUI 前报告具体错误。运行时按 `l` 开关、按 `p` 切换上下位置，并用 `[` / `]`
在 `5s、15s、30s、1m、5m、15m` 六个刷新档位间切换。

## 终端要求

推荐使用支持 UTF-8、真彩色和 Braille 字符的现代终端，并将窗口调整到至少
`88 × 15`。`auto` 渲染器会在较小窗口中切换为紧凑线稿模式，也可以通过配置或
`v` 键强制指定渲染器。程序使用备用终端屏幕，正常退出或发生 panic 时都会恢复
光标和终端模式。

大尺寸 Braille 模式的指针粗细可通过 `--hand-thickness <1-5>` 设置，默认值为
`1`；运行时按 `b` 可在五档之间循环。紧凑线稿模式使用终端字体的粗体字形，不受
该设置影响。

Linux 下 Rodio/CPAL 需要 ALSA 开发文件；Debian/Ubuntu 可安装 `libasound2-dev`，
Fedora 可安装 `alsa-lib-devel`。Windows 和 macOS 使用系统音频后端。

## 验证

```console
cargo fmt --check
cargo test
cargo clippy --all-targets -- -D warnings
```

## License

MIT
