/**
 * @file watchdog.h
 * @brief Proxlyn Kernel Driver Fail-Safe Watchdog Bypass Interface
 *
 * Implements a lock-free, IRQL <= DISPATCH_LEVEL fail-safe watchdog that guards
 * WFP ALE connect redirection paths in ProxlynDrv.sys. If the user-mode
 * management service closes its control handle unexpectedly, stops sending
 * periodic heartbeats, or pending redirections reach the configured cap, the
 * watchdog latches into fail-safe bypass mode so classify callbacks return
 * FWP_ACTION_PERMIT without rewriting remoteAddressAndPort.
 *
 * WDK COMPATIBILITY:
 * - Requires <ntddk.h> (Windows Driver Kit 10.0+ kernel headers).
 * - All routines are non-paged and safe at IRQL <= DISPATCH_LEVEL.
 * - Uses only Interlocked* intrinsics and KeQueryTickCount / KeQueryTimeIncrement
 *   (no spinlocks, no mutexes, no pageable pool, no floating point).
 * - Designed to compile cleanly under WDK /W4 /WX and /analyze (PREfast).
 *
 * Clean-Room Implementation aligned with Microsoft WDK/WFP documentation and
 * ADR-0002 (fail-open resilience).
 */

#ifndef PROXLYN_WATCHDOG_H
#define PROXLYN_WATCHDOG_H

#pragma once

/* Kernel-mode base definitions (non-paged interlocked primitives, tick counters). */
#include <ntddk.h>

#ifdef __cplusplus
extern "C" {
#endif

/* ========================================================================= */
/* Default Watchdog Thresholds                                               */
/* ========================================================================= */

/**
 * Default heartbeat timeout in milliseconds (15 seconds).
 * If no heartbeat IOCTL arrives within this interval while the service handle
 * is open, the watchdog latches fail-safe bypass mode.
 */
#define PROXLYN_WATCHDOG_DEFAULT_HEARTBEAT_TIMEOUT_MS    (15000U)

/**
 * Default maximum number of concurrently pending redirected flows.
 * Prevents unbounded resource growth in NonPagedPoolNx during service stalls
 * or connection storms.
 */
#define PROXLYN_WATCHDOG_DEFAULT_MAX_PENDING_REDIRECTS   (2048L)

/* ========================================================================= */
/* Watchdog State Structure                                                  */
/* ========================================================================= */

/**
 * PROXLYN_WATCHDOG_STATE
 *
 * Lock-free runtime state embedded in DEVICE_CONTEXT (non-paged memory).
 * All mutable counters and flags are updated exclusively via Interlocked*
 * operations so concurrent WFP classify callbacks on multiple CPUs never
 * block or deadlock.
 *
 * LIFETIME & POOL INVARIANT:
 * - Must reside in non-paged memory (e.g., KMDF DEVICE_CONTEXT).
 * - Must be initialized via ProxlynWatchdogInit before any WFP callout runs.
 */
typedef struct _PROXLYN_WATCHDOG_STATE {
    /** Number of currently open user-mode control device handles. */
    volatile LONG   ServiceHandleCount;

    /** Number of in-flight redirected flows currently tracked by the driver. */
    volatile LONG   PendingRedirects;

    /** Monotonic timestamp (ms since boot) of the most recent open/heartbeat. */
    volatile LONG64 LastHeartbeatTickMs;

    /** Maximum permitted elapsed time (ms) between heartbeats. */
    ULONG           HeartbeatTimeoutMs;

    /** Maximum permitted concurrent PendingRedirects before bypass trips. */
    LONG            MaxPendingRedirects;

    /** Non-zero when fail-safe bypass mode is latched (all flows pass through). */
    volatile LONG   FailSafeBypassActive;

    /**
     * Monotonic epoch bumped whenever fail-safe bypass latches (0 -> 1) or
     * ServiceHandleCount drops to 0. Prevents stale heartbeats from clearing
     * bypass after a concurrent close or overload trip.
     */
    volatile LONG   StateEpoch;

    /** Cumulative count of 0 -> 1 transitions into fail-safe bypass mode. */
    volatile LONG64 FailSafeTrips;
} PROXLYN_WATCHDOG_STATE, *PPROXLYN_WATCHDOG_STATE;

#ifndef C_ASSERT
#define C_ASSERT(predicate) typedef char __C_ASSERT__[(predicate) ? 1 : -1]
#endif

/* Ensure 64-bit interlocked fields remain naturally 8-byte aligned. */
C_ASSERT((FIELD_OFFSET(PROXLYN_WATCHDOG_STATE, LastHeartbeatTickMs) % 8) == 0);
C_ASSERT((FIELD_OFFSET(PROXLYN_WATCHDOG_STATE, FailSafeTrips) % 8) == 0);

/* ========================================================================= */
/* Watchdog Operations (All safe at IRQL <= DISPATCH_LEVEL)                  */
/* ========================================================================= */

/**
 * Initializes the watchdog state in fail-safe bypass mode.
 *
 * SAFETY & IRQL:
 * - IRQL: <= DISPATCH_LEVEL (typically called during DriverEntry at PASSIVE_LEVEL).
 * - Starts with FailSafeBypassActive = 1 so traffic passes through unmodified
 *   until the user-mode service opens a handle and sends its first heartbeat.
 * - If heartbeatTimeoutMs is 0, PROXLYN_WATCHDOG_DEFAULT_HEARTBEAT_TIMEOUT_MS is used.
 * - If maxPendingRedirects <= 0, PROXLYN_WATCHDOG_DEFAULT_MAX_PENDING_REDIRECTS is used.
 * - Safe against NULL watchdog pointer (no-op).
 */
_IRQL_requires_max_(DISPATCH_LEVEL)
VOID
ProxlynWatchdogInit(
    _Out_opt_ PPROXLYN_WATCHDOG_STATE watchdog,
    _In_      ULONG                   heartbeatTimeoutMs,
    _In_      LONG                    maxPendingRedirects
);

/**
 * Records that a user-mode control device handle has been opened.
 *
 * SAFETY & IRQL:
 * - IRQL: <= DISPATCH_LEVEL.
 * - Refreshes LastHeartbeatTickMs BEFORE incrementing ServiceHandleCount so
 *   concurrent classify threads never observe an open handle with a stale tick.
 * - Safe against NULL watchdog pointer (no-op).
 */
_IRQL_requires_max_(DISPATCH_LEVEL)
VOID
ProxlynWatchdogOnServiceOpen(
    _Inout_opt_ PPROXLYN_WATCHDOG_STATE watchdog
);

/**
 * Records a periodic heartbeat from the user-mode service.
 *
 * SAFETY & IRQL:
 * - IRQL: <= DISPATCH_LEVEL.
 * - Updates LastHeartbeatTickMs to the current monotonic millisecond tick.
 * - Clears FailSafeBypassActive only when ServiceHandleCount > 0,
 *   PendingRedirects < MaxPendingRedirects, and StateEpoch is unchanged
 *   across the transition; re-checks and re-latches on concurrent close or
 *   overload races.
 * - Safe against NULL watchdog pointer (no-op).
 */
_IRQL_requires_max_(DISPATCH_LEVEL)
VOID
ProxlynWatchdogOnHeartbeat(
    _Inout_opt_ PPROXLYN_WATCHDOG_STATE watchdog
);

/**
 * Records that a user-mode control device handle has been closed.
 *
 * SAFETY & IRQL:
 * - IRQL: <= DISPATCH_LEVEL.
 * - Uses an underflow-safe InterlockedCompareExchange loop so
 *   ServiceHandleCount never drops below 0.
 * - When the handle count reaches 0, bumps StateEpoch, latches
 *   FailSafeBypassActive = 1, and increments FailSafeTrips on the 0 -> 1
 *   transition.
 * - Safe against NULL watchdog pointer (no-op).
 */
_IRQL_requires_max_(DISPATCH_LEVEL)
VOID
ProxlynWatchdogOnServiceClose(
    _Inout_opt_ PPROXLYN_WATCHDOG_STATE watchdog
);

/**
 * Evaluates whether the driver must bypass redirection (fail-open).
 *
 * SAFETY & IRQL:
 * - IRQL: <= DISPATCH_LEVEL (hot path inside WFP classifyFn).
 * - Returns TRUE if watchdog == NULL, FailSafeBypassActive != 0,
 *   ServiceHandleCount <= 0, PendingRedirects >= MaxPendingRedirects, or
 *   monotonic elapsed time since LastHeartbeatTickMs exceeds HeartbeatTimeoutMs.
 * - Latches FailSafeBypassActive = 1 and increments FailSafeTrips ONLY on the
 *   0 -> 1 transition via InterlockedCompareExchange.
 */
_IRQL_requires_max_(DISPATCH_LEVEL)
BOOLEAN
ProxlynWatchdogShouldBypass(
    _Inout_opt_ PPROXLYN_WATCHDOG_STATE watchdog
);

/**
 * Attempts to reserve one pending redirection slot for a new outbound flow.
 *
 * SAFETY & IRQL:
 * - IRQL: <= DISPATCH_LEVEL (hot path inside WFP classifyFn).
 * - Checks ProxlynWatchdogShouldBypass first; then uses a lock-free CAS loop
 *   on PendingRedirects to reserve a slot only when
 *   PendingRedirects < MaxPendingRedirects (never overshooting
 *   MaxPendingRedirects or risking LONG_MAX wrap).
 * - If PendingRedirects >= MaxPendingRedirects (or < 0), latches fail-safe
 *   bypass and returns FALSE without modifying PendingRedirects.
 * - If a concurrent close/timeout/overload latches bypass mid-CAS, rolls back
 *   the slot via ProxlynWatchdogOnRedirectComplete and returns FALSE.
 * - Callers that receive TRUE MUST call ProxlynWatchdogOnRedirectComplete
 *   exactly once when the flow terminates or fails before apply.
 */
_IRQL_requires_max_(DISPATCH_LEVEL)
BOOLEAN
ProxlynWatchdogTryEnterRedirect(
    _Inout_opt_ PPROXLYN_WATCHDOG_STATE watchdog
);

/**
 * Releases one previously reserved pending redirection slot.
 *
 * SAFETY & IRQL:
 * - IRQL: <= DISPATCH_LEVEL (e.g., WFP flowDeleteFn or pre-apply error path).
 * - Uses an underflow-safe InterlockedCompareExchange loop so PendingRedirects
 *   never drops below 0 even under duplicate cleanup notifications.
 * - Safe against NULL watchdog pointer (no-op).
 */
_IRQL_requires_max_(DISPATCH_LEVEL)
VOID
ProxlynWatchdogOnRedirectComplete(
    _Inout_opt_ PPROXLYN_WATCHDOG_STATE watchdog
);

#ifdef __cplusplus
}
#endif

#endif /* PROXLYN_WATCHDOG_H */
