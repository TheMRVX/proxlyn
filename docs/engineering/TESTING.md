# Testing Policy

## 1. Objectives

The Proxlyn test suite ensures deterministic, reproducible verification of networking protocols, rule evaluation, error conditions, and connection states without reliance on flaky external services.

## 2. Testing Tiers

### Tier 1: Unit Tests
- Co-located with implementation modules (`#[cfg(test)]`).
- Verify binary packet serialization/deserialization, address parsing, rule matching logic, and state transitions.
- Zero external I/O or network dependencies. Must execute in milliseconds.

### Tier 2: Protocol Integration Tests
- Located in `tests/` within individual crates.
- Test end-to-end proxy handshakes using in-process local mock servers (e.g. mock SOCKS5 listener or mock echo server on loopback `127.0.0.1`).
- Verify timeouts, handshake rejections, authentication failures, and socket closure semantics.

### Tier 3: System & Platform Tests (Future Milestones)
- Validate Windows socket interception and WFP redirection in isolated test environments.
- Verify avoidance of routing loops, proper handling of process termination, and absence of DNS leakage.

## 3. Coverage and Quality Criteria

- Every public API and protocol state machine must have unit tests covering both the happy path and all error conditions.
- Tests must be deterministic: avoid `sleep()` delays where channel synchronisation or condition waiting is appropriate.
- Flaky tests are treated as bugs and must be investigated immediately.
