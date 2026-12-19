# KLL

**K** (Potassium — the executor it rides) **+ LL** (luaulifter).

A thin capture client and MCP agent that rides a user's **own** Potassium executor to run
gated Roblox loaders in a real environment and stream the captures to luaulifter, where the
**lift happens server-side**. KLL never ships luaulifter's lift models; it is the hands, not
the brain.

> **Status: design phase.** The box-independent core (permissions, telemetry, and a
> **read-only** Potassium extension-point detector) is built and unit-tested; the real capture
> path is server-supplied, human-gated, and intentionally **not** in this repo. The build hinged
> on one unverified assumption — whether Potassium exposes a clean extension point (autoexec
> folder / local API / plugin hook). `kll preflight` (see below) now answers that *on the Windows
> box*, read-only, touching no executor. Whether to ride it via a **sanctioned** integration
> rather than an unsanctioned autoexec drop is still open. See [docs/DESIGN.md](docs/DESIGN.md).

## Why KLL exists

luaulifter's sandbox (`lsb`) recovers behaviour and lifts VMs safely and at scale, but two
classes of gate defeat any sandbox:

- **Client-observable checks** (anti-tamper like `iscclosure` walls, HWID/`GetClientId`
  probes) — handled by pushing sandbox *fidelity* to 1:1.
- **Server-validated auth** (per-identity signed payloads, nonce↔response handshakes) — the
  secret lives on the vendor's server, so no sandbox can fake it.

The server-auth tier needs a *real* authenticated environment. Rather than luaulifter running
its own central executor box (a single machine one bad script can HWID-ban), KLL distributes
it: **each user brings their own paid Potassium and their own LL account**, captures run on
their machine and their account, and only the capture — never the lifter — crosses the wire.

## Three tiers (KLL is tier 3)

1. **Sandbox (`lsb`)** — client-observable gates. *(in luaulifter)*
2. **Real-identity relay** — HTTPS/`wss` auth gates, owner-supplied real values. *(in luaulifter)*
3. **KLL crowd-capture** — in-game-validated gates, on users' own Potassium. *(this repo)*

Each tier degrades gracefully to the next; KLL is only reached for samples the first two can't satisfy.

## Trust boundary

- **Thin client, fat server.** The instrumentation harness is server-supplied and gated; the
  lift logic never ships.
- **No reusable endpoints.** Per-user LL-authenticated; the payload is meaningless without
  server-side processing.
- **Reversing the client/MCP yields a capture trigger and an error schema — not the lifter.**

## Components

| Dir | What it is |
|---|---|
| [`mcp/`](mcp/) | Local MCP server exposing a **narrow verb set** (`preflight` / `capture` / `status` / `report`). `preflight` is a read-only extension-point check; `capture` is a gated stub that touches no executor. Lets an agent drive the whole loop; see PERMISSIONS for the tier model. |
| [`agent/`](agent/) | Orchestration: sandbox pre-screen → relay → real capture → report. |
| [`harness/`](harness/) | **Spec only.** The server-supplied real-client instrumentation is delivered at runtime, gated — it is not stored in this repo. |
| [`docs/`](docs/) | Design, permission model. |

## Security

See [SECURITY.md](SECURITY.md). Never commit keys/HWID/cookies; repo stays private; telemetry
is redacted at source; users bring their own Potassium + LL licence; permission tiers are
**server-issued scopes**; escalation to the dangerous tiers is **human-gated and never
agent-initiated**.

## Licence

TBD. The *client* may become open source later (reversing it reveals nothing of value); the
server stays closed. Private until decided.
