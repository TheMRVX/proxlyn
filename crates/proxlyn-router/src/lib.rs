//! Local loopback TCP routing server and bidirectional async relay for Proxlyn.
//!
//! Bridges `proxlyn-core` (protocol clients and [`RuleEngine`](proxlyn_core::RuleEngine))
//! with `proxlyn-windows` (WFP redirect context recovery and pre-connect loop-prevention tagging).

#![deny(missing_docs)]
#![deny(unsafe_code)]

pub mod dns_correlator;
pub mod relay;
pub mod router;
pub mod runtime;

pub use dns_correlator::{
    is_synthetic_ip, DnsCorrelator, DnsCorrelatorConfig, DnsCorrelatorError, DnsProxyHandle,
    DnsProxyServer, SyntheticLookup, MAX_SYNTHETIC_HOSTS, SYNTHETIC_PREFIX_BASE,
    SYNTHETIC_PREFIX_MASK,
};
pub use relay::{relay_bidirectional, RelayStats, RELAY_BUFFER_SIZE};
pub use router::{LoopbackRouter, RouterConfig, RouterError, RouterHandle};
#[cfg(windows)]
pub use runtime::WfpRedirectRuntime;
pub use runtime::{
    DestinationResolver, IdentityDestinationResolver, RedirectMetadata, RedirectRuntime,
};
