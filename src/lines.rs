//! 静态 LINES 表（D1）。
//!
//! 棋盘上长度 ≥ `WIN_LEN` 的所有"线"（行/列/两对角）一次性预生成，
//! 用 `OnceLock` 缓存为 `&'static [LineDesc]`。
//! 同时建立反查表 `CELL_LINES`：每格属于哪几条线（最多 4 条）。
//!
//! 设计与 02-perf-pseudocode §1 数据结构一致；为避免堆分配，
//! cells 用 `Box<[u16]>`（`u16` 足够覆盖 15×15=225）。

use std::sync::OnceLock;

use crate::board::{CELLS, SIZE, WIN_LEN, idx};

#[derive(Debug)]
pub struct LineDesc {
    /// 线上的格 idx 序列（长度 ≥ WIN_LEN）。
    pub cells: Box<[u16]>,
    /// 方向（debug 用）。`(dr, dc)`。
    pub dir: (i8, i8),
}

struct LinesData {
    lines: Vec<LineDesc>,
    /// `cell_lines[idx]`：包含 idx 这一格的所有 line_id。最多 4 条。
    cell_lines: Vec<Vec<u16>>,
}

static DATA: OnceLock<LinesData> = OnceLock::new();

fn build() -> LinesData {
    let mut lines: Vec<LineDesc> = Vec::with_capacity(72);
    let mut cell_lines: Vec<Vec<u16>> =
        (0..CELLS).map(|_| Vec::with_capacity(4)).collect();

    let push = |lines: &mut Vec<LineDesc>,
                cell_lines: &mut Vec<Vec<u16>>,
                cells: Vec<u16>,
                dir: (i8, i8)| {
        if cells.len() < WIN_LEN {
            return;
        }
        let id = lines.len() as u16;
        for &c in &cells {
            cell_lines[c as usize].push(id);
        }
        lines.push(LineDesc {
            cells: cells.into_boxed_slice(),
            dir,
        });
    };

    // 行（15 条，每条 15 格）
    for r in 0..SIZE {
        let v: Vec<u16> = (0..SIZE).map(|c| idx(r, c) as u16).collect();
        push(&mut lines, &mut cell_lines, v, (0, 1));
    }
    // 列（15 条）
    for c in 0..SIZE {
        let v: Vec<u16> = (0..SIZE).map(|r| idx(r, c) as u16).collect();
        push(&mut lines, &mut cell_lines, v, (1, 0));
    }
    // 主对角 ↘：(r0, 0) 起始（r0 = SIZE-1..1）+ (0, c0) 起始（c0 = 0..SIZE-1）
    // 长度 = SIZE - max(r0, c0)。length ≥ 5 才入表。
    for r0 in (0..SIZE).rev() {
        let mut v = Vec::new();
        let (mut r, mut c) = (r0, 0);
        while r < SIZE && c < SIZE {
            v.push(idx(r, c) as u16);
            r += 1;
            c += 1;
        }
        push(&mut lines, &mut cell_lines, v, (1, 1));
    }
    for c0 in 1..SIZE {
        let mut v = Vec::new();
        let (mut r, mut c) = (0, c0);
        while r < SIZE && c < SIZE {
            v.push(idx(r, c) as u16);
            r += 1;
            c += 1;
        }
        push(&mut lines, &mut cell_lines, v, (1, 1));
    }
    // 副对角 ↙：(r0, SIZE-1) 起始（r0 = SIZE-1..0）+ (0, c0) 起始（c0 = SIZE-2..0）
    for r0 in (0..SIZE).rev() {
        let mut v = Vec::new();
        let (mut r, mut c) = (r0, SIZE - 1);
        loop {
            v.push(idx(r, c) as u16);
            if r + 1 >= SIZE || c == 0 {
                break;
            }
            r += 1;
            c -= 1;
        }
        push(&mut lines, &mut cell_lines, v, (1, -1));
    }
    for c0 in (0..SIZE - 1).rev() {
        let mut v = Vec::new();
        let (mut r, mut c) = (0, c0);
        loop {
            v.push(idx(r, c) as u16);
            if r + 1 >= SIZE || c == 0 {
                break;
            }
            r += 1;
            c -= 1;
        }
        push(&mut lines, &mut cell_lines, v, (1, -1));
    }

    LinesData { lines, cell_lines }
}

fn data() -> &'static LinesData {
    DATA.get_or_init(build)
}

/// 全棋盘所有长度 ≥ `WIN_LEN` 的线。
pub fn lines() -> &'static [LineDesc] {
    &data().lines
}

/// 包含 `idx` 这一格的所有 line_id。
pub fn cell_lines(cell: usize) -> &'static [u16] {
    &data().cell_lines[cell]
}

/// 线的总条数。
pub fn line_count() -> usize {
    data().lines.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_count_is_72() {
        // 15 行 + 15 列 + ↘ 21 条（长度 5..15..5）+ ↙ 21 条 = 72。
        assert_eq!(line_count(), 72);
    }

    #[test]
    fn cell_in_line_consistent() {
        for (lid, line) in lines().iter().enumerate() {
            for &c in line.cells.iter() {
                assert!(
                    cell_lines(c as usize).contains(&(lid as u16)),
                    "line {} 包含 cell {} 但 cell_lines 没有反向索引",
                    lid,
                    c
                );
            }
        }
    }

    #[test]
    fn each_cell_has_at_most_four_lines() {
        for i in 0..CELLS {
            assert!(
                cell_lines(i).len() <= 4,
                "cell {} 属于 {} 条线",
                i,
                cell_lines(i).len()
            );
        }
    }

    #[test]
    fn center_cell_has_four_lines() {
        // 中心格属于 1 行 + 1 列 + 1 ↘ 主对角 + 1 ↙ 副对角 = 4 条。
        let center = idx(SIZE / 2, SIZE / 2);
        assert_eq!(cell_lines(center).len(), 4);
    }
}
