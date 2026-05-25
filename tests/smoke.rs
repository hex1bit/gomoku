//! 烟囱测试：模块拆分 + C1/C2 + D4/D5/D7/D8 后的 invariants。

use std::time::Instant;

use gomoku::board::{Board, SIZE, Stone};
use gomoku::eval::{WIN_SCORE, evaluate_board, score_line};
use gomoku::forbidden::{ForbiddenKind, check_forbidden};
use gomoku::rules::check_win;
use gomoku::search::{SearchLimits, ai_best_move, ai_best_move_with_tt, get_candidates};
use gomoku::tt::{Bound, Tt};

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

// ── D4 Zobrist ───────────────────────────────────────────────────

#[test]
fn hash_xor_self_inverse() {
    // set 后 clear，hash 应回到 0。
    let mut b = Board::new();
    let h0 = b.hash();
    b.set(7, 7, Stone::Black);
    assert_ne!(b.hash(), h0);
    b.clear(7, 7);
    assert_eq!(b.hash(), h0);
}

#[test]
fn different_positions_distinct_hash() {
    // 不同布局应产生不同 hash（极大概率）。
    let mut a = Board::new();
    let mut b = Board::new();
    a.set(7, 7, Stone::Black);
    a.set(7, 8, Stone::White);
    b.set(7, 8, Stone::White);
    b.set(7, 7, Stone::Black);
    // 顺序无关：相同最终布局 hash 必相同。
    assert_eq!(a.hash(), b.hash());

    let mut c = Board::new();
    c.set(7, 7, Stone::White); // 不同颜色
    c.set(7, 8, Stone::Black);
    assert_ne!(a.hash(), c.hash());
}

// ── D5 TT ────────────────────────────────────────────────────────

#[test]
fn tt_probe_after_store() {
    let mut tt = Tt::new(1);
    assert!(tt.slots() >= 1);
    let key = 0xDEADBEEF_CAFEBABE_u64;
    assert!(tt.probe(key).is_none());
    tt.store(key, 42, Some((7, 7)), 5, Bound::Exact);
    let e = tt.probe(key).expect("hit after store");
    assert_eq!(e.value, 42);
    assert_eq!(e.depth, 5);
    assert_eq!(e.best_move(), Some((7, 7)));
    assert_eq!(e.bound(), Bound::Exact);
}

#[test]
fn tt_clear_resets() {
    let mut tt = Tt::new(1);
    tt.store(123, 1, None, 1, Bound::Lower);
    assert!(tt.probe(123).is_some());
    tt.clear();
    assert!(tt.probe(123).is_none());
}

// ── D7 search: mate / time ──────────────────────────────────────

#[test]
fn mate_in_one_for_self() {
    // 黑四连一头开放：黑走子下一手必胜（mate-in-1）。
    let mut b = Board::new();
    for c in 3..7 {
        b.set(7, c, Stone::Black);
    }
    let m = ai_best_move(&mut b, Stone::Black).unwrap();
    assert!(m == (7, 7) || m == (7, 2), "AI 未拿下必胜点，走了 {:?}", m);
}

#[test]
fn time_limit_respected() {
    // 设硬时限 200ms，搜索必须在 ~500ms 内返回（含一些余量）。
    let mut b = Board::new();
    b.set(7, 7, Stone::Black);
    let mut tt = Tt::new(4);
    let limits = SearchLimits::timed(20, 200);
    let t0 = Instant::now();
    let (mv, info) = ai_best_move_with_tt(&mut b, Stone::White, &mut tt, limits);
    let dt = t0.elapsed().as_millis() as u64;
    assert!(mv.is_some());
    assert!(dt < 500, "search 用时 {}ms 超过预期", dt);
    assert!(info.depth_reached >= 1);
}

#[test]
fn search_does_not_corrupt_board_on_timeout() {
    // 触发 timeout 也不能污染 board：搜完后 hash 与 stones 必须与搜前完全一致。
    let mut b = Board::new();
    b.set(7, 7, Stone::Black);
    b.set(8, 8, Stone::White);
    b.set(7, 8, Stone::Black);
    let stones_before = b.stones();
    let hash_before = b.hash();

    let mut tt = Tt::new(4);
    // 给一个非常紧的硬时限，强制 timeout 在递归中间发生。
    let limits = SearchLimits::timed(20, 5);
    let _ = ai_best_move_with_tt(&mut b, Stone::White, &mut tt, limits);

    assert_eq!(b.stones(), stones_before, "search 后 stones 数变了");
    assert_eq!(
        b.hash(),
        hash_before,
        "search 后 hash 变了——make/unmake 不平衡"
    );
}

// ── D2 组合威胁识别 ─────────────────────────────────────────

#[test]
fn double_three_is_recognized_as_near_win() {
    // 黑双活三：水平 _BBB_ + 垂直 _BBB_ 共用中心点。
    // 评估应远高于普通局面（接近 COMBO_NEAR_WIN）。
    use gomoku::eval::COMBO_NEAR_WIN;
    let mut b = Board::new();
    // 横向活三 6,7,8 / 垂直活三 (5,7)(6,7)(7,7) → 共用 (6,7) 实际上不正交，重新设计：
    // 双活三需要两个独立活三。设计：
    //   行 7: 6,7,8 = Black（活三）
    //   列 8: 5,8 / 6,8 / 7,8 = Black？(7,8) 已是黑 → 列也三连。
    b.set(7, 6, Stone::Black);
    b.set(7, 7, Stone::Black);
    b.set(7, 8, Stone::Black);
    b.set(5, 8, Stone::Black);
    b.set(6, 8, Stone::Black);
    // 此时 (7,8) 同时在行的 _BBB_ 里和列的 BBB_ 里
    // 列 8: rows 5,6,7 = Black, row 4=Empty, row 8=Empty → _BBB_ 活三 ✓
    // 行 7: cols 6,7,8 = Black, col 5=Empty, col 9=Empty → _BBB_ 活三 ✓
    let s = evaluate_board(&b, Stone::Black);
    assert!(
        s >= COMBO_NEAR_WIN / 2,
        "双活三未识别为近胜：score = {}, 期望 ≥ {}",
        s,
        COMBO_NEAR_WIN / 2
    );
}

#[test]
fn ai_makes_double_three_attack() {
    // 双活三是黑禁手——所以用 AI=白 演示同样的进攻（白不受禁手约束）。
    // 局面：(7,6)(7,8)(5,7)(6,7) 都是白，下 (7,7) 同时形成行三 + 列三。
    let mut b = Board::new();
    b.set(7, 6, Stone::White);
    b.set(7, 8, Stone::White);
    b.set(5, 7, Stone::White);
    b.set(6, 7, Stone::White);
    // 黑方在远端落几个不影响的子。
    b.set(0, 0, Stone::Black);
    b.set(0, 1, Stone::Black);
    let m = ai_best_move(&mut b, Stone::White).unwrap();
    assert_eq!(m, (7, 7), "AI 没识别出双活三机会，走了 {:?}", m);
}

// ── E1 黑禁手 ───────────────────────────────────────────────

#[test]
fn forbidden_double_three_blocks_black() {
    // 经典黑双活三局面：(7,6)(7,8)(5,7)(6,7) 下 (7,7) 同时形成行三+列三。
    let mut b = Board::new();
    b.set(7, 6, Stone::Black);
    b.set(7, 8, Stone::Black);
    b.set(5, 7, Stone::Black);
    b.set(6, 7, Stone::Black);
    assert_eq!(
        check_forbidden(&mut b, 7, 7),
        Some(ForbiddenKind::DoubleThree)
    );
}

#[test]
fn forbidden_long_connect_six() {
    // BBBB_B 下中间空格 → 6 连 → 长连禁手。
    let mut b = Board::new();
    for c in 0..4 {
        b.set(7, c, Stone::Black);
    }
    b.set(7, 5, Stone::Black);
    assert_eq!(
        check_forbidden(&mut b, 7, 4),
        Some(ForbiddenKind::LongConnect)
    );
}

#[test]
fn ai_as_black_avoids_forbidden() {
    // AI 执黑：在已构成「双三/双四 候选」局面里，AI 必须选其它点（或认输）。
    let mut b = Board::new();
    // 故意构造：黑 (7,6)(7,8)(5,7)(6,7)，黑（AI）下 (7,7) 会触发双三禁手。
    b.set(7, 6, Stone::Black);
    b.set(7, 8, Stone::Black);
    b.set(5, 7, Stone::Black);
    b.set(6, 7, Stone::Black);
    // 让白也有几个子，避免局面太单薄。
    b.set(0, 0, Stone::White);
    b.set(14, 14, Stone::White);
    let m = ai_best_move(&mut b, Stone::Black);
    if let Some((r, c)) = m {
        // 验证 AI 选的点不是禁手。
        assert_ne!((r, c), (7, 7), "AI 执黑下出了双三禁手");
        let still_forbidden = check_forbidden(&mut b, r, c);
        assert_eq!(
            still_forbidden,
            None,
            "AI 执黑选了禁手点 {:?}: {:?}",
            (r, c),
            still_forbidden
        );
    }
    // m == None 也合法：表示 AI 认输（黑全禁手）。
}

#[test]
fn white_immune_to_forbidden_rules() {
    // 白方下「双活三」是合法的——禁手只针对黑。
    // 验证手段：把上面双三局面的所有黑换成白，AI 执白应该乐于下 (7,7)。
    let mut b = Board::new();
    b.set(7, 6, Stone::White);
    b.set(7, 8, Stone::White);
    b.set(5, 7, Stone::White);
    b.set(6, 7, Stone::White);
    b.set(0, 0, Stone::Black);
    b.set(0, 1, Stone::Black);
    let m = ai_best_move(&mut b, Stone::White).unwrap();
    assert_eq!(m, (7, 7), "白方应可下双活三，AI 却选了 {:?}", m);
}
