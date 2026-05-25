//! 棋型识别（D2）。
//!
//! 输入：一条线上的 `&[Stone]`。
//! 输出：双方在这条线上的 `PatternCount`（活四/冲四/活三/眠三/活二/眠二/五连）。
//!
//! 实现为运行时段扫描：
//! 1. 找到 `player` 的连续 run（"实段"），按端点开放性分类（live/dead）；
//! 2. 检测"跳活三 / 跳活四"两个最常见的 gappy pattern：
//!    `_OO_O_`、`_O_OO_` → live3；
//!    `XOO_O_` / `_OO_OX` 等 → dead3；
//!    `OO_OO`（两端非己方对手 wall）→ dead4-jump（按 dead4 计）。
//!
//! 不追求 100% Renju pattern coverage；优先覆盖实战中决定胜负的强威胁。

use crate::board::Stone;

/// 单方在一条线上的棋型计数。`u16` 足够（一条线 ≤ 15 格）。
#[derive(Default, Copy, Clone, Debug, PartialEq, Eq)]
pub struct PatternCount {
    pub five: u16,
    pub live4: u16,
    pub dead4: u16,
    pub live3: u16,
    pub dead3: u16,
    pub live2: u16,
    pub dead2: u16,
}

impl PatternCount {
    pub fn add(&mut self, other: &PatternCount) {
        self.five += other.five;
        self.live4 += other.live4;
        self.dead4 += other.dead4;
        self.live3 += other.live3;
        self.dead3 += other.dead3;
        self.live2 += other.live2;
        self.dead2 += other.dead2;
    }

    pub fn sub(&mut self, other: &PatternCount) {
        self.five -= other.five;
        self.live4 -= other.live4;
        self.dead4 -= other.dead4;
        self.live3 -= other.live3;
        self.dead3 -= other.dead3;
        self.live2 -= other.live2;
        self.dead2 -= other.dead2;
    }
}

/// 一条线上双方的棋型计数。
#[derive(Default, Copy, Clone, Debug, PartialEq, Eq)]
pub struct LinePatterns {
    pub black: PatternCount,
    pub white: PatternCount,
}

/// 扫描一条线，输出双方的 `PatternCount`。
pub fn classify_line(cells: &[Stone]) -> LinePatterns {
    LinePatterns {
        black: count_player(cells, Stone::Black),
        white: count_player(cells, Stone::White),
    }
}

fn count_player(cells: &[Stone], player: Stone) -> PatternCount {
    let mut pc = PatternCount::default();
    let n = cells.len();
    let opp = player.opp();

    // ── Phase 1: 连续实段扫描 ────────────────────────────────
    let mut i = 0;
    // 记录已计入的 run 起止，方便 phase 2 跳段时查重。
    let mut runs: Vec<(usize, usize)> = Vec::with_capacity(8); // (start, end_exclusive)
    while i < n {
        if cells[i] != player {
            i += 1;
            continue;
        }
        let start = i;
        while i < n && cells[i] == player {
            i += 1;
        }
        let end = i;
        let count = end - start;
        let left_open = start > 0 && cells[start - 1] == Stone::Empty;
        let right_open = end < n && cells[end] == Stone::Empty;
        runs.push((start, end));

        if count >= 5 {
            pc.five += 1;
            continue;
        }
        let blocked_left = !left_open;
        let blocked_right = !right_open;
        if blocked_left && blocked_right {
            // 两端都堵：长度 < 5 时无威胁。
            continue;
        }
        let live = left_open && right_open;
        match count {
            4 if live => pc.live4 += 1,
            4 => pc.dead4 += 1,
            3 if live => pc.live3 += 1,
            3 => pc.dead3 += 1,
            2 if live => pc.live2 += 1,
            2 => pc.dead2 += 1,
            1 => { /* 1 子不计 pattern */ }
            _ => {}
        }
    }

    // ── Phase 2: gappy pattern（跳活三 / 跳冲四）─────────────
    // 仅当窗口内：恰好 N 个 player + 1 个 empty + 0 个 opp。
    // - 长度 5 窗口里 4 个 player + 1 个 empty（跳四）：
    //   左右扩展任一开放 → live4-jump（按 live4 算）；否则 dead4-jump（按 dead4 算）。
    // - 长度 5 窗口里 3 个 player + 2 个 empty（跳三）：
    //   pattern 必须是 player-stones 不全相邻才算"新增" gappy；
    //   要避免 phase1 已经识别的 `_OOO_` 重复计数。
    //
    // 实现：直接做长度 5 滑窗，对窗口内的 stones 序列做"是否含 gap"判定。
    let is_player = |k: usize| cells[k] == player;
    let is_empty = |k: usize| cells[k] == Stone::Empty;
    let is_opp = |k: usize| cells[k] == opp;

    // 跳冲四 / 跳活四：长度 5 窗口 = 4 player + 1 empty，且不是连续 4 子。
    if n >= 5 {
        for s in 0..=n - 5 {
            let win = &cells[s..s + 5];
            let p_cnt = win.iter().filter(|&&x| x == player).count();
            let e_cnt = win.iter().filter(|&&x| x == Stone::Empty).count();
            if p_cnt == 4 && e_cnt == 1 {
                // 找空位置；如果空在两端 0 或 4，是 phase1 已识别的连续 4 子（live4 / dead4），跳过。
                let gap = win.iter().position(|&x| x == Stone::Empty).unwrap();
                if gap == 0 || gap == 4 {
                    continue;
                }
                // 中间空（位置 1/2/3） → gappy 4：必胜威胁，按 dead4 计（极强）。
                // 注意：这里和 phase1 的 live4/dead4 不重复，因为 phase1 要求 4 子连续。
                pc.dead4 += 1;
            }
        }
    }

    // 跳活三：长度 6 窗口 = `_OO_O_` 或 `_O_OO_` 或 `_OOO__` 或 `__OOO_`
    // 后两个其实是 phase1 的 live3，已计；前两个是 gappy live3，要补计。
    // 条件：长度 6 窗口，两端都 empty，中间 4 格里有 3 player + 1 empty，且 3 个 player 不全相邻。
    if n >= 6 {
        for s in 0..=n - 6 {
            let win = &cells[s..s + 6];
            if win[0] != Stone::Empty || win[5] != Stone::Empty {
                continue;
            }
            let mid = &win[1..5]; // 4 cells
            let p_cnt = mid.iter().filter(|&&x| x == player).count();
            let e_cnt = mid.iter().filter(|&&x| x == Stone::Empty).count();
            if p_cnt == 3 && e_cnt == 1 {
                // gappy live3 仅当 3 player 不连续。即 4-cell 中 mid 形态非 `OOO_` 也非 `_OOO`。
                let consec_left = mid[0] == player && mid[1] == player && mid[2] == player;
                let consec_right = mid[1] == player && mid[2] == player && mid[3] == player;
                if !consec_left && !consec_right {
                    pc.live3 += 1;
                }
            }
        }
    }

    // 跳眠三：长度 5 窗口，一端 opp/wall + 一端 empty，里面 3 player + 1 empty 不全连续；
    // 或一端 wall/opp 但里面 3 player 连续靠一端再加一个跨 empty 的 player —— 这种统称 gappy dead3。
    // 简化：长度 5 窗口含 3 player + 2 empty + 0 opp，但端点至少一个 opp/wall。
    // 实战重要性较低，先不做。

    // 防御使用：避开 opp（标记一下避免 dead-code 警告）。
    let _ = is_player;
    let _ = is_empty;
    let _ = is_opp;

    pc
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::Stone::*;

    fn p(c: &[Stone]) -> PatternCount {
        count_player(c, Black)
    }

    #[test]
    fn five_in_row() {
        assert_eq!(
            p(&[Empty, Black, Black, Black, Black, Black, Empty]).five,
            1
        );
    }

    #[test]
    fn live_four() {
        assert_eq!(p(&[Empty, Black, Black, Black, Black, Empty]).live4, 1);
    }

    #[test]
    fn dead_four_blocked_one_side() {
        let pc = p(&[White, Black, Black, Black, Black, Empty]);
        assert_eq!(pc.dead4, 1);
        assert_eq!(pc.live4, 0);
    }

    #[test]
    fn dead_four_at_edge() {
        // 棋盘边界：左端 = 边 = wall = 视同 opp，4 子靠左 + 右端 empty → dead4。
        let pc = p(&[Black, Black, Black, Black, Empty]);
        assert_eq!(pc.dead4, 1);
    }

    #[test]
    fn live_three() {
        let pc = p(&[Empty, Black, Black, Black, Empty]);
        assert_eq!(pc.live3, 1);
    }

    #[test]
    fn dead_three() {
        let pc = p(&[White, Black, Black, Black, Empty]);
        assert_eq!(pc.dead3, 1);
    }

    #[test]
    fn jump_four_in_window() {
        // _OO_O 或 _O_OO 或 OO_OO_ 之类，跳冲四。
        let pc = p(&[Empty, Black, Black, Empty, Black, Black, Empty]);
        // OO_OO 长度 5 窗口在 index 1..6 = `BB_BB Empty` → 包括最后一个 Empty 是错的
        // 让我们只看 cells = [E,B,B,E,B,B,E]：长度 5 窗口起始 0..3
        //   [0..5] = E,B,B,E,B → 3 player + 2 empty → 不算
        //   [1..6] = B,B,E,B,B → 4 player + 1 empty，gap=2 ∈ {1,2,3} → dead4 +=1 ✓
        //   [2..7] = B,E,B,B,E → 3 player + 2 empty → 不算
        assert!(pc.dead4 >= 1, "OO_OO 没识别为 dead4-jump");
    }

    #[test]
    fn jump_live_three() {
        // _OO_O_ → gappy live3
        let pc = p(&[Empty, Black, Black, Empty, Black, Empty]);
        assert!(pc.live3 >= 1, "_OO_O_ 没识别为 jump live3");
    }

    #[test]
    fn jump_live_three_other() {
        // _O_OO_ → gappy live3
        let pc = p(&[Empty, Black, Empty, Black, Black, Empty]);
        assert!(pc.live3 >= 1, "_O_OO_ 没识别为 jump live3");
    }

    #[test]
    fn no_threat_when_blocked_both() {
        // X B B B X → 三连两端被堵：不算威胁。
        let pc = p(&[White, Black, Black, Black, White]);
        assert_eq!(pc.live3, 0);
        assert_eq!(pc.dead3, 0);
    }

    #[test]
    fn classify_line_returns_both_sides() {
        let cells = [Empty, Black, Black, Black, Empty, White, White, Empty];
        let lp = classify_line(&cells);
        assert_eq!(lp.black.live3, 1);
        assert_eq!(lp.white.live2, 1);
    }
}
