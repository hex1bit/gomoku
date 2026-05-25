//! Renju 黑禁手判定（E1，简单计数版）。
//!
//! 在「Standard Gomoku + Renju 简化禁手」混合规则下，黑方下出
//! 长连 / 双四 / 双活三 即判负。本模块实现「下了之后会形成禁手吗？」
//! 的预判：调用方在执行 `board.set` **之前**调用 `check_forbidden`，
//! 函数内部临时落子、判断、撤回，对外保持 board 状态不变。
//!
//! 简单计数版策略：直接用 `pattern::classify_line` 在 (r,c) 经过的
//! ≤4 条线上对比落子前后的 `PatternCount`，按 delta 判定。
//! 不做「真活三」递归判定（极少数 fake live3 会被误判，但 95% 实战覆盖）。
//!
//! **五连优先**：若该手同时形成正好 5 连 + 其它禁手特征，按胜负优先于禁手处理
//! （即 `check_forbidden` 返回 `None`，调用方随后的 `check_win` 会判黑胜）。
//! 但若形成 ≥6 连（长连），即使附带 5 连也判禁手——长连本身就是禁手。

use crate::board::{Board, SIZE, Stone, idx};
use crate::lines::{cell_lines, lines};
use crate::pattern::{PatternCount, classify_line};
use crate::rules::DIRS;

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum ForbiddenKind {
    LongConnect,
    DoubleFour,
    DoubleThree,
}

/// 经过 (r,c) 的最长黑连续段长度（含 (r,c) 本身）。
/// 假设 (r,c) 当前已是 `Black`。
fn max_run_through(board: &Board, r: usize, c: usize) -> usize {
    let mut max_len = 1;
    for (dr, dc) in DIRS {
        let mut count = 1;
        for sign in [1i32, -1] {
            let mut rr = r as i32 + sign * dr;
            let mut cc = c as i32 + sign * dc;
            while rr >= 0
                && rr < SIZE as i32
                && cc >= 0
                && cc < SIZE as i32
                && board.at(rr as usize, cc as usize) == Stone::Black
            {
                count += 1;
                rr += sign * dr;
                cc += sign * dc;
            }
        }
        if count > max_len {
            max_len = count;
        }
    }
    max_len
}

/// 把 (r,c) 经过的 ≤4 条线上的黑方 `PatternCount` 累加。
fn black_pc_through(board: &Board, cell: usize) -> PatternCount {
    let mut sum = PatternCount::default();
    let mut buf: Vec<Stone> = Vec::with_capacity(15);
    for &lid in cell_lines(cell) {
        let line = &lines()[lid as usize];
        buf.clear();
        for &i in line.cells.iter() {
            buf.push(board.at_idx(i as usize));
        }
        let lp = classify_line(&buf);
        sum.add(&lp.black);
    }
    sum
}

/// 判断「黑方在 (r,c) 落子是否形成禁手」。
///
/// - 调用前要求 `board.at(r, c) == Empty`。
/// - 函数内部 `set` 然后 `clear`，对外 board 状态不变（也不影响 hash）。
/// - 五连优先：若刚好 5 连且无长连，返回 `None`（合法胜着）。
/// - 长连 ≥6：返回 `Some(LongConnect)`。
/// - delta(live4 + dead4) ≥ 2：`Some(DoubleFour)`。
/// - delta(live3) ≥ 2：`Some(DoubleThree)`。
pub fn check_forbidden(board: &mut Board, r: usize, c: usize) -> Option<ForbiddenKind> {
    debug_assert_eq!(board.at(r, c), Stone::Empty);
    let cell = idx(r, c);

    // 1. 落子前 PatternCount。
    let before = black_pc_through(board, cell);

    // 2. 临时落子。
    board.set(r, c, Stone::Black);

    // 3. 检查最长连续段。
    let run = max_run_through(board, r, c);

    // 4. 落子后 PatternCount。
    let after = black_pc_through(board, cell);

    // 5. 撤子。
    board.clear(r, c);

    // 6. 判定。
    if run >= 6 {
        return Some(ForbiddenKind::LongConnect);
    }
    if run == 5 {
        // 正好 5 连：胜负优先于禁手，合法。
        return None;
    }

    let new_four = (after.live4 + after.dead4).saturating_sub(before.live4 + before.dead4);
    if new_four >= 2 {
        return Some(ForbiddenKind::DoubleFour);
    }

    let new_live3 = after.live3.saturating_sub(before.live3);
    if new_live3 >= 2 {
        return Some(ForbiddenKind::DoubleThree);
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::Board;

    #[test]
    fn detects_long_connect() {
        // 黑 4 连，左右各有一个空，再往左一格也是黑：BBBB_B
        // 在 idx 4 (中间空格) 落子 → BBBBBB → 6 连 → LongConnect。
        let mut b = Board::new();
        b.set(7, 0, Stone::Black);
        b.set(7, 1, Stone::Black);
        b.set(7, 2, Stone::Black);
        b.set(7, 3, Stone::Black);
        // (7,4) 空
        b.set(7, 5, Stone::Black);
        let kind = check_forbidden(&mut b, 7, 4);
        assert_eq!(kind, Some(ForbiddenKind::LongConnect));
    }

    #[test]
    fn five_in_row_overrides_forbidden() {
        // 4 个连续黑 + 在右端落子 → 正好 5 连 → 合法（None）。
        let mut b = Board::new();
        for c in 3..7 {
            b.set(7, c, Stone::Black);
        }
        let kind = check_forbidden(&mut b, 7, 7);
        assert_eq!(kind, None, "正好 5 连应当合法");
    }

    #[test]
    fn detects_double_three() {
        // 复用 smoke 已知双三局面：黑已有 (7,6)(7,8)(5,7)(6,7)，下 (7,7) 同时
        // 形成行活三 + 列活三。
        let mut b = Board::new();
        b.set(7, 6, Stone::Black);
        b.set(7, 8, Stone::Black);
        b.set(5, 7, Stone::Black);
        b.set(6, 7, Stone::Black);
        let kind = check_forbidden(&mut b, 7, 7);
        assert_eq!(kind, Some(ForbiddenKind::DoubleThree));
    }

    #[test]
    fn detects_double_four() {
        // 构造一手同时形成两个四：
        // 行 7 已有 (7,3)(7,4)(7,6)(7,7) → 中间空 (7,5) 落子后 BBBBB? 不对，会 5 连。
        // 改：行 7 仅 (7,3)(7,4)(7,6)（dead4 的一半，不是四）。
        // 重新设计：用「四」+「四」共享一手。
        //   行 7: (7,3)(7,4)(7,6) → 落 (7,5) 后形成 BBBB （位置 3-6 连续 4 个）→ 一个四
        //   列 5: (4,5)(5,5)(6,5) → 落 (7,5) 后位置 4-7 连续 4 个 → 又一个四
        let mut b = Board::new();
        b.set(7, 3, Stone::Black);
        b.set(7, 4, Stone::Black);
        b.set(7, 6, Stone::Black);
        b.set(4, 5, Stone::Black);
        b.set(5, 5, Stone::Black);
        b.set(6, 5, Stone::Black);
        let kind = check_forbidden(&mut b, 7, 5);
        assert_eq!(kind, Some(ForbiddenKind::DoubleFour));
    }

    #[test]
    fn single_three_is_legal() {
        // 单活三不是禁手。
        let mut b = Board::new();
        b.set(7, 6, Stone::Black);
        b.set(7, 8, Stone::Black);
        let kind = check_forbidden(&mut b, 7, 7);
        assert_eq!(kind, None);
    }

    #[test]
    fn board_state_unchanged_after_check() {
        // check_forbidden 内部 set/clear，对外 board 必须不变。
        let mut b = Board::new();
        b.set(7, 6, Stone::Black);
        b.set(7, 8, Stone::Black);
        let hash_before = b.hash();
        let stones_before = b.stones();
        let _ = check_forbidden(&mut b, 7, 7);
        assert_eq!(b.hash(), hash_before);
        assert_eq!(b.stones(), stones_before);
        assert_eq!(b.at(7, 7), Stone::Empty);
    }
}
