# mcp/ — local MCP server

Rides the user's Potassium and exposes a **narrow verb set** so an agent can drive the capture
loop. Authority is bounded by the server-issued tier token (see ../docs/PERMISSIONS.md).

## Verbs (basic tier)
- `preflight()` — **read-only** check for a Potassium extension point (autoexec / local API /
  plugin hook). Touches no executor, runs nothing; it only reports what exists.
- `capture(scriptRef, placeId)` — run the server-supplied harness over the referenced sample on
  the user's Potassium; returns a capture id. The agent chooses *which script to analyse*, never
  *what code runs on the client*. **Today this is a gated stub**: it returns `blocked` and touches
  no executor, because (a) the capture engine is server-supplied and absent here, and (b) a real
  run additionally requires explicit, out-of-band account-risk consent (`KLL_ACCOUNT_RISK_CONSENT`).
- `status(captureId)` — progress / kick-abort / completion.
- `report(captureId)` — redacted structured result or error for the LL debug endpoint.

Advanced/custom verbs are unlocked only by a token that grants them.

> Core verbs are wired SDK-independently and unit-tested; `preflight` works. The capture *engine*
> is not here (server-supplied, gated). The extension-point check is answered read-only by
> `preflight` on the Windows box.
