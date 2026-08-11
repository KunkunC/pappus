pub mod backend;
pub mod config;
pub mod logging;
pub mod pac;
pub mod server;
pub mod share_link;

pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
