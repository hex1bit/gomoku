# 03 · 功能 1–15 设计

每项给出：**用户故事 → UI/交互 → 数据结构 → 关键流程**。

---

## 全局：状态机

```
              ┌──────────────┐  Q
              │   MainMenu   ├────────► quit
              └──────┬───────┘
              新局/继续
                    ▼
              ┌──────────────┐  Q  ┌─────────┐
              │   InGame     ├────►│ Confirm │──Y──► quit
              │              │     └────┬────┘
              │  ↑↓←→ Enter  │          │N
              │  U Undo      │◄─────────┘
              │  R Restart   │
              │  H Hint      │
              │  S Save      │
              │  L Load      │
              │  Esc → Menu  │
              └──────┬───────┘
                胜/负/和
                    ▼
              ┌──────────────┐
              │  GameOver    │  Enter=新局  Tab=进入复盘  Q=退回菜单
              └──────┬───────┘
                  Tab
                    ▼
              ┌──────────────┐
              │  Replay      │  ←/→ 步进  Home/End  Esc 返回
              └──────────────┘
```

`AppState` 枚举：

```rust
enum AppState {
    MainMenu(MenuCursor),
    InGame(GameSession),
    GameOver(GameSession),
    Replay { session: GameSession, ply: usize },
    DifficultyMenu, RuleMenu, BoardSizeMenu, ThemeMenu,
    SaveDialog(String), LoadDialog(Vec<SaveSlot>),
    QuitConfirm,
}
```

---

## 1. 悔棋 / Undo

**用户故事**：我作为黑方，下错一手，按 U 撤销「我的最近一手 + AI 的回应」。

**数据结构**：

```rust
struct History {
    moves: Vec<MoveRecord>,
    ply_index: usize,    // 用于复盘
}
struct MoveRecord {
    coord: Coord,
    stone: Stone,
    captured_state: ()   // 五子棋无吃子，留空；为对称
}
```

**逻辑**：

```text
on Undo:
    if state != InGame: ignore
    if history.len() < 2 and !ai_present: ignore
    pop one move (human side) and one move (ai side, if exists)
    for each popped move m:
        board.clear(m.coord)
        incremental.unplay(...)
        neighbour_mask.unplay(...)
    current_side = Black
    last_move = history.last().map(|m| m.coord)
    redraw

# PVP 模式：单步撤销。
```

**边界**：游戏结束后允许 undo（撤回胜负）；连续按 U 一直回到开局。

---

## 2. 难度选择

```rust
enum Difficulty {
    Easy,     // depth=2, 时间 200ms, 在前 N 个候选中均匀随机
    Normal,   // depth=4, 时间 800ms
    Hard,     // depth=6+, 时间 2500ms, VCF 深度 12
    Custom { depth: i8, time_ms: u32, vcf_depth: i8, randomness: f32 },
}

impl Difficulty {
    fn limits(&self) -> SearchLimits;
    fn randomness(&self) -> f32;   // 0.0 = 纯最大化, 1.0 = 完全随机
}
```

**Easy 随机**：从 `top_k=5` 候选里按权重 `score^2` 抽样；偶尔故意不应活三（10% 概率），降低棋力让新手赢。

**菜单 UI**（terminal 选单）：

```
─── 选择难度 ───
> Easy   （新手）
  Normal （日常）
  Hard   （硬核）
  Custom...
```

---

## 3. 先手选择 / 开局

```rust
enum OpeningRule {
    Free,                   // 任意先手
    Swap2 { phase: u8 },    // 标准 Swap2 三手开局
}

enum FirstMove { Human, AI }
```

**开局菜单**：执黑 / 执白 / Swap2。

**Swap2 流程**：
1. P1 摆三子（黑黑白），按 Enter 提交。
2. P2 选：执黑续手 / 执白续手 / 再摆两子（黑白）。
3. 若选第三种，P1 再选黑或白。

进入 `InGame` 后照常。

---

## 4. PVP / PVE / EVE

**抽象**：`Player` trait 已经存在；`GameLoop<P1, P2>` 泛型。

CLI/菜单：

```
─── 模式 ───
> 人 vs AI
  人 vs 人
  AI vs AI （观战）
```

**EVE 观战**：每步后等待 `Space` 单步前进；按 `A` 切自动模式（每步 sleep 300ms）；按 `S` 调速。可用于回归对弈测试。

实现：

```rust
match mode {
    Pve  => GameLoop::new(HumanPlayer::new(ui), AiPlayer::new(diff)),
    Pvp  => GameLoop::new(HumanPlayer::new(ui), HumanPlayer::new(ui)),
    Eve  => GameLoop::new(AiPlayer::new(diff_a), AiPlayer::new(diff_b)),
}
```

UI 区分：当前轮到哪方时高亮其名字。

---

## 5. 禁手规则开关（标准五子棋 / Renju）

只对 `Stone::Black` 应用。

```rust
fn check_forbidden(board: &Board, r, c) -> Option<ForbiddenKind> {
    // 假设此时还没真正落子，临时 set
    board.set(r, c, Black);
    let result =
        if check_overline(board, r, c)              { Some(Overline) }
        else if count_open_fours(board, r, c) >= 2  { Some(DoubleFour) }
        else if count_open_threes(board, r, c) >= 2 { Some(DoubleThree) }
        else                                        { None };
    board.clear(r, c);
    result
}
```

**注意**：双三需要进一步判定「合法三」（即落下后能继续形成活四）。这块用经典递归实现，建议参考 Renju 国际规则的 5.3 节。

**集成**：在 `try_play` 中按 `RuleSet`：

```rust
match (rule, side) {
    (Standard, Black) => if let Some(k) = check_forbidden(b, r, c) {
        return MoveResult::Forbidden(k);
    },
    _ => {}
}
```

UI 提示：禁手点用 ✕ 红色显示（仅在玩家是黑方且开启禁手时实时计算所有空点的禁手 mask；用增量缓存）。

---

## 6. AI 提示 / Hint

**用户故事**：黑方苦思无解，按 H，AI 给出当前局面下黑方的最佳着，并显示评分。

**实现**：

```text
on Hint:
    if state != InGame || current_side != Human: ignore
    info = search(board, incr, tt, current_side, limits=Normal)
    ui.show_hint(info.best, info.score, info.pv)
    cursor.move_to(info.best)
```

UI：在该格闪烁绿色边框 1.5s；状态栏显示 `推荐: H8  评分:+450  深度:4`。

---

## 7. 复盘 / Replay

**进入条件**：游戏结束后按 Tab；或主菜单加载存档后按 R。

**数据**：复用 `History`，加上 `ply: usize`（当前光标）。

**渲染**：以历史前 `ply` 步为准重建棋盘（或用「应用-撤销」队列），最后一步高亮。

```text
key handlers in Replay:
    Right / l : ply = min(ply+1, len)
    Left  / h : ply = max(ply-1, 0)
    Home      : ply = 0
    End       : ply = len
    Space     : 自动播放（每 0.6s 一步）
    Esc       : 返回 GameOver
```

---

## 8. 存档 / 读档（SGF-lite）

**目录**：`$XDG_DATA_HOME/gomoku/saves/` 或 `~/.local/share/gomoku/saves/`。

**文件格式**（人类可读）：

```
# gomoku save v1
size=15
rule=freestyle
players=human:Black,ai-normal:White
result=ongoing      # 或 black-win / white-win / draw
moves=H8 H9 I8 I9 ...   # 字母列 + 数字行
```

`H8` 表示列=H（=8）、行=8。

**API**：

```rust
fn save_to(path: &Path, session: &GameSession) -> io::Result<()>;
fn load_from(path: &Path) -> io::Result<GameSession>;
```

**菜单**：S 弹出文件名输入；L 弹出最近 10 个存档列表。

---

## 9. 字母列 / 棋谱坐标

横轴：`A B C D E F G H I J K L M N O`（跳过 I 是国际标准；本项目可保留 I 以贴合 15 路简化习惯——文档中明确说明）。
纵轴：`1..=15`，从下往上（标准）。

UI 渲染：

```rust
fn col_label(c: u8) -> char { (b'A' + c) as char } // 或跳过 I
fn row_label(r: u8) -> u8   { N - r }              // 反向显示
```

CLI 选项 `--coord-style numeric|letter`，默认 letter。

---

## 10. 思考耗时 / 深度显示

`SearchInfo` 在每个 ID 完成时回调到 UI 状态栏：

```
AI 思考中...  深度=5  节点=84,231  评分=+312  用时=0.8s
```

当 AI 走子完成后，固定显示一条「上手分析」：

```
AI: K10  深度 6  评分 +1200  耗时 1.2s  PV: K10 K11 J11 J10 H8
```

---

## 11. 铃声 / 音效

终端 BEL：`\x07`。

```rust
struct AudioCfg { enabled: bool, on_move: bool, on_win: bool }

fn beep() { let _ = write!(stdout, "\x07"); }
```

CLI `--bell`/`--no-bell`。胜利时连响 3 下并加 200ms 间隔。

---

## 12. 主题 / 颜色

```rust
struct Theme {
    name: &'static str,
    grid: Color,
    black_stone: Color,
    white_stone: Color,
    last_mark: Color,
    cursor_bg: Color,
    forbidden_mark: Color,
    info_title: Color,
}

const THEMES: &[Theme] = &[ DEFAULT, DARK, LIGHT, HIGH_CONTRAST, NO_COLOR ];
```

CLI `--theme dark|light|hc|nocolor`；菜单 T 切换。

`NO_COLOR` 主题完全不发 SGR 序列，用 `─ │ ┼ ● ○ +` 文字区分；满足 `NO_COLOR` 环境变量约定。

---

## 13. 棋盘大小 / 胜利长度

```rust
struct BoardCfg { size: u8, win_len: u8, opening: OpeningRule, rule: RuleSet }
```

支持组合：

| size | win_len | 说明 |
|---|---|---|
| 9   | 5 | 入门 |
| 13  | 5 | 快速 |
| 15  | 5 | 标准 |
| 19  | 5 | 围棋盘五子 |
| 自定义 | 3..=6 | 极端测试 |

**所有依赖 N=15 的常量必须运行时化**：`Board::new(size)` 要重建静态 `LINES`。

但「LINES 列表」每个 size 只算一次，缓存到 `OnceLock<HashMap<u8, Vec<LineDesc>>>`。

---

## 14. 鼠标支持

`crossterm`：

```rust
execute!(stdout, EnableMouseCapture)?;
match event::read()? {
    Event::Mouse(MouseEvent { kind: MouseEventKind::Down(MouseButton::Left), column, row, .. }) => {
        if let Some(coord) = screen_to_board(column, row) {
            handle_click(coord);
        }
    }
    Event::Mouse(MouseEvent { kind: MouseEventKind::Moved, column, row, .. }) => {
        if let Some(coord) = screen_to_board(column, row) {
            cursor = coord; redraw_partial();
        }
    }
    _ => {}
}
```

退出前 `DisableMouseCapture`。

`screen_to_board(x, y)`：基于 `BX, BY, CW` 反算；返回 `Option<Coord>`，越界返回 None。

CLI `--no-mouse` 关闭。

---

## 15. 统计持久化

**文件**：`$XDG_CONFIG_HOME/gomoku/stats.json`，结构：

```json
{
  "version": 1,
  "totals": {
    "pve": { "win": 12, "loss": 7, "draw": 1 },
    "pvp": { "p1_win": 3, "p2_win": 2 },
    "eve": { "black_win": 50, "white_win": 48, "draw": 2 }
  },
  "by_difficulty": {
    "Easy":   { "win": 10, "loss": 1, "draw": 0 },
    "Normal": { "win": 2,  "loss": 4, "draw": 1 },
    "Hard":   { "win": 0,  "loss": 2, "draw": 0 }
  },
  "last_played": "2026-05-25T10:14:00Z",
  "longest_win_streak": 4
}
```

**API**：

```rust
struct Stats { ... }
impl Stats {
    fn load() -> Self;             // 不存在则空
    fn save(&self) -> io::Result<()>;
    fn record(&mut self, mode: Mode, diff: Option<Difficulty>, outcome: GameOutcome);
}
```

主菜单显示：

```
─── 统计 ───
PVE 战绩:  12 胜 / 7 负 / 1 平
当前连胜:  3
最长连胜:  4
```

---

## 全局菜单一览

```
键           动作（InGame）
↑↓←→         移动光标
Enter/Space  落子 / 确认
U            悔棋
R            重开（弹出确认）
H            AI 提示（仅人类回合）
S            保存
L            读档
T            切主题
M            主菜单
Q            退出（弹出确认）
Tab          切到信息子面板
```

---

## CLI 参数总览

```
gomoku [OPTIONS]
  --mode pve|pvp|eve                  默认 pve
  --difficulty easy|normal|hard       默认 normal
  --first human|ai                    默认 human
  --rule freestyle|standard           默认 freestyle
  --size 9|13|15|19                   默认 15
  --win-len 5                         默认 5
  --opening free|swap2                默认 free
  --theme default|dark|light|hc|nocolor
  --coord-style letter|numeric        默认 letter
  --bell / --no-bell
  --mouse / --no-mouse
  --tt-mb 64
  --time-ms 800
  --max-depth 8
  --seed <u64>                         AI 随机种子（Easy 可复现）
  --load <path>                        启动时加载存档
```
