//! RFC 9110 / RFC 9112 HTTP CONNECT proxy client implementation.
//!
//! Provides [`HttpConnectClient`] which tunnels TCP connections through an upstream
//! HTTP proxy server using the `CONNECT` method as defined in RFC 9110 §9.3.6.

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use zeroize::Zeroizing;

use crate::address::TargetAddr;
use crate::error::ProxyError;
use crate::protocol::{ProxyAuth, ProxyClient, ProxyConfig};

/// Maximum allowed size for HTTP CONNECT response headers in octets (8 KiB).
///
/// Prevents denial-of-service memory exhaustion from misconfigured or malicious proxies.
pub const MAX_HEADER_SIZE: usize = 8192;

/// RFC 4648 standard Base64 alphabet.
const BASE64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Encodes binary data into standard RFC 4648 Base64 within a zero-on-drop string buffer.
///
/// Memory allocated for the returned [`Zeroizing<String>`] is zeroized upon being dropped,
/// minimizing the risk of sensitive credential exposure.
///
/// # Examples
///
/// ```
/// use proxlyn_core::http_connect::base64_encode;
///
/// let encoded = base64_encode(b"hello:world");
/// assert_eq!(encoded.as_str(), "aGVsbG86d29ybGQ=");
/// ```
pub fn base64_encode(input: &[u8]) -> Zeroizing<String> {
    if input.is_empty() {
        return Zeroizing::new(String::new());
    }

    let capacity = input.len().div_ceil(3) * 4;
    let mut out = Zeroizing::new(String::with_capacity(capacity));

    let mut chunks = input.chunks_exact(3);
    for chunk in chunks.by_ref() {
        let b0 = chunk[0];
        let b1 = chunk[1];
        let b2 = chunk[2];

        out.push(BASE64_ALPHABET[(b0 >> 2) as usize] as char);
        out.push(BASE64_ALPHABET[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
        out.push(BASE64_ALPHABET[(((b1 & 0x0F) << 2) | (b2 >> 6)) as usize] as char);
        out.push(BASE64_ALPHABET[(b2 & 0x3F) as usize] as char);
    }

    let remainder = chunks.remainder();
    match remainder.len() {
        1 => {
            let b0 = remainder[0];
            out.push(BASE64_ALPHABET[(b0 >> 2) as usize] as char);
            out.push(BASE64_ALPHABET[((b0 & 0x03) << 4) as usize] as char);
            out.push('=');
            out.push('=');
        }
        2 => {
            let b0 = remainder[0];
            let b1 = remainder[1];
            out.push(BASE64_ALPHABET[(b0 >> 2) as usize] as char);
            out.push(BASE64_ALPHABET[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
            out.push(BASE64_ALPHABET[((b1 & 0x0F) << 2) as usize] as char);
            out.push('=');
        }
        _ => {}
    }

    out
}

/// Upstream HTTP CONNECT proxy client according to RFC 9110 §9.3.6.
#[derive(Debug, Clone)]
pub struct HttpConnectClient {
    config: ProxyConfig,
}

impl HttpConnectClient {
    /// Creates a new `HttpConnectClient` with the given configuration.
    pub fn new(config: ProxyConfig) -> Self {
        Self { config }
    }

    /// Returns a reference to the proxy configuration.
    pub fn config(&self) -> &ProxyConfig {
        &self.config
    }

    /// Formats the RFC 9110 `CONNECT` request buffer inside a zero-on-drop memory buffer.
    ///
    /// Validates `target` before serialization to prevent CRLF injection and HTTP request smuggling.
    pub(crate) fn build_connect_request(
        &self,
        target: &TargetAddr,
    ) -> Result<Zeroizing<Vec<u8>>, ProxyError> {
        target.validate()?;
        let authority = target.to_string();
        let version = env!("CARGO_PKG_VERSION");

        let mut request_bytes = Zeroizing::new(Vec::with_capacity(256));

        // Request-Line: CONNECT <authority> HTTP/1.1\r\n
        request_bytes.extend_from_slice(b"CONNECT ");
        request_bytes.extend_from_slice(authority.as_bytes());
        request_bytes.extend_from_slice(b" HTTP/1.1\r\n");

        // Host header: Host: <authority>\r\n (RFC 9110 §7.2)
        request_bytes.extend_from_slice(b"Host: ");
        request_bytes.extend_from_slice(authority.as_bytes());
        request_bytes.extend_from_slice(b"\r\n");

        // Proxy-Connection header: Proxy-Connection: Keep-Alive\r\n
        request_bytes.extend_from_slice(b"Proxy-Connection: Keep-Alive\r\n");

        // User-Agent header: User-Agent: proxlyn/<version>\r\n (RFC 9110 §10.1.5)
        request_bytes.extend_from_slice(b"User-Agent: proxlyn/");
        request_bytes.extend_from_slice(version.as_bytes());
        request_bytes.extend_from_slice(b"\r\n");

        // Proxy-Authorization header if authentication is configured (RFC 9110 §11.7.2)
        if let ProxyAuth::UsernamePassword { username, password } = &self.config.auth {
            let raw_creds = Zeroizing::new(format!("{}:{}", username, password.expose_secret()));
            let encoded_creds = base64_encode(raw_creds.as_bytes());

            request_bytes.extend_from_slice(b"Proxy-Authorization: Basic ");
            request_bytes.extend_from_slice(encoded_creds.as_bytes());
            request_bytes.extend_from_slice(b"\r\n");
        }

        // Empty line CRLF terminating the HTTP request header block (RFC 9112 §2.1)
        request_bytes.extend_from_slice(b"\r\n");

        Ok(request_bytes)
    }
}

/// Reads HTTP response headers byte-by-byte from the stream until reaching `\r\n\r\n` or `\n\n`.
///
/// Bounded to [`MAX_HEADER_SIZE`] octets. Stopping immediately after the header delimiter
/// ensures that subsequent pipelined payload bytes remain in the TCP stream receive buffer.
pub async fn read_response_headers(stream: &mut TcpStream) -> Result<Vec<u8>, ProxyError> {
    let mut header_buf = Vec::with_capacity(256);
    let mut single_byte = [0u8; 1];

    loop {
        if header_buf.len() >= MAX_HEADER_SIZE {
            return Err(ProxyError::ProtocolError(
                "HTTP CONNECT response headers exceeded maximum allowed size (8 KiB)".to_string(),
            ));
        }

        stream.read_exact(&mut single_byte).await?;
        header_buf.push(single_byte[0]);

        if header_buf.ends_with(b"\r\n\r\n") || header_buf.ends_with(b"\n\n") {
            break;
        }
    }

    Ok(header_buf)
}

/// Parses the status line from raw HTTP response headers and validates the HTTP response.
///
/// Maps HTTP status codes to [`ProxyError`] variants per RFC 9110 §15:
/// - `200..=299` -> `Ok(())`
/// - `407` -> `Err(ProxyError::AuthenticationFailed(...))`
/// - `403`, `502`, `503`, `504`, or other 4xx/5xx -> `Err(ProxyError::ConnectionRefused(...))`
/// - Non-HTTP, malformed status line, or invalid code -> `Err(ProxyError::ProtocolError(...))`
pub fn parse_status_code(headers: &[u8]) -> Result<(), ProxyError> {
    if headers.is_empty() {
        return Err(ProxyError::ProtocolError(
            "Empty HTTP response received from proxy".to_string(),
        ));
    }

    // Locate status line delimiter (CRLF or LF)
    let status_line_bytes = match headers.windows(2).position(|w| w == b"\r\n") {
        Some(pos) => &headers[..pos],
        None => match headers.iter().position(|&b| b == b'\n') {
            Some(pos) => &headers[..pos],
            None => {
                return Err(ProxyError::ProtocolError(
                    "Malformed HTTP response: missing line delimiter in status line".to_string(),
                ))
            }
        },
    };

    let status_line = std::str::from_utf8(status_line_bytes).map_err(|e| {
        ProxyError::ProtocolError(format!("Invalid UTF-8 in HTTP status line: {e}"))
    })?;

    let trimmed = status_line.trim_end_matches('\r').trim();
    if trimmed.is_empty() {
        return Err(ProxyError::ProtocolError(
            "Empty status line in HTTP response".to_string(),
        ));
    }

    let mut words = trimmed.split_whitespace();
    let version = words
        .next()
        .ok_or_else(|| ProxyError::ProtocolError("Empty HTTP status line".to_string()))?;

    if !version.starts_with("HTTP/1.") {
        return Err(ProxyError::ProtocolError(format!(
            "Unsupported or invalid HTTP version: '{version}'"
        )));
    }

    let code_str = words.next().ok_or_else(|| {
        ProxyError::ProtocolError("Missing HTTP status code in status line".to_string())
    })?;

    let code = code_str.parse::<u16>().map_err(|_| {
        ProxyError::ProtocolError(format!("Invalid HTTP status code: '{code_str}'"))
    })?;

    if !(100..=599).contains(&code) {
        return Err(ProxyError::ProtocolError(format!(
            "Invalid HTTP status code range: {code}"
        )));
    }

    // Extract reason phrase safely by looking past the status code in the status line
    let version_end = status_line
        .find(version)
        .map(|p| p + version.len())
        .unwrap_or(0);
    let after_version = &status_line[version_end..];
    let reason = after_version
        .find(code_str)
        .map(|pos| after_version[pos + code_str.len()..].trim())
        .unwrap_or("");

    match code {
        200..=299 => Ok(()),
        407 => {
            let reason_text = if reason.is_empty() {
                "Proxy Authentication Required"
            } else {
                reason
            };
            Err(ProxyError::AuthenticationFailed(format!(
                "HTTP 407 Proxy Authentication Required: {reason_text}"
            )))
        }
        400..=599 => {
            let msg = if reason.is_empty() {
                format!("HTTP {code}")
            } else {
                format!("HTTP {code} {reason}")
            };
            Err(ProxyError::ConnectionRefused(msg))
        }
        _ => Err(ProxyError::ProtocolError(format!(
            "Unexpected HTTP status code for CONNECT response: {code}"
        ))),
    }
}

impl ProxyClient for HttpConnectClient {
    async fn handshake(
        &self,
        stream: &mut TcpStream,
        target: &TargetAddr,
    ) -> Result<(), ProxyError> {
        tracing::debug!(%target, "Initiating HTTP CONNECT tunnel handshake");

        let request = self.build_connect_request(target)?;
        stream.write_all(&request).await?;
        stream.flush().await?;

        let headers = read_response_headers(stream).await?;
        parse_status_code(&headers)?;

        tracing::debug!(%target, "HTTP CONNECT tunnel established successfully");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{ProxyConfig, ProxySecret};

    #[test]
    fn test_base64_encode_rfc4648_test_vectors() {
        assert_eq!(base64_encode(b"").as_str(), "");
        assert_eq!(base64_encode(b"f").as_str(), "Zg==");
        assert_eq!(base64_encode(b"fo").as_str(), "Zm8=");
        assert_eq!(base64_encode(b"foo").as_str(), "Zm9v");
        assert_eq!(base64_encode(b"foob").as_str(), "Zm9vYg==");
        assert_eq!(base64_encode(b"fooba").as_str(), "Zm9vYmE=");
        assert_eq!(base64_encode(b"foobar").as_str(), "Zm9vYmFy");
    }

    #[test]
    fn test_base64_encode_credentials() {
        let creds = "alice:secret123";
        assert_eq!(
            base64_encode(creds.as_bytes()).as_str(),
            "YWxpY2U6c2VjcmV0MTIz"
        );

        // Empty password: "user:"
        assert_eq!(base64_encode(b"user:").as_str(), "dXNlcjo=");

        // Password with multiple colons
        assert_eq!(
            base64_encode(b"user:pass:word").as_str(),
            "dXNlcjpwYXNzOndvcmQ="
        );

        // UTF-8 non-ASCII characters
        let utf8_creds = "üser:p@ßw0rd";
        let encoded = base64_encode(utf8_creds.as_bytes());
        assert!(!encoded.is_empty());
    }

    #[test]
    fn test_build_connect_request_anonymous() {
        let addr = "127.0.0.1:8080".parse::<TargetAddr>().unwrap();
        let client = HttpConnectClient::new(ProxyConfig::anonymous(addr.clone()));

        let target = "example.com:443".parse::<TargetAddr>().unwrap();
        let request_bytes = client.build_connect_request(&target).unwrap();
        let request_str = std::str::from_utf8(&request_bytes).unwrap();

        let expected_version = env!("CARGO_PKG_VERSION");
        assert!(request_str.starts_with("CONNECT example.com:443 HTTP/1.1\r\n"));
        assert!(request_str.contains("Host: example.com:443\r\n"));
        assert!(request_str.contains("Proxy-Connection: Keep-Alive\r\n"));
        assert!(request_str.contains(&format!("User-Agent: proxlyn/{expected_version}\r\n")));
        assert!(request_str.ends_with("\r\n\r\n"));
        assert!(!request_str.contains("Proxy-Authorization"));
    }

    #[test]
    fn test_build_connect_request_with_basic_auth() {
        let addr = "127.0.0.1:8080".parse::<TargetAddr>().unwrap();
        let client = HttpConnectClient::new(ProxyConfig::with_auth(
            addr,
            "alice",
            ProxySecret::new("secret123"),
        ));

        let target = "192.168.1.1:80".parse::<TargetAddr>().unwrap();
        let request_bytes = client.build_connect_request(&target).unwrap();
        let request_str = std::str::from_utf8(&request_bytes).unwrap();

        assert!(request_str.starts_with("CONNECT 192.168.1.1:80 HTTP/1.1\r\n"));
        assert!(request_str.contains("Host: 192.168.1.1:80\r\n"));
        assert!(request_str.contains("Proxy-Authorization: Basic YWxpY2U6c2VjcmV0MTIz\r\n"));
        assert!(request_str.ends_with("\r\n\r\n"));
    }

    #[test]
    fn test_build_connect_request_ipv6_bracketed_authority() {
        let addr = "127.0.0.1:8080".parse::<TargetAddr>().unwrap();
        let client = HttpConnectClient::new(ProxyConfig::anonymous(addr));

        let target = "[::1]:8443".parse::<TargetAddr>().unwrap();
        let request_bytes = client.build_connect_request(&target).unwrap();
        let request_str = std::str::from_utf8(&request_bytes).unwrap();

        assert!(request_str.starts_with("CONNECT [::1]:8443 HTTP/1.1\r\n"));
        assert!(request_str.contains("Host: [::1]:8443\r\n"));
    }

    #[test]
    fn test_build_connect_request_rejects_crlf_injection() {
        let addr = "127.0.0.1:8080".parse::<TargetAddr>().unwrap();
        let client = HttpConnectClient::new(ProxyConfig::anonymous(addr));

        let crafted = TargetAddr::Domain(
            "evil.com:443 HTTP/1.1\r\nProxy-Authorization: Basic evil\r\n\r\nGET / HTTP/1.1"
                .to_string(),
            443,
        );
        let err = client.build_connect_request(&crafted).unwrap_err();
        assert!(matches!(err, ProxyError::InvalidAddress(_)));
    }

    #[test]
    fn test_parse_status_code_success() {
        assert!(parse_status_code(b"HTTP/1.1 200 OK\r\n\r\n").is_ok());
        assert!(parse_status_code(b"HTTP/1.1 200 Connection established\r\n\r\n").is_ok());
        assert!(parse_status_code(b"HTTP/1.0 200 OK\r\n\r\n").is_ok());
        assert!(parse_status_code(b"HTTP/1.1 204 No Content\r\n\r\n").is_ok());
        assert!(parse_status_code(b"HTTP/1.1 200\r\n\r\n").is_ok());
        assert!(parse_status_code(b"HTTP/1.1 200 OK\n\n").is_ok());
    }

    #[test]
    fn test_parse_status_code_auth_required_407() {
        let err =
            parse_status_code(b"HTTP/1.1 407 Proxy Authentication Required\r\n\r\n").unwrap_err();
        match err {
            ProxyError::AuthenticationFailed(msg) => {
                assert!(msg.contains("407"));
                assert!(msg.contains("Proxy Authentication Required"));
            }
            other => panic!("Expected AuthenticationFailed, got: {other:?}"),
        }

        let err2 = parse_status_code(b"HTTP/1.1 407\r\n\r\n").unwrap_err();
        match err2 {
            ProxyError::AuthenticationFailed(msg) => {
                assert!(msg.contains("407"));
            }
            other => panic!("Expected AuthenticationFailed, got: {other:?}"),
        }
    }

    #[test]
    fn test_parse_status_code_connection_refused_variants() {
        let test_cases = [
            (403, "Forbidden", "HTTP 403 Forbidden"),
            (502, "Bad Gateway", "HTTP 502 Bad Gateway"),
            (503, "Service Unavailable", "HTTP 503 Service Unavailable"),
            (504, "Gateway Timeout", "HTTP 504 Gateway Timeout"),
            (404, "Not Found", "HTTP 404 Not Found"),
        ];

        for (code, reason, expected_sub) in test_cases {
            let response = format!("HTTP/1.1 {code} {reason}\r\n\r\n");
            let err = parse_status_code(response.as_bytes()).unwrap_err();
            match err {
                ProxyError::ConnectionRefused(msg) => {
                    assert_eq!(msg, expected_sub);
                }
                other => panic!("Expected ConnectionRefused for {code}, got: {other:?}"),
            }
        }
    }

    #[test]
    fn test_parse_status_code_malformed_errors() {
        // Empty response
        assert!(matches!(
            parse_status_code(b"").unwrap_err(),
            ProxyError::ProtocolError(_)
        ));

        // Missing newline
        assert!(matches!(
            parse_status_code(b"HTTP/1.1 200 OK").unwrap_err(),
            ProxyError::ProtocolError(_)
        ));

        // Invalid HTTP version (SSH)
        let ssh_err = parse_status_code(b"SSH-2.0-OpenSSH_8.9\r\n\r\n").unwrap_err();
        match ssh_err {
            ProxyError::ProtocolError(msg) => {
                assert!(msg.contains("Unsupported or invalid HTTP version"))
            }
            other => panic!("Expected ProtocolError, got: {other:?}"),
        }

        // Invalid HTTP version (HTTP/2)
        let h2_err = parse_status_code(b"HTTP/2.0 200 OK\r\n\r\n").unwrap_err();
        match h2_err {
            ProxyError::ProtocolError(msg) => {
                assert!(msg.contains("Unsupported or invalid HTTP version"))
            }
            other => panic!("Expected ProtocolError, got: {other:?}"),
        }

        // Missing status code
        let missing_code = parse_status_code(b"HTTP/1.1\r\n\r\n").unwrap_err();
        match missing_code {
            ProxyError::ProtocolError(msg) => assert!(msg.contains("Missing HTTP status code")),
            other => panic!("Expected ProtocolError, got: {other:?}"),
        }

        // Non-numeric status code
        let non_num = parse_status_code(b"HTTP/1.1 ABC Bad Request\r\n\r\n").unwrap_err();
        match non_num {
            ProxyError::ProtocolError(msg) => assert!(msg.contains("Invalid HTTP status code")),
            other => panic!("Expected ProtocolError, got: {other:?}"),
        }

        // Out of range status code
        let out_range = parse_status_code(b"HTTP/1.1 999 Special\r\n\r\n").unwrap_err();
        match out_range {
            ProxyError::ProtocolError(msg) => {
                assert!(msg.contains("Invalid HTTP status code range"))
            }
            other => panic!("Expected ProtocolError, got: {other:?}"),
        }
    }

    #[test]
    fn test_client_config_accessor() {
        let addr = "127.0.0.1:8080".parse::<TargetAddr>().unwrap();
        let config = ProxyConfig::anonymous(addr);
        let client = HttpConnectClient::new(config.clone());
        assert_eq!(client.config(), &config);
    }
}
