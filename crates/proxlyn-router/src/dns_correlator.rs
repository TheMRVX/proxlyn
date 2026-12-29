//! DNS observation, RFC 2544 synthetic carrier IP allocation (`198.18.0.0/15`),
//! and compact RFC 1035 loopback UDP DNS responder.
//!
//! Correlates local DNS lookups with outbound TCP connections redirected through
//! [`crate::LoopbackRouter`] by assigning deterministic carrier IPs inside `198.18.0.0/15`
//! and emitting [`DestinationIdentity::from_dns_correlated`] observations backed by
//! [`HostnameProvenance::DnsProxySynthetic`](proxlyn_core::HostnameProvenance::DnsProxySynthetic).

use std::collections::HashMap;
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use proxlyn_core::{DestinationIdentity, HostnameObservation, IdentityError};
use proxlyn_windows::ProxlynRedirectContext;
use tokio::net::UdpSocket;
use tokio::sync::watch;
use tokio::task::JoinHandle;

use crate::runtime::DestinationResolver;

/// RFC 2544 benchmarking network base address (`198.18.0.0`).
pub const SYNTHETIC_PREFIX_BASE: u32 = 0xC612_0000;

/// Subnet mask for the RFC 2544 `/15` synthetic IP carrier range (`255.254.0.0`).
pub const SYNTHETIC_PREFIX_MASK: u32 = 0xFFFE_0000;

/// Maximum number of usable host addresses in `198.18.0.0/15` (`198.18.0.1`..=`198.19.255.254`).
pub const MAX_SYNTHETIC_HOSTS: usize = 131_070;

const DNS_HEADER_LEN: usize = 12;
const DNS_MAX_PACKET_LEN: usize = 4096;
const DNS_TYPE_A: u16 = 1;
const DNS_CLASS_IN: u16 = 1;
const DNS_RCODE_NOERROR: u16 = 0;
const DNS_RCODE_NOTIMP: u16 = 4;

/// Returns `true` if `ip` falls within the RFC 2544 synthetic carrier range (`198.18.0.0/15`).
pub fn is_synthetic_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => (u32::from(v4) & SYNTHETIC_PREFIX_MASK) == SYNTHETIC_PREFIX_BASE,
        IpAddr::V6(_) => false,
    }
}

/// Configuration for [`DnsCorrelator`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DnsCorrelatorConfig {
    /// Maximum number of live synthetic domain-to-IP mappings retained (default: `4096`).
    pub max_entries: usize,
    /// Time-to-live assigned to synthetic DNS responses and mappings (default: `300s`).
    pub ttl: Duration,
}

impl Default for DnsCorrelatorConfig {
    fn default() -> Self {
        Self {
            max_entries: 4096,
            ttl: Duration::from_secs(300),
        }
    }
}

/// Errors returned by [`DnsCorrelator`] and [`DnsProxyServer`].
#[derive(Debug, thiserror::Error)]
pub enum DnsCorrelatorError {
    /// Correlator configuration parameter was out of bounds.
    #[error("Invalid DNS correlator configuration: {0}")]
    InvalidConfig(&'static str),

    /// Domain name failed `proxlyn-core` hostname validation.
    #[error("Invalid domain name: {0}")]
    InvalidDomain(#[from] IdentityError),

    /// All usable synthetic addresses in `198.18.0.0/15` are occupied.
    #[error("Synthetic IP pool exhausted (198.18.0.0/15)")]
    PoolExhausted,

    /// Incoming RFC 1035 DNS packet was truncated, oversized, or unsupported.
    #[error("Malformed DNS packet: {0}")]
    MalformedPacket(&'static str),

    /// Underlying UDP socket I/O error.
    #[error("DNS proxy I/O error: {0}")]
    Io(#[from] io::Error),

    /// The internal mutex protecting mapping state was poisoned.
    #[error("DNS correlator lock poisoned")]
    LockPoisoned,
}

/// Result of querying an IP address against [`DnsCorrelator`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyntheticLookup {
    /// Address is outside `198.18.0.0/15`.
    NotSynthetic,
    /// Address matches an active, unexpired domain mapping.
    Active(String),
    /// Address is within `198.18.0.0/15` but has expired or was never allocated.
    ExpiredOrUnknown,
}

#[derive(Debug, Clone)]
struct MappingEntry {
    domain: String,
    expires_at: Instant,
    last_accessed_seq: u64,
}

#[derive(Debug)]
struct CorrelatorState {
    domain_to_ip: HashMap<String, Ipv4Addr>,
    ip_to_entry: HashMap<Ipv4Addr, MappingEntry>,
    next_offset: u32,
    access_seq: u64,
}

impl CorrelatorState {
    fn new() -> Self {
        Self {
            domain_to_ip: HashMap::new(),
            ip_to_entry: HashMap::new(),
            next_offset: 1,
            access_seq: 0,
        }
    }

    fn bump_seq(&mut self) -> u64 {
        self.access_seq = self.access_seq.wrapping_add(1);
        self.access_seq
    }

    fn evict_expired(&mut self, now: Instant) -> usize {
        let expired: Vec<(Ipv4Addr, String)> = self
            .ip_to_entry
            .iter()
            .filter(|(_, entry)| entry.expires_at <= now)
            .map(|(ip, entry)| (*ip, entry.domain.clone()))
            .collect();

        let count = expired.len();
        for (ip, domain) in expired {
            self.ip_to_entry.remove(&ip);
            self.domain_to_ip.remove(&domain);
        }
        count
    }

    fn evict_lru_one(&mut self) {
        let lru = self
            .ip_to_entry
            .iter()
            .min_by_key(|(_, entry)| entry.last_accessed_seq)
            .map(|(ip, entry)| (*ip, entry.domain.clone()));

        if let Some((ip, domain)) = lru {
            self.ip_to_entry.remove(&ip);
            self.domain_to_ip.remove(&domain);
        }
    }

    fn find_free_ip(&mut self) -> Result<Ipv4Addr, DnsCorrelatorError> {
        let max_offset = MAX_SYNTHETIC_HOSTS as u32;
        for _ in 0..max_offset {
            let offset = self.next_offset;
            self.next_offset = if offset >= max_offset { 1 } else { offset + 1 };
            let candidate = Ipv4Addr::from(SYNTHETIC_PREFIX_BASE + offset);
            if !self.ip_to_entry.contains_key(&candidate) {
                return Ok(candidate);
            }
        }
        Err(DnsCorrelatorError::PoolExhausted)
    }
}

/// Thread-safe synthetic carrier IP allocator (`198.18.0.0/15`) and [`DestinationResolver`].
#[derive(Debug, Clone)]
pub struct DnsCorrelator {
    config: DnsCorrelatorConfig,
    state: Arc<Mutex<CorrelatorState>>,
}

impl DnsCorrelator {
    /// Creates a new [`DnsCorrelator`] after validating `config`.
    pub fn new(config: DnsCorrelatorConfig) -> Result<Self, DnsCorrelatorError> {
        if config.max_entries == 0 {
            return Err(DnsCorrelatorError::InvalidConfig(
                "max_entries must be greater than 0",
            ));
        }
        if config.max_entries > MAX_SYNTHETIC_HOSTS {
            return Err(DnsCorrelatorError::InvalidConfig(
                "max_entries exceeds usable 198.18.0.0/15 host capacity",
            ));
        }
        if config.ttl.is_zero() {
            return Err(DnsCorrelatorError::InvalidConfig(
                "ttl must be greater than zero",
            ));
        }

        Ok(Self {
            config,
            state: Arc::new(Mutex::new(CorrelatorState::new())),
        })
    }

    /// Creates a [`DnsCorrelator`] with default configuration (`max_entries = 4096`, `ttl = 300s`).
    pub fn with_defaults() -> Self {
        Self::new(DnsCorrelatorConfig::default()).expect("default DnsCorrelatorConfig is valid")
    }

    /// Returns the active [`DnsCorrelatorConfig`].
    pub fn config(&self) -> DnsCorrelatorConfig {
        self.config
    }

    /// Returns the current number of stored mappings (including not-yet-purged expired entries).
    pub fn len(&self) -> usize {
        self.state.lock().map(|s| s.ip_to_entry.len()).unwrap_or(0)
    }

    /// Returns `true` if no mappings are currently stored.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Allocates or refreshes a synthetic IPv4 address for `domain` using the current time.
    pub fn allocate(&self, domain: &str) -> Result<Ipv4Addr, DnsCorrelatorError> {
        self.allocate_at(domain, Instant::now())
    }

    /// Allocates or refreshes a synthetic IPv4 address for `domain` at timestamp `now`.
    pub fn allocate_at(&self, domain: &str, now: Instant) -> Result<Ipv4Addr, DnsCorrelatorError> {
        let normalized = normalize_and_validate_domain(domain)?;
        let expires_at = now + self.config.ttl;

        let mut state = self
            .state
            .lock()
            .map_err(|_| DnsCorrelatorError::LockPoisoned)?;

        if let Some(&existing_ip) = state.domain_to_ip.get(&normalized) {
            let seq = state.bump_seq();
            if let Some(entry) = state.ip_to_entry.get_mut(&existing_ip) {
                entry.expires_at = expires_at;
                entry.last_accessed_seq = seq;
                return Ok(existing_ip);
            }
            state.domain_to_ip.remove(&normalized);
        }

        state.evict_expired(now);
        if state.ip_to_entry.len() >= self.config.max_entries {
            state.evict_lru_one();
        }

        let ip = state.find_free_ip()?;
        let seq = state.bump_seq();
        state.domain_to_ip.insert(normalized.clone(), ip);
        state.ip_to_entry.insert(
            ip,
            MappingEntry {
                domain: normalized,
                expires_at,
                last_accessed_seq: seq,
            },
        );
        Ok(ip)
    }

    /// Looks up `ip` in the synthetic table using the current time.
    pub fn lookup_ip(&self, ip: IpAddr) -> SyntheticLookup {
        self.lookup_ip_at(ip, Instant::now())
    }

    /// Looks up `ip` in the synthetic table at timestamp `now`.
    pub fn lookup_ip_at(&self, ip: IpAddr, now: Instant) -> SyntheticLookup {
        if !is_synthetic_ip(ip) {
            return SyntheticLookup::NotSynthetic;
        }
        let IpAddr::V4(v4) = ip else {
            return SyntheticLookup::NotSynthetic;
        };

        let Ok(mut state) = self.state.lock() else {
            return SyntheticLookup::ExpiredOrUnknown;
        };

        let Some(entry) = state.ip_to_entry.get(&v4) else {
            return SyntheticLookup::ExpiredOrUnknown;
        };

        if entry.expires_at <= now {
            let domain = entry.domain.clone();
            state.ip_to_entry.remove(&v4);
            state.domain_to_ip.remove(&domain);
            return SyntheticLookup::ExpiredOrUnknown;
        }

        let domain = entry.domain.clone();
        let seq = state.bump_seq();
        if let Some(entry_mut) = state.ip_to_entry.get_mut(&v4) {
            entry_mut.last_accessed_seq = seq;
        }
        SyntheticLookup::Active(domain)
    }

    /// Removes all entries whose TTL has elapsed at `now`, returning the number evicted.
    pub fn evict_expired_at(&self, now: Instant) -> usize {
        self.state
            .lock()
            .map(|mut s| s.evict_expired(now))
            .unwrap_or(0)
    }

    /// Resolves a [`ProxlynRedirectContext`] into a [`DestinationIdentity`] at timestamp `now`.
    pub fn resolve_at(
        &self,
        context: &ProxlynRedirectContext,
        now: Instant,
    ) -> DestinationIdentity {
        let dest = context.destination;
        match self.lookup_ip_at(dest.ip(), now) {
            SyntheticLookup::NotSynthetic => context.destination_identity(),
            SyntheticLookup::Active(domain) => {
                DestinationIdentity::from_dns_correlated(dest.ip(), dest.port(), domain)
                    .unwrap_or_else(|_| context.destination_identity())
            }
            SyntheticLookup::ExpiredOrUnknown => {
                DestinationIdentity::from_intercepted_ip_missing_hostname(dest.ip(), dest.port())
                    .unwrap_or_else(|_| context.destination_identity())
            }
        }
    }

    /// Parses an RFC 1035 DNS query packet and builds the synthetic response using current time.
    pub fn handle_dns_query(&self, packet: &[u8]) -> Result<Vec<u8>, DnsCorrelatorError> {
        self.handle_dns_query_at(packet, Instant::now())
    }

    /// Parses an RFC 1035 DNS query packet and builds the synthetic response at timestamp `now`.
    pub fn handle_dns_query_at(
        &self,
        packet: &[u8],
        now: Instant,
    ) -> Result<Vec<u8>, DnsCorrelatorError> {
        if packet.len() < DNS_HEADER_LEN {
            return Err(DnsCorrelatorError::MalformedPacket(
                "packet shorter than 12-byte RFC 1035 header",
            ));
        }
        if packet.len() > DNS_MAX_PACKET_LEN {
            return Err(DnsCorrelatorError::MalformedPacket(
                "packet exceeds 4096-byte limit",
            ));
        }

        let id = u16::from_be_bytes([packet[0], packet[1]]);
        let flags = u16::from_be_bytes([packet[2], packet[3]]);
        let qdcount = u16::from_be_bytes([packet[4], packet[5]]);

        // Require standard query (QR = 0, OPCODE = 0) with exactly one question.
        if (flags & 0x8000) != 0 {
            return Err(DnsCorrelatorError::MalformedPacket(
                "expected query (QR=0), received response",
            ));
        }
        if (flags & 0x7800) != 0 {
            return Err(DnsCorrelatorError::MalformedPacket(
                "unsupported DNS opcode (expected QUERY=0)",
            ));
        }
        if qdcount != 1 {
            return Err(DnsCorrelatorError::MalformedPacket(
                "expected exactly one question (QDCOUNT=1)",
            ));
        }

        let (qname, offset) = parse_qname(packet, DNS_HEADER_LEN)?;
        if offset + 4 > packet.len() {
            return Err(DnsCorrelatorError::MalformedPacket(
                "truncated QTYPE/QCLASS fields",
            ));
        }

        let qtype = u16::from_be_bytes([packet[offset], packet[offset + 1]]);
        let qclass = u16::from_be_bytes([packet[offset + 2], packet[offset + 3]]);
        let question_end = offset + 4;
        let question_section = &packet[DNS_HEADER_LEN..question_end];
        let rd = flags & 0x0100;

        if qclass != DNS_CLASS_IN {
            return Ok(build_dns_response(
                id,
                rd,
                DNS_RCODE_NOTIMP,
                question_section,
                None,
                0,
            ));
        }

        if qtype == DNS_TYPE_A {
            let synthetic_ip = self.allocate_at(&qname, now)?;
            let ttl_secs = self.config.ttl.as_secs().min(u32::MAX as u64) as u32;
            Ok(build_dns_response(
                id,
                rd,
                DNS_RCODE_NOERROR,
                question_section,
                Some(synthetic_ip),
                ttl_secs,
            ))
        } else {
            // AAAA and other non-A IN queries receive NOERROR with empty answer for clean IPv4 fallback.
            Ok(build_dns_response(
                id,
                rd,
                DNS_RCODE_NOERROR,
                question_section,
                None,
                0,
            ))
        }
    }
}

impl DestinationResolver for DnsCorrelator {
    fn resolve(&self, context: &ProxlynRedirectContext) -> DestinationIdentity {
        self.resolve_at(context, Instant::now())
    }
}

fn normalize_and_validate_domain(domain: &str) -> Result<String, IdentityError> {
    let trimmed = domain.trim();
    let candidate = if trimmed.len() > 1 && trimmed.ends_with('.') && !trimmed.ends_with("..") {
        &trimmed[..trimmed.len() - 1]
    } else {
        trimmed
    };
    let observation = HostnameObservation::new_dns_correlated(candidate)?;
    Ok(observation.name().to_string())
}

fn parse_qname(packet: &[u8], start: usize) -> Result<(String, usize), DnsCorrelatorError> {
    let mut labels = Vec::new();
    let mut pos = start;
    let mut total_len = 0usize;

    loop {
        if pos >= packet.len() {
            return Err(DnsCorrelatorError::MalformedPacket(
                "truncated QNAME in question section",
            ));
        }

        let len_byte = packet[pos];
        if len_byte == 0 {
            pos += 1;
            break;
        }
        // Reject compression pointers (top 2 bits set) and reserved label types in question.
        if (len_byte & 0xC0) != 0 {
            return Err(DnsCorrelatorError::MalformedPacket(
                "compression pointer not permitted in question QNAME",
            ));
        }

        let label_len = len_byte as usize;
        if label_len > 63 {
            return Err(DnsCorrelatorError::MalformedPacket(
                "DNS label exceeds 63-octet limit",
            ));
        }

        pos += 1;
        if pos + label_len > packet.len() {
            return Err(DnsCorrelatorError::MalformedPacket(
                "truncated DNS label bytes",
            ));
        }

        let label_bytes = &packet[pos..pos + label_len];
        let label = std::str::from_utf8(label_bytes)
            .map_err(|_| DnsCorrelatorError::MalformedPacket("non-UTF-8 DNS label"))?;
        if !labels.is_empty() {
            total_len += 1; // dot separator
        }
        total_len += label_len;
        if total_len > 255 {
            return Err(DnsCorrelatorError::MalformedPacket(
                "QNAME exceeds 255-octet limit",
            ));
        }

        labels.push(label);
        pos += label_len;
    }

    if labels.is_empty() {
        return Err(DnsCorrelatorError::MalformedPacket("empty QNAME"));
    }

    Ok((labels.join("."), pos))
}

fn build_dns_response(
    id: u16,
    rd_bit: u16,
    rcode: u16,
    question_section: &[u8],
    answer_ip: Option<Ipv4Addr>,
    ttl_secs: u32,
) -> Vec<u8> {
    let ancount: u16 = if answer_ip.is_some() { 1 } else { 0 };
    // QR=1 (0x8000) | AA=1 (0x0400) | RD (copied) | RA=1 (0x0080) | RCODE
    let flags = 0x8480 | rd_bit | (rcode & 0x000F);

    let extra = if answer_ip.is_some() { 16 } else { 0 };
    let mut resp = Vec::with_capacity(DNS_HEADER_LEN + question_section.len() + extra);

    resp.extend_from_slice(&id.to_be_bytes());
    resp.extend_from_slice(&flags.to_be_bytes());
    resp.extend_from_slice(&1u16.to_be_bytes()); // QDCOUNT
    resp.extend_from_slice(&ancount.to_be_bytes()); // ANCOUNT
    resp.extend_from_slice(&0u16.to_be_bytes()); // NSCOUNT
    resp.extend_from_slice(&0u16.to_be_bytes()); // ARCOUNT
    resp.extend_from_slice(question_section);

    if let Some(ip) = answer_ip {
        resp.extend_from_slice(&[0xC0, 0x0C]); // NAME pointer to question QNAME at offset 12
        resp.extend_from_slice(&DNS_TYPE_A.to_be_bytes());
        resp.extend_from_slice(&DNS_CLASS_IN.to_be_bytes());
        resp.extend_from_slice(&ttl_secs.to_be_bytes());
        resp.extend_from_slice(&4u16.to_be_bytes()); // RDLENGTH
        resp.extend_from_slice(&ip.octets()); // RDATA
    }

    resp
}

/// Running handle returned by [`DnsProxyServer::spawn`].
#[derive(Debug)]
pub struct DnsProxyHandle {
    local_addr: SocketAddr,
    shutdown_tx: watch::Sender<bool>,
    task: JoinHandle<Result<(), DnsCorrelatorError>>,
}

impl DnsProxyHandle {
    /// Returns the bound local UDP address.
    pub fn local_addr(&self) -> SocketAddr {
        self.local_addr
    }

    /// Signals the DNS responder loop to shut down gracefully.
    pub fn shutdown(&self) {
        let _ = self.shutdown_tx.send(true);
    }

    /// Waits for the DNS responder task to exit.
    pub async fn join(self) -> Result<(), DnsCorrelatorError> {
        self.task
            .await
            .map_err(|_| DnsCorrelatorError::InvalidConfig("DNS proxy server task panicked"))?
    }
}

/// Async loopback UDP DNS responder translating `A` queries into synthetic `198.18.0.0/15` IPs.
#[derive(Debug)]
pub struct DnsProxyServer {
    socket: UdpSocket,
    local_addr: SocketAddr,
    correlator: DnsCorrelator,
}

impl DnsProxyServer {
    /// Binds a UDP socket on `bind_addr` backed by `correlator`.
    pub async fn bind(
        bind_addr: SocketAddr,
        correlator: DnsCorrelator,
    ) -> Result<Self, DnsCorrelatorError> {
        let socket = UdpSocket::bind(bind_addr).await?;
        let local_addr = socket.local_addr()?;
        Ok(Self {
            socket,
            local_addr,
            correlator,
        })
    }

    /// Returns the bound local UDP address.
    pub fn local_addr(&self) -> SocketAddr {
        self.local_addr
    }

    /// Spawns the UDP responder loop onto the current Tokio runtime.
    pub fn spawn(self) -> DnsProxyHandle {
        let local_addr = self.local_addr;
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let task = tokio::spawn(self.serve(shutdown_rx));
        DnsProxyHandle {
            local_addr,
            shutdown_tx,
            task,
        }
    }

    /// Runs the UDP responder loop until `shutdown_rx` receives `true` or closes.
    pub async fn serve(
        self,
        mut shutdown_rx: watch::Receiver<bool>,
    ) -> Result<(), DnsCorrelatorError> {
        let mut buf = vec![0u8; DNS_MAX_PACKET_LEN];

        loop {
            if *shutdown_rx.borrow() {
                break;
            }

            let received = tokio::select! {
                changed = shutdown_rx.changed() => {
                    if changed.is_err() || *shutdown_rx.borrow() {
                        break;
                    }
                    continue;
                }
                res = self.socket.recv_from(&mut buf) => res,
            };

            let (len, peer) = match received {
                Ok(pair) => pair,
                Err(err) => {
                    tracing::debug!(error = %err, "DNS proxy UDP recv_from error");
                    continue;
                }
            };

            match self.correlator.handle_dns_query(&buf[..len]) {
                Ok(response) => {
                    if let Err(err) = self.socket.send_to(&response, peer).await {
                        tracing::debug!(%peer, error = %err, "DNS proxy UDP send_to failed");
                    }
                }
                Err(err) => {
                    tracing::debug!(%peer, error = %err, "Ignoring invalid DNS query packet");
                }
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proxlyn_core::{EndpointResolution, HostnameConfidence, HostnameProvenance};

    fn build_query(id: u16, domain: &str, qtype: u16, qclass: u16) -> Vec<u8> {
        let mut pkt = Vec::new();
        pkt.extend_from_slice(&id.to_be_bytes());
        pkt.extend_from_slice(&0x0100u16.to_be_bytes()); // RD=1
        pkt.extend_from_slice(&1u16.to_be_bytes()); // QDCOUNT=1
        pkt.extend_from_slice(&0u16.to_be_bytes());
        pkt.extend_from_slice(&0u16.to_be_bytes());
        pkt.extend_from_slice(&0u16.to_be_bytes());
        for label in domain.split('.') {
            pkt.push(label.len() as u8);
            pkt.extend_from_slice(label.as_bytes());
        }
        pkt.push(0);
        pkt.extend_from_slice(&qtype.to_be_bytes());
        pkt.extend_from_slice(&qclass.to_be_bytes());
        pkt
    }

    // AC-DNS-001
    #[test]
    fn test_synthetic_ip_allocation_range_and_idempotency() {
        let correlator = DnsCorrelator::with_defaults();
        let ip1 = correlator.allocate("Api.Example.COM.").unwrap();
        let ip2 = correlator.allocate("api.example.com").unwrap();
        let ip3 = correlator.allocate("other.example.com").unwrap();

        assert!(is_synthetic_ip(IpAddr::V4(ip1)));
        assert!(is_synthetic_ip(IpAddr::V4(ip3)));
        assert!(!is_synthetic_ip(IpAddr::V4(Ipv4Addr::new(198, 20, 0, 1))));
        assert!(!is_synthetic_ip(IpAddr::V4(Ipv4Addr::new(
            198, 17, 255, 255
        ))));
        assert_eq!(ip1, ip2);
        assert_ne!(ip1, ip3);
        assert_eq!(correlator.len(), 2);
    }

    // AC-DNS-002
    #[test]
    fn test_destination_identity_correlation_and_provenance() {
        let correlator = DnsCorrelator::with_defaults();
        let now = Instant::now();
        let ip = correlator.allocate_at("api.example.com", now).unwrap();
        let ctx =
            ProxlynRedirectContext::new(100, SocketAddr::new(IpAddr::V4(ip), 443), 0, 1, None);

        let dest = correlator.resolve_at(&ctx, now);
        assert_eq!(dest.trusted_hostname(), Some("api.example.com"));
        let obs = dest.hostname_observation().unwrap();
        assert_eq!(obs.provenance(), HostnameProvenance::DnsProxySynthetic);
        assert_eq!(obs.confidence(), HostnameConfidence::Correlated);
        assert_eq!(dest.ip(), Some(IpAddr::V4(ip)));
        assert_eq!(dest.port(), 443);
    }

    // AC-DNS-004
    #[test]
    fn test_rfc1035_aaaa_query_returns_noerror_empty() {
        let correlator = DnsCorrelator::with_defaults();
        let query = build_query(0x1234, "api.example.com", 28, 1);
        let resp = correlator.handle_dns_query(&query).unwrap();

        assert_eq!(&resp[0..2], &0x1234u16.to_be_bytes());
        let flags = u16::from_be_bytes([resp[2], resp[3]]);
        assert_ne!(flags & 0x8000, 0); // QR=1
        assert_eq!(flags & 0x000F, 0); // RCODE=NOERROR
        assert_eq!(u16::from_be_bytes([resp[6], resp[7]]), 0); // ANCOUNT=0
    }

    // AC-DNS-005
    #[test]
    fn test_synthetic_ip_ttl_expiry_deterministic() {
        let correlator = DnsCorrelator::new(DnsCorrelatorConfig {
            max_entries: 16,
            ttl: Duration::from_secs(60),
        })
        .unwrap();

        let t0 = Instant::now();
        let ip = correlator.allocate_at("temp.example.com", t0).unwrap();
        assert_eq!(
            correlator.lookup_ip_at(IpAddr::V4(ip), t0 + Duration::from_secs(59)),
            SyntheticLookup::Active("temp.example.com".to_string())
        );

        let expired_time = t0 + Duration::from_secs(60);
        assert_eq!(
            correlator.lookup_ip_at(IpAddr::V4(ip), expired_time),
            SyntheticLookup::ExpiredOrUnknown
        );
        assert!(correlator.is_empty());

        let ctx = ProxlynRedirectContext::new(10, SocketAddr::new(IpAddr::V4(ip), 443), 0, 1, None);
        let dest = correlator.resolve_at(&ctx, expired_time);
        assert_eq!(dest.resolution(), EndpointResolution::MissingHostname);
        assert_eq!(dest.trusted_hostname(), None);
    }

    // AC-DNS-006
    #[test]
    fn test_synthetic_ip_lru_eviction_respects_recent_lookup() {
        let correlator = DnsCorrelator::new(DnsCorrelatorConfig {
            max_entries: 2,
            ttl: Duration::from_secs(300),
        })
        .unwrap();

        let t0 = Instant::now();
        let ip_a = correlator.allocate_at("a.example.com", t0).unwrap();
        let ip_b = correlator.allocate_at("b.example.com", t0).unwrap();

        // Touch `a` so `b` becomes least-recently-used.
        assert_eq!(
            correlator.lookup_ip_at(IpAddr::V4(ip_a), t0),
            SyntheticLookup::Active("a.example.com".to_string())
        );

        let ip_c = correlator.allocate_at("c.example.com", t0).unwrap();
        assert_eq!(correlator.len(), 2);
        assert_eq!(
            correlator.lookup_ip_at(IpAddr::V4(ip_a), t0),
            SyntheticLookup::Active("a.example.com".to_string())
        );
        assert_eq!(
            correlator.lookup_ip_at(IpAddr::V4(ip_c), t0),
            SyntheticLookup::Active("c.example.com".to_string())
        );
        assert_eq!(
            correlator.lookup_ip_at(IpAddr::V4(ip_b), t0),
            SyntheticLookup::ExpiredOrUnknown
        );
    }

    // AC-DNS-007
    #[test]
    fn test_invalid_domains_and_malformed_dns_packets_rejected() {
        let correlator = DnsCorrelator::with_defaults();

        assert!(matches!(
            correlator.allocate(""),
            Err(DnsCorrelatorError::InvalidDomain(_))
        ));
        assert!(matches!(
            correlator.allocate("bad..example.com"),
            Err(DnsCorrelatorError::InvalidDomain(_))
        ));
        assert!(matches!(
            correlator.handle_dns_query(&[0u8; 4]),
            Err(DnsCorrelatorError::MalformedPacket(_))
        ));

        // Compression pointer inside question QNAME.
        let mut compressed = vec![0x00, 0x01, 0x01, 0x00, 0x00, 0x01, 0, 0, 0, 0, 0, 0];
        compressed.extend_from_slice(&[0xC0, 0x0C, 0x00, 0x01, 0x00, 0x01]);
        assert!(matches!(
            correlator.handle_dns_query(&compressed),
            Err(DnsCorrelatorError::MalformedPacket(_))
        ));

        // Truncated QTYPE/QCLASS.
        let mut truncated = vec![0x00, 0x01, 0x01, 0x00, 0x00, 0x01, 0, 0, 0, 0, 0, 0];
        truncated.extend_from_slice(&[0x03, b'a', b'b', b'c', 0x00, 0x00]);
        assert!(matches!(
            correlator.handle_dns_query(&truncated),
            Err(DnsCorrelatorError::MalformedPacket(_))
        ));
    }

    // AC-DNS-008
    #[test]
    fn test_non_synthetic_ip_passes_through_as_intentional() {
        let correlator = DnsCorrelator::with_defaults();
        let real_addr: SocketAddr = "203.0.113.10:443".parse().unwrap();
        let ctx = ProxlynRedirectContext::new(50, real_addr, 0, 9, None);
        let dest = correlator.resolve_at(&ctx, Instant::now());

        assert_eq!(dest.resolution(), EndpointResolution::IntentionalIp);
        assert_eq!(dest.ip(), Some(real_addr.ip()));
        assert_eq!(dest.port(), 443);
        assert_eq!(dest.trusted_hostname(), None);
    }

    // AC-DNS-011
    #[test]
    fn test_invalid_correlator_config_rejected() {
        assert!(matches!(
            DnsCorrelator::new(DnsCorrelatorConfig {
                max_entries: 0,
                ttl: Duration::from_secs(60),
            }),
            Err(DnsCorrelatorError::InvalidConfig(_))
        ));
        assert!(matches!(
            DnsCorrelator::new(DnsCorrelatorConfig {
                max_entries: MAX_SYNTHETIC_HOSTS + 1,
                ttl: Duration::from_secs(60),
            }),
            Err(DnsCorrelatorError::InvalidConfig(_))
        ));
        assert!(matches!(
            DnsCorrelator::new(DnsCorrelatorConfig {
                max_entries: 16,
                ttl: Duration::ZERO,
            }),
            Err(DnsCorrelatorError::InvalidConfig(_))
        ));
    }
}
