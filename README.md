<p align="center">
  <img src="docs/readme/mark.webp" width="132" alt="KLL" />
</p>

<h1 align="center">KLL</h1>

<p align="center"><b>K</b> &mdash; Potassium, the executor it rides &nbsp;·&nbsp; <b>LL</b> &mdash; luaulifter</p>

<p align="center">
  A thin capture client that rides your <b>own</b> Potassium executor to run gated Roblox
  loaders in a real environment and stream the captures to luaulifter, where the
  <b>lift happens server-side</b>. KLL ships no lift models &mdash; it is the hands, not the brain.
</p>

<p align="center">
  <a href="https://luaulifter.com/kll"><img src="https://img.shields.io/badge/download-luaulifter.com%2Fkll-b4befe?style=for-the-badge&logo=windows&logoColor=white" alt="Download at luaulifter.com/kll" /></a>
  <img src="https://img.shields.io/badge/platform-Windows-6c7086?style=for-the-badge" alt="Windows" />
  <img src="https://img.shields.io/badge/licence-GPL--2.0-6c7086?style=for-the-badge" alt="GPL-2.0" />
</p>

> KLL is for anti-cheat and security developers analysing scripts they are authorised to
> inspect. It is **not** a cheat and ships **no** lift engine &mdash; the deobfuscation runs on the
> luaulifter server, and the app only drives *your own* licensed executor and account.

## Download

**[luaulifter.com/kll](https://luaulifter.com/kll)** &mdash; the desktop app (Windows, rides your
own Potassium). Bring your own paid Potassium and your own luaulifter account; the app captures
a target on the real client, scrubs it, uploads it, and shows the server-side lift.

## How it works

<table width="100%">
<tr>
<td width="33%" align="center"><img src="docs/readme/how-install.webp" width="128" alt="" /></td>
<td width="33%" align="center"><img src="docs/readme/how-capture.webp" width="128" alt="" /></td>
<td width="33%" align="center"><img src="docs/readme/how-lift.webp" width="128" alt="" /></td>
</tr>
<tr>
<td align="center"><b>1 · Install</b><br />Install KLL next to your own paid Potassium; it checks prerequisites and installs Fishstrap for you.</td>
<td align="center"><b>2 · Capture</b><br />You run the gated loader on the real client. KLL captures every layer + trace and <b>scrubs</b> keys/HWIDs before anything leaves the box.</td>
<td align="center"><b>3 · Lift</b><br />The scrubbed capture uploads to luaulifter; the <b>server-side</b> lift runs and the recovered source comes back.</td>
</tr>
</table>

*Three steps, one of them by hand — the capture trigger is always user-driven.*

## Why KLL

<table width="100%">
<tr>
<td width="25%" align="center"><img src="docs/readme/why-potassium.webp" width="84" alt="" /><br /><b>Your own executor</b></td>
<td width="25%" align="center"><img src="docs/readme/why-server.webp" width="84" alt="" /><br /><b>Lift stays server-side</b></td>
<td width="25%" align="center"><img src="docs/readme/why-keys.webp" width="84" alt="" /><br /><b>Secrets never leave the box</b></td>
<td width="25%" align="center"><img src="docs/readme/why-ui.webp" width="84" alt="" /><br /><b>Light, event-driven UI</b></td>
</tr>
<tr>
<td align="center">Each user brings their own paid Potassium and LL account. No central box one bad script can HWID-ban.</td>
<td align="center">No lift engine ships. Reversing the client or MCP yields a capture trigger and an error schema — never the lifter.</td>
<td align="center"><code>scrub::assert_clean</code> is a 0-hits gate before upload. Keys/HWIDs/tokens live only in the OS keychain, never a file or log.</td>
<td align="center">No render loop — idles at ~0 GPU, so it won't cost Roblox frames while you capture.</td>
</tr>
</table>

## The problem KLL solves

luaulifter's sandbox (`lsb`) recovers behaviour and lifts VMs safely and at scale, but two
classes of gate defeat any sandbox:

- **Client-observable checks** (anti-tamper like `iscclosure` walls, HWID/`GetClientId`
  probes) — handled by pushing sandbox *fidelity* to 1:1.
- **Server-validated auth** (per-identity signed payloads, nonce↔response handshakes) — the
  secret lives on the vendor's server, so no sandbox can fake it.

The server-auth tier needs a *real* authenticated environment. KLL distributes it: captures run
on the user's own machine and account, and only the capture — never the lifter — crosses the wire.

### Three tiers (KLL is tier 3)

1. **Sandbox (`lsb`)** — client-observable gates. *(in luaulifter)*
2. **Real-identity relay** — HTTPS/`wss` auth gates, owner-supplied real values. *(in luaulifter)*
3. **KLL crowd-capture** — in-game-validated gates, on users' own Potassium. *(this repo)*

Each tier degrades gracefully to the next; KLL is only reached for samples the first two can't satisfy.

## Components

| Dir | What it is |
|---|---|
| [`app/`](app/) | The **desktop app** users download — a Tauri capture client over `kll-core` (scrub, permissions, bridge, pipeline). See [`app/README.md`](app/README.md). |
| [`mcp/`](mcp/) | Local MCP server exposing a **narrow verb set** (`preflight` / `capture` / `status` / `report`), so an agent can drive the loop. `preflight` is a read-only extension-point check; `capture` is gated. |
| [`agent/`](agent/) | Orchestration: sandbox pre-screen → relay → real capture → report. |
| [`harness/`](harness/) | **Spec only.** The server-supplied real-client instrumentation is delivered at runtime, gated — it is not stored in this repo. |
| [`docs/`](docs/) | Design, permission model. |

## Security

See [SECURITY.md](SECURITY.md). Never commit keys/HWID/cookies; telemetry is redacted at
source; users bring their own Potassium + LL licence; permission tiers are **server-issued
scopes**; escalation to the dangerous tiers is **human-gated and never agent-initiated**.

## Licence

[GNU General Public License v2.0](LICENSE) (`GPL-2.0-only`) — see [`LICENSE`](LICENSE) for the
full text. The *client* is open source (reversing it reveals nothing of value); luaulifter's
server-side lift stays closed.

Copyright (C) 2026 Pogo-Bash.
