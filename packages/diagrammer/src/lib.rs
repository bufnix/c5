pub mod error;

pub use error::{Error, ErrorKind};

pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
