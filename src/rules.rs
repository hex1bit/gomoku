//! 胜负判定。C1/C2：用 `Stone` + `Board::at`。

use crate::board::{Board, SIZE, Stone, WIN_LEN};

pub const DIRS: [(i32, i32); 4] = [(0, 1), (1, 0), (1, 1), (1, -1)];

pub fn check_win(board: &Board, row: usize, col: usize, player: Stone) -> bool {
    debug_assert_ne!(player, Stone::Empty);
    for (dr, dc) in DIRS {
        let mut count = 1;
        for sign in [1i32, -1] {
            let mut r = row as i32 + sign * dr;
            let mut c = col as i32 + sign * dc;
            while r >= 0
                && r < SIZE as i32
                && c >= 0
                && c < SIZE as i32
                && board.at(r as usize, c as usize) == player
            {
                count += 1;
                r += sign * dr;
                c += sign * dc;
            }
        }
        if count >= WIN_LEN {
            return true;
        }
    }
    false
}
