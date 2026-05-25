//! 游戏主循环。
//!
//! E1/F1：
//! - 启动先跑菜单选 `GameMode`（人黑 / 人白 / 交替 / AI vs AI）。
//! - 黑方落子前 `forbidden::check_forbidden`：禁手 → 黑判负。
//! - 交替模式：每开一局自增 `game_index`，决定本局人执何色。
//! - AI vs AI：每帧 AI 走一步，用 `event::poll` 让用户能 Q 中断。

use std::io::{self, Write};
use std::time::Duration;

use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEvent},
    execute, terminal,
};

use crate::board::{Board, Coord, SIZE, Stone};
use crate::forbidden::{ForbiddenKind, check_forbidden};
use crate::menu::{GameMode, run_menu};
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
    /// 对局模式（启动时由菜单确定）。
    pub mode: GameMode,
    /// 人执何色；`None` 表示双 AI 对弈。
    pub human_side: Option<Stone>,
    /// 当前是程序启动后的第几局（从 0 起）。
    pub game_index: u32,
    /// 黑方禁手判负记录。`Some(kind)` 表示本局以「黑禁手 kind」结束。
    pub forbidden_loss: Option<ForbiddenKind>,
    /// AI 是否被强制认输（黑方所有走法都禁手）。
    pub ai_resigned: bool,
    /// 人类执黑试图下禁手时的提示（不判负，仅提醒换点）。
    pub forbidden_hint: Option<ForbiddenKind>,
}

impl Game {
    pub fn new(mode: GameMode, game_index: u32) -> Self {
        let human_side = match mode {
            GameMode::HumanBlack => Some(Stone::Black),
            GameMode::HumanWhite => Some(Stone::White),
            GameMode::Alternate => Some(if game_index.is_multiple_of(2) {
                Stone::Black
            } else {
                Stone::White
            }),
            GameMode::AiVsAi => None,
        };
        Game {
            board: Board::new(),
            cursor: (SIZE / 2, SIZE / 2),
            current: Stone::Black,
            winner: None,
            game_over: false,
            last_move: None,
            move_count: 0,
            tt: Tt::default(),
            mode,
            human_side,
            game_index,
            forbidden_loss: None,
            ai_resigned: false,
            forbidden_hint: None,
        }
    }

    /// 当前轮到的玩家是否是人类。
    pub fn is_human_turn(&self) -> bool {
        self.human_side == Some(self.current)
    }

    /// AI 执白？方便 UI 取标签。
    pub fn ai_side(&self) -> Option<Stone> {
        match self.human_side {
            Some(Stone::Black) => Some(Stone::White),
            Some(Stone::White) => Some(Stone::Black),
            _ => None,
        }
    }
}

/// 落子：人和 AI 共用，含黑禁手 / 胜负判定。返回是否成功落子。
///
/// `by_human=true` 时，人类执黑下出禁手只触发 `forbidden_hint` 提示，不判负；
/// `by_human=false`（AI 走子）时，黑禁手仍按规则判负——AI 搜索阶段已过滤禁手，
/// 走到这里说明搜索 bug，让它自然失败更易暴露。
fn try_place(game: &mut Game, r: usize, c: usize, side: Stone, by_human: bool) -> bool {
    if game.board.at(r, c) != Stone::Empty {
        return false;
    }
    // 黑禁手：先于 set 检查。
    if side == Stone::Black
        && let Some(kind) = check_forbidden(&mut game.board, r, c)
    {
        if by_human {
            // 人类：仅提示，不判负，不修改棋盘。
            game.forbidden_hint = Some(kind);
            return false;
        }
        game.forbidden_loss = Some(kind);
        game.winner = Some(Stone::White);
        game.game_over = true;
        return false;
    }
    // 成功落子前清掉提示。
    game.forbidden_hint = None;
    game.board.set(r, c, side);
    game.last_move = Some((r, c));
    game.move_count += 1;
    if check_win(&game.board, r, c, side) {
        game.winner = Some(side);
        game.game_over = true;
    } else {
        game.current = side.opp();
    }
    true
}

/// 启动一局：进入 raw mode + alt screen，跑菜单与主循环，退出时清理。
pub fn run() -> io::Result<()> {
    let mut stdout = io::stdout();
    terminal::enable_raw_mode()?;
    execute!(stdout, terminal::EnterAlternateScreen, cursor::Hide)?;

    let result = (|| -> io::Result<()> {
        // 选择对局模式。
        let mode = match run_menu(&mut stdout)? {
            Some(m) => m,
            None => return Ok(()),
        };
        run_loop(&mut stdout, mode)
    })();

    execute!(stdout, terminal::LeaveAlternateScreen, cursor::Show)?;
    terminal::disable_raw_mode()?;
    result
}

fn run_loop<W: Write>(stdout: &mut W, mode: GameMode) -> io::Result<()> {
    let mut game_index: u32 = 0;
    let mut game = Game::new(mode, game_index);

    'outer: loop {
        // 渲染当前局面。
        let thinking = !game.game_over && !game.is_human_turn();
        draw(stdout, &game, thinking)?;

        // AI 回合。
        if !game.game_over && !game.is_human_turn() {
            let ai_color = game.current;
            let limits = SearchLimits::timed(8, 800).with_opening_random(game.move_count < 8);
            let (mv, _info) = ai_best_move_with_tt(&mut game.board, ai_color, &mut game.tt, limits);
            match mv {
                Some((r, c)) => {
                    let ok = try_place(&mut game, r, c, ai_color, false);
                    // AI 算出来的着不应失败；若失败说明搜索 bug。理论上 try_place 在禁手时返回
                    // false，但搜索已过滤禁手——出现这种情况就让 AI 认输。
                    if !ok && !game.game_over {
                        game.ai_resigned = true;
                        game.winner = Some(ai_color.opp());
                        game.game_over = true;
                    }
                }
                None => {
                    // 黑全禁手 → AI 认输。
                    game.ai_resigned = true;
                    game.winner = Some(ai_color.opp());
                    game.game_over = true;
                }
            }
            // AI 走完立即重渲染。继续到下一轮。
            continue;
        }

        // 人类输入（或 AI vs AI 模式下的 Q 中断）。
        if game.mode == GameMode::AiVsAi && !game.game_over {
            // 双 AI：用短轮询给用户中断的机会。
            if event::poll(Duration::from_millis(80))?
                && let Event::Key(KeyEvent { code, .. }) = event::read()?
                && matches!(code, KeyCode::Char('q') | KeyCode::Char('Q'))
            {
                break 'outer;
            }
            continue;
        }

        // 等待人类按键。
        loop {
            if let Event::Key(KeyEvent { code, .. }) = event::read()? {
                match code {
                    KeyCode::Char('q') | KeyCode::Char('Q') => break 'outer,
                    KeyCode::Char('r') | KeyCode::Char('R') => {
                        game_index += 1;
                        game = Game::new(mode, game_index);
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
                            // 任意确认键开下一局。
                            game_index += 1;
                            game = Game::new(mode, game_index);
                            break;
                        }
                        if game.is_human_turn() {
                            let (r, c) = game.cursor;
                            let side = game.current;
                            // try_place 内含禁手判定；人类禁手仅提示不判负。
                            try_place(&mut game, r, c, side, true);
                            break;
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    Ok(())
}
