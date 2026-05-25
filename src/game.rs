//! 游戏主循环。B 阶段保持原结构，行为不变。
//!
//! F 阶段会引入 `trait Player` + `GameLoop<P1, P2>` 泛型化。

use std::io::{self, Write};

use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEvent},
    execute, terminal,
};

use crate::board::{BLACK, Board, EMPTY, SIZE, WHITE, empty_board};
use crate::rules::check_win;
use crate::search::ai_best_move;
use crate::ui::draw;

pub struct Game {
    pub board: Board,
    pub cursor: (usize, usize),
    pub current: u8,
    pub winner: u8,
    pub game_over: bool,
    pub last_move: Option<(usize, usize)>,
    pub move_count: u32,
}

impl Game {
    pub fn new() -> Self {
        Game {
            board: empty_board(),
            cursor: (SIZE / 2, SIZE / 2),
            current: BLACK,
            winner: WHITE.wrapping_sub(WHITE), // == EMPTY
            game_over: false,
            last_move: None,
            move_count: 0,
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
        if !game.game_over && game.current == WHITE {
            draw(stdout, &game, true)?;
            if let Some((r, c)) = ai_best_move(&mut game.board, WHITE) {
                game.board[r][c] = WHITE;
                game.last_move = Some((r, c));
                game.move_count += 1;
                if check_win(&game.board, r, c, WHITE) {
                    game.winner = WHITE;
                    game.game_over = true;
                } else {
                    game.current = BLACK;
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
                        } else if game.current == BLACK {
                            let (r, c) = game.cursor;
                            if game.board[r][c] == EMPTY {
                                game.board[r][c] = BLACK;
                                game.last_move = Some((r, c));
                                game.move_count += 1;
                                if check_win(&game.board, r, c, BLACK) {
                                    game.winner = BLACK;
                                    game.game_over = true;
                                } else {
                                    game.current = WHITE;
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
