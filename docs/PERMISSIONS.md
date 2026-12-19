# Permission tiers

Tiers are **server-issued capability tokens**, enforced where the code runs — not a client
setting. The client may *request* a level; the LL server grants a scoped token per session; the
harness/MCP honour only what the token allows. The advanced→custom line is the real security
boundary: below it, no arbitrary code runs.

| Tier | Who | Grants | Arbitrary Luau? |
|---|---|---|---|
| **basic** | every user (default) | `capture` / `status` / `report`, fixed server-supplied harness | no |
| **advanced** | verified accounts | more *knobs on the same fixed harness* — identity fields, place, budgets/timeouts, which remotes to hook, follow-depth, instrumentation **presets from a server menu**. Expands *configuration*, not *execution*. | no |
| **custom** | vetted | user/agent supplies an instrumentation snippet that runs on the client | **yes** — gated |
| **all** | owner / red-team only | raw Potassium, no restrictions | **yes** — the loaded gun |

## The boundary
`basic`/`advanced` expand **configuration surface**; `custom`/`all` expand **code-execution
surface**. Everything safe-by-construction lives at or below `advanced`.

## custom — gated, not open
- lsb-lint the snippet first; reject account-affecting calls (`Kick`, unknown-host POST,
  purchase prompts, …).
- Run it in a capability-restricted environment even on the real client: it may hook/read for
  capture but may not reach account APIs.

## all — a warning dialog is not a control
Users click through warnings and a prompt-injected agent doesn't read them. Instead:
- off by default; **human-only, out-of-band opt-in** (not a checkbox in the run flow);
- per-session, never persistent;
- every call audit-logged (redacted) to the debug endpoint.

## Escalation rule (iron)
**An agent processing a capture can never raise its own tier.** The agent swims in
attacker-controlled input; escalation is a human action taken *before* a run, never reachable
from inside one. Agent-initiated ceiling: `advanced`.
