//! Gomoku 终端五子棋 lib crate 根。
//!
//! 模块层次（B 阶段，自下而上）：
//! ```text
//! board ─┬─→ rules
//!        ├─→ pattern (占位) ─→ eval
//!        └─→ search ──→ game ──→ ui
//! ```

pub mod board;
pub mod eval;
pub mod forbidden;
pub mod game;
pub mod incr;
pub mod lines;
pub mod menu;
pub mod pattern;
pub mod rules;
pub mod search;
pub mod tt;
pub mod ui;
pub mod zobrist;
