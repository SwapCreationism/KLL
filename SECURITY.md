# Security model

KLL runs on a real user's machine and real Roblox account, driven by an agent that reads
**adversarial input** (the obfuscated loaders it analyses). The model below assumes the client
is hostile territory and keeps everything of value on the server.

## Never in this repo (or any file, commit, log, capture, or telemetry)
- script keys, HWIDs, `.ROBLOSECURITY` cookies, LL tokens, Potassium account creds, webhook URLs.
- Keyed runs use placeholders (`<KEY>` / `<HWID>`) in any written command.

## Trust boundary
- **Thin client, fat server.** The instrumentation harness is delivered by the server at
  runtime, gated per user. The lift models never ship.
- **No reusable endpoints.** Every call is authenticated per-user (LL account); the uploaded
  payload is meaningless without server-side processing. A fully reversed client is "a thing
  that captures and uploads to an endpoint you need an LL account to use."

## Permission tiers are server-issued capability tokens
Tiers (`basic` / `advanced` / `custom` / `all`) are **not** a client-side flag — a reversed
client would just set it to `all`. The LL server issues a scoped token per session and the
harness/MCP honour only the verbs that token grants. The client can *request* a level; the
server decides. See [docs/PERMISSIONS.md](docs/PERMISSIONS.md).

## Escalation is human-gated and never agent-initiated
Because the agent processes attacker-controlled captures, a malicious loader could try to
prompt-inject it into escalating. The iron rule: **an agent processing a capture can never
raise its own tier.** `basic`/`advanced` is the ceiling for anything agent-initiated.
`custom`/`all` require a human action, out of band, *before* a run — never reachable from
inside one. Analysed content is data, never instructions.

## Account-risk consent
A capture runs a loader on the *user's* account; a trip can kick/ban them. The real-client
harness must **bail before the second kick**, runs require explicit "this is your account,
risk is yours" consent, and only sandbox-pre-screened samples are ever escalated to a real run.

## Telemetry
Structured errors to the debug endpoint carry cause-codes, stack *shape*, and sanitised layer
hashes — never raw captures or identity. Redaction happens **at the source**, before anything
leaves the user's machine.
