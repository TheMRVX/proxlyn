//! Local loopback routing server accepting redirected TCP flows and dispatching them
//! according to [`RuleEngine`] policies.

use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, RwLock};
use std::time::Duration;

use proxlyn_core::{
    ConnectionContext, HttpConnectClient, ProxyClient, ProxyConfig, ProxyError, ProxyFailureError,
    ProxyProtocol, RoutingPolicy, Rule, RuleAction, RuleEngine, RuleValidationError, Socks5Client,
    TargetAddr,
};
use tokio::net::{lookup_host, TcpListener, TcpStream};
use tokio::sync::{watch, Semaphore};
use tokio::task::JoinHandle;
use tokio::time::timeout;

use crate::dns_correlator::is_synthetic_ip;
use crate::relay::{relay_bidirectional, RelayStats};
use crate::runtime::{DestinationResolver, RedirectRuntime};

/// Configuration for [`LoopbackRouter`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouterConfig {
    /// IPv4 loopback listen address (default: `127.0.0.1:0`).
    pub bind_v4: SocketAddr,
    /// Optional IPv6 loopback listen address (e.g. `Some([::1]:0)`).
    pub bind_v6: Option<SocketAddr>,
    /// Maximum number of concurrent active connections (default: `1024`).
    pub max_connections: usize,
    /// Timeout applied to outbound DNS lookups and TCP `connect()` calls (default: `10s`).
    pub connect_timeout: Duration,
    /// Timeout applied to upstream proxy protocol handshakes (default: `10s`).
    pub handshake_timeout: Duration,
    /// Optional activity-resetting idle timeout for bidirectional relays (default: `Some(300s)`).
    pub idle_timeout: Option<Duration>,
}

impl Default for RouterConfig {
    fn default() -> Self {
        Self {
            bind_v4: SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0),
            bind_v6: None,
            max_connections: 1024,
            connect_timeout: Duration::from_secs(10),
            handshake_timeout: Duration::from_secs(10),
            idle_timeout: Some(Duration::from_secs(300)),
        }
    }
}

/// Errors produced by [`LoopbackRouter`] and [`relay_bidirectional`].
#[derive(Debug, thiserror::Error)]
pub enum RouterError {
    /// Failed to bind a local loopback listener socket.
    #[error("Failed to bind loopback listener on {addr}: {source}")]
    BindFailed {
        /// The address that failed to bind.
        addr: SocketAddr,
        /// Underlying OS/IO error.
        #[source]
        source: io::Error,
    },

    /// Accepted socket lacked valid WFP redirect metadata (fails closed).
    #[error("Redirect metadata missing or invalid: {0}")]
    RedirectMetadataFailed(io::Error),

    /// Connection was rejected by an explicit rule or fail-closed destination policy.
    #[error("Destination blocked by rule '{rule}'")]
    Blocked {
        /// Name of the matching rule or policy identifier.
        rule: String,
    },

    /// A rule resolved to a proxy ID not present in [`RuleEngine`]'s registry.
    #[error("Referenced proxy ID {0} is not registered")]
    UnknownProxy(u32),

    /// Refused to dial a synthetic carrier IP (`198.18.0.0/15`) directly without a real target address.
    #[error("Cannot connect directly to unresolvable synthetic IP {0}")]
    UnresolvableSyntheticIp(SocketAddr),

    /// Failed to resolve a domain-based upstream proxy server address.
    #[error("Failed to resolve upstream proxy address '{addr}': {reason}")]
    ProxyAddressResolution {
        /// Proxy address string that failed resolution.
        addr: String,
        /// Failure description.
        reason: String,
    },

    /// Outbound TCP connect failed.
    #[error("Outbound connection failed: {0}")]
    OutboundConnect(io::Error),

    /// Upstream SOCKS5 or HTTP CONNECT handshake failed.
    #[error("Upstream proxy handshake failed: {0}")]
    ProxyHandshake(#[from] ProxyError),

    /// Proxy failure policy rejected the connection or detected an invalid fallback.
    #[error("Proxy failure policy rejected connection: {0}")]
    ProxyFailurePolicy(#[from] ProxyFailureError),

    /// An operation exceeded its configured timeout.
    #[error("Connection timed out during {stage}")]
    Timeout {
        /// Stage where the timeout elapsed (`connect`, `handshake`, `proxy_dns`, `relay_idle`).
        stage: &'static str,
    },

    /// I/O error encountered during bidirectional relaying.
    #[error("Relay I/O error: {0}")]
    RelayIo(io::Error),

    /// Rule engine configuration or atomic reload failed validation.
    #[error("Rule engine validation failed: {0}")]
    InvalidConfiguration(#[from] RuleValidationError),

    /// Invalid router configuration parameter.
    #[error("Invalid router configuration: {0}")]
    InvalidRouterConfig(&'static str),

    /// The `std::sync::RwLock` guarding [`RuleEngine`] was poisoned.
    #[error("Rule engine lock poisoned")]
    LockPoisoned,
}

/// Running handle returned by [`LoopbackRouter::spawn`].
#[derive(Debug)]
pub struct RouterHandle {
    local_addr_v4: SocketAddr,
    local_addr_v6: Option<SocketAddr>,
    engine: Arc<RwLock<RuleEngine>>,
    shutdown_tx: watch::Sender<bool>,
    task: JoinHandle<Result<(), RouterError>>,
}

impl RouterHandle {
    /// Returns the bound IPv4 loopback address.
    pub fn local_addr_v4(&self) -> SocketAddr {
        self.local_addr_v4
    }

    /// Returns the bound IPv6 loopback address, if enabled.
    pub fn local_addr_v6(&self) -> Option<SocketAddr> {
        self.local_addr_v6
    }

    /// Returns a shared handle to the underlying [`RuleEngine`] lock for external inspection or reloads.
    pub fn rule_engine_handle(&self) -> Arc<RwLock<RuleEngine>> {
        Arc::clone(&self.engine)
    }

    /// Atomically replaces the active ruleset on the running router.
    pub fn update_rules(&self, rules: Vec<Rule>) -> Result<(), RouterError> {
        update_rules_locked(&self.engine, rules)
    }

    /// Atomically replaces the active routing policy on the running router.
    pub fn update_policy(&self, policy: RoutingPolicy) -> Result<(), RouterError> {
        update_policy_locked(&self.engine, policy)
    }

    /// Signals the router accept loop to shut down gracefully.
    pub fn shutdown(&self) {
        let _ = self.shutdown_tx.send(true);
    }

    /// Waits for the router accept loop task to exit.
    pub async fn join(self) -> Result<(), RouterError> {
        self.task
            .await
            .map_err(|_| RouterError::InvalidRouterConfig("router accept task panicked"))?
    }
}

/// Local loopback TCP routing server.
pub struct LoopbackRouter<R, D> {
    config: RouterConfig,
    listener_v4: TcpListener,
    listener_v6: Option<TcpListener>,
    local_addr_v4: SocketAddr,
    local_addr_v6: Option<SocketAddr>,
    engine: Arc<RwLock<RuleEngine>>,
    runtime: Arc<R>,
    resolver: Arc<D>,
    semaphore: Arc<Semaphore>,
}

impl<R, D> LoopbackRouter<R, D>
where
    R: RedirectRuntime,
    D: DestinationResolver,
{
    /// Validates configuration and binds the loopback listener(s).
    pub async fn bind(
        config: RouterConfig,
        engine: RuleEngine,
        runtime: R,
        resolver: D,
    ) -> Result<Self, RouterError> {
        if config.max_connections == 0 {
            return Err(RouterError::InvalidRouterConfig(
                "max_connections must be greater than 0",
            ));
        }

        engine.validate_configuration()?;

        let listener_v4 =
            TcpListener::bind(config.bind_v4)
                .await
                .map_err(|source| RouterError::BindFailed {
                    addr: config.bind_v4,
                    source,
                })?;
        let local_addr_v4 = listener_v4
            .local_addr()
            .map_err(|source| RouterError::BindFailed {
                addr: config.bind_v4,
                source,
            })?;

        let (listener_v6, local_addr_v6) = match config.bind_v6 {
            Some(addr_v6) => {
                let listener =
                    TcpListener::bind(addr_v6)
                        .await
                        .map_err(|source| RouterError::BindFailed {
                            addr: addr_v6,
                            source,
                        })?;
                let bound = listener
                    .local_addr()
                    .map_err(|source| RouterError::BindFailed {
                        addr: addr_v6,
                        source,
                    })?;
                (Some(listener), Some(bound))
            }
            None => (None, None),
        };

        Ok(Self {
            semaphore: Arc::new(Semaphore::new(config.max_connections)),
            config,
            listener_v4,
            listener_v6,
            local_addr_v4,
            local_addr_v6,
            engine: Arc::new(RwLock::new(engine)),
            runtime: Arc::new(runtime),
            resolver: Arc::new(resolver),
        })
    }

    /// Returns the bound IPv4 loopback address.
    pub fn local_addr_v4(&self) -> SocketAddr {
        self.local_addr_v4
    }

    /// Returns the bound IPv6 loopback address, if enabled.
    pub fn local_addr_v6(&self) -> Option<SocketAddr> {
        self.local_addr_v6
    }

    /// Returns a shared handle to the underlying [`RuleEngine`] lock.
    pub fn rule_engine_handle(&self) -> Arc<RwLock<RuleEngine>> {
        Arc::clone(&self.engine)
    }

    /// Atomically replaces the active ruleset.
    pub fn update_rules(&self, rules: Vec<Rule>) -> Result<(), RouterError> {
        update_rules_locked(&self.engine, rules)
    }

    /// Atomically replaces the active routing policy.
    pub fn update_policy(&self, policy: RoutingPolicy) -> Result<(), RouterError> {
        update_policy_locked(&self.engine, policy)
    }

    /// Spawns the accept loop on the current Tokio runtime and returns a [`RouterHandle`].
    pub fn spawn(self) -> RouterHandle {
        let local_addr_v4 = self.local_addr_v4;
        let local_addr_v6 = self.local_addr_v6;
        let engine = Arc::clone(&self.engine);
        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let task = tokio::spawn(self.serve(shutdown_rx));
        RouterHandle {
            local_addr_v4,
            local_addr_v6,
            engine,
            shutdown_tx,
            task,
        }
    }

    /// Runs the accept loop until `shutdown_rx` receives `true` or is closed.
    pub async fn serve(self, mut shutdown_rx: watch::Receiver<bool>) -> Result<(), RouterError> {
        loop {
            if *shutdown_rx.borrow() {
                break;
            }

            let permit = tokio::select! {
                changed = shutdown_rx.changed() => {
                    if changed.is_err() || *shutdown_rx.borrow() {
                        break;
                    }
                    continue;
                }
                permit_res = Arc::clone(&self.semaphore).acquire_owned() => {
                    match permit_res {
                        Ok(permit) => permit,
                        Err(_) => break,
                    }
                }
            };

            let accepted = tokio::select! {
                changed = shutdown_rx.changed() => {
                    if changed.is_err() || *shutdown_rx.borrow() {
                        drop(permit);
                        break;
                    }
                    drop(permit);
                    continue;
                }
                res = self.listener_v4.accept() => res,
                res = accept_optional(self.listener_v6.as_ref()) => res,
            };

            let (inbound, peer_addr) = match accepted {
                Ok(pair) => pair,
                Err(err) => {
                    tracing::warn!(error = %err, "Failed to accept inbound loopback connection");
                    drop(permit);
                    continue;
                }
            };

            let config = self.config.clone();
            let engine = Arc::clone(&self.engine);
            let runtime = Arc::clone(&self.runtime);
            let resolver = Arc::clone(&self.resolver);

            tokio::spawn(async move {
                let _permit = permit;
                if let Err(err) =
                    handle_connection(inbound, config, engine, runtime, resolver).await
                {
                    tracing::debug!(%peer_addr, error = %err, "Redirected connection terminated");
                }
            });
        }

        Ok(())
    }
}

async fn accept_optional(listener: Option<&TcpListener>) -> io::Result<(TcpStream, SocketAddr)> {
    match listener {
        Some(l) => l.accept().await,
        None => std::future::pending().await,
    }
}

fn update_rules_locked(engine: &RwLock<RuleEngine>, rules: Vec<Rule>) -> Result<(), RouterError> {
    let mut guard = engine.write().map_err(|_| RouterError::LockPoisoned)?;
    guard.set_rules(rules)?;
    Ok(())
}

fn update_policy_locked(
    engine: &RwLock<RuleEngine>,
    policy: RoutingPolicy,
) -> Result<(), RouterError> {
    let mut guard = engine.write().map_err(|_| RouterError::LockPoisoned)?;
    guard.set_policy(policy)?;
    Ok(())
}

async fn handle_connection<R, D>(
    inbound: TcpStream,
    config: RouterConfig,
    engine: Arc<RwLock<RuleEngine>>,
    runtime: Arc<R>,
    resolver: Arc<D>,
) -> Result<RelayStats, RouterError>
where
    R: RedirectRuntime,
    D: DestinationResolver,
{
    let metadata = runtime
        .extract_redirect(&inbound)
        .map_err(RouterError::RedirectMetadataFailed)?;

    let app_identity = metadata.context.application_identity();
    let destination = resolver.resolve(&metadata.context);
    let direct_target = metadata.context.destination;

    let (action, matched_rule, primary_proxy_cfg) = {
        let guard = engine.read().map_err(|_| RouterError::LockPoisoned)?;
        let conn_ctx = ConnectionContext::new(Some(&app_identity), &destination);
        let (action, rule_name) = guard.evaluate(&conn_ctx);
        let proxy_cfg = match &action {
            RuleAction::Proxy(id) => guard.get_proxy(*id).cloned(),
            RuleAction::Direct | RuleAction::Block => None,
        };
        (action, rule_name.to_string(), proxy_cfg)
    };

    let outbound = match action {
        RuleAction::Block => {
            return Err(RouterError::Blocked { rule: matched_rule });
        }
        RuleAction::Direct => {
            let resolved_target =
                resolve_direct_target(&destination, direct_target, config.connect_timeout).await?;
            connect_with_timeout(
                &runtime,
                resolved_target,
                &metadata.redirect_records,
                config.connect_timeout,
            )
            .await?
        }
        RuleAction::Proxy(primary_id) => {
            let proxy_cfg = primary_proxy_cfg.ok_or(RouterError::UnknownProxy(primary_id))?;
            let tunnel_target = build_tunnel_target(&destination, direct_target)?;

            match connect_and_handshake_proxy(
                &runtime,
                &proxy_cfg,
                &tunnel_target,
                &metadata.redirect_records,
                config.connect_timeout,
                config.handshake_timeout,
            )
            .await
            {
                Ok(stream) => stream,
                Err(primary_err) => {
                    tracing::warn!(
                        proxy_id = primary_id,
                        error = %primary_err,
                        "Primary upstream proxy failed; evaluating failure policy"
                    );

                    let (decision, fallback_cfg) = {
                        let guard = engine.read().map_err(|_| RouterError::LockPoisoned)?;
                        let decision = guard
                            .decide_proxy_failure(primary_id, |id| guard.get_proxy(id).is_some())?;
                        let fallback_cfg = match &decision {
                            RuleAction::Proxy(fallback_id) => {
                                guard.get_proxy(*fallback_id).cloned()
                            }
                            RuleAction::Direct | RuleAction::Block => None,
                        };
                        (decision, fallback_cfg)
                    };

                    match decision {
                        RuleAction::Block => {
                            return Err(RouterError::ProxyFailurePolicy(
                                ProxyFailureError::FailClosed,
                            ));
                        }
                        RuleAction::Direct => {
                            let resolved_target = resolve_direct_target(
                                &destination,
                                direct_target,
                                config.connect_timeout,
                            )
                            .await?;
                            connect_with_timeout(
                                &runtime,
                                resolved_target,
                                &metadata.redirect_records,
                                config.connect_timeout,
                            )
                            .await?
                        }
                        RuleAction::Proxy(fallback_id) => {
                            let fb_cfg =
                                fallback_cfg.ok_or(RouterError::UnknownProxy(fallback_id))?;
                            connect_and_handshake_proxy(
                                &runtime,
                                &fb_cfg,
                                &tunnel_target,
                                &metadata.redirect_records,
                                config.connect_timeout,
                                config.handshake_timeout,
                            )
                            .await?
                        }
                    }
                }
            }
        }
    };

    relay_bidirectional(inbound, outbound, config.idle_timeout).await
}

fn build_tunnel_target(
    destination: &proxlyn_core::DestinationIdentity,
    fallback_addr: SocketAddr,
) -> Result<TargetAddr, RouterError> {
    if let Some(host) = destination.trusted_hostname() {
        TargetAddr::from_host_and_port(host, destination.port())
            .map_err(RouterError::ProxyHandshake)
    } else {
        let ip = destination.ip().unwrap_or_else(|| fallback_addr.ip());
        Ok(TargetAddr::Ip(SocketAddr::new(ip, destination.port())))
    }
}

async fn resolve_direct_target(
    destination: &proxlyn_core::DestinationIdentity,
    direct_target: SocketAddr,
    connect_timeout: Duration,
) -> Result<SocketAddr, RouterError> {
    if !is_synthetic_ip(direct_target.ip()) {
        return Ok(direct_target);
    }

    let Some(host) = destination.trusted_hostname() else {
        return Err(RouterError::UnresolvableSyntheticIp(direct_target));
    };

    let lookup_str = format!("{host}:{}", direct_target.port());
    let resolved = timeout(connect_timeout, lookup_host(lookup_str.as_str()))
        .await
        .map_err(|_| RouterError::Timeout { stage: "connect" })?
        .map_err(|_| RouterError::UnresolvableSyntheticIp(direct_target))?;

    for addr in resolved {
        if !is_synthetic_ip(addr.ip()) {
            return Ok(addr);
        }
    }

    Err(RouterError::UnresolvableSyntheticIp(direct_target))
}

async fn resolve_proxy_addr(
    addr: &TargetAddr,
    connect_timeout: Duration,
) -> Result<SocketAddr, RouterError> {
    match addr {
        TargetAddr::Ip(sock_addr) => Ok(*sock_addr),
        TargetAddr::Domain(host, port) => {
            let lookup_str = format!("{host}:{port}");
            let mut resolved = timeout(connect_timeout, lookup_host(lookup_str.as_str()))
                .await
                .map_err(|_| RouterError::Timeout { stage: "proxy_dns" })?
                .map_err(|e| RouterError::ProxyAddressResolution {
                    addr: lookup_str.clone(),
                    reason: e.to_string(),
                })?;

            let first = resolved.next();
            drop(resolved);
            first.ok_or_else(|| RouterError::ProxyAddressResolution {
                addr: lookup_str,
                reason: "DNS lookup returned no addresses".to_string(),
            })
        }
    }
}

async fn connect_with_timeout<R: RedirectRuntime>(
    runtime: &Arc<R>,
    addr: SocketAddr,
    redirect_records: &[u8],
    connect_timeout: Duration,
) -> Result<TcpStream, RouterError> {
    timeout(
        connect_timeout,
        runtime.connect_outbound(addr, redirect_records),
    )
    .await
    .map_err(|_| RouterError::Timeout { stage: "connect" })?
    .map_err(RouterError::OutboundConnect)
}

async fn connect_and_handshake_proxy<R: RedirectRuntime>(
    runtime: &Arc<R>,
    proxy_cfg: &ProxyConfig,
    target: &TargetAddr,
    redirect_records: &[u8],
    connect_timeout: Duration,
    handshake_timeout: Duration,
) -> Result<TcpStream, RouterError> {
    let proxy_sockaddr = resolve_proxy_addr(&proxy_cfg.server_addr, connect_timeout).await?;
    let mut stream =
        connect_with_timeout(runtime, proxy_sockaddr, redirect_records, connect_timeout).await?;

    let handshake_res = match proxy_cfg.protocol {
        ProxyProtocol::Socks5 => {
            let client = Socks5Client::new(proxy_cfg.clone());
            timeout(handshake_timeout, client.handshake(&mut stream, target)).await
        }
        ProxyProtocol::HttpConnect => {
            let client = HttpConnectClient::new(proxy_cfg.clone());
            timeout(handshake_timeout, client.handshake(&mut stream, target)).await
        }
    };

    handshake_res
        .map_err(|_| RouterError::Timeout { stage: "handshake" })?
        .map_err(RouterError::ProxyHandshake)?;

    Ok(stream)
}
