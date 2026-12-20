# KLL design

> Converged from the design discussion. Build is gated on the Potassium extension-point check
> (needs LAN access to the Windows box). Tiers 1–2 and the MCP/telemetry skeleton are
> box-independent and buildable now.

## Goal
Give luaulifter a real-environment capture tier **without** running a central executor box,
by riding each user's own Potassium and keeping the lift server-side.

## The two walls (why this is needed)
- **Client-observable checks** — the script inspects its environment (`iscclosure`/`islclosure`
  walls, fake-HWID detection, `GetClientId`, `crypt.hash` correctness, file API). Solved by
  pushing `lsb` fidelity to 1:1. Reverse Potassium's **API contract** (function semantics),
  never its injector, to do this.
- **Server-validated auth** — the vendor's server computes the payload from a real identity
  (barrage `/authentication` keyed to HWID+UserId; Luarmor v4 per-run `wss` nonce↔response;
  PolSec request-boundary consts). No sandbox fidelity crosses this; the secret is server-side.

## Three tiers
1. **Sandbox (`lsb`)** — client-observable gates. *(luaulifter)*
2. **Real-identity relay** — extend live-mode/`wsrelay`: the sandbox runs everything, but a
   known key-system domain's request goes out with the owner's **real** values and the real
   reply is fed back. Covers pure-HTTPS/`wss` auth gates with no client and no ban surface.
   *(luaulifter)*
3. **KLL crowd-capture** — in-game-validated gates (server cross-checks a real JobId / presence
   / auth ticket), run on users' own Potassium. *(this repo)*

## Riding Potassium (the load-bearing assumption)
KLL is a non-invasive add-on that **uses** Potassium's extension point (autoexec / local API /
plugin hook), inheriting its always-current Byfron bypass for free. It must **not** patch
Potassium's binary or touch its updater — that starts a second arms race and Potassium's
integrity checks would clobber or flag it. **Open question:** does Potassium expose such a
point? If not, the approach changes. Prefer a *sanctioned* integration (Potassium devs'
blessing / official plugin API) over an unsanctioned mod.

## The loop (per capture)
1. Agent pre-screens the sample in `lsb` (free, safe).
2. If gated beyond tiers 1–2, agent calls `capture(scriptRef, placeId)` over the local MCP.
3. MCP drops the **server-supplied** harness + target via Potassium's extension point; Roblox
   is launched/joined to the place (auth ticket from the user's own session).
4. Harness hooks `HttpGet`/`request`/`loadstring`/`Net.*`/`writefile`, records a trace + every
   layer, enforces a step/time budget, and **aborts on the first kick/AC signal**.
5. Capture is redacted at source and uploaded (LL-authenticated); server runs the lift and
   returns the result + explanation.
6. Any stage failure → structured, redacted error to the LL debug endpoint (same flywheel as
   the existing failed-lift webhook + corpus `queue.jsonl`): every user failure becomes a new
   real, gated sample filed by cause.

## MCP component
Shape (c): the MCP lets an agent (e.g. Claude) **connect and drive the entire process** and
report errors to the debug endpoint so the LL side can assist. Verb set is deliberately narrow
(`capture` / `status` / `report`); authority is bounded by the server-issued tier token.
Open: whose agent — the user's own, or LL's orchestrator. Mainly affects how hard the auth
boundary must be; the lift stays server-gated either way.

## Open questions / blockers
- **[RESOLVED 2026-12-19]** Potassium extension point: it is the **autoexec folder**
  (`%LOCALAPPDATA%\Potassium\autoexec`, confirmed present + populated on a real install;
  `scripts/autoexec`, `plugins`, `api.port`, `.potassium-api` absent). `kll preflight` /
  `kll.bridge.detect_extension_points` detects it read-only. Caveat found in use: autoexec
  runs only on the *first* attach per session and can't carry the key, so the reliable path
  is still the execute box (drop harness in `workspace\`, `loadstring(readfile(...))()`). The
  full capture→resolve→lift pipeline was proven end-to-end against sportsclub/Drill City
  (2026-12-19): capture the stage, resolve the Luraph constant pool live via `getconstants`,
  recover remote signatures from the game's own script-level decompile, lift with devirt.
  The design still prefers a **sanctioned** integration; actually *using* the point (the
  capture engine) stays server-supplied and out of this repo. `kll/pipeline.py` now encodes
  the agent's orchestration (prescreen → escalate-to-capture-only-if-gated → redacted report),
  with the Potassium bridge injected and tier-clamping enforced.
- Potassium ToS for third-party add-ons; pursue a sanctioned integration.
- Which corpus gates need a real join (tier 3) vs fall to the relay (tier 2) — triage barrage /
  Luarmor v4 / PolSec on the "cross-checks real Roblox presence?" axis.
- Agent ownership (user's vs LL's) and the resulting auth-boundary strength.
