# 05 · 改动点清单（Change Checklist）

按"最小可独立合并"切片排序。每项 = 一次 PR / 一个 commit。完成顺序按列表自上而下，每完成一项跑 `cargo test && cargo clippy -- -D warnings`。

> 本清单不写代码，只写"动哪里 / 为什么 / 验收"。

---

## A. 工程化基线

### A1. 加 `.gitignore`
- 内容：`/target`、`*.swp`、`.DS_Store`、`.idea/`、`.vscode/`。
- 验收：`git status` 不再列出 `target/`。

### A2. 加 `lib.rs` + 改 `Cargo.toml` 为 lib + bin
- `Cargo.toml` 加 `[lib] path = "src/lib.rs"`、`[[bin]] name = "gomoku" path = "src/main.rs"`。
- `src/lib.rs` 暂时只 `pub mod` 重新导出。
- 验收：`cargo build` 同时产出 lib 和 bin。

### A3. 添加 dev-dep
- `proptest = "1"`、`criterion = { version = "0.5", default-features = false }`。
- `Cargo.toml` 加 `[[bench]]` 项与 `harness = false`。
- 验收：`cargo bench --no-run` 通过。

### A4. 加 `rustfmt.toml`、`clippy.toml`
- 设置 `edition = 2024`、`max_width = 100`。
- 验收：`cargo fmt --all -- --check` 通过。

---

## B. 模块拆分（行为不变）

### B1. 抽 `board.rs`
- 把 `SIZE`/`Board` 类型与 `Game` 中棋盘相关字段迁出。
- **暂不改一维化、暂不改枚举**——只是搬家。
- 验收：`cargo run` 行为完全一致。

### B2. 抽 `rules.rs`
- 迁 `check_win` 与 `DIRS`。
- 函数签名保持 `fn check_win(&Board, r, c, player) -> bool`。
- 验收：同上。

### B3. 抽 `eval.rs` + `pattern.rs`
- 迁 `score_line`、`extract_lines`、`evaluate_board` 与所有 `LIVE*/DEAD*` 常量。
- `score_line` 当前是字符串扫描风格；先按现状保留，重构在 D 段做。
- 验收：同上。

### B4. 抽 `search.rs`
- 迁 `minimax`、`ai_best_move`、`get_candidates`。
- 验收：同上。

### B5. 抽 `ui/tui.rs` + `ui/mod.rs`
- 迁 `draw`、`grid_sym`、所有 `BX/BY/CW/INFO_X` 常量。
- 暂不引入 `trait Ui`；仅按文件拆分。
- 验收：同上。

### B6. 抽 `game.rs`
- 迁 `Game::new`、主循环（`'outer` loop）。
- `main.rs` 只剩 enable raw mode → run game → cleanup。
- 验收：同上。

---

## C. 类型与数据结构升级

### C1. `Stone` enum 替换 `u8`
- 全项目把 `EMPTY/BLACK/WHITE: u8` 改成 `Stone::{Empty,Black,White}`。
- `Board` 内仍可 `[u8;225]` 存储（写 `From<Stone>` 转换），或直接 `[Stone;225]`（开销可忽略）。
- 全部分支 match 改成 enum 模式。
- 验收：删除魔法常量后单测仍过。

### C2. 棋盘一维化 + `Board` 封装
- `cells: [Stone; CELLS]`（CELLS = SIZE*SIZE）。
- 提供 `at/set/clear`，禁止外部直接索引。
- 加 `stones: u16`（已落子数）。
- 验收：bench `evaluate_full` 不退化（可能微快）。

### C3. 棋盘大小运行时化
- `Board::new(size: u8)`，删 `const SIZE: usize = 15;`。
- 所有依赖 N=15 的常量迁到 `Board::size()`。
- UI 渲染坐标按 size 算。
- 验收：`gomoku --size 9` / `--size 19` 都可玩。

### C4. `History` + 走子记录
- `Vec<MoveRecord>` 跟 `Game` 同生命周期。
- 每次落子 push；为后续 Undo / Replay / Save 服务。
- 验收：Save→Load 后 history 一致。

---

## D. 评估与搜索内核

### D1. 静态 `LINES` 表
- `OnceLock<HashMap<u8, Vec<LineDesc>>>`，按 size 缓存。
- 替代 `extract_lines` 的运行时 `Vec` 构造。
- 验收：bench `evaluate_full` 提速 ≥ 30%。

### D2. `pattern.rs` 重写
- 表驱动：把局部窗口（长度 6）映射到 `Pattern`。
- 用 `match` 而非字符串扫描；预生成查表。
- 加 16 条以上 `pattern_table_test`。
- 验收：单测全过；`evaluate_full` 提速 ≥ 2×。

### D3. `Incremental` 评估器
- 数据结构见文档 02。
- 暴露 `play/unplay/score`。
- 加 property test：`incremental == full`。
- 验收：property test 通过 1k cases。

### D4. `Zobrist`
- `OnceLock<Zobrist>`，全局唯一。
- `Board::set/clear` 维护 hash。
- 加单测：set→clear 后 hash 不变。
- 验收：xor_self_inverse 测试过。

### D5. `Tt`（置换表）
- 默认 64MB，CLI 可调 `--tt-mb`。
- `probe/store`，age 字段；search 入口 `tt.age += 1`。
- 验收：`tt_changes_no_result` 单测过。

### D6. 增量候选邻域 `NeighbourMask`
- `count: [u8; CELLS]`，play/unplay 维护。
- `candidates()` O(N²) 但常数极小。
- 验收：`get_candidates` bench 提速 ≥ 5×。

### D7. Iterative deepening + 时间控制
- `SearchLimits { max_depth, time, stop }`。
- 每 4096 节点检查一次时间；超时抛 `TimedOut`，外层吃掉，返回上一深度的最佳。
- 验收：`time_limit_respected` 单测过。

### D8. PVS + 顺序优化
- 第一手全窗口；其余 null window；fail-high 重搜。
- Move ordering：TT.best → 立即胜/防 → forcing → killer → history → heuristic。
- 删除老 `minimax` 的 `truncate(10)` 硬上限，改为软上限+forcing 必出现。
- 验收：tactical 测试集通过；search bench 节点数下降 ≥ 50%。

### D9. VCF 强制延伸
- `vcf(board, side, depth_limit=12)`，只生成冲四/活四。
- search 入口先跑 VCF，再 αβ。
- 验收：mate-in-3 puzzle 全过；耗时 < 50ms。

### D10. 删除老 search 路径
- 在 D7~D9 验证后再删；`#[cfg(feature = "verify")]` 保留 baseline。
- 验收：`cargo test --features verify` 仍跑通对照测试。

---

## E. 规则增强

### E1. `RuleSet` enum + 集成
- `Freestyle | Standard`。
- `try_play` 按规则检查。
- 老 `check_win` 重命名为 `check_win_at` 并暴露。
- 验收：默认 Freestyle 行为不变。

### E2. 禁手判定
- `check_overline`、`count_open_fours`、`count_open_threes`（带"合法三"递归）。
- 测试集（`tests/fixtures/forbidden/*.txt`）至少 30 例。
- 验收：禁手单测全过；白方永不触发。

### E3. UI 提示禁手
- 标准规则下，对黑方光标当前位置实时计算，若禁手在状态栏标红 ✕。
- 进一步：按 F 显示全盘禁手点。
- 验收：手动测试 OK。

---

## F. 玩家与 GameLoop 抽象

### F1. `trait Player`
- `next_move(&mut self, ctx) -> Coord`。
- `HumanPlayer` 内部循环消费 UI 事件直到产出一次 `Confirm`。
- `AiPlayer` 包含 `Tt` / `Difficulty` / `Rng`。
- 验收：行为不变。

### F2. `GameLoop<P1, P2>` 泛型
- `run() -> GameOutcome`。
- 主循环改为：拿当前 player，调 `next_move`，try_play，渲染。
- 验收：PVE 行为不变。

### F3. PVP 支持
- 主菜单选「人 vs 人」时 P1=Human, P2=Human。
- 状态栏显示当前轮到的一方。
- 验收：手动 PVP 一局可走完。

### F4. EVE 支持
- AI vs AI；按 Space 单步、A 自动、+/- 调速。
- 用于 AI 自对弈调试。
- 验收：跑 100 局自对弈，结果分布合理（无死循环）。

### F5. `Difficulty`
- Easy/Normal/Hard/Custom。
- Easy 走子在 top-K 中按权重抽样 + 概率忽略防三。
- 验收：Easy AI 让一个 Hard AI 在 100 局中至少胜 30。

---

## G. UI 增强

### G1. `trait Ui` + `NullUi`
- 抽象 render / next_event / shutdown。
- `NullUi` 在测试中驱动 GameLoop。
- 验收：`tests/pvp_eve.rs` 用 NullUi 跑通。

### G2. 增量绘制
- 维护 `prev_view`；只重绘变化的 cell + 状态栏 diff。
- 不再 `Clear(All)`。
- Resize 事件触发全量重绘。
- 验收：肉眼无闪烁；`watch -n 0.1 cat /proc/$(pidof gomoku)/io` 显示输出量下降。

### G3. AI 思考非阻塞
- AI 在 `std::thread::spawn`，主线程 `event::poll(50ms)` + 渲染 spinner。
- 完成后通过 channel 收回。
- 思考期间按 Q 立即响应（设 stop flag + join）。
- 验收：Hard 难度下，思考中按 Q 在 100ms 内退出。

### G4. 鼠标支持
- `EnableMouseCapture`；click 落子，move 移动光标。
- `--no-mouse` 可关。
- 验收：终端鼠标可用环境下点击落子成功。

### G5. 字母列坐标
- 列头改 A..O，行号自下而上。
- 按 `--coord-style numeric` 仍可切回。
- 验收：状态栏显示 `光标: H8` 风格。

### G6. 思考耗时 / 深度显示
- 接 `SearchInfo` 回调到 UI；走子完成后保留一行"上手分析"。
- 验收：肉眼可见 PV 与节点数。

### G7. 主题
- `Theme` 表 + `--theme` + 菜单 T 切换。
- `NO_COLOR` env / 主题完全无 SGR。
- 验收：`NO_COLOR=1 gomoku` 输出无颜色码。

### G8. 铃声
- `--bell`（默认开）；落子小铃，胜利长铃。
- 验收：手动测试。

---

## H. 玩法功能

### H1. 悔棋（Undo）
- 数据用 `History`；按 U 弹两手（PVE）/一手（PVP）。
- 同步 `Incremental` 与 `NeighbourMask`。
- 验收：连续 U 至开局；hash 与开局一致。

### H2. 重新开始（已存在）
- 重置 GameSession，清 TT 可选。

### H3. AI 提示 / Hint
- 按 H 跑一次 Normal 难度搜索；高亮推荐点 1.5s。
- 不计入历史。
- 验收：手动测试。

### H4. 复盘 / Replay
- 游戏结束按 Tab 进入 Replay 模式。
- ←/→ 步进；Home/End；Space 自动。
- 验收：与原局比对，每步棋盘一致。

### H5. Save / Load
- 文本格式（见文档 03）。
- 路径 `~/.local/share/gomoku/saves/`。
- 验收：`tests/persist.rs` 全过；手动 save 后重启 load 一致。

### H6. 开局 / Swap2
- 仅在 `--opening swap2` 时启用。
- 状态机加三阶段。
- 验收：完成一局 Swap2 流程。

### H7. 棋盘大小 / 胜利长度
- CLI + 主菜单可调；UI 渲染按 size。
- 验收：9/13/15/19 各跑一局。

### H8. 统计持久化
- `Stats` 在 `~/.config/gomoku/stats.json`。
- 主菜单显示。
- 验收：连续两局后数字增长。

---

## I. CLI

### I1. 手写 args 解析
- 不引入 clap（保持瘦）。一个 `parse_args(&[String]) -> Cli`。
- 错误打印到 stderr 并退出码 2。
- `--help` 打印用法。
- 验收：`tests/cli.rs` 表驱动测试覆盖每个 flag。

---

## J. 收尾

### J1. clippy 清扫
- 全部 `cargo clippy --all-targets -- -D warnings` 通过。

### J2. README / docs
- 顶层 `README.md` 写：用法、按键、CLI、截图（asciicast）。
- `docs/bench.md` 贴最终 criterion 结果。

### J3. 删除遗留
- 删 `#[cfg(feature = "verify")]` baseline 路径。
- 删未使用 import / 死代码。

### J4. 版本号 → 0.2.0，打 tag
- `Cargo.toml` `version = "0.2.0"`。

---

## 总体顺序（可并行项标 ‖）

```
A1 → A2 → A3 → A4
   → B1 ‖ B2 ‖ B3 ‖ B4 ‖ B5 → B6
   → C1 → C2 → C3 → C4
   → D1 → D2 → D3 → D4 → D5 → D6 → D7 → D8 → D9 → D10
   → E1 → E2 → E3
   → F1 → F2 → F3 → F4 → F5
   → G1 → G2 → G3 → G4 → G5 → G6 → G7 → G8
   → H1 → H2 → H3 → H4 → H5 → H6 → H7 → H8
   → I1
   → J1 → J2 → J3 → J4
```

每完成一段（A/B/C/...），打一个 tag/标记，确保可回滚。
