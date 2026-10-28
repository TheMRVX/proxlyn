//! Target network address representation.

use std::fmt;
use std::net::{IpAddr, SocketAddr};
use std::str::FromStr;

use crate::error::ProxyError;

/// Target address representing a destination host and port.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum TargetAddr {
    /// IP socket address (IPv4 or IPv6).
    Ip(SocketAddr),
    /// Domain name host and port.
    Domain(String, u16),
}

impl TargetAddr {
    /// Returns the destination port.
    pub fn port(&self) -> u16 {
        match self {
            Self::Ip(addr) => addr.port(),
            Self::Domain(_, port) => *port,
        }
    }

    /// Returns the host representation as a string (IP or domain name).
    pub fn host_str(&self) -> String {
        match self {
            Self::Ip(addr) => addr.ip().to_string(),
            Self::Domain(domain, _) => domain.clone(),
        }
    }

    /// Constructs a `TargetAddr` from a host string and port.
    ///
    /// If `host` can be parsed as an IP address, `TargetAddr::Ip` is returned;
    /// otherwise, `TargetAddr::Domain` is returned after validating domain length.
    pub fn from_host_and_port(host: &str, port: u16) -> Result<Self, ProxyError> {
        let trimmed = host.trim();
        if trimmed.is_empty() {
            return Err(ProxyError::InvalidAddress(
                "Host cannot be empty".to_string(),
            ));
        }

        // Check if host is an IP address
        if let Ok(ip) = trimmed.parse::<IpAddr>() {
            return Ok(Self::Ip(SocketAddr::new(ip, port)));
        }

        // Validate domain length according to RFC 1928 (1 byte length prefix = max 255 chars)
        if trimmed.len() > 255 {
            return Err(ProxyError::InvalidAddress(
                "Domain name exceeds maximum length of 255 octets".to_string(),
            ));
        }

        Ok(Self::Domain(trimmed.to_string(), port))
    }
}

impl FromStr for TargetAddr {
    type Err = ProxyError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let trimmed = s.trim();
        if trimmed.is_empty() {
            return Err(ProxyError::InvalidAddress(
                "Address string is empty".to_string(),
            ));
        }

        // Try direct SocketAddr parsing first (handles IPv4:port and [IPv6]:port)
        if let Ok(socket_addr) = trimmed.parse::<SocketAddr>() {
            return Ok(Self::Ip(socket_addr));
        }

        // Handle domain:port or [ipv6]:port format
        if let Some((host_part, port_part)) = trimmed.rsplit_once(':') {
            let port = port_part.parse::<u16>().map_err(|_| {
                ProxyError::InvalidAddress(format!("Invalid port in address: {port_part}"))
            })?;

            // Strip IPv6 brackets if present
            let host_clean = if host_part.starts_with('[') && host_part.ends_with(']') {
                &host_part[1..host_part.len() - 1]
            } else {
                host_part
            };

            Self::from_host_and_port(host_clean, port)
        } else {
            Err(ProxyError::InvalidAddress(format!(
                "Address '{s}' missing port separator ':'"
            )))
        }
    }
}

impl fmt::Display for TargetAddr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ip(addr) => write!(f, "{addr}"),
            Self::Domain(domain, port) => write!(f, "{domain}:{port}"),
        }
    }
}

impl From<SocketAddr> for TargetAddr {
    fn from(addr: SocketAddr) -> Self {
        Self::Ip(addr)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Ipv4Addr, Ipv6Addr};

    #[test]
    fn test_parse_ipv4() {
        let addr = "127.0.0.1:1080".parse::<TargetAddr>().unwrap();
        assert_eq!(
            addr,
            TargetAddr::Ip(SocketAddr::new(
                IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)),
                1080
            ))
        );
        assert_eq!(addr.port(), 1080);
        assert_eq!(addr.host_str(), "127.0.0.1");
        assert_eq!(addr.to_string(), "127.0.0.1:1080");
    }

    #[test]
    fn test_parse_ipv6() {
        let addr = "[::1]:8443".parse::<TargetAddr>().unwrap();
        assert_eq!(
            addr,
            TargetAddr::Ip(SocketAddr::new(IpAddr::V6(Ipv6Addr::LOCALHOST), 8443))
        );
        assert_eq!(addr.port(), 8443);
        assert_eq!(addr.host_str(), "::1");
        assert_eq!(addr.to_string(), "[::1]:8443");
    }

    #[test]
    fn test_parse_domain() {
        let addr = "example.com:443".parse::<TargetAddr>().unwrap();
        assert_eq!(addr, TargetAddr::Domain("example.com".to_string(), 443));
        assert_eq!(addr.port(), 443);
        assert_eq!(addr.host_str(), "example.com");
        assert_eq!(addr.to_string(), "example.com:443");
    }

    #[test]
    fn test_parse_invalid_addresses() {
        assert!("".parse::<TargetAddr>().is_err());
        assert!("example.com".parse::<TargetAddr>().is_err());
        assert!("example.com:invalid".parse::<TargetAddr>().is_err());
        assert!("example.com:999999".parse::<TargetAddr>().is_err());

        // Domain > 255 chars
        let long_domain = format!("{}:80", "a".repeat(256));
        assert!(long_domain.parse::<TargetAddr>().is_err());
    }

    #[test]
    fn test_from_socket_addr() {
        let socket = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1)), 8080);
        let target: TargetAddr = socket.into();
        assert_eq!(target, TargetAddr::Ip(socket));
    }
}
