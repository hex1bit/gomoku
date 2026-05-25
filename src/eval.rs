//! 静态评估。B 阶段保持原算法（line 字符串扫描），行为不变。
//!
//! D1/D2/D3 会替换为：静态 LINES 表 + 表驱动 pattern + Incremental 增量评估器。
//! D 阶段重写时会顺便消除以下 clippy 警告。
#![allow(clippy::needless_range_loop)]

use crate::board::{BLACK, Board, EMPTY, SIZE, WHITE, WIN_LEN};

// ── scoring constants ────────────────────────────────────────────
pub const WIN_SCORE: i64 = 10_000_000;
pub const LIVE4: i64 = 1_000_000;
pub const DEAD4: i64 = 100_000;
pub const LIVE3: i64 = 50_000;
pub const DEAD3: i64 = 1_000;
pub const LIVE2: i64 = 100;
pub const DEAD2: i64 = 10;

pub fn score_line(line: &[u8], player: u8) -> i64 {
    let opp = if player == BLACK { WHITE } else { BLACK };
    let n = line.len();
    let mut score = 0i64;
    let mut i = 0;
    while i < n {
        if line[i] == player {
            let start = i;
            while i < n && line[i] == player {
                i += 1;
            }
            let count = i - start;
            let open_left = start > 0 && line[start - 1] == EMPTY;
            let open_right = i < n && line[i] == EMPTY;
            let blocked_both = (start == 0 || line[start - 1] == opp) && (i == n || line[i] == opp);
            if blocked_both {
                continue;
            }
            let live = open_left && open_right;
            score += match count {
                c if c >= 5 => WIN_SCORE,
                4 if live => LIVE4,
                4 => DEAD4,
                3 if live => LIVE3,
                3 => DEAD3,
                2 if live => LIVE2,
                2 => DEAD2,
                _ => 1,
            };
        } else {
            i += 1;
        }
    }
    score
}

pub fn extract_lines(board: &Board) -> Vec<Vec<u8>> {
    let mut lines: Vec<Vec<u8>> = Vec::new();

    // rows
    for r in 0..SIZE {
        lines.push(board[r].to_vec());
    }
    // cols
    for c in 0..SIZE {
        lines.push((0..SIZE).map(|r| board[r][c]).collect());
    }
    // diagonals top-left → bottom-right
    for start in 0..SIZE {
        let diag: Vec<u8> = (0..)
            .map_while(|k| {
                if start + k < SIZE {
                    Some(board[start + k][k])
                } else {
                    None
                }
            })
            .collect();
        if diag.len() >= WIN_LEN {
            lines.push(diag);
        }
        if start > 0 {
            let diag: Vec<u8> = (0..)
                .map_while(|k| {
                    if start + k < SIZE {
                        Some(board[k][start + k])
                    } else {
                        None
                    }
                })
                .collect();
            if diag.len() >= WIN_LEN {
                lines.push(diag);
            }
        }
    }
    // diagonals top-right → bottom-left
    for start in 0..SIZE {
        let diag: Vec<u8> = (0..)
            .map_while(|k| {
                let c = (SIZE - 1) as i32 - k as i32;
                if start + k < SIZE && c >= 0 {
                    Some(board[start + k][c as usize])
                } else {
                    None
                }
            })
            .collect();
        if diag.len() >= WIN_LEN {
            lines.push(diag);
        }
        if start > 0 {
            let c0 = SIZE - 1 - start;
            let diag: Vec<u8> = (0..)
                .map_while(|k| {
                    let c = c0 as i32 - k as i32;
                    if k < SIZE && c >= 0 {
                        Some(board[k][c as usize])
                    } else {
                        None
                    }
                })
                .collect();
            if diag.len() >= WIN_LEN {
                lines.push(diag);
            }
        }
    }
    lines
}

pub fn evaluate_board(board: &Board, player: u8) -> i64 {
    let opp = if player == BLACK { WHITE } else { BLACK };
    let lines = extract_lines(board);
    let mut score = 0i64;
    for line in &lines {
        score += score_line(line, player);
        score -= score_line(line, opp);
    }
    score
}
