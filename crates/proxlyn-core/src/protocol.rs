//! Proxy protocol abstractions and configuration.

use std::fmt;
use tokio::net::TcpStream;
use zeroize::Zeroizing;

use crate::address::TargetAddr;
use crate::error::ProxyError;

/// Zero-on-drop secret string wrapper that redacts its contents in `Debug` output
/// and omits `Display` to prevent accidental credential exposure in logs.
#[derive(Clone, PartialEq, Eq)]
pub struct ProxySecret(Zeroizing<String>);

impl ProxySecret {
    /// Wraps a secret string in a zero-on-drop buffer.
    pub fn new(secret: impl Into<String>) -> Self {
        Self(Zeroizing::new(secret.into()))
    }

    /// Wraps an already zero-on-drop `Zeroizing<String>` buffer.
    pub fn from_zeroizing(secret: Zeroizing<String>) -> Self {
        Self(secret)
    }

    /// Exposes the underlying secret slice for protocol serialization.
    pub fn expose_secret(&self) -> &str {
        self.0.as_str()
    }

    /// Returns the length of the secret in bytes.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Returns `true` if the secret is empty.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl fmt::Debug for ProxySecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ProxySecret([REDACTED])")
    }
}

impl From<String> for ProxySecret {
    fn from(value: String) -> Self {
        Self::new(value)
    }
}

impl From<&str> for ProxySecret {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}

impl From<Zeroizing<String>> for ProxySecret {
    fn from(value: Zeroizing<String>) -> Self {
        Self::from_zeroizing(value)
    }
}

/// Supported upstream proxy authentication schemes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProxyAuth {
    /// No authentication.
    None,
    /// Username and password authentication (RFC 1929).
    UsernamePassword {
        /// Username
        username: String,
        /// Password stored in a zero-on-drop redacted buffer
        password: ProxySecret,
    },
}

/// Upstream proxy protocol type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProxyProtocol {
    /// SOCKS5 protocol (RFC 1928).
    Socks5,
    /// HTTP CONNECT tunneling protocol (RFC 9110 §9.3.6 / RFC 9112).
    HttpConnect,
}

impl fmt::Display for ProxyProtocol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Socks5 => write!(f, "SOCKS5"),
            Self::HttpConnect => write!(f, "HTTP CONNECT"),
        }
    }
}

/// Upstream proxy server configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProxyConfig {
    /// Upstream proxy protocol (defaults to [`ProxyProtocol::Socks5`]).
    pub protocol: ProxyProtocol,
    /// Proxy server host address and port.
    pub server_addr: TargetAddr,
    /// Authentication credentials.
    pub auth: ProxyAuth,
}

impl ProxyConfig {
    /// Creates a new anonymous SOCKS5 proxy configuration.
    pub fn anonymous(server_addr: TargetAddr) -> Self {
        Self::anonymous_with_protocol(ProxyProtocol::Socks5, server_addr)
    }

    /// Creates a new anonymous proxy configuration for the specified protocol.
    pub fn anonymous_with_protocol(protocol: ProxyProtocol, server_addr: TargetAddr) -> Self {
        Self {
            protocol,
            server_addr,
            auth: ProxyAuth::None,
        }
    }

    /// Creates a new SOCKS5 proxy configuration with username/password authentication.
    pub fn with_auth(
        server_addr: TargetAddr,
        username: impl Into<String>,
        password: impl Into<ProxySecret>,
    ) -> Self {
        Self::with_auth_and_protocol(ProxyProtocol::Socks5, server_addr, username, password)
    }

    /// Creates a new proxy configuration with username/password authentication for the specified protocol.
    pub fn with_auth_and_protocol(
        protocol: ProxyProtocol,
        server_addr: TargetAddr,
        username: impl Into<String>,
        password: impl Into<ProxySecret>,
    ) -> Self {
        Self {
            protocol,
            server_addr,
            auth: ProxyAuth::UsernamePassword {
                username: username.into(),
                password: password.into(),
            },
        }
    }

    /// Sets the upstream proxy protocol and returns the updated configuration.
    pub fn with_protocol(mut self, protocol: ProxyProtocol) -> Self {
        self.protocol = protocol;
        self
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
                password: ProxySecret::new("secret123"),
            }
        );
    }

    #[test]
    fn test_proxy_secret_debug_redacted() {
        let addr = "127.0.0.1:1080".parse::<TargetAddr>().unwrap();
        let secret = ProxySecret::new("top_secret_pw");
        let config = ProxyConfig::with_auth(addr, "alice", secret.clone());

        let secret_dbg = format!("{secret:?}");
        let config_dbg = format!("{config:?}");

        assert_eq!(secret_dbg, "ProxySecret([REDACTED])");
        assert!(config_dbg.contains("[REDACTED]"));
        assert!(!config_dbg.contains("top_secret_pw"));
    }

    #[test]
    fn test_proxy_secret_conversions_and_len() {
        let from_str: ProxySecret = "abc".into();
        let from_string: ProxySecret = String::from("abc").into();
        let from_zeroizing: ProxySecret = Zeroizing::new(String::from("abc")).into();

        assert_eq!(from_str, from_string);
        assert_eq!(from_str, from_zeroizing);
        assert_eq!(from_str.expose_secret(), "abc");
        assert_eq!(from_str.len(), 3);
        assert!(!from_str.is_empty());
        assert!(ProxySecret::new("").is_empty());
    }

    #[test]
    fn test_proxy_protocol_display_and_equality() {
        assert_eq!(ProxyProtocol::Socks5.to_string(), "SOCKS5");
        assert_eq!(ProxyProtocol::HttpConnect.to_string(), "HTTP CONNECT");
        assert_ne!(ProxyProtocol::Socks5, ProxyProtocol::HttpConnect);
    }
}
