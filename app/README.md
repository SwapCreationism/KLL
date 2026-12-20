# KLL desktop app

The human front-end to luaulifter — a thin capture client that runs on the user's
own Windows box next to their own Potassium, captures a target on the real client,
scrubs it, uploads it, and shows the **server-side** lift. It is NOT a cheat and
ships no lift engine: the deobfuscation runs on the luaulifter server.

## Layout
```
app/
  core/   kll-core  — scrub, permissions, bridge+lifter traits, pipeline (guardrails live here)
  cli/    kll       — command-line / headless front-end over the pipeline
  gui/    kll-gui   — Tauri v2 window; one `capture` command delegating to kll-core
  assets/ RENDER_LIST.md — the Blender static assets to render
```

## Guardrails (enforced in `core`, not the UI)
- **Secrets never leave the box.** `scrub::assert_clean` is a 0-hits gate the
  pipeline runs on the capture before any upload; keys/HWIDs/tokens live only in the
  box env / OS keychain, never a file or log.
- **No self-escalation.** `permissions` mirrors the server tiers (basic<advanced<
  custom<all); the client clamps requested to granted. `custom`/`all` are human-gated.
- **Thin client.** The lift is server-side (`lifter::Lifter`); the capture harness is
  server-supplied (`bridge`), not shipped here.
- **Analysis, not weaponization.** The app recovers source for analysis; it does not
  assemble or run cheats, and it only drives the user's own licensed executor/account.
- **Light.** Event-driven UI, no render loop — idles at ~0 GPU so it won't cost
  Roblox frames.

## Build & run
Core + CLI (works now):
```bash
cd app && cargo test            # 17 tests
cargo run -p kll-cli -- capture "loader.example/loader.luau" --place 123
```
GUI (needs the Tauri toolchain):
```bash
cargo install tauri-cli --version '^2'      # one-time
cd app/gui/src-tauri && cargo tauri dev     # dev window
cargo tauri build                           # bundle
```
GUI status: scaffolded and wired to `kll-core` (one `capture` command); not yet
built/verified here (tauri-cli wasn't installed). Verify with `cargo tauri dev`.

## luaulifter server API (contract the client expects)
```
POST {base}/v1/capture   Authorization: Bearer <LL token>
    { "place_id": u64, "capture": <scrubbed JSON> }  -> { "lift_id": str }
GET  {base}/v1/lift/{id}  Authorization: Bearer <LL token>
    -> { "status": "pending"|"done"|"error", "summary": str, "source": str? }
```
`lifter::MockLifter` implements this offline for dev; swap in an `HttpLifter` against
the real endpoints (token from the keychain) for production.

## Wiring left (next increments)
- `bridge::LocalPotassium` — **done**: discovers the Potassium data dir, drops the
  server-supplied harness in `workspace\`, polls for `exec_capture_*.json` + the
  done marker, and bundles them. Triggering the run stays user-driven (attach +
  run; Potassium's only extension point is the first-attach `autoexec`). Still to
  wire: the **harness source** — fetch the server-supplied harness from luaulifter
  (dev: `KLL_HARNESS` env) so `LocalPotassium::new(install, harness)` gets it.
- `HttpLifter` — the real luaulifter client (keychain token) against the API contract.
- Render the Blender assets (RENDER_LIST.md) into `gui/web/assets/`.
- Build/verify the GUI with the Tauri toolchain (`cargo tauri dev`).
