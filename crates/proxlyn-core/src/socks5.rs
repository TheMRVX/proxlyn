//! SOCKS5 protocol client implementation according to RFC 1928 and RFC 1929.

use std::net::SocketAddr;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use zeroize::Zeroizing;

use crate::address::TargetAddr;
use crate::error::ProxyError;
use crate::protocol::{ProxyAuth, ProxyClient, ProxyConfig, ProxySecret};

const SOCKS_VERSION: u8 = 0x05;
const AUTH_METHOD_NO_AUTH: u8 = 0x00;
const AUTH_METHOD_USER_PASS: u8 = 0x02;
const AUTH_METHOD_NO_ACCEPTABLE: u8 = 0xFF;

const CMD_CONNECT: u8 = 0x01;
const RSV: u8 = 0x00;

const ATYP_IPV4: u8 = 0x01;
const ATYP_DOMAIN: u8 = 0x03;
const ATYP_IPV6: u8 = 0x04;

const USER_PASS_SUBNEGOTIATION_VERSION: u8 = 0x01;
const USER_PASS_STATUS_SUCCESS: u8 = 0x00;

const REP_SUCCESS: u8 = 0x00;
const REP_GENERAL_FAILURE: u8 = 0x01;
const REP_NOT_ALLOWED: u8 = 0x02;
const REP_NETWORK_UNREACHABLE: u8 = 0x03;
const REP_HOST_UNREACHABLE: u8 = 0x04;
const REP_CONNECTION_REFUSED: u8 = 0x05;
const REP_TTL_EXPIRED: u8 = 0x06;
const REP_COMMAND_NOT_SUPPORTED: u8 = 0x07;
const REP_ADDRESS_NOT_SUPPORTED: u8 = 0x08;

/// Client for SOCKS5 proxy connections.
#[derive(Debug, Clone)]
pub struct Socks5Client {
    config: ProxyConfig,
}

impl Socks5Client {
    /// Creates a new `Socks5Client` with the given configuration.
    pub fn new(config: ProxyConfig) -> Self {
        Self { config }
    }

    /// Returns a reference to the proxy configuration.
    pub fn config(&self) -> &ProxyConfig {
        &self.config
    }

    /// Internal method to negotiate authentication methods with the proxy server.
    async fn negotiate_auth(&self, stream: &mut TcpStream) -> Result<(), ProxyError> {
        let request = match &self.config.auth {
            ProxyAuth::None => vec![SOCKS_VERSION, 1, AUTH_METHOD_NO_AUTH],
            ProxyAuth::UsernamePassword { .. } => {
                vec![SOCKS_VERSION, 2, AUTH_METHOD_NO_AUTH, AUTH_METHOD_USER_PASS]
            }
        };

        stream.write_all(&request).await?;
        stream.flush().await?;

        let mut response = [0u8; 2];
        stream.read_exact(&mut response).await?;

        if response[0] != SOCKS_VERSION {
            return Err(ProxyError::ProtocolError(format!(
                "Invalid SOCKS version in auth response: expected 0x05, got {:#04x}",
                response[0]
            )));
        }

        let selected_method = response[1];
        if selected_method == AUTH_METHOD_NO_ACCEPTABLE {
            return Err(ProxyError::AuthenticationFailed(
                "Upstream proxy rejected authentication methods (0xFF)".to_string(),
            ));
        }

        match (&self.config.auth, selected_method) {
            (ProxyAuth::None, AUTH_METHOD_NO_AUTH) => Ok(()),
            (ProxyAuth::UsernamePassword { username, password }, AUTH_METHOD_USER_PASS) => {
                self.authenticate_user_pass(stream, username, password)
                    .await
            }
            (ProxyAuth::UsernamePassword { .. }, AUTH_METHOD_NO_AUTH) => {
                // Server accepted anonymous connection even though client has credentials
                Ok(())
            }
            _ => Err(ProxyError::ProtocolError(format!(
                "Unexpected auth method selected by server: {:#04x}",
                selected_method
            ))),
        }
    }

    /// Performs RFC 1929 username/password authentication subnegotiation.
    async fn authenticate_user_pass(
        &self,
        stream: &mut TcpStream,
        username: &str,
        password: &ProxySecret,
    ) -> Result<(), ProxyError> {
        let password_str = password.expose_secret();
        if username.len() > 255 || password_str.len() > 255 {
            return Err(ProxyError::AuthenticationFailed(
                "Username or password exceeds maximum length of 255 octets".to_string(),
            ));
        }

        let mut req = Zeroizing::new(Vec::with_capacity(3 + username.len() + password_str.len()));
        req.push(USER_PASS_SUBNEGOTIATION_VERSION);
        req.push(username.len() as u8);
        req.extend_from_slice(username.as_bytes());
        req.push(password_str.len() as u8);
        req.extend_from_slice(password_str.as_bytes());

        stream.write_all(&req).await?;
        stream.flush().await?;

        let mut resp = [0u8; 2];
        stream.read_exact(&mut resp).await?;

        if resp[0] != USER_PASS_SUBNEGOTIATION_VERSION {
            return Err(ProxyError::ProtocolError(format!(
                "Invalid subnegotiation version: expected 0x01, got {:#04x}",
                resp[0]
            )));
        }

        if resp[1] != USER_PASS_STATUS_SUCCESS {
            return Err(ProxyError::AuthenticationFailed(format!(
                "Username/password authentication rejected with status code: {:#04x}",
                resp[1]
            )));
        }

        Ok(())
    }

    /// Constructs the SOCKS5 CONNECT command payload for a target address.
    pub fn build_connect_request(target: &TargetAddr) -> Vec<u8> {
        let mut req = Vec::with_capacity(32);
        req.push(SOCKS_VERSION);
        req.push(CMD_CONNECT);
        req.push(RSV);

        match target {
            TargetAddr::Ip(SocketAddr::V4(addr)) => {
                req.push(ATYP_IPV4);
                req.extend_from_slice(&addr.ip().octets());
                req.extend_from_slice(&addr.port().to_be_bytes());
            }
            TargetAddr::Ip(SocketAddr::V6(addr)) => {
                req.push(ATYP_IPV6);
                req.extend_from_slice(&addr.ip().octets());
                req.extend_from_slice(&addr.port().to_be_bytes());
            }
            TargetAddr::Domain(domain, port) => {
                req.push(ATYP_DOMAIN);
                req.push(domain.len() as u8);
                req.extend_from_slice(domain.as_bytes());
                req.extend_from_slice(&port.to_be_bytes());
            }
        }

        req
    }

    /// Parses the SOCKS5 server CONNECT response code and consumes bound address bytes.
    async fn evaluate_connect_reply(stream: &mut TcpStream) -> Result<(), ProxyError> {
        let mut header = [0u8; 4];
        stream.read_exact(&mut header).await?;

        if header[0] != SOCKS_VERSION {
            return Err(ProxyError::ProtocolError(format!(
                "Invalid SOCKS version in reply: expected 0x05, got {:#04x}",
                header[0]
            )));
        }

        let rep = header[1];
        let atyp = header[3];

        // Consume BND.ADDR and BND.PORT to keep stream cleanly aligned
        match atyp {
            ATYP_IPV4 => {
                let mut bnd = [0u8; 4 + 2];
                stream.read_exact(&mut bnd).await?;
            }
            ATYP_IPV6 => {
                let mut bnd = [0u8; 16 + 2];
                stream.read_exact(&mut bnd).await?;
            }
            ATYP_DOMAIN => {
                let mut len = [0u8; 1];
                stream.read_exact(&mut len).await?;
                let mut domain_and_port = vec![0u8; len[0] as usize + 2];
                stream.read_exact(&mut domain_and_port).await?;
            }
            _ => {
                return Err(ProxyError::ProtocolError(format!(
                    "Invalid BND address type in reply: {:#04x}",
                    atyp
                )));
            }
        }

        // Evaluate reply status code
        match rep {
            REP_SUCCESS => Ok(()),
            REP_GENERAL_FAILURE => Err(ProxyError::ConnectionRefused(
                "General SOCKS server failure".into(),
            )),
            REP_NOT_ALLOWED => Err(ProxyError::ConnectionRefused(
                "Connection not allowed by ruleset".into(),
            )),
            REP_NETWORK_UNREACHABLE => {
                Err(ProxyError::ConnectionRefused("Network unreachable".into()))
            }
            REP_HOST_UNREACHABLE => Err(ProxyError::ConnectionRefused("Host unreachable".into())),
            REP_CONNECTION_REFUSED => Err(ProxyError::ConnectionRefused(
                "Connection refused by destination host".into(),
            )),
            REP_TTL_EXPIRED => Err(ProxyError::ConnectionRefused("TTL expired".into())),
            REP_COMMAND_NOT_SUPPORTED => Err(ProxyError::ProtocolError(
                "Command not supported by server".into(),
            )),
            REP_ADDRESS_NOT_SUPPORTED => Err(ProxyError::ProtocolError(
                "Address type not supported by server".into(),
            )),
            other => Err(ProxyError::ConnectionRefused(format!(
                "Unassigned SOCKS5 error: {other:#04x}"
            ))),
        }
    }
}

impl ProxyClient for Socks5Client {
    async fn handshake(
        &self,
        stream: &mut TcpStream,
        target: &TargetAddr,
    ) -> Result<(), ProxyError> {
        target.validate()?;
        self.negotiate_auth(stream).await?;

        let connect_req = Self::build_connect_request(target);
        stream.write_all(&connect_req).await?;
        stream.flush().await?;

        Self::evaluate_connect_reply(stream).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

    #[test]
    fn test_build_connect_request_ipv4() {
        let addr = TargetAddr::Ip(SocketAddr::new(
            IpAddr::V4(Ipv4Addr::new(192, 168, 1, 10)),
            80,
        ));
        let req = Socks5Client::build_connect_request(&addr);
        assert_eq!(
            req,
            vec![
                0x05, 0x01, 0x00, // VER, CMD (CONNECT), RSV
                0x01, // ATYP (IPv4)
                192, 168, 1, 10, // IP
                0x00, 80 // Port 80
            ]
        );
    }

    #[test]
    fn test_build_connect_request_ipv6() {
        let addr = TargetAddr::Ip(SocketAddr::new(IpAddr::V6(Ipv6Addr::LOCALHOST), 8443));
        let req = Socks5Client::build_connect_request(&addr);
        assert_eq!(req[0..4], [0x05, 0x01, 0x00, 0x04]);
        assert_eq!(&req[4..20], &Ipv6Addr::LOCALHOST.octets());
        assert_eq!(&req[20..22], &8443u16.to_be_bytes());
    }

    #[test]
    fn test_build_connect_request_domain() {
        let addr = TargetAddr::Domain("example.com".to_string(), 443);
        let req = Socks5Client::build_connect_request(&addr);
        assert_eq!(
            req[0..5],
            [
                0x05, 0x01, 0x00, // VER, CMD, RSV
                0x03, 11 // ATYP (Domain), length 11
            ]
        );
        assert_eq!(&req[5..16], b"example.com");
        assert_eq!(&req[16..18], &443u16.to_be_bytes());
    }
}
