pub mod assets;
pub mod audit;
mod audit_anti_cheat;
mod audit_async;
mod audit_cargo;
pub mod audit_cli;
mod audit_ignore;
mod audit_rules;
pub mod audit_scope;
pub mod audit_strip;
mod audit_workspace;
pub mod clean;
pub mod cli;
pub mod deps;
pub mod doctor;
pub mod fix;
pub mod fs_util;
pub mod gate;
pub mod improve;
pub mod init;
pub mod inspect;
pub mod install;
pub mod investigate;
pub mod json;
pub mod mcp;
pub mod mcp_install;
mod mcp_schema;
pub mod port;
pub mod prescribe;
mod prescribe_recipes;
pub mod receipt;
pub mod scaffold;
pub mod timings;
mod toml_util;
pub mod waive;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn help_text() -> &'static str {
    static HELP: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    HELP.get_or_init(cli::OhMyRustCli::render_root_help)
        .as_str()
}
