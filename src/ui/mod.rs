//! UI 模块。B 阶段仅按文件拆分，未引入 `trait Ui`（G1 处理）。

pub mod tui;

pub use tui::draw;
