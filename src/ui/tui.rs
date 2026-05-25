//! crossterm 终端绘制。C1/C2 类型替换；渲染逻辑保持 B 阶段。
//!
//! G2 会改为增量重绘；G7 会接入主题。

use std::io::{self, Write};

use crossterm::{
    cursor, queue,
    style::{Attribute, Color, Print, ResetColor, SetAttribute, SetForegroundColor},
    terminal::{self, ClearType},
};

use crate::board::{SIZE, Stone};
use crate::forbidden::ForbiddenKind;
use crate::game::Game;
use crate::menu::GameMode;

pub const BX: u16 = 3;
pub const BY: u16 = 2;
/// 单元格宽（屏幕列数）。每格 4 列让黑白棋之间留出更多空隙。
pub const CW: u16 = 4;
/// 单元格高（屏幕行数）。第 1 行是棋子/连线，第 2 行只画垂直连线。
pub const RH: u16 = 2;
pub const INFO_X: u16 = BX + SIZE as u16 * CW + 3;

pub fn grid_sym(r: usize, c: usize) -> &'static str {
    let last = SIZE - 1;
    let star = matches!((r, c), (3, 3) | (3, 11) | (7, 7) | (11, 3) | (11, 11));
    match (r, c) {
        (0, 0) => "┌── ",
        (0, x) if x == last => "┐   ",
        (y, 0) if y == last => "└── ",
        (y, x) if y == last && x == last => "┘   ",
        (0, _) => "┬── ",
        (y, _) if y == last => "┴── ",
        (_, 0) => "├── ",
        (_, x) if x == last => "┤   ",
        _ if star => "╋── ",
        _ => "┼── ",
    }
}

pub fn draw(stdout: &mut impl Write, game: &Game, thinking: bool) -> io::Result<()> {
    queue!(stdout, terminal::Clear(ClearType::All))?;

    // title
    let title = match game.mode {
        GameMode::HumanBlack => "★  五子棋  ★   ● 你(黑) vs AI(白) ○".to_string(),
        GameMode::HumanWhite => "★  五子棋  ★   ● AI(黑) vs 你(白) ○".to_string(),
        GameMode::Alternate => {
            let role = if game.human_side == Some(Stone::Black) {
                "你=●黑  AI=○白"
            } else {
                "AI=●黑  你=○白"
            };
            format!(
                "★  五子棋  ★   交替模式 第 {} 局：{}",
                game.game_index + 1,
                role
            )
        }
        GameMode::AiVsAi => "★  五子棋  ★   AI vs AI（按 Q 退出）".to_string(),
    };
    queue!(
        stdout,
        cursor::MoveTo(BX, 0),
        SetForegroundColor(Color::Yellow),
        Print(title),
        ResetColor
    )?;

    // column header
    for c in 0..SIZE {
        queue!(
            stdout,
            cursor::MoveTo(BX + c as u16 * CW, 1),
            SetForegroundColor(Color::DarkGrey),
            Print(format!("{:<4}", c + 1)),
            ResetColor
        )?;
    }

    // board
    for r in 0..SIZE {
        let y = BY + r as u16 * RH;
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
                    // 光标优先于「最后落子」标记；都没有时显示普通棋子。
                    // 4-列宽：尾随 1 个空格让格子之间留白。
                    // ⬤ 是「BLACK LARGE CIRCLE」(U+2B24)，比 ● 更大更醒目。
                    let s = if is_cursor {
                        "[⬤] "
                    } else if is_last {
                        "(⬤) "
                    } else {
                        " ⬤  "
                    };
                    queue!(
                        stdout,
                        SetForegroundColor(Color::White),
                        SetAttribute(Attribute::Bold),
                        Print(s),
                        SetAttribute(Attribute::Reset),
                        ResetColor
                    )?;
                }
                Stone::White => {
                    // ◯ 是「LARGE CIRCLE」(U+25EF)，比 ○ 大且笔画更粗。
                    let s = if is_cursor {
                        "[◯] "
                    } else if is_last {
                        "(◯) "
                    } else {
                        " ◯  "
                    };
                    queue!(
                        stdout,
                        SetForegroundColor(Color::Cyan),
                        SetAttribute(Attribute::Bold),
                        Print(s),
                        SetAttribute(Attribute::Reset),
                        ResetColor
                    )?;
                }
                Stone::Empty => {
                    if is_cursor {
                        // 空格 + 光标：亮黄色 [+] —— 与黑/白棋的 White/Cyan 都不冲突。
                        queue!(
                            stdout,
                            SetForegroundColor(Color::Yellow),
                            Print("[+] "),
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
        // 行间垂直连线（最后一行后不画）。
        if r < SIZE - 1 {
            let yv = y + 1;
            for c in 0..SIZE {
                let x = BX + c as u16 * CW;
                queue!(
                    stdout,
                    cursor::MoveTo(x, yv),
                    SetForegroundColor(Color::DarkGrey),
                    Print("│"),
                    ResetColor
                )?;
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
    let (black_label, white_label): (&str, &str) = match game.human_side {
        Some(Stone::Black) => (" ●  你  (黑棋)", " ○  AI (白棋)"),
        Some(Stone::White) => (" ●  AI (黑棋)", " ○  你  (白棋)"),
        Some(Stone::Empty) | None => (" ●  AI₁ (黑棋)", " ○  AI₂ (白棋)"),
    };
    queue!(
        stdout,
        cursor::MoveTo(INFO_X, iy + 7),
        SetForegroundColor(Color::White),
        Print(black_label),
        ResetColor
    )?;
    queue!(
        stdout,
        cursor::MoveTo(INFO_X, iy + 8),
        SetForegroundColor(Color::Cyan),
        Print(white_label),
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
    let (sc, st): (Color, String) = if game.game_over {
        match (game.winner, game.forbidden_loss, game.ai_resigned) {
            (Some(Stone::White), Some(ForbiddenKind::LongConnect), _) => {
                (Color::Red, "★ 黑禁手·长连！白胜 ★".to_string())
            }
            (Some(Stone::White), Some(ForbiddenKind::DoubleFour), _) => {
                (Color::Red, "★ 黑禁手·双四！白胜 ★".to_string())
            }
            (Some(Stone::White), Some(ForbiddenKind::DoubleThree), _) => {
                (Color::Red, "★ 黑禁手·双活三！白胜 ★".to_string())
            }
            (Some(winner), _, true) => {
                let s = match winner {
                    Stone::Black => "AI 认输（白方禁手锁死）— 黑胜",
                    Stone::White => "AI 认输（黑方禁手锁死）— 白胜",
                    Stone::Empty => "—",
                };
                (Color::Magenta, s.to_string())
            }
            (Some(winner), _, _) => {
                let won_human = game.human_side == Some(winner);
                let s = match (winner, won_human) {
                    (Stone::Black, true) => "★ 恭喜你赢了!（黑胜）",
                    (Stone::Black, false) => "AI 获胜!（黑）",
                    (Stone::White, true) => "★ 恭喜你赢了!（白胜）",
                    (Stone::White, false) => "AI 获胜!（白）",
                    _ => "—",
                };
                let color = if won_human { Color::Yellow } else { Color::Red };
                (color, s.to_string())
            }
            _ => (Color::White, "平局!".to_string()),
        }
    } else if thinking {
        (Color::Magenta, "AI 思考中...   ".to_string())
    } else if let Some(kind) = game.forbidden_hint {
        // 人类执黑禁手提示：覆盖「轮到你落子」，亮黄色警示。
        let name = match kind {
            ForbiddenKind::LongConnect => "长连",
            ForbiddenKind::DoubleFour => "双四",
            ForbiddenKind::DoubleThree => "双活三",
        };
        (Color::Yellow, format!("⚠ 禁手·{}！换一点", name))
    } else if game.is_human_turn() {
        (Color::Green, "轮到你落子    ".to_string())
    } else {
        (Color::Cyan, "AI 准备落子...  ".to_string())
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
        cursor::MoveTo(BX, BY + SIZE as u16 * RH),
        SetForegroundColor(Color::DarkGrey),
        Print("[ ]=光标  (●)(○)=最后落子  ╋=星位"),
        ResetColor
    )?;

    stdout.flush()
}
