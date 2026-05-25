//! Zobrist 哈希：每格 × {Black, White} 一个 u64 随机量；side-to-move 单独一个 u64。
//!
//! - `Empty` 不入表（落子/撤子都是异或同一个常量两次自抵消）。
//! - 全局唯一，`OnceLock` 初始化。
//! - 用确定性 xorshift64 种子，便于测试与回归对照。
//!
//! 设计与"P2-pseudo §2"一致；按本项目对原文档的修订采纳「side 进 hash」。

use std::sync::OnceLock;

use crate::board::{CELLS, Stone};

pub struct Zobrist {
    /// `z[idx][s]`，s: 0=Black, 1=White。
    z: [[u64; 2]; CELLS],
    /// side-to-move 翻转用的常量。
    side: u64,
}

impl Zobrist {
    fn new() -> Self {
        // xorshift64 + 固定种子，保证编译期到运行期的可复现性。
        let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut next = || -> u64 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        let mut z = [[0u64; 2]; CELLS];
        for cell in z.iter_mut() {
            cell[0] = next();
            cell[1] = next();
        }
        let side = next();
        Zobrist { z, side }
    }

    /// 全局共享实例。
    pub fn global() -> &'static Zobrist {
        static INSTANCE: OnceLock<Zobrist> = OnceLock::new();
        INSTANCE.get_or_init(Self::new)
    }

    /// 该格、该色的 Zobrist 单元。`Empty` 返回 0（异或不变）。
    #[inline]
    pub fn cell(&self, idx: usize, s: Stone) -> u64 {
        match s {
            Stone::Black => self.z[idx][0],
            Stone::White => self.z[idx][1],
            Stone::Empty => 0,
        }
    }

    /// side-to-move 翻转常量。
    #[inline]
    pub fn side(&self) -> u64 {
        self.side
    }

    /// 给定走子方，返回应异或进 hash 的"侧别 key"。
    /// 约定：Black 不异或（key 0），White 异或 `side`。
    #[inline]
    pub fn side_key(&self, side: Stone) -> u64 {
        match side {
            Stone::Black => 0,
            Stone::White => self.side,
            Stone::Empty => panic!("Zobrist::side_key(Empty)"),
        }
    }
}
