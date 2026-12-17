pub mod backend;
mod clash;
pub mod config;
pub mod diagnose;
pub mod logging;
pub mod pac;
pub mod qrcode;
pub mod runtime;
pub mod server;
pub mod share_link;
pub mod subscription;
pub mod system_proxy;
pub mod traffic;

pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
