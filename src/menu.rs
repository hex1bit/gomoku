//! 启动菜单（F2）：选择 AI 执子方与对局模式。

use std::io::{self, Write};

use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEvent},
    queue,
    style::{Color, Print, ResetColor, SetBackgroundColor, SetForegroundColor},
    terminal::{self, ClearType},
};

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum GameMode {
    /// 人 = 黑（先手），AI = 白。
    HumanBlack,
    /// 人 = 白，AI = 黑（先手）。
    HumanWhite,
    /// 每局自动换边：第 1 局 人=黑，第 2 局 人=白，依次循环。
    Alternate,
    /// 双 AI 自动对弈，Q 中断。
    AiVsAi,
}

impl GameMode {
    pub fn label(self) -> &'static str {
        match self {
            GameMode::HumanBlack => "人执黑（先手） vs  AI 执白",
            GameMode::HumanWhite => " AI 执黑（先手）vs 人执白",
            GameMode::Alternate => "每局自动换边（第 1 局 人=黑）",
            GameMode::AiVsAi => "AI 自对弈（观摩，Q 中断）",
        }
    }
}

const OPTIONS: [GameMode; 4] = [
    GameMode::HumanBlack,
    GameMode::HumanWhite,
    GameMode::Alternate,
    GameMode::AiVsAi,
];

/// 运行启动菜单。返回选中的模式；用户按 Q 返回 `Ok(None)`。
///
/// 调用前调用方需自行启用 raw mode + alt screen（参见 `game::run`）。
pub fn run_menu<W: Write>(stdout: &mut W) -> io::Result<Option<GameMode>> {
    let mut selected: usize = 0;
    loop {
        draw(stdout, selected)?;
        if let Event::Key(KeyEvent { code, .. }) = event::read()? {
            match code {
                KeyCode::Char('q') | KeyCode::Char('Q') => return Ok(None),
                KeyCode::Up | KeyCode::Char('k') => {
                    if selected > 0 {
                        selected -= 1;
                    } else {
                        selected = OPTIONS.len() - 1;
                    }
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    selected = (selected + 1) % OPTIONS.len();
                }
                KeyCode::Enter | KeyCode::Char(' ') => return Ok(Some(OPTIONS[selected])),
                _ => {}
            }
        }
    }
}

fn draw<W: Write>(stdout: &mut W, selected: usize) -> io::Result<()> {
    queue!(stdout, terminal::Clear(ClearType::All))?;
    queue!(
        stdout,
        cursor::MoveTo(4, 2),
        SetForegroundColor(Color::Yellow),
        Print("★  五子棋 Gomoku  ★   ── 选择对局模式 ──"),
        ResetColor
    )?;

    for (i, opt) in OPTIONS.iter().enumerate() {
        let y = 5 + i as u16 * 2;
        if i == selected {
            queue!(
                stdout,
                cursor::MoveTo(6, y),
                SetForegroundColor(Color::Black),
                SetBackgroundColor(Color::Green),
                Print(format!(" ▶ {} ", opt.label())),
                ResetColor
            )?;
        } else {
            queue!(
                stdout,
                cursor::MoveTo(6, y),
                SetForegroundColor(Color::White),
                Print(format!("   {}  ", opt.label())),
                ResetColor
            )?;
        }
    }

    queue!(
        stdout,
        cursor::MoveTo(4, 5 + OPTIONS.len() as u16 * 2 + 1),
        SetForegroundColor(Color::DarkGrey),
        Print("↑↓ / jk 选择    Enter / Space 确认    Q 退出"),
        ResetColor
    )?;
    queue!(
        stdout,
        cursor::MoveTo(4, 5 + OPTIONS.len() as u16 * 2 + 3),
        SetForegroundColor(Color::DarkGrey),
        Print("提示：黑棋有禁手（长连 / 双四 / 双活三 → 黑负）"),
        ResetColor
    )?;
    stdout.flush()
}
