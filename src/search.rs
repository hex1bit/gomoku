//! αβ minimax + 候选生成。C1/C2 类型替换；算法保持 B 阶段原样。
//!
//! D5/D7/D8/D9 会替换为：TT + 迭代加深 + PVS + VCF + 增量候选。

use crate::board::{Board, Coord, SIZE, Stone, from_idx};
use crate::eval::{WIN_SCORE, evaluate_board};
use crate::rules::check_win;

/// 半径 2 邻域候选。空盘返回中心。
pub fn get_candidates(board: &Board) -> Vec<Coord> {
    if board.stones() == 0 {
        return vec![(SIZE / 2, SIZE / 2)];
    }
    let mut seen = vec![false; SIZE * SIZE];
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
    seen.iter()
        .enumerate()
        .filter(|(_, v)| **v)
        .map(|(i, _)| from_idx(i))
        .collect()
}

pub fn minimax(
    board: &mut Board,
    depth: i32,
    mut alpha: i64,
    mut beta: i64,
    maximizing: bool,
    ai: Stone,
) -> i64 {
    debug_assert_ne!(ai, Stone::Empty);
    if depth == 0 {
        return evaluate_board(board, ai);
    }
    let player = if maximizing { ai } else { ai.opp() };
    let mut candidates = get_candidates(board);
    if candidates.is_empty() {
        return 0;
    }

    candidates.sort_by_cached_key(|&(r, c)| {
        board.set(r, c, player);
        let s = evaluate_board(board, ai);
        board.clear(r, c);
        if maximizing { -s } else { s }
    });
    candidates.truncate(10);

    if maximizing {
        let mut best = i64::MIN + 1;
        for (r, c) in candidates {
            board.set(r, c, player);
            if check_win(board, r, c, player) {
                board.clear(r, c);
                return WIN_SCORE + depth as i64 * 100;
            }
            let val = minimax(board, depth - 1, alpha, beta, false, ai);
            board.clear(r, c);
            if val > best {
                best = val;
            }
            if best > alpha {
                alpha = best;
            }
            if alpha >= beta {
                break;
            }
        }
        best
    } else {
        let mut best = i64::MAX - 1;
        for (r, c) in candidates {
            board.set(r, c, player);
            if check_win(board, r, c, player) {
                board.clear(r, c);
                return -(WIN_SCORE + depth as i64 * 100);
            }
            let val = minimax(board, depth - 1, alpha, beta, true, ai);
            board.clear(r, c);
            if val < best {
                best = val;
            }
            if best < beta {
                beta = best;
            }
            if alpha >= beta {
                break;
            }
        }
        best
    }
}

pub fn ai_best_move(board: &mut Board, ai: Stone) -> Option<Coord> {
    debug_assert_ne!(ai, Stone::Empty);
    let mut candidates = get_candidates(board);
    if candidates.is_empty() {
        return None;
    }

    candidates.sort_by_cached_key(|&(r, c)| {
        board.set(r, c, ai);
        let s = evaluate_board(board, ai);
        board.clear(r, c);
        -s
    });
    candidates.truncate(15);

    let depth = 4;
    let mut best_val = i64::MIN + 1;
    let mut best_move = candidates[0];
    let mut alpha = i64::MIN + 1;

    for (r, c) in candidates {
        board.set(r, c, ai);
        if check_win(board, r, c, ai) {
            board.clear(r, c);
            return Some((r, c));
        }
        let val = minimax(board, depth - 1, alpha, i64::MAX - 1, false, ai);
        board.clear(r, c);
        if val > best_val {
            best_val = val;
            best_move = (r, c);
        }
        if best_val > alpha {
            alpha = best_val;
        }
    }
    Some(best_move)
}
