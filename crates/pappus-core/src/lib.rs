pub mod config;
pub mod server;

pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
