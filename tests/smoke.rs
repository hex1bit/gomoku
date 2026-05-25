//! B7 烟囱测试：模块拆分后基本 invariants。
//!
//! 这些测试只验证"重构后行为一致"，不覆盖完整规则——
//! 完整覆盖在 D/E 阶段每模块各自单测中给出。

use gomoku::board::{BLACK, EMPTY, SIZE, WHITE, empty_board};
use gomoku::eval::{WIN_SCORE, evaluate_board, score_line};
use gomoku::rules::check_win;
use gomoku::search::{ai_best_move, get_candidates};

#[test]
fn empty_board_is_zero_eval() {
    let b = empty_board();
    assert_eq!(evaluate_board(&b, BLACK), 0);
    assert_eq!(evaluate_board(&b, WHITE), 0);
    for r in 0..SIZE {
        for c in 0..SIZE {
            assert_eq!(b[r][c], EMPTY);
        }
    }
}

#[test]
fn check_win_detects_horizontal_five() {
    let mut b = empty_board();
    for c in 3..8 {
        b[7][c] = BLACK;
    }
    assert!(check_win(&b, 7, 5, BLACK));
    assert!(!check_win(&b, 7, 5, WHITE));
}

#[test]
fn check_win_detects_diagonal_five() {
    let mut b = empty_board();
    for k in 0..5 {
        b[3 + k][3 + k] = WHITE;
    }
    assert!(check_win(&b, 5, 5, WHITE));
}

#[test]
fn check_win_rejects_four_in_row() {
    let mut b = empty_board();
    for c in 3..7 {
        b[7][c] = BLACK;
    }
    assert!(!check_win(&b, 7, 5, BLACK));
}

#[test]
fn score_line_recognises_five() {
    let line = vec![EMPTY, BLACK, BLACK, BLACK, BLACK, BLACK, EMPTY];
    assert!(score_line(&line, BLACK) >= WIN_SCORE);
}

#[test]
fn empty_board_candidates_is_center() {
    let b = empty_board();
    let cands = get_candidates(&b);
    assert_eq!(cands, vec![(SIZE / 2, SIZE / 2)]);
}

#[test]
fn candidates_neighbour_radius_2() {
    let mut b = empty_board();
    b[7][7] = BLACK;
    let cands = get_candidates(&b);
    // 5x5 邻域去掉中心已落子 = 24 个空位
    assert_eq!(cands.len(), 24);
    assert!(cands.contains(&(5, 5)));
    assert!(cands.contains(&(9, 9)));
    assert!(!cands.contains(&(7, 7))); // 已落子
    assert!(!cands.contains(&(4, 7))); // 半径 3
}

#[test]
fn ai_picks_winning_move() {
    // 黑方四连，白方 AI（在我们设定中 AI=白）应阻挡。
    let mut b = empty_board();
    for c in 3..7 {
        b[7][c] = BLACK;
    }
    let m = ai_best_move(&mut b, WHITE).unwrap();
    // 必走 (7,2) 或 (7,7) 之一阻挡活四
    assert!(m == (7, 2) || m == (7, 7), "AI 未阻挡活四，走了 {:?}", m);
}
