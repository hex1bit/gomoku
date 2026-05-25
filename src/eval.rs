//! 静态评估（D2 升级版）。
//!
//! - 用 `crate::lines` 静态预生成的 LINES 表，避免 per-call `Vec` 构造（D1）。
//! - 用 `crate::pattern::classify_line` 输出 `PatternCount`，识别活四/冲四/活三/眠三/活二/眠二（D2）。
//! - 聚合后追加"组合奖励"：双活三、四三、双四 → near-win；含 live4 / 五连直接接近 win 分。
//!
//! 旧的字符串扫描风格 `score_line` 保留为单元测试可见的辅助函数，
//! 调用方应使用 `evaluate_board`。

use crate::board::{Board, Stone};
use crate::lines::lines;
use crate::pattern::{LinePatterns, PatternCount, classify_line};

// ── scoring constants ────────────────────────────────────────────
pub const WIN_SCORE: i64 = 10_000_000;
pub const LIVE4: i64 = 1_000_000;
pub const DEAD4: i64 = 100_000;
pub const LIVE3: i64 = 50_000;
pub const DEAD3: i64 = 1_000;
pub const LIVE2: i64 = 100;
pub const DEAD2: i64 = 10;

/// 组合威胁奖励：双活三 / 三四 / 双四 ≈ 接近必胜。
pub const COMBO_NEAR_WIN: i64 = 5_000_000;

/// 把单方的 `PatternCount` 翻译成基础分（不含组合奖励）。
pub fn score_count(pc: &PatternCount) -> i64 {
    pc.five as i64 * WIN_SCORE
        + pc.live4 as i64 * LIVE4
        + pc.dead4 as i64 * DEAD4
        + pc.live3 as i64 * LIVE3
        + pc.dead3 as i64 * DEAD3
        + pc.live2 as i64 * LIVE2
        + pc.dead2 as i64 * DEAD2
}

/// 单方组合威胁奖励。
///
/// - five ≥ 1：交给基础分，已是 WIN_SCORE。
/// - live4 ≥ 1：必胜（对手只能堵一端）→ COMBO_NEAR_WIN。
/// - dead4 ≥ 2（双四）：对手无法同时挡两个 → COMBO_NEAR_WIN。
/// - dead4 ≥ 1 + live3 ≥ 1（四三）：对手只能挡一边 → COMBO_NEAR_WIN。
/// - live3 ≥ 2（双活三）：对手必出活四接 → COMBO_NEAR_WIN。
pub fn score_combo(pc: &PatternCount) -> i64 {
    if pc.five > 0 {
        return 0; // 已含在 score_count 里。
    }
    if pc.live4 > 0 {
        return COMBO_NEAR_WIN;
    }
    if pc.dead4 >= 2 || (pc.dead4 >= 1 && pc.live3 >= 1) {
        return COMBO_NEAR_WIN;
    }
    if pc.live3 >= 2 {
        return COMBO_NEAR_WIN;
    }
    0
}

/// 单方总分 = 基础分 + 组合奖励。
#[inline]
pub fn score_player(pc: &PatternCount) -> i64 {
    score_count(pc) + score_combo(pc)
}

/// 把 `Board` 从 `player` 视角做整盘评估。
pub fn evaluate_board(board: &Board, player: Stone) -> i64 {
    debug_assert_ne!(player, Stone::Empty);
    let mut me_total = PatternCount::default();
    let mut opp_total = PatternCount::default();
    let opp = player.opp();

    // 复用一块 buffer，避免 per-line 分配。
    let mut buf: Vec<Stone> = Vec::with_capacity(15);
    for line in lines() {
        buf.clear();
        for &c in line.cells.iter() {
            buf.push(board.at_idx(c as usize));
        }
        let lp = classify_line(&buf);
        let (mine, theirs) = match player {
            Stone::Black => (&lp.black, &lp.white),
            Stone::White => (&lp.white, &lp.black),
            Stone::Empty => unreachable!(),
        };
        me_total.add(mine);
        opp_total.add(theirs);
    }
    let _ = opp; // 未直接使用变量，仅做对照说明。

    score_player(&me_total) - score_player(&opp_total)
}

// ── 辅助：按线编号取一线的 `LinePatterns`（给增量评估用）。

/// 提取指定 line_id 的当前 `LinePatterns`。
pub fn line_patterns_at(board: &Board, line_id: u16) -> LinePatterns {
    let line = &lines()[line_id as usize];
    let mut buf: Vec<Stone> = Vec::with_capacity(line.cells.len());
    for &c in line.cells.iter() {
        buf.push(board.at_idx(c as usize));
    }
    classify_line(&buf)
}

/// 单线分（供 Incremental 维护用）：返回 `[black_score, white_score]`，
/// 分数定义与 `evaluate_board` 一致（含组合奖励——但**组合奖励在线级会重复**，
/// 因此 Incremental 选择只在 line 上保存 base 分，combo 在聚合时一次性加）。
#[inline]
pub fn line_base_scores(lp: &LinePatterns) -> [i64; 2] {
    [score_count(&lp.black), score_count(&lp.white)]
}

// ── 旧 API 兼容（仅给内部测试调用）─────────────────────────────

/// 旧版 score_line（B 阶段算法）。保留是为了 smoke 测试保持兼容；
/// 新代码请用 `pattern::classify_line` + `score_count`。
pub fn score_line(line: &[Stone], player: Stone) -> i64 {
    let pc = match player {
        Stone::Black => classify_line(line).black,
        Stone::White => classify_line(line).white,
        Stone::Empty => panic!("score_line(Empty)"),
    };
    score_count(&pc)
}
