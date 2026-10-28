//! Proxy protocol abstractions and configuration.

use tokio::net::TcpStream;

use crate::address::TargetAddr;
use crate::error::ProxyError;

/// Supported upstream proxy authentication schemes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProxyAuth {
    /// No authentication.
    None,
    /// Username and password authentication (RFC 1929).
    UsernamePassword {
        /// Username
        username: String,
        /// Password
        password: String,
    },
}

/// Upstream proxy server configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProxyConfig {
    /// Proxy server host address and port.
    pub server_addr: TargetAddr,
    /// Authentication credentials.
    pub auth: ProxyAuth,
}

impl ProxyConfig {
    /// Creates a new anonymous proxy configuration.
    pub fn anonymous(server_addr: TargetAddr) -> Self {
        Self {
            server_addr,
            auth: ProxyAuth::None,
        }
    }

    /// Creates a new proxy configuration with username/password authentication.
    pub fn with_auth(
        server_addr: TargetAddr,
        username: impl Into<String>,
        password: impl Into<String>,
    ) -> Self {
        Self {
            server_addr,
            auth: ProxyAuth::UsernamePassword {
                username: username.into(),
                password: password.into(),
            },
        }
    }
}

/// Trait implemented by proxy protocol client implementations.
pub trait ProxyClient: Send + Sync {
    /// Performs the protocol handshake over an established TCP connection to connect to `target`.
    fn handshake(
        &self,
        stream: &mut TcpStream,
        target: &TargetAddr,
    ) -> impl std::future::Future<Output = Result<(), ProxyError>> + Send;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_proxy_config_anonymous() {
        let addr = "127.0.0.1:1080".parse::<TargetAddr>().unwrap();
        let config = ProxyConfig::anonymous(addr.clone());
        assert_eq!(config.server_addr, addr);
        assert_eq!(config.auth, ProxyAuth::None);
    }

    #[test]
    fn test_proxy_config_with_auth() {
        let addr = "127.0.0.1:1080".parse::<TargetAddr>().unwrap();
        let config = ProxyConfig::with_auth(addr.clone(), "alice", "secret123");
        assert_eq!(config.server_addr, addr);
        assert_eq!(
            config.auth,
            ProxyAuth::UsernamePassword {
                username: "alice".to_string(),
                password: "secret123".to_string(),
            }
        );
    }
}
