# ADR 009: Works everywhere, better where a platform's services help

**Status:** Accepted (2026-12-09)

## Context

Homefellow needs to work on Android devices without Google Play Services.
A closed app may miss a recent change, such as a reminder that someone
else completed. An optional wake signal helps some devices collect sooner.
A fixed delivery time depends on network and operating system scheduling.

## Decision

1. **Use the shared sync protocol everywhere.** Android devices without
   Google’s services can still edit and sync the household.
2. **Use platform features when available.** The family should be able to
   continue with the app open when background services are unavailable.
3. **Catch up when possible.** A foreground connection can see changes
   as they arrive. Apple background refresh and Android jobs are subject
   to system limits. Android also attempts a sync before a reminder rings.
   A push-enabled iPhone can receive an empty wake signal if configured.
   These paths carry no promise of immediate delivery.
4. **Keep Android independent of push.** The FCM sender is a stub. Adding
   another delivery option would require separate platform and privacy review.

## Consequences

Compare the observable outcome on each platform. Test foreground catch-up
with push unavailable, offline reminders, and reconnect after another
device completes a task. See [sync](../sync.md) and the
[wake relay](../../services/wake/README.md).
