//! 烟囱测试：模块拆分 + C1/C2 后的 invariants。

use gomoku::board::{Board, SIZE, Stone};
use gomoku::eval::{WIN_SCORE, evaluate_board, score_line};
use gomoku::rules::check_win;
use gomoku::search::{ai_best_move, get_candidates};

#[test]
fn empty_board_is_zero_eval() {
    let b = Board::new();
    assert_eq!(evaluate_board(&b, Stone::Black), 0);
    assert_eq!(evaluate_board(&b, Stone::White), 0);
    for r in 0..SIZE {
        for c in 0..SIZE {
            assert_eq!(b.at(r, c), Stone::Empty);
        }
    }
    assert_eq!(b.stones(), 0);
}

#[test]
fn set_and_clear_track_stones() {
    let mut b = Board::new();
    b.set(7, 7, Stone::Black);
    assert_eq!(b.at(7, 7), Stone::Black);
    assert_eq!(b.stones(), 1);
    b.set(7, 8, Stone::White);
    assert_eq!(b.stones(), 2);
    b.clear(7, 7);
    assert_eq!(b.at(7, 7), Stone::Empty);
    assert_eq!(b.stones(), 1);
}

#[test]
fn stone_opp() {
    assert_eq!(Stone::Black.opp(), Stone::White);
    assert_eq!(Stone::White.opp(), Stone::Black);
}

#[test]
fn check_win_detects_horizontal_five() {
    let mut b = Board::new();
    for c in 3..8 {
        b.set(7, c, Stone::Black);
    }
    assert!(check_win(&b, 7, 5, Stone::Black));
    assert!(!check_win(&b, 7, 5, Stone::White));
}

#[test]
fn check_win_detects_diagonal_five() {
    let mut b = Board::new();
    for k in 0..5 {
        b.set(3 + k, 3 + k, Stone::White);
    }
    assert!(check_win(&b, 5, 5, Stone::White));
}

#[test]
fn check_win_rejects_four_in_row() {
    let mut b = Board::new();
    for c in 3..7 {
        b.set(7, c, Stone::Black);
    }
    assert!(!check_win(&b, 7, 5, Stone::Black));
}

#[test]
fn score_line_recognises_five() {
    let line = vec![
        Stone::Empty,
        Stone::Black,
        Stone::Black,
        Stone::Black,
        Stone::Black,
        Stone::Black,
        Stone::Empty,
    ];
    assert!(score_line(&line, Stone::Black) >= WIN_SCORE);
}

#[test]
fn empty_board_candidates_is_center() {
    let b = Board::new();
    let cands = get_candidates(&b);
    assert_eq!(cands, vec![(SIZE / 2, SIZE / 2)]);
}

#[test]
fn candidates_neighbour_radius_2() {
    let mut b = Board::new();
    b.set(7, 7, Stone::Black);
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
    // 黑方四连，白方 AI 必须阻挡。
    let mut b = Board::new();
    for c in 3..7 {
        b.set(7, c, Stone::Black);
    }
    let m = ai_best_move(&mut b, Stone::White).unwrap();
    assert!(m == (7, 2) || m == (7, 7), "AI 未阻挡活四，走了 {:?}", m);
}
