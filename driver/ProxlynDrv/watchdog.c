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
 * - Compiled cleanly with /W4 /WX and /analyze (PREfast).
 * - Uses only documented WDK routines: KeQueryTickCount, KeQueryTimeIncrement,
 *   RtlZeroMemory, InterlockedCompareExchange, InterlockedExchange64,
 *   InterlockedIncrement, InterlockedIncrement64.
 *
 * Clean-Room Implementation aligned with Microsoft WDK/WFP documentation and
 * ADR-0002 (fail-open resilience).
 */

#include "watchdog.h"

/* ========================================================================= */
/* Internal Lock-Free Helpers (Non-Paged, IRQL <= DISPATCH_LEVEL)            */
/* ========================================================================= */

/**
 * Returns a monotonic millisecond timestamp derived from the kernel tick count.
 *
 * SAFETY & OVERFLOW INVARIANT:
 * - Splits KeQueryTimeIncrement() (100-ns units per tick) into whole
 *   milliseconds and sub-millisecond remainder to avoid intermediate 64-bit
 *   multiplication overflow across long uptimes.
 * - Masks the sign bit so the returned value is always non-negative.
 * - Safe at IRQL <= DISPATCH_LEVEL on all supported Windows x64 versions.
 */
static LONG64
ProxlynQueryMonotonicMs(
    VOID
)
{
    LARGE_INTEGER tickCount;
    ULONGLONG ticks;
    ULONGLONG inc100ns;
    ULONGLONG msPerTick;
    ULONGLONG rem100ns;
    ULONGLONG ms;

    KeQueryTickCount(&tickCount);
    ticks    = (ULONGLONG)tickCount.QuadPart;
    inc100ns = (ULONGLONG)KeQueryTimeIncrement();

    msPerTick = inc100ns / 10000ULL;
    rem100ns  = inc100ns % 10000ULL;
    ms        = (ticks * msPerTick) + ((ticks * rem100ns) / 10000ULL);

    return (LONG64)(ms & 0x7FFFFFFFFFFFFFFFULL);
}

/**
 * Computes non-negative monotonic elapsed milliseconds between two samples.
 *
 * Handles cross-CPU observation skew (where another core refreshes
 * LastHeartbeatTickMs after the caller sampled nowMs) and 63-bit wraparound
 * safely by returning 0 whenever the signed unsigned-difference is negative.
 */
static ULONGLONG
ProxlynElapsedMs(
    _In_ LONG64 nowMs,
    _In_ LONG64 thenMs
)
{
    const LONG64 delta = (LONG64)((ULONGLONG)nowMs - (ULONGLONG)thenMs);
    return (delta > 0LL) ? (ULONGLONG)delta : 0ULL;
}

/**
 * Atomically reads a volatile LONG without modifying it.
 */
static __forceinline LONG
ProxlynAtomicReadLong(
    _In_ volatile LONG* target
)
{
    return InterlockedCompareExchange(target, 0L, 0L);
}

/**
 * Atomically reads a volatile LONG64 without modifying it.
 */
static __forceinline LONG64
ProxlynAtomicReadLong64(
    _In_ volatile LONG64* target
)
{
    return InterlockedCompareExchange64(target, 0LL, 0LL);
}

/**
 * Latches fail-safe bypass mode and increments FailSafeTrips strictly once
 * on the 0 -> 1 transition.
 */
static VOID
ProxlynLatchFailSafeBypass(
    _Inout_ PPROXLYN_WATCHDOG_STATE watchdog
)
{
    if (InterlockedCompareExchange(&watchdog->FailSafeBypassActive, 1L, 0L) == 0L) {
        InterlockedIncrement64(&watchdog->FailSafeTrips);
    }
}

/* ========================================================================= */
/* Public Watchdog Interface                                                 */
/* ========================================================================= */

VOID
ProxlynWatchdogInit(
    _Out_ PPROXLYN_WATCHDOG_STATE watchdog,
    _In_  ULONG                   heartbeatTimeoutMs,
    _In_  LONG                    maxPendingRedirects
)
{
    if (watchdog == NULL) {
        return;
    }

    RtlZeroMemory(watchdog, sizeof(PROXLYN_WATCHDOG_STATE));

    watchdog->HeartbeatTimeoutMs = (heartbeatTimeoutMs > 0U)
        ? heartbeatTimeoutMs
        : PROXLYN_WATCHDOG_DEFAULT_HEARTBEAT_TIMEOUT_MS;

    watchdog->MaxPendingRedirects = (maxPendingRedirects > 0L)
        ? maxPendingRedirects
        : PROXLYN_WATCHDOG_DEFAULT_MAX_PENDING_REDIRECTS;

    watchdog->ServiceHandleCount   = 0L;
    watchdog->PendingRedirects     = 0L;
    watchdog->LastHeartbeatTickMs  = 0LL;
    watchdog->FailSafeTrips        = 0LL;

    /* Start fail-safe until user-mode opens a handle and sends a heartbeat. */
    InterlockedExchange(&watchdog->FailSafeBypassActive, 1L);
}

VOID
ProxlynWatchdogOnServiceOpen(
    _Inout_ PPROXLYN_WATCHDOG_STATE watchdog
)
{
    LONG64 nowMs;

    if (watchdog == NULL) {
        return;
    }

    /* Record fresh heartbeat BEFORE publishing the incremented handle count. */
    nowMs = ProxlynQueryMonotonicMs();
    InterlockedExchange64(&watchdog->LastHeartbeatTickMs, nowMs);
    InterlockedIncrement(&watchdog->ServiceHandleCount);
}

VOID
ProxlynWatchdogOnHeartbeat(
    _Inout_ PPROXLYN_WATCHDOG_STATE watchdog
)
{
    LONG64 nowMs;
    LONG handleCount;
    LONG pendingCount;

    if (watchdog == NULL) {
        return;
    }

    nowMs = ProxlynQueryMonotonicMs();
    InterlockedExchange64(&watchdog->LastHeartbeatTickMs, nowMs);

    handleCount  = ProxlynAtomicReadLong(&watchdog->ServiceHandleCount);
    pendingCount = ProxlynAtomicReadLong(&watchdog->PendingRedirects);

    if (handleCount > 0L && pendingCount < watchdog->MaxPendingRedirects) {
        InterlockedExchange(&watchdog->FailSafeBypassActive, 0L);
    }
}

VOID
ProxlynWatchdogOnServiceClose(
    _Inout_ PPROXLYN_WATCHDOG_STATE watchdog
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
                ProxlynLatchFailSafeBypass(watchdog);
            }
            return;
        }
    }
}

BOOLEAN
ProxlynWatchdogShouldBypass(
    _Inout_ PPROXLYN_WATCHDOG_STATE watchdog
)
{
    LONG handleCount;
    LONG pendingCount;
    LONG64 lastTickMs;
    LONG64 nowMs;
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

    lastTickMs = ProxlynAtomicReadLong64(&watchdog->LastHeartbeatTickMs);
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

BOOLEAN
ProxlynWatchdogTryEnterRedirect(
    _Inout_ PPROXLYN_WATCHDOG_STATE watchdog
)
{
    LONG pendingAfter;

    if (watchdog == NULL) {
        return FALSE;
    }

    if (ProxlynWatchdogShouldBypass(watchdog)) {
        return FALSE;
    }

    pendingAfter = InterlockedIncrement(&watchdog->PendingRedirects);
    if (pendingAfter <= 0L || pendingAfter > watchdog->MaxPendingRedirects) {
        ProxlynWatchdogOnRedirectComplete(watchdog);
        ProxlynLatchFailSafeBypass(watchdog);
        return FALSE;
    }

    /* Guard against a concurrent close/timeout latching bypass mid-increment. */
    if (ProxlynAtomicReadLong(&watchdog->FailSafeBypassActive) != 0L ||
        ProxlynAtomicReadLong(&watchdog->ServiceHandleCount) <= 0L) {
        ProxlynWatchdogOnRedirectComplete(watchdog);
        return FALSE;
    }

    return TRUE;
}

VOID
ProxlynWatchdogOnRedirectComplete(
    _Inout_ PPROXLYN_WATCHDOG_STATE watchdog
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
