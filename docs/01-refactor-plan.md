# 01 · 重构总体方案

## 0. 背景

当前实现集中在单文件 `src/main.rs`（约 490 行），混合了棋盘表示、规则、评估、搜索、终端 UI、主循环六大职责。带来三类问题：

1. **可维护性差**：UI 改动会触发整体重编译；评估/搜索难以单独基准化。
2. **性能瓶颈**：`evaluate_board` 在每个 minimax 叶子节点都重建所有 `Vec<u8>` 行/列/对角线；`get_candidates` 全盘扫描；无置换表、无增量评估、无时间控制。
3. **缺特性扩展点**：没有 trait 抽象的"玩家"，无法插入 PVP / EVE / 不同搜索算法；无规则可插拔，禁手/胜利长度都硬编码。

---

## 1. 目标

- **职责单一**：每个模块只做一件事，类型边界清晰。
- **可测试**：纯函数（规则、评估、搜索）100% 可单测；UI 通过抽象层与逻辑解耦，可被脚本驱动。
- **可基准化**：`benches/` 用 `criterion` 跑搜索/评估，回归可量化。
- **可扩展**：玩家、规则、UI 后端都通过 trait 注入。
- **保持二进制兼容**：`cargo run` 仍然给出相同/更好的终端体验，无外部新依赖（除 `criterion` 仅 dev-dep）。

---

## 2. 模块划分

```
gomoku/
├── Cargo.toml
├── benches/
│   ├── eval_bench.rs        # 评估函数基准
│   └── search_bench.rs      # AI 搜索基准（固定开局集）
├── tests/
│   ├── rules.rs             # 黑白手胜负 / 禁手集成测试
│   ├── eval.rs              # score_line / pattern 单测
│   └── search.rs            # tactical puzzles（必胜/必防）
├── src/
│   ├── main.rs              # 入口，仅做：解析 CLI → 选 UI → 跑 GameLoop
│   ├── lib.rs               # 重新导出 pub api（便于 tests/benches 引用）
│   ├── cli.rs               # clap-less 手写 args 解析（保持零额外依赖）
│   ├── board.rs             # Board / Stone / Coord / Move 历史
│   ├── rules.rs             # 胜负判定、禁手判定（freestyle / standard）
│   ├── pattern.rs           # 棋型识别（用于 eval & VCF）
│   ├── eval.rs              # 静态评估（增量 + 全量两套实现）
│   ├── zobrist.rs           # Zobrist hash 表
│   ├── tt.rs                # 置换表
│   ├── search.rs            # iterative deepening + αβ + PVS + TT + VCF
│   ├── player.rs            # trait Player + HumanPlayer + AiPlayer
│   ├── game.rs              # GameState / GameLoop / 事件驱动
│   ├── persist.rs           # 存档（save/load/SGF-lite）+ 统计
│   ├── ui/
│   │   ├── mod.rs           # trait Ui
│   │   ├── tui.rs           # crossterm 实现（增量绘制）
│   │   └── null.rs          # 测试用空 UI
│   └── theme.rs             # 颜色 / 符号集
```

### 模块依赖（自下而上）

```
board ─┬─→ rules ──┐
       ├─→ pattern ─→ eval ─┐
       └─→ zobrist ──→ tt ──┴─→ search ─┐
                                         ├─→ player ─┐
                                         └───────────┴─→ game ─→ ui / persist / cli ─→ main
```

无环。`ui` 不依赖 `search`，`search` 不依赖 `ui`。

---

## 3. 关键类型签名

### 3.1 board.rs

```rust
#[repr(u8)]
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum Stone { Empty = 0, Black = 1, White = 2 }

impl Stone {
    pub fn opp(self) -> Stone;       // panic on Empty
    pub fn idx(self) -> usize;       // 0/1/2
}

pub type Coord = (u8, u8);            // (row, col)，节省内存
pub const DIRS: [(i8, i8); 4];        // 横、竖、↘、↗

#[derive(Clone)]
pub struct Board {
    cells: [Stone; MAX_CELLS],        // MAX_CELLS = MAX_SIZE * MAX_SIZE，一维
    size: u8,
    hash: u64,                        // Zobrist 增量维护
    stones: u16,                      // 已落子计数
}

impl Board {
    pub fn new(size: u8) -> Self;
    pub fn at(&self, r: u8, c: u8) -> Stone;     // 内联
    pub fn set(&mut self, r: u8, c: u8, s: Stone); // 维护 hash + stones
    pub fn clear(&mut self, r: u8, c: u8);
    pub fn size(&self) -> u8;
    pub fn hash(&self) -> u64;
    pub fn iter_lines(&self) -> impl Iterator<Item = LineView<'_>>;  // 静态生成 line index
}

pub struct History {
    moves: Vec<(Coord, Stone)>,       // 用于悔棋 / 复盘
}
```

### 3.2 rules.rs

```rust
pub enum RuleSet { Freestyle, Standard /*带禁手*/ }

pub enum MoveResult { Ok, Win(Stone), Forbidden(ForbiddenKind), OutOfBoard, Occupied }
pub enum ForbiddenKind { DoubleThree, DoubleFour, Overline }

pub fn check_win_at(b: &Board, r: u8, c: u8, s: Stone) -> bool;
pub fn check_forbidden(b: &Board, r: u8, c: u8) -> Option<ForbiddenKind>;
pub fn try_play(b: &mut Board, r: u8, c: u8, s: Stone, rule: RuleSet) -> MoveResult;
```

### 3.3 pattern.rs

```rust
pub enum Pattern { Five, LiveFour, DeadFour, LiveThree, DeadThree, LiveTwo, DeadTwo, None }

/// 在指定方向上以 (r,c) 为端点扫描，返回该方向上 player 的最大棋型。
pub fn pattern_at(b: &Board, r: u8, c: u8, dir: (i8,i8), s: Stone) -> Pattern;

/// 高层：(r,c) 落 s 后，4 方向上各得到的 Pattern 数组。
pub fn patterns_around(b: &Board, r: u8, c: u8, s: Stone) -> [Pattern; 4];
```

### 3.4 eval.rs

```rust
pub const SCORE: [i32; PATTERN_COUNT];      // 静态分表
pub const WIN: i32 = 10_000_000;

/// 全量评估（仅供测试 / 开局），O(N²)。
pub fn evaluate_full(b: &Board, who: Stone) -> i32;

/// 增量评估器：维护「当前总分」，每 set/clear 调一次 O(1)。
pub struct Incremental {
    score_black: i32,
    score_white: i32,
    line_scores: Box<[i32; LINE_COUNT * 2]>, // 每条线、每方
}
impl Incremental {
    pub fn from_board(b: &Board) -> Self;
    pub fn play(&mut self, b: &Board, r: u8, c: u8, s: Stone);
    pub fn unplay(&mut self, b: &Board, r: u8, c: u8, s: Stone);
    pub fn score(&self, who: Stone) -> i32;
}
```

### 3.5 zobrist.rs / tt.rs

```rust
pub struct Zobrist { table: [[u64; 2]; MAX_CELLS] }   // 每格 × {Black,White}
impl Zobrist {
    pub fn global() -> &'static Zobrist;              // OnceLock
    pub fn key_for(&self, idx: usize, s: Stone) -> u64;
}

pub enum Bound { Exact, Lower, Upper }
pub struct TtEntry { pub key: u64, pub depth: i8, pub value: i32, pub bound: Bound, pub best: Option<Coord> }
pub struct Tt { table: Vec<TtEntry>, mask: usize }
impl Tt {
    pub fn new(mb: usize) -> Self;
    pub fn probe(&self, key: u64) -> Option<&TtEntry>;
    pub fn store(&mut self, e: TtEntry);
    pub fn clear(&mut self);
}
```

### 3.6 search.rs

```rust
pub struct SearchLimits {
    pub max_depth: i8,
    pub time: Duration,
    pub stop: Arc<AtomicBool>,
}

pub struct SearchInfo {
    pub depth: i8,
    pub nodes: u64,
    pub elapsed: Duration,
    pub best: Coord,
    pub score: i32,
    pub pv: Vec<Coord>,
}

pub fn search(
    b: &mut Board,
    incr: &mut Incremental,
    tt: &mut Tt,
    side: Stone,
    limits: SearchLimits,
    on_progress: impl FnMut(&SearchInfo),
) -> SearchInfo;
```

内部：
- iterative deepening：depth = 2,3,4,...
- αβ + PVS + TT
- 候选生成：`Incremental::neighbour_count[idx] > 0` 增量维护
- move ordering：TT.best → 形成 4/3 的点 → killer → 启发评估
- VCF (Victory by Continuous Four)：遇到 live4/double4 时强制延伸

### 3.7 player.rs / game.rs

```rust
pub trait Player {
    fn next_move(&mut self, ctx: &GameCtx) -> Coord;
    fn name(&self) -> &str;
}

pub struct HumanPlayer<'ui> { ui: &'ui mut dyn Ui }
pub struct AiPlayer { difficulty: Difficulty, tt: Tt }

pub enum Difficulty { Easy, Normal, Hard, Custom { depth: i8, time_ms: u32 } }

pub struct GameCtx<'a> { pub board: &'a Board, pub history: &'a History, pub side: Stone, pub rule: RuleSet }

pub struct GameLoop<P1: Player, P2: Player, U: Ui> { /* ... */ }
impl GameLoop {
    pub fn run(&mut self) -> GameOutcome;
}
```

### 3.8 ui/

```rust
pub trait Ui {
    fn render(&mut self, view: &View) -> io::Result<()>;
    fn next_event(&mut self, timeout: Duration) -> io::Result<Option<UiEvent>>;
    fn shutdown(&mut self) -> io::Result<()>;
}

pub enum UiEvent { Move(Direction), Confirm, Undo, Restart, Quit, Hint, Resize, Mouse(Coord) }

pub struct View<'a> { /* board ref + cursor + last_move + status + thinking_info */ }
```

`tui` 实现：
- 增量重绘：维护 `prev_view`，只重写差异 cell。
- 鼠标支持：`EnableMouseCapture`。
- AI 思考期间：`event::poll(50ms)` 非阻塞，渲染 spinner + 节点数。

---

## 4. 开发阶段（建议顺序）

阶段 | 内容 | 验收
---|---|---
**P0** | 拆模块（行为不变，仅迁代码到对应文件）；增加 `lib.rs`；接 `tests/` 基础烟囱测试 | `cargo test` 全绿，`cargo run` 行为一致
**P1** | `Stone` enum + `Board` 一维化 + Zobrist | 测试覆盖 set/clear/hash 反演
**P2** | `pattern.rs` + `eval::Incremental`；用增量结果对照 `evaluate_full` 做 property test | 1000 局随机走子，每步 incr.score == full.score
**P3** | `tt.rs` + iterative deepening + PVS + 时间控制 | 与旧 AI 对弈胜率 ≥ 80%；同样 4 层节点数下降 ≥ 50%
**P4** | VCF / killer / history heuristic | tactical 测试集（活三必应、双三必胜等）通过
**P5** | `rules::Standard`（禁手），可由 CLI 选择 | 禁手单测（双三、双四、长连）通过
**P6** | `ui/tui` 增量绘制 + 鼠标 + 非阻塞 AI 思考 | 视觉无闪烁；AI 思考时 Q 即退出
**P7** | 功能 1–4：Undo / 难度 / 先手 / PVP·EVE | 集成测试覆盖
**P8** | 功能 5–9：禁手开关 / Hint / 复盘 / Save&Load / 字母列 | 同上
**P9** | 功能 10–15：耗时·深度显示 / 铃声 / 主题 / 棋盘大小 / 鼠标 / 统计 | 端到端跑通
**P10** | benchmark + clippy 清扫 + README 更新 | `cargo clippy -- -D warnings` 0 报错；bench 数据写入 `docs/bench.md`

---

## 5. 风险 / 取舍

- **增量评估正确性**最容易踩坑：必须用 property test 把 1k+ 随机局面与全量结果对齐。
- **置换表大小**：默认 64 MB，CLI `--tt-mb` 可调。注意 64 位平台对齐。
- **时间控制**：一定要在搜索内部周期性检查 `stop`，否则 ID 在深层会超时。建议每 4096 个节点检查一次。
- **禁手判定开销**：标准规则下，每个候选都要检查禁手。给禁手判定加一层 cache（Zobrist key + coord）。
- **终端兼容**：增量重绘要小心 SGR 状态；保留 `--no-color`、`--simple` fallback 路径。

---

## 6. 不做（明确划界）

- 不做 MCTS / 神经网络。
- 不做网络对战 / 联机。
- 不做 GUI（gtk/egui）；终端 UI 是唯一前端，但通过 `Ui` trait 留出未来接入空间。
- 不做引擎协议（Gomocup）—— 列在长期 backlog。
