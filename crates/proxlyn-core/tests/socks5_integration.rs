//! Deterministic integration tests for SOCKS5 protocol client.

use std::net::SocketAddr;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use proxlyn_core::{ProxyClient, ProxyConfig, ProxyError, Socks5Client, TargetAddr};

/// Spawns an in-process mock SOCKS5 server on loopback with configured authentication and reply behavior.
async fn spawn_mock_socks5(
    expected_auth: Option<(&'static str, &'static str)>,
    reply_code: u8,
) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let local_addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();

        // 1. Read method selection
        let mut ver_and_nmethods = [0u8; 2];
        socket.read_exact(&mut ver_and_nmethods).await.unwrap();
        assert_eq!(ver_and_nmethods[0], 0x05);

        let nmethods = ver_and_nmethods[1] as usize;
        let mut methods = vec![0u8; nmethods];
        socket.read_exact(&mut methods).await.unwrap();

        match expected_auth {
            Some((exp_user, exp_pass)) => {
                if methods.contains(&0x02) {
                    // Method 0x02: Username/Password
                    socket.write_all(&[0x05, 0x02]).await.unwrap();

                    // Read auth request: [0x01, ulen, user..., plen, pass...]
                    let mut ver_and_ulen = [0u8; 2];
                    socket.read_exact(&mut ver_and_ulen).await.unwrap();
                    assert_eq!(ver_and_ulen[0], 0x01);

                    let ulen = ver_and_ulen[1] as usize;
                    let mut user_bytes = vec![0u8; ulen];
                    socket.read_exact(&mut user_bytes).await.unwrap();
                    let user = String::from_utf8(user_bytes).unwrap();

                    let mut plen = [0u8; 1];
                    socket.read_exact(&mut plen).await.unwrap();
                    let mut pass_bytes = vec![0u8; plen[0] as usize];
                    socket.read_exact(&mut pass_bytes).await.unwrap();
                    let pass = String::from_utf8(pass_bytes).unwrap();

                    if user == exp_user && pass == exp_pass {
                        socket.write_all(&[0x01, 0x00]).await.unwrap(); // Success
                    } else {
                        socket.write_all(&[0x01, 0x01]).await.unwrap(); // Rejection
                        return;
                    }
                } else {
                    // No acceptable auth method
                    socket.write_all(&[0x05, 0xFF]).await.unwrap();
                    return;
                }
            }
            None => {
                if methods.contains(&0x00) {
                    socket.write_all(&[0x05, 0x00]).await.unwrap(); // No auth
                } else {
                    socket.write_all(&[0x05, 0xFF]).await.unwrap();
                    return;
                }
            }
        }

        // 2. Read CONNECT request: [0x05, 0x01, 0x00, atyp, ...]
        let mut req_header = [0u8; 4];
        if socket.read_exact(&mut req_header).await.is_err() {
            return;
        }
        assert_eq!(req_header[0], 0x05);
        assert_eq!(req_header[1], 0x01); // CONNECT

        let atyp = req_header[3];
        match atyp {
            0x01 => {
                let mut buf = [0u8; 4 + 2];
                socket.read_exact(&mut buf).await.unwrap();
            }
            0x03 => {
                let mut len = [0u8; 1];
                socket.read_exact(&mut len).await.unwrap();
                let mut buf = vec![0u8; len[0] as usize + 2];
                socket.read_exact(&mut buf).await.unwrap();
            }
            0x04 => {
                let mut buf = [0u8; 16 + 2];
                socket.read_exact(&mut buf).await.unwrap();
            }
            _ => panic!("Unexpected atyp: {atyp}"),
        }

        // 3. Send response: [0x05, rep, 0x00, 0x01, bnd_ip (4), bnd_port (2)]
        let reply = [0x05, reply_code, 0x00, 0x01, 127, 0, 0, 1, 0x1F, 0x90];
        let _ = socket.write_all(&reply).await;
    });

    local_addr
}

#[tokio::test]
async fn test_anonymous_connect_ipv4_success() {
    let mock_addr = spawn_mock_socks5(None, 0x00).await;
    let config = ProxyConfig::anonymous(mock_addr.into());
    let client = Socks5Client::new(config);

    let mut stream = TcpStream::connect(mock_addr).await.unwrap();
    let target = "192.168.1.100:80".parse::<TargetAddr>().unwrap();

    let result = client.handshake(&mut stream, &target).await;
    assert!(result.is_ok());
}

#[tokio::test]
async fn test_anonymous_connect_domain_success() {
    let mock_addr = spawn_mock_socks5(None, 0x00).await;
    let config = ProxyConfig::anonymous(mock_addr.into());
    let client = Socks5Client::new(config);

    let mut stream = TcpStream::connect(mock_addr).await.unwrap();
    let target = "api.github.com:443".parse::<TargetAddr>().unwrap();

    let result = client.handshake(&mut stream, &target).await;
    assert!(result.is_ok());
}

#[tokio::test]
async fn test_auth_success() {
    let mock_addr = spawn_mock_socks5(Some(("proxlyn_user", "pass_secret")), 0x00).await;
    let config = ProxyConfig::with_auth(mock_addr.into(), "proxlyn_user", "pass_secret");
    let client = Socks5Client::new(config);

    let mut stream = TcpStream::connect(mock_addr).await.unwrap();
    let target = "10.0.0.5:8080".parse::<TargetAddr>().unwrap();

    let result = client.handshake(&mut stream, &target).await;
    assert!(result.is_ok());
}

#[tokio::test]
async fn test_auth_rejection() {
    let mock_addr = spawn_mock_socks5(Some(("valid_user", "correct_pass")), 0x00).await;
    let config = ProxyConfig::with_auth(mock_addr.into(), "valid_user", "WRONG_PASSWORD");
    let client = Socks5Client::new(config);

    let mut stream = TcpStream::connect(mock_addr).await.unwrap();
    let target = "10.0.0.5:8080".parse::<TargetAddr>().unwrap();

    let result = client.handshake(&mut stream, &target).await;
    match result {
        Err(ProxyError::AuthenticationFailed(msg)) => {
            assert!(msg.contains("authentication rejected"));
        }
        other => panic!("Expected AuthenticationFailed, got: {other:?}"),
    }
}

#[tokio::test]
async fn test_connection_refused_reply() {
    // Reply code 0x05 = Connection refused
    let mock_addr = spawn_mock_socks5(None, 0x05).await;
    let config = ProxyConfig::anonymous(mock_addr.into());
    let client = Socks5Client::new(config);

    let mut stream = TcpStream::connect(mock_addr).await.unwrap();
    let target = "192.168.1.1:80".parse::<TargetAddr>().unwrap();

    let result = client.handshake(&mut stream, &target).await;
    match result {
        Err(ProxyError::ConnectionRefused(msg)) => {
            assert!(msg.contains("Connection refused"));
        }
        other => panic!("Expected ConnectionRefused, got: {other:?}"),
    }
}

#[tokio::test]
async fn test_host_unreachable_reply() {
    // Reply code 0x04 = Host unreachable
    let mock_addr = spawn_mock_socks5(None, 0x04).await;
    let config = ProxyConfig::anonymous(mock_addr.into());
    let client = Socks5Client::new(config);

    let mut stream = TcpStream::connect(mock_addr).await.unwrap();
    let target = "1.2.3.4:9000".parse::<TargetAddr>().unwrap();

    let result = client.handshake(&mut stream, &target).await;
    match result {
        Err(ProxyError::ConnectionRefused(msg)) => {
            assert!(msg.contains("Host unreachable"));
        }
        other => panic!("Expected ConnectionRefused, got: {other:?}"),
    }
}
