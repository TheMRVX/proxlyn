//! Local loopback TCP routing server and bidirectional async relay for Proxlyn.
//!
//! Bridges `proxlyn-core` (protocol clients and [`RuleEngine`](proxlyn_core::RuleEngine))
//! with `proxlyn-windows` (WFP redirect context recovery and pre-connect loop-prevention tagging).

#![deny(missing_docs)]
#![deny(unsafe_code)]

pub mod relay;
pub mod router;
pub mod runtime;

pub use relay::{relay_bidirectional, RelayStats, RELAY_BUFFER_SIZE};
pub use router::{LoopbackRouter, RouterConfig, RouterError, RouterHandle};
#[cfg(windows)]
pub use runtime::WfpRedirectRuntime;
pub use runtime::{
    DestinationResolver, IdentityDestinationResolver, RedirectMetadata, RedirectRuntime,
};
