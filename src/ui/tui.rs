//! crossterm 终端绘制。C1/C2 类型替换；渲染逻辑保持 B 阶段。
//!
//! G2 会改为增量重绘；G7 会接入主题。

use std::io::{self, Write};

use crossterm::{
    cursor, queue,
    style::{Color, Print, ResetColor, SetBackgroundColor, SetForegroundColor},
    terminal::{self, ClearType},
};

use crate::board::{SIZE, Stone};
use crate::game::Game;

pub const BX: u16 = 3;
pub const BY: u16 = 2;
pub const CW: u16 = 3;
pub const INFO_X: u16 = BX + SIZE as u16 * CW + 3;

pub fn grid_sym(r: usize, c: usize) -> &'static str {
    let last = SIZE - 1;
    let star = matches!((r, c), (3, 3) | (3, 11) | (7, 7) | (11, 3) | (11, 11));
    match (r, c) {
        (0, 0) => "┌─ ",
        (0, x) if x == last => "┐  ",
        (y, 0) if y == last => "└─ ",
        (y, x) if y == last && x == last => "┘  ",
        (0, _) => "┬─ ",
        (y, _) if y == last => "┴─ ",
        (_, 0) => "├─ ",
        (_, x) if x == last => "┤  ",
        _ if star => "╋─ ",
        _ => "┼─ ",
    }
}

pub fn draw(stdout: &mut impl Write, game: &Game, thinking: bool) -> io::Result<()> {
    queue!(stdout, terminal::Clear(ClearType::All))?;

    // title
    queue!(
        stdout,
        cursor::MoveTo(BX, 0),
        SetForegroundColor(Color::Yellow),
        Print("★  五子棋 Gomoku  ★   ● 你(黑) vs AI(白) ○"),
        ResetColor
    )?;

    // column header
    for c in 0..SIZE {
        queue!(
            stdout,
            cursor::MoveTo(BX + c as u16 * CW, 1),
            SetForegroundColor(Color::DarkGrey),
            Print(format!("{:<3}", c + 1)),
            ResetColor
        )?;
    }

    // board
    for r in 0..SIZE {
        let y = BY + r as u16;
        queue!(
            stdout,
            cursor::MoveTo(0, y),
            SetForegroundColor(Color::DarkGrey),
            Print(format!("{:2}", r + 1)),
            ResetColor
        )?;
        for c in 0..SIZE {
            let x = BX + c as u16 * CW;
            queue!(stdout, cursor::MoveTo(x, y))?;
            let is_last = game.last_move == Some((r, c));
            let is_cursor = (r, c) == game.cursor;
            match game.board.at(r, c) {
                Stone::Black => {
                    let s = if is_last { "(●)" } else { " ● " };
                    if is_cursor {
                        queue!(
                            stdout,
                            SetForegroundColor(Color::White),
                            SetBackgroundColor(Color::Green),
                            Print(s),
                            ResetColor
                        )?;
                    } else {
                        queue!(
                            stdout,
                            SetForegroundColor(Color::White),
                            Print(s),
                            ResetColor
                        )?;
                    }
                }
                Stone::White => {
                    let s = if is_last { "(○)" } else { " ○ " };
                    if is_cursor {
                        queue!(
                            stdout,
                            SetForegroundColor(Color::Cyan),
                            SetBackgroundColor(Color::Green),
                            Print(s),
                            ResetColor
                        )?;
                    } else {
                        queue!(
                            stdout,
                            SetForegroundColor(Color::Cyan),
                            Print(s),
                            ResetColor
                        )?;
                    }
                }
                Stone::Empty => {
                    if is_cursor {
                        queue!(
                            stdout,
                            SetForegroundColor(Color::Black),
                            SetBackgroundColor(Color::Green),
                            Print(" + "),
                            ResetColor
                        )?;
                    } else {
                        queue!(
                            stdout,
                            SetForegroundColor(Color::DarkGrey),
                            Print(grid_sym(r, c)),
                            ResetColor
                        )?;
                    }
                }
            }
        }
    }

    // info panel
    let iy = BY;
    queue!(
        stdout,
        cursor::MoveTo(INFO_X, iy),
        SetForegroundColor(Color::Yellow),
        Print("─── 操作 ───"),
        ResetColor
    )?;
    queue!(
        stdout,
        cursor::MoveTo(INFO_X, iy + 1),
        Print("↑↓←→  移动光标")
    )?;
    queue!(stdout, cursor::MoveTo(INFO_X, iy + 2), Print("Enter  落子"))?;
    queue!(
        stdout,
        cursor::MoveTo(INFO_X, iy + 3),
        Print("R      重新开始")
    )?;
    queue!(stdout, cursor::MoveTo(INFO_X, iy + 4), Print("Q      退出"))?;

    queue!(
        stdout,
        cursor::MoveTo(INFO_X, iy + 6),
        SetForegroundColor(Color::Yellow),
        Print("─── 信息 ───"),
        ResetColor
    )?;
    queue!(
        stdout,
        cursor::MoveTo(INFO_X, iy + 7),
        SetForegroundColor(Color::White),
        Print(" ●  你  (黑棋)"),
        ResetColor
    )?;
    queue!(
        stdout,
        cursor::MoveTo(INFO_X, iy + 8),
        SetForegroundColor(Color::Cyan),
        Print(" ○  AI (白棋)"),
        ResetColor
    )?;
    queue!(
        stdout,
        cursor::MoveTo(INFO_X, iy + 9),
        Print(format!("步数: {}", game.move_count))
    )?;
    queue!(
        stdout,
        cursor::MoveTo(INFO_X, iy + 10),
        Print(format!(
            "光标: ({:2},{:2})",
            game.cursor.1 + 1,
            game.cursor.0 + 1
        ))
    )?;

    queue!(
        stdout,
        cursor::MoveTo(INFO_X, iy + 12),
        SetForegroundColor(Color::Yellow),
        Print("─── 状态 ───"),
        ResetColor
    )?;
    let (sc, st): (Color, &str) = if game.game_over {
        match game.winner {
            Some(Stone::Black) => (Color::Yellow, "★ 恭喜你赢了! ★"),
            Some(Stone::White) => (Color::Red, "AI 获胜! 再来?"),
            _ => (Color::White, "平局!"),
        }
    } else if thinking {
        (Color::Magenta, "AI 思考中...   ")
    } else if game.current == Stone::Black {
        (Color::Green, "轮到你落子 ●  ")
    } else {
        (Color::Cyan, "AI 准备落子...  ")
    };
    queue!(
        stdout,
        cursor::MoveTo(INFO_X, iy + 13),
        SetForegroundColor(sc),
        Print(st),
        ResetColor
    )?;

    if game.game_over {
        queue!(
            stdout,
            cursor::MoveTo(INFO_X, iy + 14),
            SetForegroundColor(Color::DarkGrey),
            Print("按 Enter 再来一局"),
            ResetColor
        )?;
    }

    // footer
    queue!(
        stdout,
        cursor::MoveTo(BX, BY + SIZE as u16 + 1),
        SetForegroundColor(Color::DarkGrey),
        Print("[ ]=光标  (●)(○)=最后落子  ╋=星位"),
        ResetColor
    )?;

    stdout.flush()
}
