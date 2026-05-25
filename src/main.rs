//! Gomoku 终端五子棋 — 入口。
//!
//! 主循环、UI、搜索均在 lib crate 中；`main` 仅做启动委托。

use std::io;

fn main() -> io::Result<()> {
    gomoku::game::run()
}
