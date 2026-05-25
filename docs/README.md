# Gomoku 重构与增强方案

本目录包含将 `src/main.rs`（单文件 ~490 行）重构为模块化、可测试、高性能、功能完整的终端五子棋项目的全部设计文档。

| 文件 | 内容 |
|---|---|
| [01-refactor-plan.md](01-refactor-plan.md) | 总体方案：模块划分、关键类型签名、开发阶段、风险取舍 |
| [02-perf-pseudocode.md](02-perf-pseudocode.md) | 性能优化伪代码：增量评估 / Zobrist+TT / 迭代加深 / PVS / VCF / 邻域候选 |
| [03-features-design.md](03-features-design.md) | 功能 1–15 设计：Undo / 难度 / 先手 / PVP·EVE / 禁手 / Hint / 复盘 / 存档 / 字母列 / 思考显示 / 铃声 / 主题 / 棋盘大小 / 鼠标 / 统计 |
| [04-test-and-bench.md](04-test-and-bench.md) | 测试金字塔 + property test + tactical 测试集 + criterion 基准 + 覆盖率目标 |
| [05-change-checklist.md](05-change-checklist.md) | 逐项「改动点 + 验收」清单（A1..J4），按合并粒度排好顺序 |

## 阅读顺序建议

1. **想理解整体方向** → 01
2. **想动手实现搜索/评估** → 02 + 04
3. **想做某项功能** → 03（按编号查）
4. **想知道下一步该改哪** → 05（自上而下做）

## 设计原则

- 模块单一职责；纯函数优先。
- 所有性能优化必须有 property test 与 baseline 对比。
- UI 与逻辑解耦；通过 `trait Ui` 与 `trait Player` 抽象，便于测试与扩展。
- 不引入重型依赖（除 `criterion`/`proptest` 仅 dev-dep）。
- 不做 GUI、不做联机、不做神经网络（明确划界）。
