# 02 · 性能优化伪代码

本文给每项关键优化提供：**问题 → 数据结构 → 伪代码 → 复杂度对照**。

---

## 1. 增量评估（Incremental Evaluation）

### 问题
旧实现每个 minimax 叶子调用 `evaluate_board`，复杂度 O(L · K)（L 条线、每线 K 长度），且每次都做 `Vec<u8>::new + push`，堆分配密集。

### 数据结构

```rust
// 全棋盘所有「长度 ≥ 5」的线，每条线有唯一 line_id。
// 线由 (start_idx, dir, len) 描述；预先静态生成。
struct LineDesc { start: u16, dir: (i8, i8), len: u8, cells: &'static [u16] }
static LINES: OnceLock<Vec<LineDesc>> = ...;          // 共 4·N - O(N) 条

// 每条线、每个 player 当前得分。
struct Incremental {
    line_score: Box<[[i32; 2]; LINE_MAX]>, // [line_id][stone.idx() - 1]
    total: [i32; 2],                       // 累计 = sum(line_score)
    cell_lines: Box<[SmallVec<[u16; 4]>; CELLS]>, // 每格属于哪几条线（≤4）
}
```

`cell_lines` 在 `Board` 初始化时填好：每格属于「最多 4 条」线（横/竖/2 对角线）。

### 伪代码

```text
fn play(incr, board, r, c, s):
    idx = r * N + c
    for line_id in cell_lines[idx]:
        old = (incr.line_score[line_id][BLACK], incr.line_score[line_id][WHITE])
        # 在该 line 上重新算两方分数（线长 ≤ N=15，O(N)）
        new_b = score_line_on(board, LINES[line_id], BLACK)
        new_w = score_line_on(board, LINES[line_id], WHITE)
        incr.total[BLACK] += new_b - old.0
        incr.total[WHITE] += new_w - old.1
        incr.line_score[line_id] = (new_b, new_w)

fn unplay(incr, board, r, c, s):
    play(incr, board, r, c, EMPTY)   # 复用：先把 board 改回，再调 play 更新 4 条线
```

注意：调用方负责先 `board.set(r,c,s)` 再 `incr.play(...)`；撤销时先 `board.clear` 再 `incr.play(EMPTY 走到那 4 条线)`。

### 复杂度对照

| 操作 | 旧 | 新 |
|---|---|---|
| 一次评估 | O((4N) · N) ≈ O(N²) | O(4 · N) = O(N) |
| 堆分配 | 每次 ~ 4N 个 Vec | 0 |

### 正确性保证（property test）

```text
fn prop_incremental_equals_full():
    repeat 1000 times:
        b = empty board
        incr = Incremental::from_board(b)
        for step in 0..120:
            (r, c) = random empty cell
            s = if step % 2 == 0 then BLACK else WHITE
            b.set(r, c, s)
            incr.play(b, r, c, s)
            assert incr.total == evaluate_full_both(b)
```

---

## 2. Zobrist 哈希 + 置换表（TT）

### 数据结构

```rust
struct Zobrist { z: [[u64; 2]; CELLS] }  // 每格 × {Black, White}

impl Board {
    fn set(&mut self, r, c, s) {
        let i = r*N + c;
        self.cells[i] = s;
        self.hash ^= ZOBRIST.z[i][s.idx() - 1];   // s != Empty
    }
    fn clear(&mut self, r, c) {
        let i = r*N + c;
        let s = self.cells[i];
        self.cells[i] = Empty;
        self.hash ^= ZOBRIST.z[i][s.idx() - 1];
    }
}
```

注：side-to-move 不进 hash，因为搜索值会带 side（minimax 视角自旋；可加但开销大）。如果加 PVS 双方对称评估，需要把 side 也异或进去。

### 置换表

```rust
#[repr(C)]
struct TtEntry {
    key: u64,        // 原始 hash
    value: i32,      // 已剪枝过的 αβ 值
    best: u16,       // 最佳走子的格 idx
    depth: i8,
    bound: u8,       // 0=Exact, 1=Lower, 2=Upper
    age: u8,
}

struct Tt { table: Vec<TtEntry>, mask: usize, age: u8 }

fn probe(tt, key, depth, alpha, beta) -> Option<(i32, Coord)>:
    e = tt.table[key as usize & tt.mask]
    if e.key != key: return None
    if e.depth >= depth:
        match e.bound:
            Exact: return Some((e.value, idx_to_coord(e.best)))
            Lower if e.value >= beta:  return Some((beta, ...))
            Upper if e.value <= alpha: return Some((alpha, ...))
    # 即使 depth 不够，也返回 best 用于 move ordering
    return Some_for_ordering((..., idx_to_coord(e.best)))

fn store(tt, key, depth, value, alpha_orig, beta, best):
    bound = if value <= alpha_orig { Upper }
            else if value >= beta  { Lower }
            else                   { Exact }
    slot = &mut tt.table[key as usize & tt.mask]
    if slot.age != tt.age || slot.depth <= depth:
        *slot = TtEntry { key, value, best, depth, bound, age: tt.age }
```

### 大小：

64 MB / sizeof(TtEntry≈24B) ≈ 2.6M 条；`mask` 取 2^21 - 1 即 2M 条。

---

## 3. 迭代加深 + 时间控制

```text
fn search(board, incr, tt, side, limits):
    deadline = now + limits.time
    best = first_legal_move()
    score = 0
    for d in 1..=limits.max_depth:
        try:
            (s, m) = pvs(board, incr, tt, side, d, -INF, +INF, deadline, limits.stop)
        catch TimedOut:
            break
        best = m; score = s
        report(SearchInfo { depth: d, best, score, ... })
        if s.abs() >= WIN - 1000:
            break    # 已找到必胜
    return best
```

时间检查：

```text
const NODES_PER_CHECK: u64 = 4096
fn check_time(stop, deadline, nodes):
    if nodes & (NODES_PER_CHECK - 1) == 0:
        if stop.load() || now() >= deadline:
            throw TimedOut
```

---

## 4. PVS（Principal Variation Search）+ αβ + TT

```text
fn pvs(board, incr, tt, side, depth, alpha, beta, deadline, stop) -> i32:
    nodes += 1
    check_time()

    # 立即胜：上手已经五连？由调用者 check_win_at 判断后传入。
    if depth == 0:
        return incr.score(side)        # leaf

    key = board.hash() ^ side_key(side)
    alpha_orig = alpha
    tt_best = None
    if let Some(e) = tt.probe(key):
        if e.depth >= depth:
            apply_bound!(e, alpha, beta) # 可能直接返回
        tt_best = Some(e.best)

    moves = ordered_candidates(board, side, tt_best, killers[depth], history)
    if moves.is_empty(): return 0    # 平局兜底

    best_score = -INF
    best_move = moves[0]
    first = true

    for m in moves:
        play(board, incr, m, side)
        if check_win_at(board, m, side):
            score = WIN - (limits.max_depth - depth)
        else:
            if first:
                score = -pvs(board, incr, tt, side.opp(), depth-1, -beta, -alpha, ...)
            else:
                # null window
                score = -pvs(..., depth-1, -alpha-1, -alpha, ...)
                if alpha < score < beta:
                    # re-search full window
                    score = -pvs(..., depth-1, -beta, -alpha, ...)
        unplay(board, incr, m, side)

        if score > best_score:
            best_score = score; best_move = m
        if score > alpha:
            alpha = score
            history.bump(m, depth)
        if alpha >= beta:
            killers[depth].push(m)
            break
        first = false

    tt.store(key, depth, best_score, alpha_orig, beta, best_move)
    return best_score
```

### Move ordering（按优先级）

1. TT.best
2. 立刻五连 / 阻止对手五连
3. 形成活四 / 冲四
4. 形成活三 / 阻止对手活三
5. killer moves（同一 depth 上次造成 cutoff 的两手）
6. history heuristic（历史好走子频率）
7. 启发评估（仅用 4 条线的快速估值，而非全盘）

---

## 5. 增量候选邻域（Neighbour Mask）

### 问题
旧 `get_candidates` 每次扫全盘 O(N² · 25)；放进 minimax 后乘以分支数，开销极大。

### 数据结构

```rust
struct NeighbourMask {
    count: [u8; CELLS],   // 每格的 5x5 邻域内有多少枚子
}
```

### 维护

```text
fn play(mask, board, r, c):
    for dr in -2..=2, dc in -2..=2:
        if (dr,dc) == (0,0): continue
        if in_bounds(r+dr, c+dc):
            mask.count[(r+dr)*N + (c+dc)] += 1

fn unplay(mask, board, r, c):
    # 同上但减一
```

### 候选生成

```text
fn candidates(board, mask) -> impl Iterator<Coord>:
    if board.stones == 0: return [center]
    return (0..CELLS).filter(|i| board.cells[i] == Empty && mask.count[i] > 0)
                     .map(idx_to_coord)
```

复杂度 O(N²)，但常数极小且无嵌套；更重要的是它支持精确控制半径（改成 1 即可）。

### 进一步：分级候选

```text
struct CandidateLevels {
    must_play: Vec<Coord>,    // 形成五 / 阻止对手五
    forcing:   Vec<Coord>,    // 活四 / 冲四
    strong:    Vec<Coord>,    // 活三
    normal:    Vec<Coord>,
}
```

在 search 入口算一次（基于 `pattern`），上层只在 `must_play` 非空时强制只走 `must_play`，可显著减小分支因子。

---

## 6. VCF / VCT 强制延伸

VCF (Victory by Continuous Fours)：连续冲四直至胜利。

```text
fn vcf(board, incr, side, depth_limit) -> Option<Vec<Coord>>:
    if depth_limit == 0: return None
    moves = generate_fours(board, side)   # 仅生成形成冲四/活四的着
    for m in moves:
        play(...)
        if check_win_at(board, m, side):
            unplay(...); return Some(vec![m])
        # 对手必须防（生成对方阻挡所有冲四的点）
        defends = generate_defends(board, side.opp())
        all_lose = true
        for d in defends:
            play_def(...)
            if let Some(seq) = vcf(board, incr, side, depth_limit - 1):
                unplay_def(...); /* 这一防守失败 */
            else:
                all_lose = false; unplay_def(...); break
        unplay(...)
        if all_lose: return Some([m, ...])
    None
```

在 search 主循环：每个根节点先跑 VCF（深度 12），找到必胜直接返回，否则进 αβ。

---

## 7. 总体节点数预期

固定开局（中盘 30 子局面），依次启用各优化的 depth=4 节点数（粗估）：

| 配置 | 节点数 | 时间 |
|---|---|---|
| 基线（旧） | ~1.5M | ~3000 ms |
| + 增量评估 | ~1.5M | ~600 ms |
| + 增量候选 | ~1.0M | ~400 ms |
| + TT | ~300k | ~150 ms |
| + PVS + ordering | ~120k | ~70 ms |
| + VCF 优先 | ~80k | ~40 ms（命中时 < 5 ms） |

→ 同样时间预算下深度可从 4 提到 6–8。

---

## 8. 实现顺序与回归口袋

每开启一个新优化，**保留旧路径作为对照**：

```rust
#[cfg(any(test, feature = "verify"))]
fn search_baseline(...) -> ...
#[cfg(test)]
fn assert_same_result_under(seed) {
    let a = search_baseline(...);
    let b = search_optimized(...);
    assert_eq!(a.best_score, b.best_score);
}
```

所有优化必须：
1. 通过 property test（与全量结果一致）；
2. 通过 tactical 测试集（指定开局必走指定点）；
3. bench 不退化（criterion 的 `--baseline` 比对）。
