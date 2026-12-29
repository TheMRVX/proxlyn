/**
 * @file watchdog.c
 * @brief Proxlyn Kernel Driver Fail-Safe Watchdog Bypass Implementation
 *
 * Lock-free, non-paged implementation of the ProxlynDrv.sys emergency bypass
 * watchdog. Every function executes strictly at IRQL <= DISPATCH_LEVEL without
 * acquiring locks or touching pageable memory, making it safe inside WFP
 * ALE_CONNECT_REDIRECT classifyFn and flowDeleteFn callbacks.
 *
 * WDK COMPATIBILITY:
 * - No ALLOC_PRAGMA PAGE directives are used; all code resides in non-paged text.
 * - Designed to compile cleanly with /W4 /WX and /analyze (PREfast); WDK build pending.
 * - Uses only documented WDK routines: KeQueryTickCount, KeQueryTimeIncrement,
 *   RtlZeroMemory, InterlockedCompareExchange, InterlockedCompareExchange64,
 *   InterlockedExchange, InterlockedExchange64, InterlockedIncrement,
 *   InterlockedIncrement64.
 *
 * Clean-Room Implementation aligned with Microsoft WDK/WFP documentation and
 * ADR-0002 (fail-open resilience).
 */

#include "watchdog.h"

/* ========================================================================= */
/* Internal Lock-Free Helpers (Non-Paged, IRQL <= DISPATCH_LEVEL)            */
/* ========================================================================= */

/**
 * Returns an unmasked 64-bit monotonic millisecond timestamp derived from the
 * kernel tick count.
 *
 * SAFETY & OVERFLOW INVARIANT:
 * - Splits KeQueryTimeIncrement() (100-ns units per tick) into whole
 *   milliseconds and sub-millisecond remainder to avoid intermediate 64-bit
 *   multiplication overflow across long uptimes.
 * - Preserves all 64 bits so modular unsigned differences remain exact across
 *   both the 63-bit boundary (0x7FFFFFFFFFFFFFFF -> 0x8000000000000000) and
 *   full 64-bit wraparound (0xFFFFFFFFFFFFFFFF -> 0).
 * - Safe at IRQL <= DISPATCH_LEVEL on all supported Windows x64 versions.
 */
static ULONGLONG
ProxlynQueryMonotonicMs(
    VOID
)
{
    LARGE_INTEGER tickCount;
    ULONGLONG ticks;
    ULONGLONG inc100ns;
    ULONGLONG msPerTick;
    ULONGLONG rem100ns;

    KeQueryTickCount(&tickCount);
    ticks    = (ULONGLONG)tickCount.QuadPart;
    inc100ns = (ULONGLONG)KeQueryTimeIncrement();

    msPerTick = inc100ns / 10000ULL;
    rem100ns  = inc100ns % 10000ULL;

    return (ticks * msPerTick) + ((ticks * rem100ns) / 10000ULL);
}

/**
 * Computes non-negative monotonic elapsed milliseconds between two unmasked
 * 64-bit tick samples using modular arithmetic.
 *
 * Handles cross-CPU observation skew (where another core refreshes
 * LastHeartbeatTickMs after the caller sampled nowMs) by returning 0 when the
 * unsigned difference lies in the upper half-range (>= 2^63), while still
 * computing exact deltas across both bit-63 crossings and full 64-bit
 * wraparound.
 */
static ULONGLONG
ProxlynElapsedMs(
    _In_ ULONGLONG nowMs,
    _In_ ULONGLONG thenMs
)
{
    const ULONGLONG delta = nowMs - thenMs;
    return (delta < 0x8000000000000000ULL) ? delta : 0ULL;
}

/**
 * Atomically reads a volatile LONG without modifying it.
 */
static __forceinline LONG
ProxlynAtomicReadLong(
    _Inout_ volatile LONG* target
)
{
    return InterlockedCompareExchange(target, 0L, 0L);
}

/**
 * Atomically reads a volatile LONG64 without modifying it.
 */
static __forceinline LONG64
ProxlynAtomicReadLong64(
    _Inout_ volatile LONG64* target
)
{
    return InterlockedCompareExchange64(target, 0LL, 0LL);
}

/**
 * Latches fail-safe bypass mode, advances StateEpoch, and increments
 * FailSafeTrips strictly once on the 0 -> 1 transition.
 */
static VOID
ProxlynLatchFailSafeBypass(
    _Inout_ PPROXLYN_WATCHDOG_STATE watchdog
)
{
    if (InterlockedCompareExchange(&watchdog->FailSafeBypassActive, 1L, 0L) == 0L) {
        InterlockedIncrement(&watchdog->StateEpoch);
        InterlockedIncrement64(&watchdog->FailSafeTrips);
    }
}

/* ========================================================================= */
/* Public Watchdog Interface                                                 */
/* ========================================================================= */

_IRQL_requires_max_(DISPATCH_LEVEL)
VOID
ProxlynWatchdogInit(
    _Out_opt_ PPROXLYN_WATCHDOG_STATE watchdog,
    _In_      ULONG                   heartbeatTimeoutMs,
    _In_      LONG                    maxPendingRedirects
)
{
    if (watchdog == NULL) {
        return;
    }

    /* Zeroes counters, LastHeartbeatTickMs, StateEpoch, and FailSafeTrips. */
    RtlZeroMemory(watchdog, sizeof(PROXLYN_WATCHDOG_STATE));

    watchdog->HeartbeatTimeoutMs = (heartbeatTimeoutMs > 0U)
        ? heartbeatTimeoutMs
        : PROXLYN_WATCHDOG_DEFAULT_HEARTBEAT_TIMEOUT_MS;

    watchdog->MaxPendingRedirects = (maxPendingRedirects > 0L)
        ? maxPendingRedirects
        : PROXLYN_WATCHDOG_DEFAULT_MAX_PENDING_REDIRECTS;

    /* Start fail-safe until user-mode opens a handle and sends a heartbeat. */
    InterlockedExchange(&watchdog->FailSafeBypassActive, 1L);
}

_IRQL_requires_max_(DISPATCH_LEVEL)
VOID
ProxlynWatchdogOnServiceOpen(
    _Inout_opt_ PPROXLYN_WATCHDOG_STATE watchdog
)
{
    ULONGLONG nowMs;

    if (watchdog == NULL) {
        return;
    }

    /* Record fresh heartbeat BEFORE publishing the incremented handle count. */
    nowMs = ProxlynQueryMonotonicMs();
    InterlockedExchange64(&watchdog->LastHeartbeatTickMs, (LONG64)nowMs);
    InterlockedIncrement(&watchdog->ServiceHandleCount);
}

_IRQL_requires_max_(DISPATCH_LEVEL)
VOID
ProxlynWatchdogOnHeartbeat(
    _Inout_opt_ PPROXLYN_WATCHDOG_STATE watchdog
)
{
    LONG epochBefore;
    ULONGLONG nowMs;
    LONG handleCount;
    LONG pendingCount;

    if (watchdog == NULL) {
        return;
    }

    epochBefore = ProxlynAtomicReadLong(&watchdog->StateEpoch);
    nowMs       = ProxlynQueryMonotonicMs();
    InterlockedExchange64(&watchdog->LastHeartbeatTickMs, (LONG64)nowMs);

    handleCount  = ProxlynAtomicReadLong(&watchdog->ServiceHandleCount);
    pendingCount = ProxlynAtomicReadLong(&watchdog->PendingRedirects);

    if (handleCount > 0L &&
        pendingCount < watchdog->MaxPendingRedirects &&
        ProxlynAtomicReadLong(&watchdog->StateEpoch) == epochBefore &&
        ProxlynAtomicReadLong(&watchdog->FailSafeBypassActive) != 0L) {
        if (InterlockedCompareExchange(&watchdog->FailSafeBypassActive, 0L, 1L) == 1L) {
            /*
             * Re-verify liveness, capacity, and epoch after clearing bypass so a
             * stale heartbeat cannot leave bypass cleared after a concurrent
             * close or overload trip.
             */
            if (ProxlynAtomicReadLong(&watchdog->ServiceHandleCount) <= 0L ||
                ProxlynAtomicReadLong(&watchdog->PendingRedirects) >= watchdog->MaxPendingRedirects ||
                ProxlynAtomicReadLong(&watchdog->StateEpoch) != epochBefore) {
                ProxlynLatchFailSafeBypass(watchdog);
            }
        }
    }
}

_IRQL_requires_max_(DISPATCH_LEVEL)
VOID
ProxlynWatchdogOnServiceClose(
    _Inout_opt_ PPROXLYN_WATCHDOG_STATE watchdog
)
{
    if (watchdog == NULL) {
        return;
    }

    for (;;) {
        const LONG current = ProxlynAtomicReadLong(&watchdog->ServiceHandleCount);
        if (current <= 0L) {
            ProxlynLatchFailSafeBypass(watchdog);
            return;
        }

        if (InterlockedCompareExchange(
                &watchdog->ServiceHandleCount,
                current - 1L,
                current) == current) {
            if (current == 1L) {
                InterlockedIncrement(&watchdog->StateEpoch);
                ProxlynLatchFailSafeBypass(watchdog);
            }
            return;
        }
    }
}

_IRQL_requires_max_(DISPATCH_LEVEL)
BOOLEAN
ProxlynWatchdogShouldBypass(
    _Inout_opt_ PPROXLYN_WATCHDOG_STATE watchdog
)
{
    LONG handleCount;
    LONG pendingCount;
    ULONGLONG lastTickMs;
    ULONGLONG nowMs;
    ULONGLONG elapsedMs;

    if (watchdog == NULL) {
        return TRUE;
    }

    handleCount = ProxlynAtomicReadLong(&watchdog->ServiceHandleCount);
    if (handleCount <= 0L) {
        ProxlynLatchFailSafeBypass(watchdog);
        return TRUE;
    }

    pendingCount = ProxlynAtomicReadLong(&watchdog->PendingRedirects);
    if (pendingCount >= watchdog->MaxPendingRedirects) {
        ProxlynLatchFailSafeBypass(watchdog);
        return TRUE;
    }

    lastTickMs = (ULONGLONG)ProxlynAtomicReadLong64(&watchdog->LastHeartbeatTickMs);
    nowMs      = ProxlynQueryMonotonicMs();
    elapsedMs  = ProxlynElapsedMs(nowMs, lastTickMs);

    if (elapsedMs > (ULONGLONG)watchdog->HeartbeatTimeoutMs) {
        ProxlynLatchFailSafeBypass(watchdog);
        return TRUE;
    }

    if (ProxlynAtomicReadLong(&watchdog->FailSafeBypassActive) != 0L) {
        return TRUE;
    }

    return FALSE;
}

_IRQL_requires_max_(DISPATCH_LEVEL)
BOOLEAN
ProxlynWatchdogTryEnterRedirect(
    _Inout_opt_ PPROXLYN_WATCHDOG_STATE watchdog
)
{
    if (watchdog == NULL) {
        return FALSE;
    }

    if (ProxlynWatchdogShouldBypass(watchdog)) {
        return FALSE;
    }

    for (;;) {
        const LONG current = ProxlynAtomicReadLong(&watchdog->PendingRedirects);

        if (current < 0L || current >= watchdog->MaxPendingRedirects) {
            ProxlynLatchFailSafeBypass(watchdog);
            return FALSE;
        }

        if (ProxlynAtomicReadLong(&watchdog->FailSafeBypassActive) != 0L ||
            ProxlynAtomicReadLong(&watchdog->ServiceHandleCount) <= 0L) {
            return FALSE;
        }

        if (InterlockedCompareExchange(
                &watchdog->PendingRedirects,
                current + 1L,
                current) == current) {
            /* Guard against a concurrent close/timeout/overload latching bypass mid-CAS. */
            if (ProxlynAtomicReadLong(&watchdog->FailSafeBypassActive) != 0L ||
                ProxlynAtomicReadLong(&watchdog->ServiceHandleCount) <= 0L) {
                ProxlynWatchdogOnRedirectComplete(watchdog);
                return FALSE;
            }
            return TRUE;
        }
    }
}

_IRQL_requires_max_(DISPATCH_LEVEL)
VOID
ProxlynWatchdogOnRedirectComplete(
    _Inout_opt_ PPROXLYN_WATCHDOG_STATE watchdog
)
{
    if (watchdog == NULL) {
        return;
    }

    for (;;) {
        const LONG current = ProxlynAtomicReadLong(&watchdog->PendingRedirects);
        if (current <= 0L) {
            return;
        }

        if (InterlockedCompareExchange(
                &watchdog->PendingRedirects,
                current - 1L,
                current) == current) {
            return;
        }
    }
}
