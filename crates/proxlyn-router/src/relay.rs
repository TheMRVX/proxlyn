//! Bidirectional async TCP relay with fixed buffers, half-close, and activity-based idle timeout.

use std::io;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::Instant;

use crate::router::RouterError;

/// Fixed per-direction relay buffer size in bytes (16 KiB; 32 KiB total per connection).
pub const RELAY_BUFFER_SIZE: usize = 16 * 1024;

/// Byte counts transferred during a completed bidirectional relay session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RelayStats {
    /// Total bytes relayed from the client socket to the upstream socket.
    pub client_to_upstream_bytes: u64,
    /// Total bytes relayed from the upstream socket to the client socket.
    pub upstream_to_client_bytes: u64,
}

/// Relays TCP bytes bidirectionally between `client` and `upstream`.
///
/// Preserves TCP half-close semantics (propagating EOF as `shutdown()` while allowing the
/// reverse direction to drain). When `idle_timeout` is `Some(limit)`, the timer resets on
/// every successful read or write in either direction and aborts only after `limit` elapses
/// with no traffic.
pub async fn relay_bidirectional(
    mut client: TcpStream,
    mut upstream: TcpStream,
    idle_timeout: Option<Duration>,
) -> Result<RelayStats, RouterError> {
    let start = Instant::now();
    let last_activity_ms = Arc::new(AtomicU64::new(0));

    let (mut c_read, mut c_write) = client.split();
    let (mut u_read, mut u_write) = upstream.split();

    let relay_fut = async {
        let (client_to_upstream_bytes, upstream_to_client_bytes) = tokio::try_join!(
            copy_one_way(&mut c_read, &mut u_write, &last_activity_ms, start),
            copy_one_way(&mut u_read, &mut c_write, &last_activity_ms, start),
        )?;
        Ok::<RelayStats, RouterError>(RelayStats {
            client_to_upstream_bytes,
            upstream_to_client_bytes,
        })
    };

    match idle_timeout {
        None => relay_fut.await,
        Some(limit) => {
            let monitor_activity = Arc::clone(&last_activity_ms);
            let idle_fut = async move {
                loop {
                    let last_ms = monitor_activity.load(Ordering::Relaxed);
                    let elapsed = start
                        .elapsed()
                        .saturating_sub(Duration::from_millis(last_ms));
                    if elapsed >= limit {
                        break;
                    }
                    let remaining = limit.saturating_sub(elapsed);
                    tokio::time::sleep(remaining).await;
                }
            };

            tokio::select! {
                result = relay_fut => result,
                () = idle_fut => Err(RouterError::Timeout { stage: "relay_idle" }),
            }
        }
    }
}

async fn copy_one_way<R, W>(
    reader: &mut R,
    writer: &mut W,
    last_activity_ms: &AtomicU64,
    start: Instant,
) -> Result<u64, RouterError>
where
    R: tokio::io::AsyncRead + Unpin,
    W: tokio::io::AsyncWrite + Unpin,
{
    let mut buf = vec![0u8; RELAY_BUFFER_SIZE];
    let mut total: u64 = 0;

    loop {
        let n = reader.read(&mut buf).await.map_err(RouterError::RelayIo)?;
        if n == 0 {
            if let Err(err) = writer.shutdown().await {
                if !matches!(
                    err.kind(),
                    io::ErrorKind::NotConnected | io::ErrorKind::BrokenPipe
                ) {
                    return Err(RouterError::RelayIo(err));
                }
            }
            return Ok(total);
        }

        record_activity(last_activity_ms, start);
        writer
            .write_all(&buf[..n])
            .await
            .map_err(RouterError::RelayIo)?;
        record_activity(last_activity_ms, start);
        total += n as u64;
    }
}

#[inline]
fn record_activity(last_activity_ms: &AtomicU64, start: Instant) {
    let ms = start.elapsed().as_millis().min(u64::MAX as u128) as u64;
    last_activity_ms.store(ms, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    async fn connected_tcp_pair() -> (TcpStream, TcpStream) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (client_res, server_res) = tokio::join!(TcpStream::connect(addr), listener.accept());
        (client_res.unwrap(), server_res.unwrap().0)
    }

    #[tokio::test]
    async fn test_relay_idle_timeout_resets_on_activity() {
        // Case 1: completely idle stream times out.
        let (client_app, client_relay) = connected_tcp_pair().await;
        let (upstream_relay, upstream_app) = connected_tcp_pair().await;

        let err = relay_bidirectional(
            client_relay,
            upstream_relay,
            Some(Duration::from_millis(120)),
        )
        .await
        .unwrap_err();
        assert!(
            matches!(
                err,
                RouterError::Timeout {
                    stage: "relay_idle"
                }
            ),
            "Expected relay_idle timeout, got: {err:?}"
        );
        drop(client_app);
        drop(upstream_app);

        // Case 2: active trickle longer than idle_timeout succeeds because activity resets timer.
        let (mut client_app, client_relay) = connected_tcp_pair().await;
        let (upstream_relay, mut upstream_app) = connected_tcp_pair().await;

        let relay_task = tokio::spawn(relay_bidirectional(
            client_relay,
            upstream_relay,
            Some(Duration::from_millis(150)),
        ));

        let sender = tokio::spawn(async move {
            for i in 0..5u8 {
                tokio::time::sleep(Duration::from_millis(50)).await;
                client_app.write_all(&[i]).await.unwrap();
            }
            client_app.shutdown().await.unwrap();
        });

        let mut received = Vec::new();
        upstream_app.read_to_end(&mut received).await.unwrap();
        upstream_app.shutdown().await.unwrap();

        sender.await.unwrap();
        let stats = relay_task.await.unwrap().unwrap();
        assert_eq!(received, vec![0, 1, 2, 3, 4]);
        assert_eq!(stats.client_to_upstream_bytes, 5);
        assert_eq!(stats.upstream_to_client_bytes, 0);
    }

    #[tokio::test]
    async fn test_relay_half_close_preserves_reverse_stream() {
        let (mut client_app, client_relay) = connected_tcp_pair().await;
        let (upstream_relay, mut upstream_app) = connected_tcp_pair().await;

        let relay_task = tokio::spawn(relay_bidirectional(
            client_relay,
            upstream_relay,
            Some(Duration::from_secs(5)),
        ));

        let upstream_task = tokio::spawn(async move {
            let mut req = Vec::new();
            upstream_app.read_to_end(&mut req).await.unwrap();
            assert_eq!(req, b"PING_HALF_CLOSE");
            upstream_app.write_all(b"PONG_AFTER_FIN").await.unwrap();
            upstream_app.shutdown().await.unwrap();
        });

        client_app.write_all(b"PING_HALF_CLOSE").await.unwrap();
        // Send TCP FIN while keeping the read half open to receive the upstream reply.
        client_app.shutdown().await.unwrap();

        let mut resp = Vec::new();
        client_app.read_to_end(&mut resp).await.unwrap();
        assert_eq!(resp, b"PONG_AFTER_FIN");

        upstream_task.await.unwrap();
        let stats = relay_task.await.unwrap().unwrap();
        assert_eq!(stats.client_to_upstream_bytes, 15);
        assert_eq!(stats.upstream_to_client_bytes, 14);
    }
}
