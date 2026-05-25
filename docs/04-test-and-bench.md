# 04 · 测试与基准设计

## 0. 总体策略

- **三层金字塔**：
  - 单元测试（`src/<mod>` 内 `#[cfg(test)] mod tests`） — 快、覆盖纯函数。
  - 集成测试（`tests/*.rs`） — 跨模块行为。
  - Property test（`proptest` crate，仅 dev-dep） — 不变量。
- **Tactical 测试集**：固定开局 + 期望最佳走子，回归 AI 棋力。
- **Bench**（`benches/*.rs`，`criterion`） — 性能回归。
- CI / 本地：`cargo test --all && cargo clippy -- -D warnings && cargo bench --no-run`。

---

## 1. 单元测试清单

### 1.1 `board.rs`

| 测试 | 期望 |
|---|---|
| `new_board_is_empty` | 所有格 Empty，`stones==0`，`hash==0` |
| `set_then_clear_restores_hash` | 任意 (r,c,s)：set→clear 后 hash 与初始相同 |
| `set_twice_same_cell_panics` (debug_assert) | 重复落子触发 assert |
| `idx_round_trip` | for all cells: idx_to_coord(coord_to_idx(x)) == x |
| `iter_lines_count` | size=15 时返回 (4·15) - 边角线少于 5 的 = 72 条 |

### 1.2 `pattern.rs`

```text
fn p(line: &str) -> Vec<Stone>: 'X'=Black, 'O'=White, '.'=Empty
```

| 输入 (中心 X) | 期望 |
|---|---|
| `..XXXXX..` | Five |
| `..XXXX...` | LiveFour |
| `OXXXX....` | DeadFour |
| `..XXX....` | LiveThree |
| `OXXX.....` | DeadThree |
| `.X.XX....` | DeadThree（跳活三按规则归类为 DeadThree 或 LiveThree——明确写注释） |
| `..XX.....` | LiveTwo |
| `OXX......` | DeadTwo |

每个方向都要测；构造一个 `pattern_table_test()` 用宏批量。

### 1.3 `eval.rs`

- `evaluate_full_symmetry`: `evaluate_full(b, Black) == -evaluate_full(b.swap_colors(), White)`（旋转色后取反）。
- `winning_line_dominates`: 任何有五子线的局面，`evaluate_full` 必 ≥ WIN_SCORE - 1000。
- **Property: incremental == full**：随机走子 200 步，每步两侧得分必须等于全量评估。
  ```rust
  proptest! {
      #[test]
      fn incremental_matches_full(seed in any::<u64>()) {
          let mut rng = StdRng::seed_from_u64(seed);
          let mut b = Board::new(15);
          let mut incr = Incremental::from_board(&b);
          for step in 0..200 {
              let empties = b.empties();
              if empties.is_empty() { break; }
              let &(r, c) = empties.choose(&mut rng).unwrap();
              let s = if step % 2 == 0 { Black } else { White };
              b.set(r, c, s);
              incr.play(&b, r, c, s);
              prop_assert_eq!(incr.score(Black), evaluate_full(&b, Black));
              prop_assert_eq!(incr.score(White), evaluate_full(&b, White));
          }
      }
  }
  ```

### 1.4 `rules.rs`

- `check_win_at` 在 4 方向 × 端点/中点共 8 种相对位置都识别五连。
- 长连（六连）在 Freestyle 下也是赢；在 Standard 下对黑方是 Overline 禁手。
- 禁手三例（标准用棋谱）：
  - 双三：`X..X..X.X.`（构造略，使用经典 Renju 测试集 `forbidden-corpus.json`）。
  - 双四：经典两冲四交叉。
  - 长连：六连黑方违例。
- 白方在标准规则下永不触发禁手。

### 1.5 `zobrist.rs`

- `xor_self_inverse`：`set(s)` 两次 xor 后 hash 复原。
- `different_positions_collide_rarely`：随机 10000 局面，hash 不重复（允许 ≤ 2 次碰撞）。

### 1.6 `tt.rs`

- `probe_after_store_returns_value`。
- `replace_when_deeper_or_aged`。
- `clear_resets`。

### 1.7 `search.rs`

- `mate_in_one`：黑方下一手能五连，搜索深度 1 必返回该点，score == WIN - 1。
- `block_mate_in_one`：白方对手能下一手胜，搜索必返回阻挡点。
- `time_limit_respected`：设 limit=100ms，实测耗时 < 200ms（包含一次完整 ID）。
- `tt_changes_no_result`：开/关 TT，最佳走子和评分一致（同 seed）。
- `pvs_equiv_alphabeta`：在固定深度 4 下，PVS 与朴素 αβ 给出相同 best_move。

### 1.8 `persist.rs`

- `roundtrip_save_load`：随机 50 步局面写盘再读回，状态等价（棋盘 + 历史）。
- `parse_invalid_returns_err`：损坏的存档文件返回明确错误。

### 1.9 `ui/null.rs`

- 用 `NullUi` 在测试中跑一个完整 `GameLoop`，断言：能在 X 步内出胜负或平局。

---

## 2. 集成测试（`tests/`）

### 2.1 `tests/rules.rs`

- 端到端走棋谱：加载 `tests/fixtures/games/*.txt`，验证最终结果（黑胜/白胜/和）。
- 标准规则下尝试落禁手点 → `MoveResult::Forbidden(...)`。

### 2.2 `tests/tactical.rs`（AI 棋力回归）

固定 puzzle 集，每个 puzzle 是：

```
size=15 rule=freestyle to_play=Black depth>=4
moves=H8 H9 G9 I9 ...
expected_best=J10
note=阻活三
```

加载、跑 search、断言 `best == expected_best`。

最少 30 个 puzzle，覆盖：
- 5 个 mate-in-1
- 5 个 mate-in-3 / VCF
- 10 个对手活三必应
- 5 个双三必胜
- 5 个 endgame（剩 < 30 空）

### 2.3 `tests/replay.rs`

- 对一个完整对局，逐步 replay，每步重建棋盘等于「按前 ply 步 set」的结果。

### 2.4 `tests/pvp_eve.rs`

- 用 `NullUi + DeterministicAiPlayer(seed)` 跑 EVE 对局，断言每次结果可复现。

---

## 3. Property tests 汇总

| Property | 模块 |
|---|---|
| `set/clear` 与 hash 反演 | board |
| `incremental.score == full.score`（任意走子序列） | eval |
| 任意局面 `evaluate(b, B) == -evaluate(swap(b), W)` | eval |
| 同 seed 的 search 返回完全相同结果 | search |
| `try_play(...) ∘ undo == identity` | game |
| save→load→save 文件字节级一致 | persist |

---

## 4. Benchmarks（criterion）

`benches/eval_bench.rs`：

```rust
fn bench_evaluate_full(c: &mut Criterion) {
    let board = midgame_board();   // 30 子开局
    c.bench_function("evaluate_full/15", |b| b.iter(|| {
        black_box(evaluate_full(&board, Stone::Black))
    }));
}
fn bench_incremental_play(c: &mut Criterion) {
    let mut board = midgame_board();
    let mut incr = Incremental::from_board(&board);
    c.bench_function("incremental_play_unplay/15", |b| b.iter(|| {
        let (r, c) = (5, 7);
        board.set(r, c, Stone::Black);
        incr.play(&board, r, c, Stone::Black);
        incr.unplay(&board, r, c, Stone::Black);
        board.clear(r, c);
    }));
}
```

`benches/search_bench.rs`：

```rust
fn bench_search_depth4(c: &mut Criterion) {
    let mut board = midgame_board();
    let mut tt = Tt::new(64);
    c.bench_function("search/depth4", |b| b.iter(|| {
        let info = search(&mut board, ..., SearchLimits { max_depth: 4, time: Duration::from_secs(60), .. });
        black_box(info.best);
    }));
}
```

并加：`search/depth6`、`search/midgame_complex`、`search/tactical_set`（跑全部 puzzle 取均值）。

**baseline 流程**：

```
git checkout main; cargo bench --bench search_bench -- --save-baseline main
git checkout feat-x; cargo bench --bench search_bench -- --baseline main
```

CI 上保存 `target/criterion/...` 作为 artifact。

---

## 5. Fuzz（可选）

`cargo fuzz` target：

- `fuzz_parse_save`：喂随机字节给 `persist::load_from`，要求不 panic。
- `fuzz_play_sequence`：喂随机走子序列给 `try_play`，要求 `Board::invariants()` 始终成立（stones 计数 == 非空格数；hash == 重算的 hash）。

---

## 6. 测试数据约束

- 所有 fixture 棋谱用纯文本（行=步号，内容=`H8`），便于 diff。
- Puzzle 文件放 `tests/fixtures/puzzles/*.txt`。
- Property test 默认 256 cases；`PROPTEST_CASES=10000` 跑 nightly。

---

## 7. 覆盖率目标

- `cargo llvm-cov` 行覆盖率 ≥ 85%。
- `rules.rs` / `eval.rs` / `pattern.rs` 必须 ≥ 95%。
- `ui/tui.rs` 不强制覆盖率（终端难测）；用 `NullUi` 覆盖逻辑路径。

---

## 8. CI 配置（建议 `.github/workflows/ci.yml`）

```yaml
- run: cargo fmt --all -- --check
- run: cargo clippy --all-targets -- -D warnings
- run: cargo test --all
- run: cargo bench --no-run            # 仅编译，避免在 CI 跑数小时
- run: cargo llvm-cov --fail-under-lines 85
```
