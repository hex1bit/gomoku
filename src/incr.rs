//! 增量评估器（D3）。
//!
//! 维护：
//! - `line_patterns[line_id]`：每条线当前的 `LinePatterns`；
//! - `total[Black/White]`：双方在全盘的 `PatternCount` 累计。
//!
//! 落子 `set(r,c,s)` / 撤子 `clear(r,c)` 后，只需 re-classify 经过 `(r,c)` 的
//! ≤4 条线（参见 `lines::cell_lines`）：
//! 1. 从 `total` 减去这些线的旧 `PatternCount`；
//! 2. 重新 classify、覆盖 `line_patterns`；
//! 3. 把新 `PatternCount` 加回 `total`。
//!
//! 复杂度：每次 play/unplay 是 `O(4 · L)`（L≤15），相比全盘 `O(72 · L)` 提升 ~18×。
//!
//! `score(player)` = `score_player(total[player])` − `score_player(total[opp])`，
//! 与 `eval::evaluate_board` 在同一局面上**完全一致**（property test 验证）。

use crate::board::{Board, Stone};
use crate::eval::score_player;
use crate::lines::{cell_lines, line_count, lines};
use crate::pattern::{LinePatterns, PatternCount, classify_line};

#[derive(Clone)]
pub struct Incremental {
    line_patterns: Vec<LinePatterns>,
    /// `total[0]` = Black, `total[1]` = White。
    total: [PatternCount; 2],
    /// classify_line 复用的临时 buffer，避免每次 play 分配。
    scratch: Vec<Stone>,
}

impl Incremental {
    /// 从当前棋盘全量构建。
    pub fn from_board(board: &Board) -> Self {
        let mut line_patterns = vec![LinePatterns::default(); line_count()];
        let mut total = [PatternCount::default(), PatternCount::default()];
        let mut scratch: Vec<Stone> = Vec::with_capacity(15);

        for (lid, line) in lines().iter().enumerate() {
            scratch.clear();
            for &c in line.cells.iter() {
                scratch.push(board.at_idx(c as usize));
            }
            let lp = classify_line(&scratch);
            total[0].add(&lp.black);
            total[1].add(&lp.white);
            line_patterns[lid] = lp;
        }
        Incremental {
            line_patterns,
            total,
            scratch,
        }
    }

    /// 棋盘已经 set/clear 过，重新计算 `cell` 所在的所有线。
    /// 同一个方法既用于 `set` 之后也用于 `clear` 之后——只看当前 board 状态。
    pub fn refresh_cell(&mut self, board: &Board, cell: usize) {
        for &lid in cell_lines(cell) {
            let line = &lines()[lid as usize];
            self.scratch.clear();
            for &c in line.cells.iter() {
                self.scratch.push(board.at_idx(c as usize));
            }
            let new_lp = classify_line(&self.scratch);
            // 减去旧、加上新。
            let old = self.line_patterns[lid as usize];
            self.total[0].sub(&old.black);
            self.total[1].sub(&old.white);
            self.total[0].add(&new_lp.black);
            self.total[1].add(&new_lp.white);
            self.line_patterns[lid as usize] = new_lp;
        }
    }

    /// 从 `player` 视角的当前局面分（含组合奖励）。
    #[inline]
    pub fn score(&self, player: Stone) -> i64 {
        debug_assert_ne!(player, Stone::Empty);
        let (mine, theirs) = match player {
            Stone::Black => (&self.total[0], &self.total[1]),
            Stone::White => (&self.total[1], &self.total[0]),
            Stone::Empty => unreachable!(),
        };
        score_player(mine) - score_player(theirs)
    }

    /// 累计 `PatternCount`（debug / 测试用）。
    #[cfg(test)]
    pub fn total(&self, player: Stone) -> PatternCount {
        match player {
            Stone::Black => self.total[0],
            Stone::White => self.total[1],
            Stone::Empty => panic!("Incremental::total(Empty)"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::{Board, SIZE};
    use crate::eval::evaluate_board;

    /// 用确定性 LCG 当 RNG，避免引入新依赖。
    fn lcg(seed: &mut u64) -> u64 {
        *seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        *seed
    }

    #[test]
    fn incremental_equals_full_random_1k() {
        let mut seed: u64 = 0x00C0_FFEE_DEAD_BEEF;
        for game in 0..50 {
            let mut b = Board::new();
            let mut incr = Incremental::from_board(&b);
            // 每局 60 步，共 50 * 60 = 3000 次比较，远超文档要求的 1k。
            for step in 0..60 {
                // 随机选一个空格。
                let mut tries = 0;
                let (r, c) = loop {
                    let v = lcg(&mut seed);
                    let r = (v as usize) % SIZE;
                    let c = ((v >> 16) as usize) % SIZE;
                    if b.at(r, c) == Stone::Empty {
                        break (r, c);
                    }
                    tries += 1;
                    if tries > 1000 {
                        // 棋盘满了，跳出本局。
                        return;
                    }
                };
                let side = if step % 2 == 0 {
                    Stone::Black
                } else {
                    Stone::White
                };
                b.set(r, c, side);
                incr.refresh_cell(&b, r * SIZE + c);

                let inc_b = incr.score(Stone::Black);
                let full_b = evaluate_board(&b, Stone::Black);
                assert_eq!(
                    inc_b, full_b,
                    "game {} step {} after set ({},{},{:?}): incr={} full={}",
                    game, step, r, c, side, inc_b, full_b
                );
            }
        }
    }

    #[test]
    fn incremental_clear_consistent() {
        // 落 5 子再撤回，每一步 incr 都跟 evaluate_board 对齐。
        let mut b = Board::new();
        let mut incr = Incremental::from_board(&b);
        let moves = [
            (7, 7, Stone::Black),
            (8, 8, Stone::White),
            (7, 8, Stone::Black),
            (6, 7, Stone::White),
            (8, 7, Stone::Black),
        ];
        for &(r, c, s) in &moves {
            b.set(r, c, s);
            incr.refresh_cell(&b, r * SIZE + c);
            assert_eq!(incr.score(Stone::Black), evaluate_board(&b, Stone::Black));
        }
        // 倒序撤回。
        for &(r, c, _) in moves.iter().rev() {
            b.clear(r, c);
            incr.refresh_cell(&b, r * SIZE + c);
            assert_eq!(incr.score(Stone::Black), evaluate_board(&b, Stone::Black));
        }
        // 全空。
        assert_eq!(incr.score(Stone::Black), 0);
    }
}
