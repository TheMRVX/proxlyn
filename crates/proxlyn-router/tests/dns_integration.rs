//! Deterministic Tier 2 integration tests for DNS synthetic IP correlation (`TASK-M4-03`).

use std::io;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use proxlyn_core::{
    DomainPattern, ProxyConfig, ProxyProtocol, RoutingPolicy, Rule, RuleAction, RuleEngine,
    TargetMatcher, UnknownDestinationPolicy,
};
use proxlyn_router::{
    is_synthetic_ip, DnsCorrelator, DnsProxyServer, LoopbackRouter, RedirectMetadata,
    RedirectRuntime, RouterConfig,
};
use proxlyn_windows::ProxlynRedirectContext;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream, UdpSocket};

#[derive(Clone)]
struct MockRedirectRuntime {
    metadata: Arc<Mutex<RedirectMetadata>>,
    outbound_targets: Arc<Mutex<Vec<SocketAddr>>>,
}

impl MockRedirectRuntime {
    fn new(dest: SocketAddr, records: Vec<u8>) -> Self {
        Self {
            metadata: Arc::new(Mutex::new(RedirectMetadata {
                context: ProxlynRedirectContext::new(
                    777,
                    dest,
                    0,
                    1,
                    Some(PathBuf::from(r"C:\Apps\browser.exe")),
                ),
                redirect_records: records,
            })),
            outbound_targets: Arc::new(Mutex::new(Vec::new())),
        }
    }

    fn set_destination(&self, dest: SocketAddr) {
        self.metadata.lock().unwrap().context.destination = dest;
    }

    fn outbound_targets(&self) -> Vec<SocketAddr> {
        self.outbound_targets.lock().unwrap().clone()
    }
}

impl RedirectRuntime for MockRedirectRuntime {
    fn extract_redirect(&self, _inbound: &TcpStream) -> io::Result<RedirectMetadata> {
        Ok(self.metadata.lock().unwrap().clone())
    }

    async fn connect_outbound(
        &self,
        addr: SocketAddr,
        _redirect_records: &[u8],
    ) -> io::Result<TcpStream> {
        self.outbound_targets.lock().unwrap().push(addr);
        TcpStream::connect(addr).await
    }
}

fn build_dns_a_query(id: u16, domain: &str) -> Vec<u8> {
    let mut pkt = Vec::new();
    pkt.extend_from_slice(&id.to_be_bytes());
    pkt.extend_from_slice(&0x0100u16.to_be_bytes());
    pkt.extend_from_slice(&1u16.to_be_bytes());
    pkt.extend_from_slice(&0u16.to_be_bytes());
    pkt.extend_from_slice(&0u16.to_be_bytes());
    pkt.extend_from_slice(&0u16.to_be_bytes());
    for label in domain.split('.') {
        pkt.push(label.len() as u8);
        pkt.extend_from_slice(label.as_bytes());
    }
    pkt.push(0);
    pkt.extend_from_slice(&1u16.to_be_bytes()); // QTYPE=A
    pkt.extend_from_slice(&1u16.to_be_bytes()); // QCLASS=IN
    pkt
}

fn parse_a_response_ip(resp: &[u8]) -> Ipv4Addr {
    assert_eq!(
        u16::from_be_bytes([resp[6], resp[7]]),
        1,
        "expected 1 answer"
    );
    let rdata_start = resp.len() - 4;
    Ipv4Addr::new(
        resp[rdata_start],
        resp[rdata_start + 1],
        resp[rdata_start + 2],
        resp[rdata_start + 3],
    )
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

async fn spawn_mock_socks5_domain_proxy() -> (SocketAddr, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let seen_clone = Arc::clone(&seen);

    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let seen_inner = Arc::clone(&seen_clone);
            tokio::spawn(async move {
                let mut head = [0u8; 2];
                if socket.read_exact(&mut head).await.is_err() {
                    return;
                }
                let mut methods = vec![0u8; head[1] as usize];
                let _ = socket.read_exact(&mut methods).await;
                let _ = socket.write_all(&[0x05, 0x00]).await;

                let mut req_head = [0u8; 4];
                if socket.read_exact(&mut req_head).await.is_err() {
                    return;
                }
                assert_eq!(
                    req_head[3], 0x03,
                    "expected ATYP=DOMAIN (no local DNS leak)"
                );
                let mut len = [0u8; 1];
                let _ = socket.read_exact(&mut len).await;
                let mut dom = vec![0u8; len[0] as usize];
                let mut port = [0u8; 2];
                let _ = socket.read_exact(&mut dom).await;
                let _ = socket.read_exact(&mut port).await;
                seen_inner.lock().unwrap().push(format!(
                    "{}:{}",
                    String::from_utf8_lossy(&dom),
                    u16::from_be_bytes(port)
                ));

                let _ = socket
                    .write_all(&[0x05, 0x00, 0x00, 0x01, 127, 0, 0, 1, 0, 0])
                    .await;
                let mut buf = [0u8; 1024];
                if let Ok(n) = socket.read(&mut buf).await {
                    let _ = socket.write_all(&buf[..n]).await;
                }
            });
        }
    });

    (addr, seen)
}

async fn spawn_mock_http_domain_proxy() -> (SocketAddr, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let seen_clone = Arc::clone(&seen);

    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let seen_inner = Arc::clone(&seen_clone);
            tokio::spawn(async move {
                let req = read_http_request(&mut socket).await;
                seen_inner.lock().unwrap().push(req);
                let _ = socket
                    .write_all(b"HTTP/1.1 200 Connection Established\r\n\r\n")
                    .await;
                let mut buf = [0u8; 1024];
                if let Ok(n) = socket.read(&mut buf).await {
                    let _ = socket.write_all(&buf[..n]).await;
                }
            });
        }
    });

    (addr, seen)
}

// AC-DNS-003
#[tokio::test]
async fn test_dns_proxy_synthetic_ip_end_to_end_socks5_and_http_connect() {
    let correlator = DnsCorrelator::with_defaults();
    let dns_server = DnsProxyServer::bind("127.0.0.1:0".parse().unwrap(), correlator.clone())
        .await
        .unwrap()
        .spawn();

    // Send real UDP RFC 1035 A query for api.example.com.
    let client_udp = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let query = build_dns_a_query(0xABCD, "api.example.com");
    client_udp
        .send_to(&query, dns_server.local_addr())
        .await
        .unwrap();
    let mut resp_buf = [0u8; 512];
    let (resp_len, _) =
        tokio::time::timeout(Duration::from_secs(2), client_udp.recv_from(&mut resp_buf))
            .await
            .unwrap()
            .unwrap();
    let synthetic_ip = parse_a_response_ip(&resp_buf[..resp_len]);
    assert!(is_synthetic_ip(synthetic_ip.into()));

    let (socks_addr, seen_socks) = spawn_mock_socks5_domain_proxy().await;
    let (http_addr, seen_http) = spawn_mock_http_domain_proxy().await;

    let runtime = MockRedirectRuntime::new(SocketAddr::new(synthetic_ip.into(), 443), vec![0x01]);
    let mut engine = RuleEngine::with_policy(RoutingPolicy::enterprise_fail_closed());
    engine.register_proxy(
        1,
        ProxyConfig::anonymous_with_protocol(ProxyProtocol::Socks5, socks_addr.into()),
    );
    engine.register_proxy(
        2,
        ProxyConfig::anonymous_with_protocol(ProxyProtocol::HttpConnect, http_addr.into()),
    );

    let mut rule = Rule::new("domain-socks5", RuleAction::Proxy(1)).unwrap();
    rule.targets.push(TargetMatcher::Domain(
        DomainPattern::parse("*.example.com").unwrap(),
    ));
    engine.add_rule(rule).unwrap();

    let router = LoopbackRouter::bind(
        RouterConfig::default(),
        engine,
        runtime.clone(),
        correlator.clone(),
    )
    .await
    .unwrap()
    .spawn();

    // 1. SOCKS5 via synthetic IP -> forwards TargetAddr::Domain("api.example.com", 443).
    let mut c1 = TcpStream::connect(router.local_addr_v4()).await.unwrap();
    c1.write_all(b"hello-socks").await.unwrap();
    let mut r1 = [0u8; 11];
    c1.read_exact(&mut r1).await.unwrap();
    assert_eq!(&r1, b"hello-socks");

    // 2. Reload rule to HTTP CONNECT -> forwards CONNECT api.example.com:443.
    let mut http_rule = Rule::new("domain-http", RuleAction::Proxy(2)).unwrap();
    http_rule.targets.push(TargetMatcher::Domain(
        DomainPattern::parse("*.example.com").unwrap(),
    ));
    router.update_rules(vec![http_rule]).unwrap();
    runtime.set_destination(SocketAddr::new(synthetic_ip.into(), 443));

    let mut c2 = TcpStream::connect(router.local_addr_v4()).await.unwrap();
    c2.write_all(b"hello-http").await.unwrap();
    let mut r2 = [0u8; 10];
    c2.read_exact(&mut r2).await.unwrap();
    assert_eq!(&r2, b"hello-http");

    assert_eq!(
        seen_socks.lock().unwrap().as_slice(),
        &["api.example.com:443"]
    );
    {
        let http_reqs = seen_http.lock().unwrap();
        assert_eq!(http_reqs.len(), 1);
        assert!(http_reqs[0].starts_with("CONNECT api.example.com:443 HTTP/1.1\r\n"));
    }

    router.shutdown();
    router.join().await.unwrap();
    dns_server.shutdown();
    dns_server.join().await.unwrap();
}

// AC-DNS-009
#[tokio::test]
async fn test_expired_synthetic_ip_domain_rule_fails_closed() {
    let correlator = DnsCorrelator::with_defaults();
    let unknown_synthetic: SocketAddr = "198.18.0.99:443".parse().unwrap();
    let runtime = MockRedirectRuntime::new(unknown_synthetic, vec![1]);

    let mut engine = RuleEngine::with_policy(RoutingPolicy {
        default_action: RuleAction::Direct,
        unknown_destination_policy: UnknownDestinationPolicy::FailClosed,
        proxy_failure_policy: proxlyn_core::ProxyFailurePolicy::FailClosed,
    });
    engine.register_proxy(
        1,
        ProxyConfig::anonymous_with_protocol(
            ProxyProtocol::Socks5,
            "127.0.0.1:1080".parse().unwrap(),
        ),
    );
    let mut rule = Rule::new("domain-rule", RuleAction::Proxy(1)).unwrap();
    rule.targets.push(TargetMatcher::Domain(
        DomainPattern::parse("secret.example.com").unwrap(),
    ));
    engine.add_rule(rule).unwrap();

    let router = LoopbackRouter::bind(RouterConfig::default(), engine, runtime.clone(), correlator)
        .await
        .unwrap()
        .spawn();

    let mut client = TcpStream::connect(router.local_addr_v4()).await.unwrap();
    let mut buf = [0u8; 16];
    assert!(matches!(client.read(&mut buf).await, Ok(0) | Err(_)));
    assert!(runtime.outbound_targets().is_empty());

    router.shutdown();
    router.join().await.unwrap();
}

// AC-DNS-010
#[tokio::test]
async fn test_expired_synthetic_ip_direct_rule_never_dials_synthetic_range() {
    let correlator = DnsCorrelator::with_defaults();
    let unknown_synthetic: SocketAddr = "198.18.0.99:443".parse().unwrap();
    let runtime = MockRedirectRuntime::new(unknown_synthetic, vec![1]);
    let engine = RuleEngine::new(RuleAction::Direct);

    let router = LoopbackRouter::bind(RouterConfig::default(), engine, runtime.clone(), correlator)
        .await
        .unwrap()
        .spawn();

    let mut client = TcpStream::connect(router.local_addr_v4()).await.unwrap();
    let mut buf = [0u8; 16];
    assert!(matches!(client.read(&mut buf).await, Ok(0) | Err(_)));
    assert!(
        runtime.outbound_targets().is_empty(),
        "Router must never dial 198.18.0.0/15 directly"
    );

    router.shutdown();
    router.join().await.unwrap();
}

// AC-DNS-012
#[tokio::test]
async fn test_dns_proxy_server_graceful_shutdown() {
    let correlator = DnsCorrelator::with_defaults();
    let dns_server = DnsProxyServer::bind("127.0.0.1:0".parse().unwrap(), correlator)
        .await
        .unwrap()
        .spawn();

    dns_server.shutdown();
    tokio::time::timeout(Duration::from_secs(2), dns_server.join())
        .await
        .expect("DnsProxyServer shutdown timed out")
        .unwrap();
}
