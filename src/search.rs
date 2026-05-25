//! αβ 搜索：迭代加深 + PVS（negamax 形态）+ TT + 时间控制 + 着法排序。
//!
//! D7：迭代加深（顶层逐层加深，soft+hard 时限）+ PVS（首着满窗、其余 null-window，
//!     必要时 re-search）。
//! D8：着法排序：TT.best > 立即胜 > 必挡 > killer > history > 启发式 eval。
//! 时间到 → `Result<i32, TimedOut>` 上抛、丢弃当前未完成 ply 的结果。

use std::time::{Duration, Instant};

use crate::board::{Board, Coord, SIZE, Stone, from_idx, idx};
use crate::forbidden::check_forbidden;
use crate::incr::Incremental;
use crate::rules::check_win;
use crate::tt::{Bound, Tt};

/// 内部「+∞」哨兵；要严格小于 i32::MAX，并大于任何可能的 mate score。
pub const SCORE_INF: i32 = 1_000_000_000;
/// mate 基准；mate-in-k 用 `MATE_SCORE - k` 表示，越浅越大。
pub const MATE_SCORE: i32 = 100_000_000;

#[derive(Debug, Copy, Clone)]
pub struct TimedOut;

#[derive(Copy, Clone, Debug)]
pub struct SearchLimits {
    pub max_depth: i32,
    pub soft_ms: u64,
    pub hard_ms: u64,
}

impl SearchLimits {
    pub fn fixed_depth(d: i32) -> Self {
        SearchLimits {
            max_depth: d,
            soft_ms: u64::MAX,
            hard_ms: u64::MAX,
        }
    }
    pub fn timed(max_depth: i32, total_ms: u64) -> Self {
        SearchLimits {
            max_depth,
            soft_ms: total_ms / 2,
            hard_ms: total_ms,
        }
    }
}

#[derive(Default, Clone, Debug)]
pub struct SearchInfo {
    pub nodes: u64,
    pub depth_reached: i32,
    pub best_score: i32,
    pub elapsed: Duration,
}

#[derive(Copy, Clone, Default)]
struct Killers {
    a: Option<Coord>,
    b: Option<Coord>,
}
impl Killers {
    fn push(&mut self, m: Coord) {
        if self.a == Some(m) {
            return;
        }
        self.b = self.a;
        self.a = Some(m);
    }
}

const MAX_PLY: usize = 64;

pub struct Searcher<'a> {
    board: &'a mut Board,
    ai: Stone,
    tt: &'a mut Tt,
    limits: SearchLimits,
    start: Instant,
    nodes: u64,
    timed_out: bool,
    killers: [Killers; MAX_PLY],
    /// `history[stone_idx][cell]`，stone_idx 用 Stone 的 repr。
    history: [[i32; SIZE * SIZE]; 3],
    /// 增量评估器（D3）：每次 set/clear 后只 refresh 4 条受影响线。
    incr: Incremental,
}

impl<'a> Searcher<'a> {
    pub fn new(board: &'a mut Board, ai: Stone, tt: &'a mut Tt, limits: SearchLimits) -> Self {
        let incr = Incremental::from_board(board);
        Searcher {
            board,
            ai,
            tt,
            limits,
            start: Instant::now(),
            nodes: 0,
            timed_out: false,
            killers: [Killers::default(); MAX_PLY],
            history: [[0i32; SIZE * SIZE]; 3],
            incr,
        }
    }

    /// make/unmake 包装：set/clear board 之后必须 refresh 增量评估器。
    /// `make` 与 `unmake` 是同一段逻辑——`Incremental::refresh_cell` 不区分方向。
    #[inline]
    fn make(&mut self, r: usize, c: usize, side: Stone) {
        self.board.set(r, c, side);
        self.incr.refresh_cell(self.board, idx(r, c));
    }

    #[inline]
    fn unmake(&mut self, r: usize, c: usize) {
        let i = idx(r, c);
        self.board.clear(r, c);
        self.incr.refresh_cell(self.board, i);
    }

    #[inline]
    fn elapsed_ms(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }

    #[inline]
    fn check_time(&mut self) -> Result<(), TimedOut> {
        if self.nodes & 0xFFF == 0 && self.elapsed_ms() >= self.limits.hard_ms {
            self.timed_out = true;
            return Err(TimedOut);
        }
        Ok(())
    }

    fn candidates(&self) -> Vec<Coord> {
        if self.board.stones() == 0 {
            return vec![(SIZE / 2, SIZE / 2)];
        }
        let mut seen = [false; SIZE * SIZE];
        for r in 0..SIZE {
            for c in 0..SIZE {
                if self.board.at(r, c) == Stone::Empty {
                    continue;
                }
                for dr in -2i32..=2 {
                    for dc in -2i32..=2 {
                        let nr = r as i32 + dr;
                        let nc = c as i32 + dc;
                        if nr >= 0 && nr < SIZE as i32 && nc >= 0 && nc < SIZE as i32 {
                            let (nr, nc) = (nr as usize, nc as usize);
                            if self.board.at(nr, nc) == Stone::Empty {
                                seen[nr * SIZE + nc] = true;
                            }
                        }
                    }
                }
            }
        }
        let mut v = Vec::with_capacity(48);
        for (i, &b) in seen.iter().enumerate() {
            if b {
                v.push(from_idx(i));
            }
        }
        v
    }

    /// 着法排序得分（越大越早搜）。
    fn order_score(&mut self, m: Coord, side: Stone, ply: usize, tt_best: Option<Coord>) -> i64 {
        let (r, c) = m;
        if Some(m) == tt_best {
            return 1_000_000_000_000;
        }
        // 立即胜
        self.make(r, c, side);
        let me_win = check_win(self.board, r, c, side);
        self.unmake(r, c);
        if me_win {
            return 900_000_000_000;
        }
        // 必挡
        let opp = side.opp();
        self.make(r, c, opp);
        let opp_win = check_win(self.board, r, c, opp);
        self.unmake(r, c);
        if opp_win {
            return 800_000_000_000;
        }
        let kk = self.killers[ply.min(MAX_PLY - 1)];
        if kk.a == Some(m) {
            return 100_000_000_000;
        }
        if kk.b == Some(m) {
            return 50_000_000_000;
        }
        let h = self.history[side as usize][r * SIZE + c] as i64;
        // 启发式 eval：落子后从 side 视角的局面分（增量评估，O(1)）。
        self.make(r, c, side);
        let s_side = self.incr.score(side);
        self.unmake(r, c);
        h * 16 + s_side
    }

    fn cap_for_depth(depth: i32) -> usize {
        if depth >= 6 {
            16
        } else if depth >= 4 {
            20
        } else {
            24
        }
    }

    /// negamax PVS。返回从 `side`（当前应走方）视角的分数。
    fn pvs(
        &mut self,
        depth: i32,
        mut alpha: i32,
        beta: i32,
        side: Stone,
        ply: usize,
    ) -> Result<i32, TimedOut> {
        self.nodes += 1;
        self.check_time()?;

        let key = self.board.hash() ^ self.tt_side_key(side);
        let mut tt_best: Option<Coord> = None;
        if let Some(e) = self.tt.probe(key) {
            tt_best = e.best_move();
            if (e.depth as i32) >= depth {
                let v = e.value;
                match e.bound() {
                    Bound::Exact => return Ok(v),
                    Bound::Lower if v >= beta => return Ok(v),
                    Bound::Upper if v <= alpha => return Ok(v),
                    _ => {}
                }
            }
        }

        if depth <= 0 {
            // 叶子：从 side 视角增量评估（O(1)，已在 make 时维护）。
            let v = self
                .incr
                .score(side)
                .clamp(-(SCORE_INF as i64), SCORE_INF as i64);
            return Ok(v as i32);
        }

        let mut moves = self.candidates();
        if moves.is_empty() {
            return Ok(0);
        }
        let mut keyed: Vec<(i64, Coord)> = moves
            .drain(..)
            .map(|m| (self.order_score(m, side, ply, tt_best), m))
            .collect();
        keyed.sort_unstable_by(|a, b| b.0.cmp(&a.0));
        let cap = Self::cap_for_depth(depth);
        if keyed.len() > cap {
            keyed.truncate(cap);
        }
        // 黑方禁手过滤：长连/双四/双活三 直接跳过。
        if side == Stone::Black {
            let board = &mut *self.board;
            keyed.retain(|(_, m)| check_forbidden(board, m.0, m.1).is_none());
            if keyed.is_empty() {
                // 黑方所有候选都是禁手 → 黑方在该节点判负。
                // 从黑方视角：-(MATE - ply)；ply 越浅越糟。
                let loss = -(MATE_SCORE - ply as i32);
                self.tt.store(key, loss, None, depth as i8, Bound::Exact);
                return Ok(loss);
            }
        }

        let alpha_orig = alpha;
        let mut best = -SCORE_INF;
        let mut best_move: Option<Coord> = None;

        for (i, (_, m)) in keyed.iter().enumerate() {
            let (r, c) = *m;
            self.make(r, c, side);
            // 立即胜：编码 mate 距离。
            if check_win(self.board, r, c, side) {
                self.unmake(r, c);
                let score = MATE_SCORE - ply as i32;
                self.tt
                    .store(key, score, Some(*m), depth as i8, Bound::Exact);
                return Ok(score);
            }
            // 注意：若 pvs 返回 TimedOut，必须先 unmake 再上抛，
            // 否则 board 状态被污染，调用方 (game.rs) 会在污染过的盘面上落子。
            let score_res: Result<i32, TimedOut> = if i == 0 {
                self.pvs(depth - 1, -beta, -alpha, side.opp(), ply + 1)
                    .map(|v| -v)
            } else {
                let null_res = self
                    .pvs(depth - 1, -alpha - 1, -alpha, side.opp(), ply + 1)
                    .map(|v| -v);
                match null_res {
                    Ok(null) if null > alpha && null < beta => self
                        .pvs(depth - 1, -beta, -alpha, side.opp(), ply + 1)
                        .map(|v| -v),
                    other => other,
                }
            };
            self.unmake(r, c);
            let score = score_res?;

            if score > best {
                best = score;
                best_move = Some(*m);
            }
            if best > alpha {
                alpha = best;
            }
            if alpha >= beta {
                // β 截断：更新 killer + history。
                self.killers[ply.min(MAX_PLY - 1)].push(*m);
                self.history[side as usize][r * SIZE + c] += depth * depth;
                self.tt
                    .store(key, best, best_move, depth as i8, Bound::Lower);
                return Ok(best);
            }
        }

        let bound = if best > alpha_orig {
            Bound::Exact
        } else {
            Bound::Upper
        };
        self.tt.store(key, best, best_move, depth as i8, bound);
        Ok(best)
    }

    fn tt_side_key(&self, side: Stone) -> u64 {
        crate::zobrist::Zobrist::global().side_key(side)
    }

    pub fn search(&mut self) -> (Option<Coord>, SearchInfo) {
        self.start = Instant::now();
        self.nodes = 0;
        self.timed_out = false;
        self.tt.new_search();

        let mut info = SearchInfo::default();
        let mut best_move: Option<Coord> = None;
        let mut best_score: i32 = 0;

        for depth in 1..=self.limits.max_depth {
            if depth > 1 && self.elapsed_ms() >= self.limits.soft_ms {
                break;
            }
            match self.root_search(depth) {
                Ok((m, s)) => {
                    if let Some(mm) = m {
                        best_move = Some(mm);
                        best_score = s;
                        info.depth_reached = depth;
                    }
                    // 找到必胜/必败提前停止。
                    if s.abs() >= MATE_SCORE / 2 {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        info.nodes = self.nodes;
        info.elapsed = self.start.elapsed();
        info.best_score = best_score;
        (best_move, info)
    }

    fn root_search(&mut self, depth: i32) -> Result<(Option<Coord>, i32), TimedOut> {
        let key = self.board.hash() ^ self.tt_side_key(self.ai);
        let tt_best = self.tt.probe(key).and_then(|e| e.best_move());
        let mut moves = self.candidates();
        if moves.is_empty() {
            return Ok((None, 0));
        }
        let mut keyed: Vec<(i64, Coord)> = moves
            .drain(..)
            .map(|m| (self.order_score(m, self.ai, 0, tt_best), m))
            .collect();
        keyed.sort_unstable_by(|a, b| b.0.cmp(&a.0));
        let cap = Self::cap_for_depth(depth);
        if keyed.len() > cap {
            keyed.truncate(cap);
        }
        // AI 执黑：过滤禁手着法。
        if self.ai == Stone::Black {
            let board = &mut *self.board;
            keyed.retain(|(_, m)| check_forbidden(board, m.0, m.1).is_none());
            if keyed.is_empty() {
                // 黑方所有候选都禁手 → AI 认输（返回 None 让 game 视为投降）。
                return Ok((None, -MATE_SCORE));
            }
        }

        let mut alpha = -SCORE_INF;
        let beta = SCORE_INF;
        let mut best_score = -SCORE_INF;
        let mut best_move: Option<Coord> = Some(keyed[0].1);

        for (i, (_, m)) in keyed.iter().enumerate() {
            let (r, c) = *m;
            self.make(r, c, self.ai);
            if check_win(self.board, r, c, self.ai) {
                self.unmake(r, c);
                let s = MATE_SCORE;
                self.tt.store(key, s, Some(*m), depth as i8, Bound::Exact);
                return Ok((Some(*m), s));
            }
            // 同 pvs：timeout 必须先 unmake 再上抛。
            let score_res: Result<i32, TimedOut> = if i == 0 {
                self.pvs(depth - 1, -beta, -alpha, self.ai.opp(), 1)
                    .map(|v| -v)
            } else {
                let null_res = self
                    .pvs(depth - 1, -alpha - 1, -alpha, self.ai.opp(), 1)
                    .map(|v| -v);
                match null_res {
                    Ok(null) if null > alpha && null < beta => self
                        .pvs(depth - 1, -beta, -alpha, self.ai.opp(), 1)
                        .map(|v| -v),
                    other => other,
                }
            };
            self.unmake(r, c);
            let score = score_res?;
            if score > best_score {
                best_score = score;
                best_move = Some(*m);
            }
            if best_score > alpha {
                alpha = best_score;
            }
        }
        self.tt
            .store(key, best_score, best_move, depth as i8, Bound::Exact);
        Ok((best_move, best_score))
    }
}

// ── 兼容老 API（tests / game.rs）─────────────────────────────────

pub fn get_candidates(board: &Board) -> Vec<Coord> {
    if board.stones() == 0 {
        return vec![(SIZE / 2, SIZE / 2)];
    }
    let mut seen = [false; SIZE * SIZE];
    for r in 0..SIZE {
        for c in 0..SIZE {
            if board.at(r, c) == Stone::Empty {
                continue;
            }
            for dr in -2i32..=2 {
                for dc in -2i32..=2 {
                    let nr = r as i32 + dr;
                    let nc = c as i32 + dc;
                    if nr >= 0 && nr < SIZE as i32 && nc >= 0 && nc < SIZE as i32 {
                        let (nr, nc) = (nr as usize, nc as usize);
                        if board.at(nr, nc) == Stone::Empty {
                            seen[nr * SIZE + nc] = true;
                        }
                    }
                }
            }
        }
    }
    let mut v = Vec::with_capacity(48);
    for (i, &b) in seen.iter().enumerate() {
        if b {
            v.push(from_idx(i));
        }
    }
    v
}

/// 老 API：每次新建一个临时 TT。游戏循环复用 TT 走 `ai_best_move_with_tt`。
pub fn ai_best_move(board: &mut Board, ai: Stone) -> Option<Coord> {
    debug_assert_ne!(ai, Stone::Empty);
    let mut tt = Tt::default();
    let limits = SearchLimits::timed(8, 800);
    let mut s = Searcher::new(board, ai, &mut tt, limits);
    s.search().0
}

pub fn ai_best_move_with_tt(
    board: &mut Board,
    ai: Stone,
    tt: &mut Tt,
    limits: SearchLimits,
) -> (Option<Coord>, SearchInfo) {
    let mut s = Searcher::new(board, ai, tt, limits);
    s.search()
}
