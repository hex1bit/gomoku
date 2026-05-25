//! Gomoku 棋盘表示。
//!
//! - C1：`Stone` enum 取代 `EMPTY/BLACK/WHITE: u8` 魔法常量。
//! - C2：`Board` 改 struct，`cells` 一维化，外部仅通过 `at/set/clear` 访问；
//!   维护 `stones` 计数，便于「空盘判定」和未来 Zobrist。
//! - D4：`hash: u64` 字段在 `set/clear` 中维护 Zobrist。

use crate::zobrist::Zobrist;

pub const SIZE: usize = 15;
pub const WIN_LEN: usize = 5;
pub const CELLS: usize = SIZE * SIZE;

/// 棋子颜色。`#[repr(u8)]` + `Empty = 0` 与历史 u8 编码兼容，便于将来 Zobrist 索引。
#[repr(u8)]
#[derive(Copy, Clone, Eq, PartialEq, Debug, Hash)]
pub enum Stone {
    Empty = 0,
    Black = 1,
    White = 2,
}

impl Stone {
    /// 返回对手；要求 `self != Empty`。
    #[inline]
    pub fn opp(self) -> Stone {
        match self {
            Stone::Black => Stone::White,
            Stone::White => Stone::Black,
            Stone::Empty => panic!("Stone::Empty.opp()"),
        }
    }
}

/// `(row, col)`。
pub type Coord = (usize, usize);

#[inline]
pub fn idx(r: usize, c: usize) -> usize {
    r * SIZE + c
}

#[inline]
pub fn from_idx(i: usize) -> Coord {
    (i / SIZE, i % SIZE)
}

#[derive(Clone)]
pub struct Board {
    cells: [Stone; CELLS],
    stones: u16,
    hash: u64,
}

impl Board {
    /// 空棋盘。
    pub fn new() -> Self {
        Board {
            cells: [Stone::Empty; CELLS],
            stones: 0,
            hash: 0,
        }
    }

    #[inline]
    pub fn size(&self) -> usize {
        SIZE
    }

    #[inline]
    pub fn at(&self, r: usize, c: usize) -> Stone {
        self.cells[idx(r, c)]
    }

    /// 用一维 idx 直接读 cell（给 LINES 表/增量评估用）。
    #[inline]
    pub fn at_idx(&self, i: usize) -> Stone {
        self.cells[i]
    }

    /// 落子。要求 `s != Empty` 且 `(r,c)` 当前为 `Empty`（debug assert）。
    #[inline]
    pub fn set(&mut self, r: usize, c: usize, s: Stone) {
        debug_assert_ne!(s, Stone::Empty, "set with Empty; use clear instead");
        let i = idx(r, c);
        debug_assert_eq!(self.cells[i], Stone::Empty, "set on occupied cell");
        self.cells[i] = s;
        self.stones += 1;
        self.hash ^= Zobrist::global().cell(i, s);
    }

    /// 撤子。要求 `(r,c)` 当前非 `Empty`（debug assert）。
    #[inline]
    pub fn clear(&mut self, r: usize, c: usize) {
        let i = idx(r, c);
        let s = self.cells[i];
        debug_assert_ne!(s, Stone::Empty, "clear on empty cell");
        self.hash ^= Zobrist::global().cell(i, s);
        self.cells[i] = Stone::Empty;
        self.stones -= 1;
    }

    #[inline]
    pub fn stones(&self) -> u16 {
        self.stones
    }

    /// Zobrist 哈希（不含 side-to-move）。
    #[inline]
    pub fn hash(&self) -> u64 {
        self.hash
    }
}

impl Default for Board {
    fn default() -> Self {
        Self::new()
    }
}
