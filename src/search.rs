//! αβ minimax + 候选生成。B 阶段保持原算法，行为不变。
//!
//! D5/D7/D8/D9 会替换为：TT + 迭代加深 + PVS + VCF + 增量候选。

use crate::board::{BLACK, Board, EMPTY, SIZE, WHITE};
use crate::eval::{WIN_SCORE, evaluate_board};
use crate::rules::check_win;

/// 半径 2 邻域候选。
pub fn get_candidates(board: &Board) -> Vec<(usize, usize)> {
    let mut seen = vec![false; SIZE * SIZE];
    let mut any = false;
    for r in 0..SIZE {
        for c in 0..SIZE {
            if board[r][c] == EMPTY {
                continue;
            }
            any = true;
            for dr in -2i32..=2 {
                for dc in -2i32..=2 {
                    let nr = r as i32 + dr;
                    let nc = c as i32 + dc;
                    if nr >= 0 && nr < SIZE as i32 && nc >= 0 && nc < SIZE as i32 {
                        let (nr, nc) = (nr as usize, nc as usize);
                        if board[nr][nc] == EMPTY {
                            seen[nr * SIZE + nc] = true;
                        }
                    }
                }
            }
        }
    }
    if !any {
        return vec![(SIZE / 2, SIZE / 2)];
    }
    seen.iter()
        .enumerate()
        .filter(|(_, v)| **v)
        .map(|(i, _)| (i / SIZE, i % SIZE))
        .collect()
}

pub fn minimax(
    board: &mut Board,
    depth: i32,
    mut alpha: i64,
    mut beta: i64,
    maximizing: bool,
    ai: u8,
) -> i64 {
    if depth == 0 {
        return evaluate_board(board, ai);
    }
    let human = if ai == WHITE { BLACK } else { WHITE };
    let player = if maximizing { ai } else { human };
    let mut candidates = get_candidates(board);
    if candidates.is_empty() {
        return 0;
    }

    candidates.sort_by_cached_key(|&(r, c)| {
        board[r][c] = player;
        let s = evaluate_board(board, ai);
        board[r][c] = EMPTY;
        if maximizing { -s } else { s }
    });
    candidates.truncate(10);

    if maximizing {
        let mut best = i64::MIN + 1;
        for (r, c) in candidates {
            board[r][c] = player;
            if check_win(board, r, c, player) {
                board[r][c] = EMPTY;
                return WIN_SCORE + depth as i64 * 100;
            }
            let val = minimax(board, depth - 1, alpha, beta, false, ai);
            board[r][c] = EMPTY;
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
            board[r][c] = player;
            if check_win(board, r, c, player) {
                board[r][c] = EMPTY;
                return -(WIN_SCORE + depth as i64 * 100);
            }
            let val = minimax(board, depth - 1, alpha, beta, true, ai);
            board[r][c] = EMPTY;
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

pub fn ai_best_move(board: &mut Board, ai: u8) -> Option<(usize, usize)> {
    let mut candidates = get_candidates(board);
    if candidates.is_empty() {
        return None;
    }

    candidates.sort_by_cached_key(|&(r, c)| {
        board[r][c] = ai;
        let s = evaluate_board(board, ai);
        board[r][c] = EMPTY;
        -s
    });
    candidates.truncate(15);

    let depth = 4;
    let mut best_val = i64::MIN + 1;
    let mut best_move = candidates[0];
    let mut alpha = i64::MIN + 1;

    for (r, c) in candidates {
        board[r][c] = ai;
        if check_win(board, r, c, ai) {
            board[r][c] = EMPTY;
            return Some((r, c));
        }
        let val = minimax(board, depth - 1, alpha, i64::MAX - 1, false, ai);
        board[r][c] = EMPTY;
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
