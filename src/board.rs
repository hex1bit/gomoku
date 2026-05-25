//! Gomoku 棋盘表示。
//!
//! B 阶段：仅迁移现有类型与常量，行为不变。
//! 后续 C2 会一维化 + Stone enum；C3 棋盘大小运行时化。

pub const SIZE: usize = 15;
pub const WIN_LEN: usize = 5;

pub const EMPTY: u8 = 0;
pub const BLACK: u8 = 1; // 玩家
pub const WHITE: u8 = 2; // AI

pub type Board = [[u8; SIZE]; SIZE];

#[inline]
pub fn empty_board() -> Board {
    [[EMPTY; SIZE]; SIZE]
}
