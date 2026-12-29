//! Deterministic Tier 2 loopback integration tests for `proxlyn-router` (`AC-001`–`AC-015`).

use std::io;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use proxlyn_core::{
    ApplicationMatcher, DestinationIdentity, DomainPattern, ProxyConfig, ProxyFailurePolicy,
    ProxyProtocol, RoutingPolicy, Rule, RuleAction, RuleEngine, TargetMatcher,
    UnknownDestinationPolicy,
};
use proxlyn_router::{
    DestinationResolver, IdentityDestinationResolver, LoopbackRouter, RedirectMetadata,
    RedirectRuntime, RouterConfig,
};
use proxlyn_windows::ProxlynRedirectContext;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;

#[derive(Debug, Clone, PartialEq, Eq)]
struct OutboundEvent {
    target: SocketAddr,
    tagged_records_before_connect: Vec<u8>,
}

#[derive(Clone)]
struct MockRedirectRuntime {
    extract_result: Arc<Mutex<Result<RedirectMetadata, io::ErrorKind>>>,
    events: Arc<Mutex<Vec<OutboundEvent>>>,
}

impl MockRedirectRuntime {
    fn with_metadata(metadata: RedirectMetadata) -> Self {
        Self {
            extract_result: Arc::new(Mutex::new(Ok(metadata))),
            events: Arc::new(Mutex::new(Vec::new())),
        }
    }

    fn missing_context() -> Self {
        Self {
            extract_result: Arc::new(Mutex::new(Err(io::ErrorKind::NotFound))),
            events: Arc::new(Mutex::new(Vec::new())),
        }
    }

    fn events(&self) -> Vec<OutboundEvent> {
        self.events.lock().unwrap().clone()
    }
}

impl RedirectRuntime for MockRedirectRuntime {
    fn extract_redirect(&self, _inbound: &TcpStream) -> io::Result<RedirectMetadata> {
        match &*self.extract_result.lock().unwrap() {
            Ok(meta) => Ok(meta.clone()),
            Err(kind) => Err(io::Error::new(*kind, "missing WFP redirect context")),
        }
    }

    async fn connect_outbound(
        &self,
        addr: SocketAddr,
        redirect_records: &[u8],
    ) -> io::Result<TcpStream> {
        // Record the pre-connect tag strictly BEFORE initiating TcpStream::connect.
        self.events.lock().unwrap().push(OutboundEvent {
            target: addr,
            tagged_records_before_connect: redirect_records.to_vec(),
        });
        TcpStream::connect(addr).await
    }
}

struct CorrelatedDomainResolver {
    domain: String,
}

impl DestinationResolver for CorrelatedDomainResolver {
    fn resolve(&self, context: &ProxlynRedirectContext) -> DestinationIdentity {
        DestinationIdentity::from_dns_correlated(
            context.destination.ip(),
            context.destination.port(),
            self.domain.clone(),
        )
        .unwrap()
    }
}

fn sample_metadata(dest: SocketAddr, records: Vec<u8>) -> RedirectMetadata {
    RedirectMetadata {
        context: ProxlynRedirectContext::new(
            4242,
            dest,
            0,
            7,
            Some(PathBuf::from(r"C:\Program Files\Demo\app.exe")),
        ),
        redirect_records: records,
    }
}

async fn spawn_echo_server() -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                loop {
                    match socket.read(&mut buf).await {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            if socket.write_all(&buf[..n]).await.is_err() {
                                break;
                            }
                        }
                    }
                }
            });
        }
    });
    addr
}

async fn read_http_request(stream: &mut TcpStream) -> String {
    let mut buf = Vec::new();
    let mut b = [0u8; 1];
    loop {
        stream.read_exact(&mut b).await.unwrap();
        buf.push(b[0]);
        if buf.ends_with(b"\r\n\r\n") {
            break;
        }
    }
    String::from_utf8(buf).unwrap()
}

fn runtime_test_token(seed: u32) -> String {
    std::process::id()
        .wrapping_mul(31)
        .wrapping_add(seed)
        .to_string()
}

async fn spawn_mock_socks5_proxy(
    expected_auth: Option<(String, String)>,
    reply_code: u8,
) -> (SocketAddr, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let seen_targets = Arc::new(Mutex::new(Vec::new()));
    let seen_clone = Arc::clone(&seen_targets);

    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let seen = Arc::clone(&seen_clone);
            let auth = expected_auth.clone();
            tokio::spawn(async move {
                let mut head = [0u8; 2];
                if socket.read_exact(&mut head).await.is_err() {
                    return;
                }
                let mut methods = vec![0u8; head[1] as usize];
                if socket.read_exact(&mut methods).await.is_err() {
                    return;
                }

                if let Some((expected_user, expected_pass)) = auth {
                    let _ = socket.write_all(&[0x05, 0x02]).await;
                    let mut ver_ulen = [0u8; 2];
                    if socket.read_exact(&mut ver_ulen).await.is_err() {
                        return;
                    }
                    let mut user = vec![0u8; ver_ulen[1] as usize];
                    let _ = socket.read_exact(&mut user).await;
                    let mut plen = [0u8; 1];
                    let _ = socket.read_exact(&mut plen).await;
                    let mut pass = vec![0u8; plen[0] as usize];
                    let _ = socket.read_exact(&mut pass).await;

                    let ok = user == expected_user.as_bytes() && pass == expected_pass.as_bytes();
                    let status = if ok { 0x00 } else { 0x01 };
                    let _ = socket.write_all(&[0x01, status]).await;
                    if !ok {
                        return;
                    }
                } else {
                    let _ = socket.write_all(&[0x05, 0x00]).await;
                }

                let mut req_head = [0u8; 4];
                if socket.read_exact(&mut req_head).await.is_err() {
                    return;
                }
                let target_desc = match req_head[3] {
                    0x01 => {
                        let mut ip = [0u8; 4];
                        let mut port = [0u8; 2];
                        let _ = socket.read_exact(&mut ip).await;
                        let _ = socket.read_exact(&mut port).await;
                        format!("{}:{}", Ipv4Addr::from(ip), u16::from_be_bytes(port))
                    }
                    0x03 => {
                        let mut len = [0u8; 1];
                        let _ = socket.read_exact(&mut len).await;
                        let mut dom = vec![0u8; len[0] as usize];
                        let mut port = [0u8; 2];
                        let _ = socket.read_exact(&mut dom).await;
                        let _ = socket.read_exact(&mut port).await;
                        format!(
                            "{}:{}",
                            String::from_utf8_lossy(&dom),
                            u16::from_be_bytes(port)
                        )
                    }
                    0x04 => {
                        let mut ip = [0u8; 16];
                        let mut port = [0u8; 2];
                        let _ = socket.read_exact(&mut ip).await;
                        let _ = socket.read_exact(&mut port).await;
                        format!("[{}]:{}", Ipv6Addr::from(ip), u16::from_be_bytes(port))
                    }
                    _ => return,
                };
                seen.lock().unwrap().push(target_desc);

                let _ = socket
                    .write_all(&[0x05, reply_code, 0x00, 0x01, 127, 0, 0, 1, 0, 0])
                    .await;
                if reply_code != 0x00 {
                    return;
                }

                let mut buf = [0u8; 4096];
                loop {
                    match socket.read(&mut buf).await {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            let reply = format!("SOCKS5:{}", String::from_utf8_lossy(&buf[..n]));
                            if socket.write_all(reply.as_bytes()).await.is_err() {
                                break;
                            }
                        }
                    }
                }
            });
        }
    });

    (addr, seen_targets)
}

async fn spawn_mock_http_proxy(
    expected_basic_header: Option<String>,
    status_line: &'static str,
) -> (SocketAddr, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let seen_requests = Arc::new(Mutex::new(Vec::new()));
    let seen_clone = Arc::clone(&seen_requests);

    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let seen = Arc::clone(&seen_clone);
            let basic_header = expected_basic_header.clone();
            tokio::spawn(async move {
                let req = read_http_request(&mut socket).await;
                seen.lock().unwrap().push(req.clone());

                if let Some(expected) = basic_header {
                    if !req.contains(expected.as_str()) {
                        let _ = socket
                            .write_all(b"HTTP/1.1 407 Proxy Authentication Required\r\n\r\n")
                            .await;
                        return;
                    }
                }

                let resp = format!("{status_line}\r\n\r\n");
                let _ = socket.write_all(resp.as_bytes()).await;
                if !status_line.contains(" 200 ") {
                    return;
                }

                let mut buf = [0u8; 4096];
                loop {
                    match socket.read(&mut buf).await {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            let reply = format!("HTTP:{}", String::from_utf8_lossy(&buf[..n]));
                            if socket.write_all(reply.as_bytes()).await.is_err() {
                                break;
                            }
                        }
                    }
                }
            });
        }
    });

    (addr, seen_requests)
}

// AC-001
#[tokio::test]
async fn test_direct_route_tags_records_before_connect_and_relays() {
    let echo_addr = spawn_echo_server().await;
    let records = vec![0xDE, 0xAD, 0xBE, 0xEF];
    let runtime = MockRedirectRuntime::with_metadata(sample_metadata(echo_addr, records.clone()));
    let engine = RuleEngine::new(RuleAction::Direct);

    let router = LoopbackRouter::bind(
        RouterConfig::default(),
        engine,
        runtime.clone(),
        IdentityDestinationResolver,
    )
    .await
    .unwrap()
    .spawn();

    let mut client = TcpStream::connect(router.local_addr_v4()).await.unwrap();
    client.write_all(b"hello direct").await.unwrap();
    let mut buf = [0u8; 12];
    client.read_exact(&mut buf).await.unwrap();
    assert_eq!(&buf, b"hello direct");

    let events = runtime.events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].target, echo_addr);
    assert_eq!(events[0].tagged_records_before_connect, records);

    router.shutdown();
    router.join().await.unwrap();
}

// AC-002
#[tokio::test]
async fn test_proxy_route_socks5_success_and_tagging() {
    let fake_dest: SocketAddr = "203.0.113.10:443".parse().unwrap();
    let records = vec![1, 2, 3, 4];
    let token = runtime_test_token(1);

    for (auth, expected_auth) in [
        (None, None),
        (
            Some(("alice".to_string(), token.clone())),
            Some(("alice".to_string(), token.clone())),
        ),
    ] {
        let (proxy_addr, seen) = spawn_mock_socks5_proxy(expected_auth, 0x00).await;
        let proxy_cfg = match auth {
            Some((u, p)) => {
                ProxyConfig::with_auth_and_protocol(ProxyProtocol::Socks5, proxy_addr.into(), u, p)
            }
            None => ProxyConfig::anonymous_with_protocol(ProxyProtocol::Socks5, proxy_addr.into()),
        };

        let mut engine = RuleEngine::new(RuleAction::Proxy(1));
        engine.register_proxy(1, proxy_cfg);

        let runtime =
            MockRedirectRuntime::with_metadata(sample_metadata(fake_dest, records.clone()));
        let router = LoopbackRouter::bind(
            RouterConfig::default(),
            engine,
            runtime.clone(),
            IdentityDestinationResolver,
        )
        .await
        .unwrap()
        .spawn();

        let mut client = TcpStream::connect(router.local_addr_v4()).await.unwrap();
        client.write_all(b"ping").await.unwrap();
        let mut resp = [0u8; 11];
        client.read_exact(&mut resp).await.unwrap();
        assert_eq!(&resp, b"SOCKS5:ping");

        assert_eq!(seen.lock().unwrap().as_slice(), &["203.0.113.10:443"]);
        let events = runtime.events();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].target, proxy_addr);
        assert_eq!(events[0].tagged_records_before_connect, records);

        router.shutdown();
        router.join().await.unwrap();
    }
}

// AC-003
#[tokio::test]
async fn test_proxy_route_http_connect_success_and_tagging() {
    let fake_dest: SocketAddr = "203.0.113.20:443".parse().unwrap();
    let records = vec![9, 8, 7, 6];
    let token = runtime_test_token(2);
    let encoded = proxlyn_core::http_connect::base64_encode(format!("alice:{token}").as_bytes());
    let auth_header = format!("Proxy-Authorization: Basic {}\r\n", encoded.as_str());

    for (with_auth, expected_hdr) in [(false, None), (true, Some(auth_header.clone()))] {
        let (proxy_addr, seen) =
            spawn_mock_http_proxy(expected_hdr.clone(), "HTTP/1.1 200 Connection Established")
                .await;
        let proxy_cfg = if with_auth {
            ProxyConfig::with_auth_and_protocol(
                ProxyProtocol::HttpConnect,
                proxy_addr.into(),
                "alice",
                token.clone(),
            )
        } else {
            ProxyConfig::anonymous_with_protocol(ProxyProtocol::HttpConnect, proxy_addr.into())
        };

        let mut engine = RuleEngine::new(RuleAction::Proxy(1));
        engine.register_proxy(1, proxy_cfg);

        let runtime =
            MockRedirectRuntime::with_metadata(sample_metadata(fake_dest, records.clone()));
        let router = LoopbackRouter::bind(
            RouterConfig::default(),
            engine,
            runtime.clone(),
            IdentityDestinationResolver,
        )
        .await
        .unwrap()
        .spawn();

        let mut client = TcpStream::connect(router.local_addr_v4()).await.unwrap();
        client.write_all(b"ping").await.unwrap();
        let mut resp = [0u8; 9];
        client.read_exact(&mut resp).await.unwrap();
        assert_eq!(&resp, b"HTTP:ping");

        {
            let reqs = seen.lock().unwrap();
            assert_eq!(reqs.len(), 1);
            assert!(reqs[0].starts_with("CONNECT 203.0.113.20:443 HTTP/1.1\r\n"));
            if let Some(hdr) = expected_hdr {
                assert!(reqs[0].contains(hdr.as_str()));
            } else {
                assert!(!reqs[0].contains("Proxy-Authorization"));
            }
        }

        let events = runtime.events();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].target, proxy_addr);
        assert_eq!(events[0].tagged_records_before_connect, records);

        router.shutdown();
        router.join().await.unwrap();
    }
}

// AC-004
#[tokio::test]
async fn test_trusted_hostname_sent_as_domain_target() {
    let synthetic_dest: SocketAddr = "198.18.0.5:443".parse().unwrap();
    let (socks_addr, seen_socks) = spawn_mock_socks5_proxy(None, 0x00).await;
    let (http_addr, seen_http) =
        spawn_mock_http_proxy(None, "HTTP/1.1 200 Connection Established").await;

    for (proto, proxy_addr) in [
        (ProxyProtocol::Socks5, socks_addr),
        (ProxyProtocol::HttpConnect, http_addr),
    ] {
        let mut engine = RuleEngine::new(RuleAction::Direct);
        engine.register_proxy(
            1,
            ProxyConfig::anonymous_with_protocol(proto, proxy_addr.into()),
        );
        let mut rule = Rule::new("proxy-api", RuleAction::Proxy(1)).unwrap();
        rule.targets.push(TargetMatcher::Domain(
            DomainPattern::parse("api.example.com").unwrap(),
        ));
        engine.add_rule(rule).unwrap();

        let runtime = MockRedirectRuntime::with_metadata(sample_metadata(synthetic_dest, vec![42]));
        let resolver = CorrelatedDomainResolver {
            domain: "api.example.com".to_string(),
        };

        let router = LoopbackRouter::bind(RouterConfig::default(), engine, runtime, resolver)
            .await
            .unwrap()
            .spawn();

        let mut client = TcpStream::connect(router.local_addr_v4()).await.unwrap();
        client.write_all(b"hi").await.unwrap();
        let mut buf = [0u8; 2];
        let _ = client.read(&mut buf).await.unwrap();

        router.shutdown();
        router.join().await.unwrap();
    }

    assert_eq!(
        seen_socks.lock().unwrap().as_slice(),
        &["api.example.com:443"]
    );
    let http_reqs = seen_http.lock().unwrap();
    assert_eq!(http_reqs.len(), 1);
    assert!(http_reqs[0].starts_with("CONNECT api.example.com:443 HTTP/1.1\r\n"));
}

// AC-005
#[tokio::test]
async fn test_block_rule_drops_without_outbound_connect() {
    let dest: SocketAddr = "203.0.113.50:80".parse().unwrap();
    let runtime = MockRedirectRuntime::with_metadata(sample_metadata(dest, vec![1]));

    let mut engine = RuleEngine::new(RuleAction::Direct);
    let mut block_rule = Rule::new("block-app", RuleAction::Block).unwrap();
    block_rule
        .applications
        .push(ApplicationMatcher::BinaryName("app.exe".to_string()));
    engine.add_rule(block_rule).unwrap();

    let router = LoopbackRouter::bind(
        RouterConfig::default(),
        engine,
        runtime.clone(),
        IdentityDestinationResolver,
    )
    .await
    .unwrap()
    .spawn();

    let mut client = TcpStream::connect(router.local_addr_v4()).await.unwrap();
    let mut buf = [0u8; 16];
    let read_res = client.read(&mut buf).await;
    assert!(matches!(read_res, Ok(0) | Err(_)));
    assert!(runtime.events().is_empty());

    router.shutdown();
    router.join().await.unwrap();
}

// AC-006
#[tokio::test]
async fn test_proxy_failure_fallback_proxy_succeeds() {
    let dest: SocketAddr = "203.0.113.60:443".parse().unwrap();
    let records = vec![5, 4, 3, 2, 1];
    let (primary_addr, _) = spawn_mock_socks5_proxy(None, 0x05).await; // connection refused
    let (fallback_addr, _) = spawn_mock_socks5_proxy(None, 0x00).await; // success

    let mut engine = RuleEngine::with_policy(RoutingPolicy {
        default_action: RuleAction::Proxy(1),
        unknown_destination_policy: UnknownDestinationPolicy::FailClosed,
        proxy_failure_policy: ProxyFailurePolicy::FallbackProxy(2),
    });
    engine.register_proxy(
        1,
        ProxyConfig::anonymous_with_protocol(ProxyProtocol::Socks5, primary_addr.into()),
    );
    engine.register_proxy(
        2,
        ProxyConfig::anonymous_with_protocol(ProxyProtocol::Socks5, fallback_addr.into()),
    );

    let runtime = MockRedirectRuntime::with_metadata(sample_metadata(dest, records.clone()));
    let router = LoopbackRouter::bind(
        RouterConfig::default(),
        engine,
        runtime.clone(),
        IdentityDestinationResolver,
    )
    .await
    .unwrap()
    .spawn();

    let mut client = TcpStream::connect(router.local_addr_v4()).await.unwrap();
    client.write_all(b"fb").await.unwrap();
    let mut resp = [0u8; 9];
    client.read_exact(&mut resp).await.unwrap();
    assert_eq!(&resp, b"SOCKS5:fb");

    let events = runtime.events();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].target, primary_addr);
    assert_eq!(events[1].target, fallback_addr);
    assert_eq!(events[1].tagged_records_before_connect, records);

    router.shutdown();
    router.join().await.unwrap();
}

// AC-007
#[tokio::test]
async fn test_atomic_rule_reload_affects_new_connections() {
    let echo_addr = spawn_echo_server().await;
    let runtime = MockRedirectRuntime::with_metadata(sample_metadata(echo_addr, vec![7]));
    let engine = RuleEngine::new(RuleAction::Block);

    let router = LoopbackRouter::bind(
        RouterConfig::default(),
        engine,
        runtime.clone(),
        IdentityDestinationResolver,
    )
    .await
    .unwrap()
    .spawn();

    // Initially blocked.
    let mut c1 = TcpStream::connect(router.local_addr_v4()).await.unwrap();
    let mut b1 = [0u8; 8];
    assert!(matches!(c1.read(&mut b1).await, Ok(0) | Err(_)));
    assert!(runtime.events().is_empty());

    // Reload rules to allow direct traffic for app.exe.
    let mut allow_rule = Rule::new("allow-app", RuleAction::Direct).unwrap();
    allow_rule
        .applications
        .push(ApplicationMatcher::BinaryName("app.exe".to_string()));
    router.update_rules(vec![allow_rule]).unwrap();

    let mut c2 = TcpStream::connect(router.local_addr_v4()).await.unwrap();
    c2.write_all(b"reloaded").await.unwrap();
    let mut b2 = [0u8; 8];
    c2.read_exact(&mut b2).await.unwrap();
    assert_eq!(&b2, b"reloaded");
    assert_eq!(runtime.events().len(), 1);

    router.shutdown();
    router.join().await.unwrap();
}

// AC-009
#[tokio::test]
async fn test_missing_redirect_context_fails_closed() {
    let runtime = MockRedirectRuntime::missing_context();
    let engine = RuleEngine::new(RuleAction::Direct);

    let router = LoopbackRouter::bind(
        RouterConfig::default(),
        engine,
        runtime.clone(),
        IdentityDestinationResolver,
    )
    .await
    .unwrap()
    .spawn();

    let mut client = TcpStream::connect(router.local_addr_v4()).await.unwrap();
    let mut buf = [0u8; 16];
    let read_res = client.read(&mut buf).await;
    assert!(matches!(read_res, Ok(0) | Err(_)));
    assert!(runtime.events().is_empty());

    router.shutdown();
    router.join().await.unwrap();
}

// AC-010
#[tokio::test]
async fn test_handshake_timeout_closes_client() {
    // Stalling proxy accepts TCP and never replies.
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let stalling_proxy = listener.local_addr().unwrap();
    let (done_tx, done_rx) = oneshot::channel::<()>();
    tokio::spawn(async move {
        let Ok((socket, _)) = listener.accept().await else {
            return;
        };
        let _ = done_rx.await;
        drop(socket);
    });

    let mut engine = RuleEngine::with_policy(RoutingPolicy {
        default_action: RuleAction::Proxy(1),
        unknown_destination_policy: UnknownDestinationPolicy::FailClosed,
        proxy_failure_policy: ProxyFailurePolicy::FailClosed,
    });
    engine.register_proxy(
        1,
        ProxyConfig::anonymous_with_protocol(ProxyProtocol::Socks5, stalling_proxy.into()),
    );

    let config = RouterConfig {
        handshake_timeout: Duration::from_millis(120),
        ..RouterConfig::default()
    };
    let dest: SocketAddr = "203.0.113.99:443".parse().unwrap();
    let runtime = MockRedirectRuntime::with_metadata(sample_metadata(dest, vec![1]));

    let router = LoopbackRouter::bind(config, engine, runtime, IdentityDestinationResolver)
        .await
        .unwrap()
        .spawn();

    let mut client = TcpStream::connect(router.local_addr_v4()).await.unwrap();
    let mut buf = [0u8; 16];
    let res = tokio::time::timeout(Duration::from_secs(2), client.read(&mut buf))
        .await
        .expect("Client should be closed after handshake timeout");
    assert!(matches!(res, Ok(0) | Err(_)));

    let _ = done_tx.send(());
    router.shutdown();
    router.join().await.unwrap();
}

// AC-013
#[tokio::test]
async fn test_proxy_failure_fail_closed_never_leaks_direct() {
    let echo_addr = spawn_echo_server().await;
    let (failing_proxy, _) = spawn_mock_socks5_proxy(None, 0x05).await;

    let mut engine = RuleEngine::with_policy(RoutingPolicy::enterprise_fail_closed());
    engine.register_proxy(
        1,
        ProxyConfig::anonymous_with_protocol(ProxyProtocol::Socks5, failing_proxy.into()),
    );
    let mut rule = Rule::new("proxy-all", RuleAction::Proxy(1)).unwrap();
    rule.applications
        .push(ApplicationMatcher::BinaryName("app.exe".to_string()));
    engine.add_rule(rule).unwrap();

    let runtime = MockRedirectRuntime::with_metadata(sample_metadata(echo_addr, vec![0xAA]));
    let router = LoopbackRouter::bind(
        RouterConfig::default(),
        engine,
        runtime.clone(),
        IdentityDestinationResolver,
    )
    .await
    .unwrap()
    .spawn();

    let mut client = TcpStream::connect(router.local_addr_v4()).await.unwrap();
    let mut buf = [0u8; 16];
    assert!(matches!(client.read(&mut buf).await, Ok(0) | Err(_)));

    let events = runtime.events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].target, failing_proxy);
    assert!(
        events.iter().all(|e| e.target != echo_addr),
        "FailClosed must never leak a direct connection"
    );

    router.shutdown();
    router.join().await.unwrap();
}

// AC-014
#[tokio::test]
async fn test_proxy_failure_explicit_bypass_direct() {
    let echo_addr = spawn_echo_server().await;
    let records = vec![0x01, 0x02, 0x03];
    let (failing_proxy, _) = spawn_mock_socks5_proxy(None, 0x05).await;

    let mut engine = RuleEngine::with_policy(RoutingPolicy {
        default_action: RuleAction::Proxy(1),
        unknown_destination_policy: UnknownDestinationPolicy::FailClosed,
        proxy_failure_policy: ProxyFailurePolicy::BypassDirect,
    });
    engine.register_proxy(
        1,
        ProxyConfig::anonymous_with_protocol(ProxyProtocol::Socks5, failing_proxy.into()),
    );

    let runtime = MockRedirectRuntime::with_metadata(sample_metadata(echo_addr, records.clone()));
    let router = LoopbackRouter::bind(
        RouterConfig::default(),
        engine,
        runtime.clone(),
        IdentityDestinationResolver,
    )
    .await
    .unwrap()
    .spawn();

    let mut client = TcpStream::connect(router.local_addr_v4()).await.unwrap();
    client.write_all(b"bypass").await.unwrap();
    let mut resp = [0u8; 6];
    client.read_exact(&mut resp).await.unwrap();
    assert_eq!(&resp, b"bypass");

    let events = runtime.events();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].target, failing_proxy);
    assert_eq!(events[1].target, echo_addr);
    assert_eq!(events[1].tagged_records_before_connect, records);

    router.shutdown();
    router.join().await.unwrap();
}

// AC-015
#[tokio::test]
async fn test_concurrency_limit_and_graceful_shutdown() {
    let echo_addr = spawn_echo_server().await;
    let runtime = MockRedirectRuntime::with_metadata(sample_metadata(echo_addr, vec![0x10]));
    let engine = RuleEngine::new(RuleAction::Direct);

    let config = RouterConfig {
        bind_v4: SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0),
        max_connections: 1,
        idle_timeout: Some(Duration::from_secs(5)),
        ..RouterConfig::default()
    };

    let router = LoopbackRouter::bind(config, engine, runtime, IdentityDestinationResolver)
        .await
        .unwrap()
        .spawn();

    // Hold the single semaphore permit open with client 1.
    let mut c1 = TcpStream::connect(router.local_addr_v4()).await.unwrap();
    c1.write_all(b"one").await.unwrap();
    let mut b1 = [0u8; 3];
    c1.read_exact(&mut b1).await.unwrap();
    assert_eq!(&b1, b"one");

    // Client 2 cannot be processed until client 1 releases its permit.
    let mut c2 = TcpStream::connect(router.local_addr_v4()).await.unwrap();
    c2.write_all(b"two").await.unwrap();
    let mut b2 = [0u8; 3];
    assert!(
        tokio::time::timeout(Duration::from_millis(80), c2.read_exact(&mut b2))
            .await
            .is_err(),
        "Second connection should wait while max_connections=1 permit is held"
    );

    // Releasing client 1 unblocks client 2.
    drop(c1);
    tokio::time::timeout(Duration::from_secs(2), c2.read_exact(&mut b2))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(&b2, b"two");
    drop(c2);

    // Shutdown exits cleanly even without further connections.
    router.shutdown();
    tokio::time::timeout(Duration::from_secs(2), router.join())
        .await
        .expect("Router shutdown timed out")
        .unwrap();
}
