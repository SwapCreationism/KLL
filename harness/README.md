# harness/ — real-client instrumentation (SPEC ONLY)

The real-Roblox twin of luaulifter's `sandbox/prelude.luau`: hooks `HttpGet`/`request`/
`loadstring`/`Net.*`/`writefile`, records a trace + every downloaded layer, enforces a
step/time budget, and **aborts on the first kick / anti-cheat signal — before a second kick**.

**This code is server-supplied and gated; it is NOT stored in this repo.** This directory holds
only its spec and interface, so the thin client carries none of luaulifter's value.
