# agent/ — orchestration

Drives the full pipeline: sandbox pre-screen (`lsb`) → relay (tiers 1–2) → real capture via the
MCP (tier 3, only if still gated) → upload → report. Runs at the agent-initiated ceiling
(`advanced`); never escalates itself.

> Skeleton only — no implementation yet.
