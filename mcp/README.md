# mcp/ — local MCP server

Rides the user's Potassium and exposes a **narrow verb set** so an agent can drive the capture
loop. Authority is bounded by the server-issued tier token (see ../docs/PERMISSIONS.md).

## Verbs (basic tier)
- `capture(scriptRef, placeId)` — run the server-supplied harness over the referenced sample on
  the user's Potassium; returns a capture id. The agent chooses *which script to analyse*, never
  *what code runs on the client*.
- `status(captureId)` — progress / kick-abort / completion.
- `report(captureId)` — redacted structured result or error for the LL debug endpoint.

Advanced/custom verbs are unlocked only by a token that grants them.

> Skeleton only — no implementation yet. Blocked on the Potassium extension-point check.
