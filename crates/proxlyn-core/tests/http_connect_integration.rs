//! Deterministic integration tests for RFC 9110 / RFC 9112 HTTP CONNECT protocol client.

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use proxlyn_core::{HttpConnectClient, ProxyClient, ProxyConfig, ProxyError, TargetAddr};

/// Helper to read a complete HTTP request (terminated by \r\n\r\n) from a TCP stream.
async fn read_http_request(stream: &mut TcpStream) -> String {
    let mut buf = Vec::new();
    let mut single = [0u8; 1];
    loop {
        stream.read_exact(&mut single).await.unwrap();
        buf.push(single[0]);
        if buf.ends_with(b"\r\n\r\n") {
            break;
        }
    }
    String::from_utf8(buf).unwrap()
}

#[tokio::test]
async fn test_http_connect_success_200_ok() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let server_addr = listener.local_addr().unwrap();

    let server_task = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let request = read_http_request(&mut socket).await;

        assert!(request.starts_with("CONNECT example.com:443 HTTP/1.1\r\n"));
        assert!(request.contains("Host: example.com:443\r\n"));
        assert!(request.contains("Proxy-Connection: Keep-Alive\r\n"));
        assert!(request.contains(&format!(
            "User-Agent: proxlyn/{}\r\n",
            env!("CARGO_PKG_VERSION")
        )));

        socket
            .write_all(b"HTTP/1.1 200 Connection Established\r\nProxy-Agent: mock/1.0\r\n\r\n")
            .await
            .unwrap();
        socket.flush().await.unwrap();
    });

    let config = ProxyConfig::anonymous(server_addr.into());
    let client = HttpConnectClient::new(config);

    let mut stream = TcpStream::connect(server_addr).await.unwrap();
    let target = "example.com:443".parse::<TargetAddr>().unwrap();

    let result = client.handshake(&mut stream, &target).await;
    assert!(result.is_ok());

    server_task.await.unwrap();
}

#[tokio::test]
async fn test_http_connect_basic_auth_success() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let server_addr = listener.local_addr().unwrap();

    let server_task = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let request = read_http_request(&mut socket).await;

        assert!(request.starts_with("CONNECT 10.0.0.1:8080 HTTP/1.1\r\n"));
        assert!(request.contains("Host: 10.0.0.1:8080\r\n"));
        // alice:secret123 in base64 is YWxpY2U6c2VjcmV0MTIz
        assert!(request.contains("Proxy-Authorization: Basic YWxpY2U6c2VjcmV0MTIz\r\n"));

        socket.write_all(b"HTTP/1.1 200 OK\r\n\r\n").await.unwrap();
        socket.flush().await.unwrap();
    });

    let config = ProxyConfig::with_auth(server_addr.into(), "alice", "secret123");
    let client = HttpConnectClient::new(config);

    let mut stream = TcpStream::connect(server_addr).await.unwrap();
    let target = "10.0.0.1:8080".parse::<TargetAddr>().unwrap();

    let result = client.handshake(&mut stream, &target).await;
    assert!(result.is_ok());

    server_task.await.unwrap();
}

#[tokio::test]
async fn test_http_connect_basic_auth_failure_407() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let server_addr = listener.local_addr().unwrap();

    let server_task = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let _request = read_http_request(&mut socket).await;

        socket
            .write_all(
                b"HTTP/1.1 407 Proxy Authentication Required\r\nProxy-Authenticate: Basic realm=\"proxlyn\"\r\n\r\n",
            )
            .await
            .unwrap();
        socket.flush().await.unwrap();
    });

    let config = ProxyConfig::with_auth(server_addr.into(), "wrong_user", "bad_pass");
    let client = HttpConnectClient::new(config);

    let mut stream = TcpStream::connect(server_addr).await.unwrap();
    let target = "target.corp:443".parse::<TargetAddr>().unwrap();

    let err = client.handshake(&mut stream, &target).await.unwrap_err();
    match err {
        ProxyError::AuthenticationFailed(msg) => {
            assert!(msg.contains("407"));
            assert!(msg.contains("Proxy Authentication Required"));
        }
        other => panic!("Expected AuthenticationFailed, got: {other:?}"),
    }

    server_task.await.unwrap();
}

#[tokio::test]
async fn test_http_connect_connection_refused_codes() {
    let status_codes = [
        (403, "Forbidden", "HTTP 403 Forbidden"),
        (502, "Bad Gateway", "HTTP 502 Bad Gateway"),
        (503, "Service Unavailable", "HTTP 503 Service Unavailable"),
        (504, "Gateway Timeout", "HTTP 504 Gateway Timeout"),
    ];

    for (code, reason, expected_err) in status_codes {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let server_addr = listener.local_addr().unwrap();

        let server_task = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let _request = read_http_request(&mut socket).await;

            let response = format!("HTTP/1.1 {code} {reason}\r\n\r\n");
            socket.write_all(response.as_bytes()).await.unwrap();
            socket.flush().await.unwrap();
        });

        let config = ProxyConfig::anonymous(server_addr.into());
        let client = HttpConnectClient::new(config);

        let mut stream = TcpStream::connect(server_addr).await.unwrap();
        let target = "blocked.domain:80".parse::<TargetAddr>().unwrap();

        let err = client.handshake(&mut stream, &target).await.unwrap_err();
        match err {
            ProxyError::ConnectionRefused(msg) => {
                assert_eq!(msg, expected_err);
            }
            other => panic!("Expected ConnectionRefused for {code}, got: {other:?}"),
        }

        server_task.await.unwrap();
    }
}

#[tokio::test]
async fn test_http_connect_pipelined_byte_preservation() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let server_addr = listener.local_addr().unwrap();

    let server_task = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let _request = read_http_request(&mut socket).await;

        // Write CONNECT 200 response followed immediately by pipelined application payload
        let mut response = Vec::new();
        response.extend_from_slice(b"HTTP/1.1 200 OK\r\nServer: test-proxy\r\n\r\n");
        response.extend_from_slice(b"HELLOWORLD_PIPELINED_DATA");

        socket.write_all(&response).await.unwrap();
        socket.flush().await.unwrap();
    });

    let config = ProxyConfig::anonymous(server_addr.into());
    let client = HttpConnectClient::new(config);

    let mut stream = TcpStream::connect(server_addr).await.unwrap();
    let target = "secure.service:443".parse::<TargetAddr>().unwrap();

    // Client performs CONNECT handshake
    let result = client.handshake(&mut stream, &target).await;
    assert!(result.is_ok());

    // Because bounded byte-by-byte header reading stopped on the final \n of \r\n\r\n,
    // the subsequent pipelined payload bytes must remain unconsumed in the socket buffer.
    let mut payload_buf = [0u8; 25];
    stream.read_exact(&mut payload_buf).await.unwrap();
    assert_eq!(&payload_buf, b"HELLOWORLD_PIPELINED_DATA");

    server_task.await.unwrap();
}

#[tokio::test]
async fn test_http_connect_oversized_header_rejection() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let server_addr = listener.local_addr().unwrap();

    let server_task = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let _request = read_http_request(&mut socket).await;

        // Send > 8192 bytes of headers without \r\n\r\n
        let mut huge_header = Vec::with_capacity(9000);
        huge_header.extend_from_slice(b"HTTP/1.1 200 OK\r\nX-Padding: ");
        huge_header.extend(std::iter::repeat_n(b'A', 8500));
        huge_header.extend_from_slice(b"\r\n\r\n");

        socket.write_all(&huge_header).await.unwrap();
        socket.flush().await.unwrap();
    });

    let config = ProxyConfig::anonymous(server_addr.into());
    let client = HttpConnectClient::new(config);

    let mut stream = TcpStream::connect(server_addr).await.unwrap();
    let target = "target:80".parse::<TargetAddr>().unwrap();

    let err = client.handshake(&mut stream, &target).await.unwrap_err();
    match err {
        ProxyError::ProtocolError(msg) => {
            assert!(msg.contains("maximum allowed size"));
            assert!(msg.contains("8 KiB"));
        }
        other => panic!("Expected ProtocolError for oversized headers, got: {other:?}"),
    }

    server_task.await.unwrap();
}

#[tokio::test]
async fn test_http_connect_ipv6_target_handshake() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let server_addr = listener.local_addr().unwrap();

    let server_task = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let request = read_http_request(&mut socket).await;

        assert!(request.starts_with("CONNECT [::1]:8443 HTTP/1.1\r\n"));
        assert!(request.contains("Host: [::1]:8443\r\n"));

        socket.write_all(b"HTTP/1.1 200 OK\r\n\r\n").await.unwrap();
        socket.flush().await.unwrap();
    });

    let config = ProxyConfig::anonymous(server_addr.into());
    let client = HttpConnectClient::new(config);

    let mut stream = TcpStream::connect(server_addr).await.unwrap();
    let target = "[::1]:8443".parse::<TargetAddr>().unwrap();

    let result = client.handshake(&mut stream, &target).await;
    assert!(result.is_ok());

    server_task.await.unwrap();
}
