//! 置换表（Transposition Table）。
//!
//! - D5：每槽 16 字节 packed entry：`key:u64 + value:i32 + best:u16 + depth:i8 + flag:u8`。
//! - 槽数为 2 的幂，索引用 `key as usize & mask`。
//! - 替换策略：新条目 depth ≥ 旧条目 depth 或老 age 时替换；否则保留旧条目。
//! - `flag` 低 2 bit 存 `Bound`，高 6 bit 存 `age`（0..=63 循环）。
//!
//! 没有把 `key` 拆成「low+verify」，因为 64-bit Zobrist 与 hash% mask 已足够低碰撞。

use crate::board::{SIZE, from_idx, idx};

#[repr(u8)]
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum Bound {
    /// 精确值（PV 节点）。
    Exact = 0,
    /// 下界：搜索时 `score >= beta`，发生 β 截断。
    Lower = 1,
    /// 上界：搜索时 `score <= alpha`，没有改进 α。
    Upper = 2,
}

impl Bound {
    #[inline]
    fn from_bits(b: u8) -> Bound {
        match b & 0b11 {
            0 => Bound::Exact,
            1 => Bound::Lower,
            _ => Bound::Upper,
        }
    }
}

/// 16 字节 entry。`key == 0` 表示空槽（与「未落子」的初始 Zobrist 一致；
/// 实际搜索状态至少有一颗子，hash 几乎不可能为 0；冲到 0 会被识别为空槽，
/// 仅造成一次 miss，不影响正确性）。
#[derive(Copy, Clone)]
#[repr(C)]
pub struct TtEntry {
    pub key: u64,
    pub value: i32,
    /// 最佳着法编码：`r * SIZE + c`，u16::MAX 表示无。
    pub best: u16,
    pub depth: i8,
    /// 低 2 bit = Bound，高 6 bit = age。
    pub flag: u8,
}

const NO_BEST: u16 = u16::MAX;

impl TtEntry {
    #[inline]
    pub const fn empty() -> Self {
        TtEntry {
            key: 0,
            value: 0,
            best: NO_BEST,
            depth: i8::MIN,
            flag: 0,
        }
    }

    #[inline]
    pub fn bound(&self) -> Bound {
        Bound::from_bits(self.flag)
    }

    #[inline]
    pub fn age(&self) -> u8 {
        self.flag >> 2
    }

    #[inline]
    pub fn best_move(&self) -> Option<(usize, usize)> {
        if self.best == NO_BEST {
            None
        } else {
            Some(from_idx(self.best as usize))
        }
    }
}

/// 编码 (r,c) → u16；`None` → `NO_BEST`。
#[inline]
pub fn encode_move(m: Option<(usize, usize)>) -> u16 {
    match m {
        Some((r, c)) => idx(r, c) as u16,
        None => NO_BEST,
    }
}

#[inline]
fn pack_flag(bound: Bound, age: u8) -> u8 {
    (age << 2) | (bound as u8 & 0b11)
}

pub struct Tt {
    table: Vec<TtEntry>,
    mask: usize,
    age: u8,
}

impl Tt {
    /// 按 MB 分配，向下取整到 2 的幂槽数。最低 1 槽。
    pub fn new(mb: usize) -> Self {
        let bytes = mb.saturating_mul(1024 * 1024);
        let want = (bytes / std::mem::size_of::<TtEntry>()).max(1);
        // 向下取最大的 2 的幂。
        let pow2 = want.next_power_of_two();
        let slots = if pow2 > want { pow2 >> 1 } else { pow2 }.max(1);
        Tt {
            table: vec![TtEntry::empty(); slots],
            mask: slots - 1,
            age: 0,
        }
    }

    pub fn slots(&self) -> usize {
        self.table.len()
    }

    /// 每次「新一轮搜索（顶层 ID 开始）」推进 age；6 bit 模 64 循环。
    pub fn new_search(&mut self) {
        self.age = (self.age + 1) & 0x3F;
    }

    pub fn current_age(&self) -> u8 {
        self.age
    }

    /// 全部清空（`Game::new()` 时调用）。
    pub fn clear(&mut self) {
        for e in &mut self.table {
            *e = TtEntry::empty();
        }
        self.age = 0;
    }

    #[inline]
    fn slot(&self, key: u64) -> usize {
        (key as usize) & self.mask
    }

    /// 查询。命中且 key 匹配返回 `Some(&entry)`。
    #[inline]
    pub fn probe(&self, key: u64) -> Option<&TtEntry> {
        let e = &self.table[self.slot(key)];
        if e.key == key && e.depth != i8::MIN {
            Some(e)
        } else {
            None
        }
    }

    /// 写入。替换策略：
    /// - 旧槽空 → 写入；
    /// - 旧槽 age 与当前不同（"过期"） → 写入；
    /// - 新 depth ≥ 旧 depth → 写入；
    /// - 否则保留旧条目（保护深搜结果不被浅搜冲掉）。
    pub fn store(
        &mut self,
        key: u64,
        value: i32,
        best: Option<(usize, usize)>,
        depth: i8,
        bound: Bound,
    ) {
        debug_assert!((SIZE * SIZE) <= u16::MAX as usize);
        let slot = self.slot(key);
        let cur = self.table[slot];
        let cur_empty = cur.depth == i8::MIN;
        let stale = cur.age() != self.age;
        let deeper = depth >= cur.depth;
        if cur_empty || stale || deeper {
            self.table[slot] = TtEntry {
                key,
                value,
                best: encode_move(best),
                depth,
                flag: pack_flag(bound, self.age),
            };
        }
    }
}

impl Default for Tt {
    fn default() -> Self {
        // 默认 32 MB → 2^21 槽。
        Tt::new(32)
    }
}
