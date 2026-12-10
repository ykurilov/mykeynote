//! Агентский пульт — этап C: ИИ-агент управляет презентацией через MCP
//! и команду `mykeynote` в терминале.
//!
//! * [`Console`] — все инструменты пульта над одним `mk_core::Workspace`.
//!   Изменения — только `Workspace::execute` с `Origin::Agent`: окно получает
//!   событие и обновляется сразу, отмена общая с окном.
//! * [`ipc`] — локальное соединение с запущенным приложением (Unix-сокет,
//!   только для владельца). Приложение держит [`ipc::LiveServer`], MCP и
//!   команда в терминале подключаются через [`ipc::LiveClient`].
//! * [`AutoBackend`] — приложение открыто → работа с окном, закрыто → с
//!   файлами `.mykey` напрямую, без окна.
//! * [`mcp`] — сервер MCP поверх stdio.
//! * Снимок слайда — `mk_render::slide_scene` + `rasterize_png`, та же
//!   картинка, что в окне.

mod backend;
mod console;
mod edit;
mod export;
mod find;
#[doc(hidden)]
pub mod layout_check;
pub mod ipc;
pub mod mcp;
pub mod movie_frames;
mod outline;
mod output;
pub mod play;
pub mod preferences;
pub mod recent;
mod shape_library;
mod snapshot;
mod specs;
pub mod toolbar;
mod values;

pub use backend::{AutoBackend, Backend};
pub use console::Console;
pub use output::{AgentError, Content, ToolCall, ToolOutput};
pub use specs::{tool_specs, ToolSpec};
