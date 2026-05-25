//! 游戏主循环。C1/C2：`Game` 内 `Board` 改 struct；`current/winner` 用 `Stone`/`Option<Stone>`。
//!
//! F 阶段会引入 `trait Player` + `GameLoop<P1, P2>` 泛型化。

use std::io::{self, Write};

use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEvent},
    execute, terminal,
};

use crate::board::{Board, Coord, SIZE, Stone};
use crate::rules::check_win;
use crate::search::{SearchLimits, ai_best_move_with_tt};
use crate::tt::Tt;
use crate::ui::draw;

pub struct Game {
    pub board: Board,
    pub cursor: Coord,
    pub current: Stone,
    pub winner: Option<Stone>,
    pub game_over: bool,
    pub last_move: Option<Coord>,
    pub move_count: u32,
    /// 跨着复用的置换表。`new()` 时清空。
    pub tt: Tt,
}

impl Game {
    pub fn new() -> Self {
        Game {
            board: Board::new(),
            cursor: (SIZE / 2, SIZE / 2),
            current: Stone::Black,
            winner: None,
            game_over: false,
            last_move: None,
            move_count: 0,
            tt: Tt::default(),
        }
    }
}

impl Default for Game {
    fn default() -> Self {
        Self::new()
    }
}

/// 启动一局游戏：进入 raw mode + alt screen，跑主循环，退出时清理。
pub fn run() -> io::Result<()> {
    let mut stdout = io::stdout();
    terminal::enable_raw_mode()?;
    execute!(stdout, terminal::EnterAlternateScreen, cursor::Hide)?;

    let result = run_loop(&mut stdout);

    execute!(stdout, terminal::LeaveAlternateScreen, cursor::Show)?;
    terminal::disable_raw_mode()?;
    result
}

fn run_loop<W: Write>(stdout: &mut W) -> io::Result<()> {
    let mut game = Game::new();

    'outer: loop {
        // AI turn
        if !game.game_over && game.current == Stone::White {
            draw(stdout, &game, true)?;
            let limits = SearchLimits::timed(8, 800);
            let (mv, _info) =
                ai_best_move_with_tt(&mut game.board, Stone::White, &mut game.tt, limits);
            if let Some((r, c)) = mv {
                game.board.set(r, c, Stone::White);
                game.last_move = Some((r, c));
                game.move_count += 1;
                if check_win(&game.board, r, c, Stone::White) {
                    game.winner = Some(Stone::White);
                    game.game_over = true;
                } else {
                    game.current = Stone::Black;
                }
            }
        }

        draw(stdout, &game, false)?;

        // wait for valid input
        loop {
            if let Event::Key(KeyEvent { code, .. }) = event::read()? {
                match code {
                    KeyCode::Char('q') | KeyCode::Char('Q') => break 'outer,
                    KeyCode::Char('r') | KeyCode::Char('R') => {
                        game = Game::new();
                        break;
                    }
                    KeyCode::Up if game.cursor.0 > 0 => {
                        game.cursor.0 -= 1;
                        break;
                    }
                    KeyCode::Down if game.cursor.0 < SIZE - 1 => {
                        game.cursor.0 += 1;
                        break;
                    }
                    KeyCode::Left if game.cursor.1 > 0 => {
                        game.cursor.1 -= 1;
                        break;
                    }
                    KeyCode::Right if game.cursor.1 < SIZE - 1 => {
                        game.cursor.1 += 1;
                        break;
                    }
                    KeyCode::Enter | KeyCode::Char(' ') => {
                        if game.game_over {
                            game = Game::new();
                            break;
                        } else if game.current == Stone::Black {
                            let (r, c) = game.cursor;
                            if game.board.at(r, c) == Stone::Empty {
                                game.board.set(r, c, Stone::Black);
                                game.last_move = Some((r, c));
                                game.move_count += 1;
                                if check_win(&game.board, r, c, Stone::Black) {
                                    game.winner = Some(Stone::Black);
                                    game.game_over = true;
                                } else {
                                    game.current = Stone::White;
                                }
                                break;
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    Ok(())
}
