//! Proxlyn Core Library
//!
//! Networking engine, protocol implementations, and rule-driven routing policies.

#![deny(missing_docs)]
#![deny(unsafe_code)]

/// Returns the current library version.
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_core_version() {
        assert_eq!(version(), "0.1.0");
    }
}
