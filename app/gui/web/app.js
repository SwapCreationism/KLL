// Workbench — UI logic. Event-driven, no polling loop.
// Inside Tauri, `invoke` goes to the Rust commands listed below. Opened in a plain
// browser (no Tauri), it falls back to an in-file mock so every screen still runs.
//
// Backend contract (unchanged from the skeleton):
//   check_prereqs()                   -> { fishstrap, fishstrap_running, roblox_running, potassium: { found, weak, running }, actions }
//   install_fishstrap()               -> String  (install path)
//   launch_roblox({ place })          -> String
//   launch_potassium()                -> String
//   capture({ target, place, key, hwid, retry }) -> Outcome
//   run_example()                     -> Outcome
//   Outcome = { status: "lifted"|"lifted_in_sandbox"|"inconclusive"|"blocked"|"error", tier?, result?: { summary, source }, message? }
//           | { status: "blocked" | "error", message }
// Optional live progress: emit STEP_EVENT with { step, state } while a job runs,
//   step  = "check" | "collect" | "clean" | "upload" | "process"
//   state = "active" | "done" | "warn"
// e.g. app.emit("job-step", StepUpdate { step: "upload".into(), state: "active".into() })
// If no such events arrive, the steps advance on a timer as before.
//
// Release-feature commands (additive; stubbed in mockInvoke below). Tauri maps
// camelCase JS arg keys to snake_case Rust params (suggestedName -> suggested_name).
//   get_settings()                    -> Settings
//   save_settings({ settings })       -> Settings   settings = { endpoint, keep_on_top,
//                                         reduce_motion, token? }  token omitted = keep
//                                         the saved one, "" = remove it, string = replace
//   test_connection({ endpoint, token }) -> { ok, message, latency_ms? }
//                                         (args are the unsaved form values; endpoint ""
//                                         = the default, token null = the saved token)
//   Settings = { endpoint, endpoint_default, keep_on_top, reduce_motion,
//                token_set: bool, token_masked: "••••••••3f9a" }   (never the raw token)
//   get_onboarded()                   -> bool
//   set_onboarded({ value: true })    -> null
//   list_history()                    -> [Row], newest first, at most 50
//   get_history_item({ id })          -> Row & { outcome: Outcome }
//   clear_history()                   -> null
//   Row = { id, status: "lifted"|"lifted_in_sandbox"|"inconclusive"|"blocked"|"error", input, at: epoch ms, size: bytes, tier }
//   save_output({ text, suggestedName }) -> saved path (String) | null when cancelled
//                                         (host shows its native save dialog)
//   win_minimize() / win_close()      -> null
//   win_toggle_maximize()             -> bool (maximized after the toggle)
//   app_version()                     -> "1.4.0"
//   check_update()                    -> { available: bool, current, version?, notes?: [String] }
// The backend appends a history Row after each capture / run_example (never the key/HWID).

// ---- backend bridge --------------------------------------------------------
const TAURI = window.__TAURI__;            // needs app.withGlobalTauri = true
const nativeInvoke =
  TAURI?.core?.invoke ??                   // Tauri v2
  TAURI?.tauri?.invoke ?? TAURI?.invoke ??  // Tauri v1
  window.__TAURI_INTERNALS__?.invoke;      // v2 without withGlobalTauri
const nativeListen = TAURI?.event?.listen; // events need withGlobalTauri
const IS_NATIVE = typeof nativeInvoke === "function";
const STEP_EVENT = "job-step";

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
async function invoke(cmd, args) {
  return IS_NATIVE ? nativeInvoke(cmd, args) : mockInvoke(cmd, args);
}

// ---- browser-only mock -----------------------------------------------------
// Mock state persists in localStorage so a reload keeps settings, the onboarded
// flag and history. The mock never stores a raw token: only its length and, for
// long tokens, the last four characters (enough to render the masked hint).
// Mock knobs (set in devtools): localStorage["wb-mock-update"] = "1" offers an
// update; localStorage["wb-mock-save"] = "cancel" | "error" fakes the save dialog.
const MOCK_KEY = "wb-mock-state";
const MOCK_VERSION = "1.4.0";
const MOCK_ENDPOINT = "https://luaulifter.com";
const HISTORY_CAP = 50;
let mockMaximized = false;
function mockLoad() {
  const base = {
    settings: { endpoint: "", token: null, keep_on_top: false, reduce_motion: false },
    onboarded: false,
    history: [],
  };
  try {
    const st = JSON.parse(localStorage.getItem(MOCK_KEY) || "null");
    if (st && typeof st === "object")
      return { ...base, ...st, settings: { ...base.settings, ...st.settings } };
  } catch {}
  return base;
}
function mockStore(st) {
  try { localStorage.setItem(MOCK_KEY, JSON.stringify(st)); } catch {}
}
function mockKnob(name) {
  try { return localStorage.getItem("wb-mock-" + name); } catch { return null; }
}
function mockPublicSettings(s) {
  return {
    endpoint: s.endpoint || "",
    endpoint_default: MOCK_ENDPOINT,
    keep_on_top: !!s.keep_on_top,
    reduce_motion: !!s.reduce_motion,
    token_set: !!s.token,
    token_masked: s.token ? "••••••••" + (s.token.last4 || "") : "",
  };
}
function mockTokenRecord(raw) {
  // length + last four (only when long enough that four chars reveal little)
  return { len: raw.length, last4: raw.length >= 12 ? raw.slice(-4) : "" };
}
function mockRecordRun(cmd, args, outcome) {
  const st = mockLoad();
  const clip = (v) => (v.length > 80 ? v.slice(0, 79) + "…" : v);
  const input =
    cmd === "run_example" ? "Bundled example" :
    args?.target ? "Loader · " + clip(String(args.target)) : "Loader · empty";
  const body = outcome.result?.source ?? "";
  st.history.unshift({
    id: "h" + Date.now().toString(36) + Math.random().toString(36).slice(2, 6),
    status: outcome.status,
    input,
    at: Date.now(),
    size: new TextEncoder().encode(body).length,
    tier: outcome.tier ?? "",
    outcome,
  });
  st.history.length = Math.min(st.history.length, HISTORY_CAP);
  mockStore(st);
}
const mockRow = ({ outcome, ...row }) => row;

async function mockInvoke(cmd, args) {
  switch (cmd) {
    case "check_prereqs":
      await sleep(500);
      return { fishstrap: true, potassium: { found: true, running: true }, roblox_running: true };
    case "install_fishstrap":
      await sleep(800);
      return "C:\\Users\\You\\AppData\\Local\\Fishstrap\\Fishstrap.exe";
    case "launch_roblox":
      await sleep(120);
      return "Roblox is launching";
    case "launch_potassium":
      await sleep(120);
      return "Potassium launched — let it attach to Roblox";
    case "capture": {
      await sleep(200);
      const outcome = {
        status: "lifted",
        tier: "Basic",
        result: { summary: "engine=luraph verified=true (mock)", source: SAMPLE_OUTPUT },
      };
      mockRecordRun(cmd, args, outcome);
      return outcome;
    }
    case "run_example": {
      await sleep(200);
      const outcome = {
        status: "lifted",
        tier: "Basic",
        result: { summary: "Bundled example — a proven lift (demo, offline)", source: SAMPLE_OUTPUT },
      };
      mockRecordRun(cmd, args, outcome);
      return outcome;
    }

    // settings
    case "get_settings":
      await sleep(40);
      return mockPublicSettings(mockLoad().settings);
    case "save_settings": {
      await sleep(160);
      const st = mockLoad();
      const inc = args?.settings ?? {};
      const next = { ...st.settings };
      if (typeof inc.endpoint === "string") next.endpoint = inc.endpoint.trim();
      if ("keep_on_top" in inc) next.keep_on_top = !!inc.keep_on_top;
      if ("reduce_motion" in inc) next.reduce_motion = !!inc.reduce_motion;
      if (typeof inc.token === "string") next.token = inc.token ? mockTokenRecord(inc.token) : null;
      st.settings = next;
      mockStore(st);
      return mockPublicSettings(next);
    }
    case "test_connection": {
      await sleep(650 + Math.random() * 350);
      const saved = mockLoad().settings;
      const endpoint = (args?.endpoint ?? saved.endpoint) || MOCK_ENDPOINT;
      const typed = typeof args?.token === "string" && args.token ? args.token : null;
      let url;
      try { url = new URL(endpoint); } catch {}
      if (!url || !/^https?:$/.test(url.protocol))
        return { ok: false, message: "Endpoint must be an http(s) URL" };
      if (/(^|\.)(invalid|unreachable)(\.|$)/.test(url.hostname))
        return { ok: false, message: "Couldn't reach " + url.hostname };
      if (!typed && !saved.token) return { ok: false, message: "No access token set" };
      if ((typed ? typed.length : saved.token.len) < 8)
        return { ok: false, message: "Token was rejected (401)" };
      return { ok: true, message: "Connected", latency_ms: 40 + Math.round(Math.random() * 90) };
    }

    // onboarding
    case "get_onboarded":
      await sleep(20);
      return !!mockLoad().onboarded;
    case "set_onboarded": {
      const st = mockLoad();
      st.onboarded = args?.value !== false;
      mockStore(st);
      return null;
    }

    // history
    case "list_history":
      await sleep(60);
      return mockLoad().history.map(mockRow);
    case "get_history_item": {
      await sleep(60);
      const item = mockLoad().history.find((h) => h.id === args?.id);
      if (!item) throw new Error("history item not found");
      return item;
    }
    case "clear_history": {
      await sleep(80);
      const st = mockLoad();
      st.history = [];
      mockStore(st);
      return null;
    }

    // export (the real host opens its native save dialog here)
    case "save_output": {
      await sleep(350);
      const knob = mockKnob("save");
      if (knob === "cancel") return null;
      if (knob === "error") throw new Error("permission denied");
      return "C:\\Users\\you\\Documents\\" + (args?.suggestedName || "output.txt");
    }

    // window chrome (no-ops in a browser)
    case "win_minimize":
    case "win_close":
      return null;
    case "win_toggle_maximize":
      mockMaximized = !mockMaximized;
      return mockMaximized;

    // about / updates (no update server yet: "latest" unless the knob is set)
    case "app_version":
      return MOCK_VERSION;
    case "check_update":
      await sleep(900);
      return mockKnob("update")
        ? { available: true, current: MOCK_VERSION, version: "1.5.0",
            url: "https://github.com/SwapCreationism/KLL/releases/latest/download/KLL.exe",
            sha256: "0".repeat(64),
            notes: ["Faster uploads on slow connections", "Search in History", "Fixes for the File pane"] }
        : { available: false, current: MOCK_VERSION };
    case "install_update":
      await sleep(1500);
      throw new Error("Mock preview — the real app verifies the download and restarts here.");

    default:
      throw new Error("unknown command: " + cmd);
  }
}
const SAMPLE_OUTPUT =
  "-- sample output\nlocal function main()\n  print(\"hello from the sample\")\nend\nmain()\n";

// ---- screens ---------------------------------------------------------------
const $ = (id) => document.getElementById(id);
const screens = ["setup", "input", "run", "done"];
function show(name) {
  for (const s of screens)
    $("screen-" + s).classList.toggle("active", s === name);
}
function markStep(step, state) {
  const li = document.querySelector(`.steps li[data-step="${step}"]`);
  if (li) li.className = state || "";
  updateProgress();
}
const STEP_ORDER = ["prescreen", "capture", "scrub", "upload", "lift"];

// progress header: derived from the step states, so it follows whatever drives
// markStep (the mock timer here, real progress updates in the native app).
function updateProgress() {
  const items = [...document.querySelectorAll(".steps li")];
  const n = items.length;
  const done = items.filter((li) => li.classList.contains("done")).length;
  const active = items.some((li) => li.classList.contains("active"));
  const warn = items.findIndex((li) => li.classList.contains("warn"));
  const bar = $("run-bar");
  bar.style.setProperty("--p", String((done + (active ? 0.5 : 0)) / n));
  bar.classList.toggle("complete", done === n);
  bar.classList.toggle("halted", warn >= 0);
  $("run-count").textContent =
    warn >= 0 ? `Stopped at step ${warn + 1} of ${n}` :
    done === n ? `All ${n} steps complete` :
    done === 0 && !active ? "Starting…" :
    `Step ${Math.min(done + 1, n)} of ${n}`;
}

// elapsed clock: ticks only while a job is running, cleared otherwise.
let clockTimer = null, clockStart = 0, lastElapsed = 0;
const fmtSecs = (ms) => (ms / 1000).toFixed(1) + " s";
function startClock() {
  stopClock();
  clockStart = performance.now();
  $("run-elapsed").textContent = fmtSecs(0);
  clockTimer = setInterval(() => { $("run-elapsed").textContent = fmtSecs(performance.now() - clockStart); }, 100);
}
function stopClock() {
  if (clockTimer) {
    clearInterval(clockTimer);
    clockTimer = null;
    lastElapsed = performance.now() - clockStart;
    $("run-elapsed").textContent = fmtSecs(lastElapsed);
  }
}

// ---- setup / dependency checks (runs at launch) ----------------------------
function setCheck(id, state, text) {
  const li = $(id);
  if (!li) return;
  li.className = state; // ok | bad | checking
  li.querySelector(".cstate").textContent = text;
}
let depsSeq = 0; // a newer check (Re-check) wins over a slower earlier one
async function checkDeps() {
  const note = $("setup-note");
  const cont = $("start");
  const installBtn = $("install-a");
  const seq = ++depsSeq;
  setCheck("dep-a", "checking", "checking…");
  setCheck("dep-b", "checking", "checking…");
  note.textContent = "";
  installBtn.hidden = true;
  cont.disabled = true;

  let r;
  try {
    r = await invoke("check_prereqs");
  } catch (e) {
    if (seq !== depsSeq) return;
    setCheck("dep-a", "bad", "unknown");
    setCheck("dep-b", "bad", "unknown");
    note.textContent = "check failed: " + errText(e);
    return;
  }
  if (seq !== depsSeq) return;
  if (!r) { setCheck("dep-a", "bad", "unknown"); setCheck("dep-b", "bad", "unknown"); note.textContent = "check returned nothing."; return; }

  if (r.fishstrap) setCheck("dep-a", "ok", r.roblox_running ? "installed · game open" : "installed");
  else { setCheck("dep-a", "bad", "not installed"); installBtn.hidden = false; }

  if (r.potassium?.found) {
    const open = !!r.potassium.running;
    setCheck("dep-b", open ? "ok" : "bad", open ? "found · open" : "found · not open");
    cont.disabled = false; // installed → can continue; the capture gate enforces open-ness
    if (!open) note.textContent = "Potassium is installed but not open. Open it and attach to Roblox before capturing.";
    else if (!r.roblox_running) note.textContent = "Potassium is open — join the game in Roblox before capturing.";
  } else if (r.potassium?.weak) {
    setCheck("dep-b", "bad", "weak match");
    note.textContent = "A Potassium data dir was found but didn't fingerprint cleanly. Open Potassium once, then Re-check.";
  } else {
    setCheck("dep-b", "bad", "not found");
    note.textContent = "Potassium has no public installer — install it yourself, open it once, then Re-check.";
  }
}
async function installDepA() {
  const note = $("setup-note");
  const btn = $("install-a");
  btn.disabled = true;
  note.textContent = "Installing…";
  try {
    const path = await invoke("install_fishstrap");
    note.textContent = "Fishstrap installed: " + path;
    toast("Fishstrap installed", "success");
  } catch (e) {
    note.textContent = "install failed: " + e;
    toast("Install failed: " + errText(e), "error");
  }
  btn.disabled = false;
  checkDeps();
}

// ---- input: value / file source toggle + drag-drop -------------------------
let pickedFileName = "";
let srcMode = "text";

// The Loader field wants a URL (the harness does game:HttpGet(url)). People paste
// the whole one-liner instead — `loadstring(game:HttpGet("URL"))()` — so pull the
// URL out of that if we see it; otherwise use the trimmed input as-is.
function normalizeLoader(raw) {
  const s = (raw || "").trim();
  const m = s.match(/HttpGet(?:Async)?\s*\(\s*["']([^"']+)["']/i);
  return m ? m[1] : s;
}
// Build a safe double-quoted Lua string literal (escape \ and " so a stray quote
// in the input can't break the pasted line — the bug Denis hit).
function luaStr(s) {
  return '"' + String(s).replace(/\\/g, "\\\\").replace(/"/g, '\\"').replace(/[\r\n]+/g, " ") + '"';
}
// The one line the user pastes. The key stays in memory (getgenv), never a file, and the
// loader URL rides along, so kll_capture.luau is the SAME file for everyone. getgenv lasts
// as long as the game does: a blank field must clear what an earlier paste set, or the old
// HWID override stays on. Blank HWID = Potassium's own gethwid() is used.
function pasteLine({ loader, key, hwid }) {
  return `getgenv().script_key=${key ? luaStr(key) : "nil"}; `
    + `getgenv().script_hwid=${hwid ? luaStr(hwid) : "nil"}; `
    + (loader ? `getgenv().KLL_LOADER=${luaStr(loader)}; ` : "")
    + `loadstring(readfile("kll_capture.luau"))()`;
}
function setSource(mode) {
  srcMode = mode;
  document.querySelectorAll("#srcmode button").forEach((b) => {
    const on = b.dataset.src === mode;
    b.classList.toggle("on", on);
    b.setAttribute("aria-selected", String(on));
  });
  $("pane-text").hidden = mode !== "text";
  $("pane-file").hidden = mode !== "file";
}
function fmtBytes(n) {
  if (!Number.isFinite(n)) return "";
  if (n < 1024) return n + " B";
  if (n < 1024 * 1024) return (n / 1024).toFixed(1) + " KB";
  return (n / 1024 / 1024).toFixed(1) + " MB";
}
function wireFile() {
  const box = $("pane-file");
  const input = $("in-file");
  const main = $("file-main");
  const info = $("file-info");
  const accept = (file) => {
    if (!file) return;
    pickedFileName = file.name;
    box.classList.add("ok");
    main.textContent = file.name;
    main.title = file.name;
    info.textContent = (file.size != null ? fmtBytes(file.size) + " · " : "") + "ready";
  };
  input.addEventListener("change", () => accept(input.files[0]));
  ["dragenter", "dragover"].forEach((ev) =>
    box.addEventListener(ev, (e) => { e.preventDefault(); box.classList.add("over"); }));
  ["dragleave", "drop"].forEach((ev) =>
    box.addEventListener(ev, (e) => { e.preventDefault(); box.classList.remove("over"); }));
  box.addEventListener("drop", (e) => accept(e.dataTransfer?.files?.[0]));
  wireNativeDrop(box, accept);
}
// Tauri intercepts files dropped from the OS (window dragDropEnabled, on by
// default) and sends them as events with paths instead of HTML drop events.
// Route those to the drop zone while the File pane is showing. If you set
// dragDropEnabled: false, the HTML handlers above take over and this is idle.
function wireNativeDrop(box, accept) {
  if (!nativeListen) return;
  const live = () => !box.hidden && $("screen-input").classList.contains("active");
  const over = (on) => { if (live()) box.classList.toggle("over", on); };
  const dropped = (paths) => {
    box.classList.remove("over");
    const p = Array.isArray(paths) ? paths[0] : null;
    if (live() && p) accept({ name: p.split(/[\\/]/).pop(), size: null });
  };
  const on = (ev, fn) => nativeListen(ev, (e) => fn(e.payload)).catch(() => {});
  // v2
  on("tauri://drag-enter", () => over(true));
  on("tauri://drag-over", () => over(true));
  on("tauri://drag-leave", () => over(false));
  on("tauri://drag-drop", (p) => dropped(p?.paths));
  // v1
  on("tauri://file-drop-hover", () => over(true));
  on("tauri://file-drop-cancelled", () => over(false));
  on("tauri://file-drop", (p) => dropped(p));
}

// ---- run: walk the live steps while the job runs ---------------------------
let jobTimer = null;
let runSeq = 0; // bumped by Stop, so a stopped run never jumps to the result
let runLive = false;   // a job is in flight (accept step events)
let gotSteps = false;  // the backend sent real step updates this run
if (nativeListen) {
  nativeListen(STEP_EVENT, ({ payload }) => {
    if (!runLive || !payload || !STEP_ORDER.includes(payload.step)) return;
    if (!gotSteps) {                       // first real update: drop the timer
      gotSteps = true;
      clearInterval(jobTimer);
      STEP_ORDER.forEach((s) => markStep(s, ""));
    }
    markStep(payload.step, ["active", "done", "warn"].includes(payload.state) ? payload.state : "");
  }).catch(() => {});
}
function setStopButton(back) {
  $("run-eyebrow").textContent = back ? "Stopped" : "In progress";
  $("h-run").textContent = back ? "Capture stopped" : "Capturing";
  const btn = $("btn-stop");
  btn.classList.toggle("back", back);
  btn.querySelector(".btn-label").textContent = back ? "Back" : "Stop";
}
// `retry`: collect a capture the user already pasted for, instead of starting over.
async function runJob(cmd, retry = false) {
  const seq = ++runSeq;
  const example = cmd === "run_example";
  const loader = normalizeLoader($("in-url").value);
  const key = $("in-key").value.trim();
  const hwid = $("in-hwid").value.trim();
  const place = parseInt($("in-id").value.trim() || "0", 10) || 0;

  show("run");
  STEP_ORDER.forEach((s) => markStep(s, ""));
  $("run-note").textContent = "";
  setStopButton(false);
  $("run-subject").textContent = example
    ? "Bundled example — a proven lift"
    : srcMode === "file"
      ? (pickedFileName ? "File · " + pickedFileName : "File · none chosen")
      : (loader ? "Loader · " + loader : "Loader · empty");

  const pasteWrap = $("paste-cmd");
  if (example || srcMode === "file") {
    pasteWrap.hidden = true;
  } else {
    const line = pasteLine({ loader, key, hwid });
    $("run-cmd").textContent = line;
    if (hwid) $("run-note").textContent =
      "HWID override is on. If the loader rejects this run, clear Advanced → HWID override and try again.";
    pasteWrap.hidden = false;
    try { await navigator.clipboard.writeText(line); } catch {}
  }

  startClock();
  runLive = true;
  gotSteps = false;

  // animate the steps so the process is visible; the backend drives them from
  // real STEP_EVENT updates when it emits them, otherwise this timer walks.
  let i = 0;
  markStep(STEP_ORDER[0], "active");
  clearInterval(jobTimer);
  jobTimer = setInterval(() => {
    if (i < STEP_ORDER.length) { markStep(STEP_ORDER[i], "done"); i++; }
    if (i < STEP_ORDER.length) markStep(STEP_ORDER[i], "active");
  }, 550);

  let outcome;
  try {
    outcome = await invoke(cmd, example ? {} : { target: loader, place, key, hwid, retry });
  } catch (e) {
    if (seq !== runSeq) return;
    runLive = false;
    clearInterval(jobTimer);
    stopClock();
    const cur = document.querySelector(".steps li.active");
    if (cur) markStep(cur.dataset.step, "warn");
    $("run-note").textContent = "error: " + errText(e);
    setStopButton(true);
    return;
  }
  runLive = false;
  const bad = outcome && (outcome.status === "blocked" || outcome.status === "error" || outcome.status === "inconclusive");
  if (!gotSteps && !bad) await sleep(Math.max(0, 550 * STEP_ORDER.length - 200));
  if (seq !== runSeq) return;
  clearInterval(jobTimer);
  stopClock();
  if (bad) {
    const cur = document.querySelector(".steps li.active") || document.querySelector('.steps li[data-step="prescreen"]');
    if (cur) markStep(cur.dataset.step, "warn");
  } else {
    STEP_ORDER.forEach((s) => markStep(s, "done"));
  }
  renderResult(outcome);
}
const RESULT_VIEW = {
  lifted:            { cls: "ok",      title: "Lifted" },
  lifted_in_sandbox: { cls: "ok",      title: "Lifted in sandbox" },
  inconclusive:      { cls: "blocked", title: "Inconclusive" },
  blocked:           { cls: "blocked", title: "Blocked" },
  error:             { cls: "error",   title: "Failed" },
};
// `from` is set when re-opening a stored run from History (read-only view).
function renderResult(o, from) {
  const statusEl = $("out-status");
  const bodyEl = $("out-body");
  const view = RESULT_VIEW[o?.status] ?? { cls: "unknown", title: "Unexpected result" };
  bodyEl.textContent = "";
  $("out-tier").textContent = "";
  let showHowto = false, showLaunch = false, showRetry = false;
  switch (o?.status) {
    case "lifted":
      statusEl.textContent = o.result?.summary ?? "";
      bodyEl.textContent = o.result?.source ?? "";
      if (o.tier) $("out-tier").textContent = o.tier + " tier";
      break;
    case "lifted_in_sandbox":
      statusEl.textContent = "Recovered in the sandbox — no executor needed.";
      break;
    case "inconclusive":
      statusEl.textContent = "The sandbox couldn't decide. Open Potassium, attach to your game, then capture.";
      showHowto = showLaunch = showRetry = true;
      break;
    case "blocked":
      statusEl.textContent = o.message ?? "";
      showHowto = showLaunch = showRetry = true;
      break;
    case "error":
      statusEl.textContent = o.message ?? "see logs";
      showRetry = true;
      break;
    default:
      statusEl.textContent = JSON.stringify(o);
  }
  $("out-banner").className = "banner " + view.cls;
  $("out-title").textContent = view.title;
  $("out-time").textContent = lastElapsed ? "in " + fmtSecs(lastElapsed) : "";
  $("out-eyebrow").textContent = from ? "From history" : "Result";
  $("btn-hist-back").hidden = !from;
  if (from) $("out-time").textContent = fmtStamp(from.at);
  // history view is read-only: never show the live launch/retry controls there
  const live = !from;
  $("howto").hidden = !(showHowto && live);
  $("btn-launch-roblox").hidden = !(showLaunch && live);
  $("btn-launch-potassium").hidden = !(showLaunch && live);
  $("btn-retry").hidden = !(showRetry && live);
  const text = bodyEl.textContent;
  $("out-panel").hidden = !text;
  const lines = text ? text.replace(/\n$/, "").split("\n").length : 0;
  $("out-lines").textContent = lines ? lines + (lines === 1 ? " line" : " lines") : "";
  show("done");
}

// copy output: one-shot feedback, no lingering timers
let copyReset = null;
async function copyOutput() {
  const btn = $("btn-copy");
  const text = $("out-body").textContent;
  let ok = false;
  try { await navigator.clipboard.writeText(text); ok = true; }
  catch {
    const r = document.createRange();
    r.selectNodeContents($("out-body"));
    const sel = getSelection(); sel.removeAllRanges(); sel.addRange(r);
    ok = document.execCommand?.("copy") ?? false;
  }
  btn.classList.toggle("copied", ok);
  btn.querySelector(".btn-label").textContent = ok ? "Copied" : "Selected";
  if (ok) toast("Output copied to clipboard", "success");
  else toast("Output selected. Press Ctrl+C to copy it.", "warning");
  clearTimeout(copyReset);
  copyReset = setTimeout(() => {
    btn.classList.remove("copied");
    btn.querySelector(".btn-label").textContent = "Copy";
  }, 1600);
}

// ============================================================================
// Release features: splash, onboarding, settings, history, save, title bar,
// toasts, about. Event-driven like the rest: nothing ticks at idle.
// ============================================================================
const shell = document.querySelector("main.shell");
const SVG_NS = "http://www.w3.org/2000/svg";
const errText = (e) => (typeof e === "string" ? e : e?.message || String(e));
function icon(id, cls = "ic") {
  const svg = document.createElementNS(SVG_NS, "svg");
  svg.setAttribute("class", cls);
  svg.setAttribute("aria-hidden", "true");
  const use = document.createElementNS(SVG_NS, "use");
  use.setAttribute("href", "#" + id);
  svg.append(use);
  return svg;
}
// run fn once node's current (one-shot) animation ends, with a fallback timer
function afterAnimation(node, fallbackMs, fn) {
  let done = false;
  const finish = () => {
    if (done) return;
    done = true;
    clearTimeout(timer);
    node.removeEventListener("animationend", onEnd);
    fn();
  };
  const onEnd = (e) => { if (e.target === node) finish(); };
  node.addEventListener("animationend", onEnd);
  const timer = setTimeout(finish, fallbackMs);
}
const pad2 = (n) => String(n).padStart(2, "0");
function fmtWhen(ms) {
  if (!Number.isFinite(ms)) return "";
  const d = new Date(ms), now = new Date();
  const secs = (now - d) / 1000;
  const time = d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  if (secs < 45) return "Just now";
  if (secs < 3600) return Math.round(secs / 60) + " min ago";
  if (d.toDateString() === now.toDateString()) return "Today, " + time;
  const y = new Date(now); y.setDate(now.getDate() - 1);
  if (d.toDateString() === y.toDateString()) return "Yesterday, " + time;
  return d.toLocaleDateString([], { month: "short", day: "numeric" }) + ", " + time;
}
function fmtStamp(ms) {
  return Number.isFinite(ms)
    ? new Date(ms).toLocaleString([], { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" })
    : "";
}

// ---- toasts ------------------------------------------------------------------
// toast(message, kind) with kind = default | success | warning | error.
// Animates in and out only; each one has a single timeout (paused on hover/focus).
const TOAST_ICON = { default: "i-info", success: "i-ok", warning: "i-warn", error: "i-error" };
const TOAST_MAX = 4;
function toast(message, kind = "default", { timeout } = {}) {
  if (!(kind in TOAST_ICON)) kind = "default";
  const host = $("toasts");
  const t = document.createElement("div");
  t.className = "toast " + kind;
  t.setAttribute("role", kind === "error" ? "alert" : "status");
  const msg = document.createElement("span");
  msg.className = "toast-msg";
  msg.textContent = String(message);
  const x = document.createElement("button");
  x.type = "button";
  x.className = "btn text icon sm toast-x";
  x.setAttribute("aria-label", "Dismiss notification");
  x.append(icon("i-close"));
  t.append(icon(TOAST_ICON[kind], "ic toast-ic"), msg, x);

  const ms = timeout ?? (kind === "error" ? 6500 : 4000);
  let timer = 0;
  const arm = () => { clearTimeout(timer); timer = setTimeout(() => dismissToast(t), ms); };
  const hold = () => clearTimeout(timer);
  t.addEventListener("mouseenter", hold);
  t.addEventListener("mouseleave", arm);
  t.addEventListener("focusin", hold);
  t.addEventListener("focusout", arm);
  x.addEventListener("click", () => dismissToast(t));
  t._hold = hold;
  host.append(t);
  const live = [...host.children].filter((n) => !n.classList.contains("leaving"));
  live.slice(0, Math.max(0, live.length - TOAST_MAX)).forEach(dismissToast);
  arm();
  return t;
}
function dismissToast(t) {
  if (!t.isConnected || t.classList.contains("leaving")) return;
  t._hold?.();
  if (t.contains(document.activeElement)) document.activeElement.blur();
  t.classList.add("leaving");
  afterAnimation(t, 400, () => t.remove());
}

// ---- sheets (settings / history): scrim, Esc, focus trap ----------------------
let openLayer = null;
let sheetReturnFocus = null;
const FOCUSABLE =
  'button:not([disabled]), input:not([disabled]), select, textarea, summary, [href], [tabindex]:not([tabindex="-1"])';
const focusables = (root) =>
  [...root.querySelectorAll(FOCUSABLE)].filter((n) => n.getClientRects().length > 0);
function openSheet(id) {
  const layer = $(id);
  if (openLayer === layer) return;
  if (openLayer) closeSheet({ immediate: true, restore: false });
  else sheetReturnFocus = document.activeElement;
  layer.classList.remove("closing");
  layer.hidden = false;
  $("app-viewport").inert = true;      // the title bar stays live: window controls
  openLayer = layer;
  focusables(layer.querySelector(".sheet"))[0]?.focus({ preventScroll: true });
}
function closeSheet({ immediate = false, restore = true } = {}) {
  const layer = openLayer;
  if (!layer) return;
  openLayer = null;
  layer.dispatchEvent(new Event("sheetclose"));
  $("app-viewport").inert = false;
  const finish = () => {
    if (openLayer === layer) return;   // re-opened while closing
    layer.hidden = true;
    layer.classList.remove("closing");
  };
  if (immediate) finish();
  else {
    layer.classList.add("closing");
    afterAnimation(layer.querySelector(".sheet"), 450, finish);
  }
  const back = sheetReturnFocus;
  sheetReturnFocus = null;
  if (restore && back?.isConnected && back.getClientRects().length) back.focus({ preventScroll: true });
  else if (layer.contains(document.activeElement)) document.activeElement.blur();
}
function trapTab(e) {
  const list = focusables(openLayer.querySelector(".sheet"));
  if (!list.length) return;
  const first = list[0], last = list[list.length - 1];
  const active = document.activeElement;
  const inside = openLayer.contains(active);
  if (e.shiftKey && (active === first || !inside)) { e.preventDefault(); last.focus(); }
  else if (!e.shiftKey && (active === last || !inside)) { e.preventDefault(); first.focus(); }
}
// inline confirm strip inside a sheet -> Promise<boolean>
function askConfirm(strip, message, okLabel) {
  strip._cancel?.();
  return new Promise((resolve) => {
    const ok = strip.querySelector('[data-confirm="ok"]');
    const no = strip.querySelector('[data-confirm="cancel"]');
    const returnTo = document.activeElement;
    strip.querySelector(".confirm-msg").textContent = message;
    ok.querySelector(".btn-label").textContent = okLabel;
    strip.hidden = false;
    const done = (v) => {
      strip.hidden = true;
      ok.onclick = no.onclick = null;
      strip._cancel = null;
      if (openLayer && openLayer.contains(strip) && returnTo?.isConnected) returnTo.focus({ preventScroll: true });
      resolve(v);
    };
    ok.onclick = () => done(true);
    no.onclick = () => done(false);
    strip._cancel = () => done(false);
    strip.scrollIntoView({ block: "nearest" });
    no.focus({ preventScroll: true });
  });
}
const cancelConfirms = (root) => root.querySelectorAll(".confirm").forEach((c) => c._cancel?.());

// ---- settings ---------------------------------------------------------------
// `settings` only ever holds what get_settings returns: the token is masked.
let settings = null;
let testSeq = 0, testing = false, savingSettings = false;
const DEFAULT_ENDPOINT = "https://luaulifter.com";
function applySettings(s) {
  if (!s || typeof s !== "object") return;
  settings = s;
  document.documentElement.classList.toggle("reduce-motion", !!s.reduce_motion);
}
async function loadSettings() {
  try { applySettings(await invoke("get_settings")); } catch { /* host without settings yet */ }
  return settings;
}
function isHttpUrl(v) {
  try { return /^https?:$/.test(new URL(v).protocol); } catch { return false; }
}
function setEndpointError(msg) {
  $("set-endpoint-field").classList.toggle("invalid", !!msg);
  $("set-endpoint-help").textContent = msg || "Leave empty to use the default.";
}
function setTokenVisible(on) {
  const btn = $("set-token-toggle");
  $("set-token").type = on ? "text" : "password";
  btn.setAttribute("aria-pressed", String(on));
  btn.setAttribute("aria-label", on ? "Hide token" : "Show token");
  btn.title = on ? "Hide token" : "Show token";
}
function setChip(kind, text) {
  const chip = $("set-test-chip");
  chip.hidden = !kind;
  if (!kind) return;
  chip.className = "chip " + kind;
  chip.querySelector("use").setAttribute("href", kind === "ok" ? "#i-ok" : kind === "err" ? "#i-error" : "#i-refresh");
  chip.querySelector(".chip-text").textContent = text;
}
function fillSettings(s) {
  $("set-endpoint").value = s?.endpoint ?? "";
  $("set-endpoint").placeholder = s?.endpoint_default || DEFAULT_ENDPOINT;
  setEndpointError("");
  $("set-token").value = "";
  setTokenVisible(false);
  $("set-token").placeholder = s?.token_set ? (s.token_masked || "••••••••") + "  (saved)" : "Paste your access token";
  $("set-token-hint").textContent = s?.token_set
    ? "A token is saved. Paste a new one to replace it, or leave this empty to keep it."
    : "Not set. Stored on this device and never shown in full.";
  $("set-ontop").checked = !!s?.keep_on_top;
  $("set-motion").checked = !!s?.reduce_motion;
  setChip(null);
  $("about-update-result").hidden = true;
}
async function openSettings() {
  if (openLayer === $("sheet-settings") || document.body.classList.contains("booting")) return;
  await loadSettings();
  fillSettings(settings);
  openSheet("sheet-settings");
  loadVersion();
}
async function testConnection() {
  if (testing) return;
  const endpoint = $("set-endpoint").value.trim();
  if (endpoint && !isHttpUrl(endpoint)) {
    setEndpointError("Enter a full http(s) URL, or leave it empty.");
    setChip("err", "Invalid endpoint");
    return;
  }
  const seq = ++testSeq;
  testing = true;
  $("set-test").setAttribute("aria-busy", "true");
  setChip("busy", "Testing…");
  try {
    const r = await invoke("test_connection", { endpoint, token: $("set-token").value.trim() || null });
    if (seq !== testSeq) return;
    if (r?.ok) setChip("ok", (r.message || "Connected") + (Number.isFinite(r.latency_ms) ? " · " + r.latency_ms + " ms" : ""));
    else setChip("err", r?.message || "Connection failed");
  } catch (e) {
    if (seq === testSeq) setChip("err", errText(e));
  } finally {
    if (seq === testSeq) { testing = false; $("set-test").removeAttribute("aria-busy"); }
  }
}
async function saveSettings() {
  if (savingSettings) return;
  const endpoint = $("set-endpoint").value.trim();
  if (endpoint && !isHttpUrl(endpoint)) {
    setEndpointError("Enter a full http(s) URL, or leave it empty.");
    $("set-endpoint").focus();
    return;
  }
  const payload = { endpoint, keep_on_top: $("set-ontop").checked, reduce_motion: $("set-motion").checked };
  const tok = $("set-token").value.trim();
  if (tok) payload.token = tok;      // omitted = keep the saved token
  savingSettings = true;
  try {
    const s = await invoke("save_settings", { settings: payload });
    $("set-token").value = "";
    if (s && typeof s === "object") applySettings(s); else await loadSettings();
    closeSheet();
    toast("Settings saved", "success");
  } catch (e) {
    toast("Couldn't save settings: " + errText(e), "error");
  } finally {
    savingSettings = false;
  }
}
async function resetSettings() {
  if (!(await askConfirm($("set-confirm"), "Reset all settings and remove the saved token?", "Reset"))) return;
  try {
    const s = await invoke("save_settings", {
      settings: { endpoint: "", token: "", keep_on_top: false, reduce_motion: false },
    });
    if (s && typeof s === "object") applySettings(s); else await loadSettings();
    fillSettings(settings);
    toast("Settings reset to defaults", "success");
  } catch (e) {
    toast("Couldn't reset settings: " + errText(e), "error");
  }
}
async function clearHistory(strip) {
  if (!(await askConfirm(strip, "Delete every saved run? This can't be undone.", "Clear history"))) return false;
  try {
    await invoke("clear_history");
    toast("History cleared", "success");
    return true;
  } catch (e) {
    toast("Couldn't clear history: " + errText(e), "error");
    return false;
  }
}

// ---- about / version / update check -------------------------------------------
let appVersion = null, checkingUpdate = false;
async function loadVersion() {
  if (!appVersion) {
    try { appVersion = await invoke("app_version"); }
    catch { try { appVersion = (await TAURI?.app?.getVersion?.()) || null; } catch {} }
  }
  $("about-version").textContent = appVersion ? "Version " + appVersion : "Version unavailable";
}
async function checkUpdate() {
  if (checkingUpdate) return;
  checkingUpdate = true;
  const btn = $("about-update"), out = $("about-update-result");
  btn.setAttribute("aria-busy", "true");
  btn.querySelector(".btn-label").textContent = "Checking…";
  let r, err;
  try { r = await invoke("check_update"); } catch (e) { err = e; }
  checkingUpdate = false;
  btn.removeAttribute("aria-busy");
  btn.querySelector(".btn-label").textContent = "Check for updates";

  const body = document.createElement("div");
  const head = document.createElement("strong");
  body.append(head);
  let ic = "i-ok";
  if (err) {
    out.className = "about-result failed";
    ic = "i-error";
    head.textContent = "Couldn't check for updates";
    body.append(errText(err));
  } else if (r?.available) {
    out.className = "about-result available";
    ic = "i-update";
    head.textContent = "Version " + (r.version || "?") + " is available";
    body.append("You have " + (r.current || appVersion || "an older version") + ".");
    const notes = Array.isArray(r.notes) ? r.notes : r.notes ? [String(r.notes)] : [];
    if (notes.length) {
      const det = document.createElement("details");
      const sum = document.createElement("summary");
      sum.textContent = "What's new";
      const ul = document.createElement("ul");
      notes.forEach((n) => { const li = document.createElement("li"); li.textContent = n; ul.append(li); });
      det.append(sum, ul);
      body.append(det);
    }
    if (r.url && r.sha256) {
      const inst = document.createElement("button");
      inst.className = "btn filled";
      inst.style.marginTop = "10px";
      inst.textContent = "Install " + (r.version ? "v" + r.version : "update");
      inst.addEventListener("click", async () => {
        inst.disabled = true;
        inst.textContent = "Installing… the app will restart";
        try { await invoke("install_update", { url: r.url, sha256: r.sha256 }); }
        catch (e) { inst.disabled = false; inst.textContent = "Retry install"; toast("Update failed: " + errText(e), "error"); }
      });
      body.append(inst);
    }
  } else {
    out.className = "about-result";
    head.textContent = "You're on the latest version";
    body.append("KLL " + (r?.current || appVersion || "") + " is up to date.");
  }
  out.replaceChildren(icon(ic), body);
  out.hidden = false;
}

// Auto-update on launch: check, and if a newer build is published, show a notice
// and install it (the native side verifies the SHA-256, swaps the exe, relaunches
// — so a successful install never returns here; the app restarts). Never blocks
// startup: any failure just leaves the current build running.
async function autoUpdate() {
  let r;
  try { r = await invoke("check_update"); } catch { return; }
  if (!r || !r.available || !r.url || !r.sha256) return;
  toast("Updating KLL to " + (r.version || "the latest version") + "… the app will restart.", "default", 60000);
  try {
    await invoke("install_update", { url: r.url, sha256: r.sha256 });
  } catch (e) {
    toast("Update failed: " + errText(e) + ". Keeping the current version.", "warning");
  }
}

// ---- first-run onboarding -----------------------------------------------------
const OB_STEPS = 3;
let obStep = 0;
function obGo(i) {
  obStep = Math.max(0, Math.min(OB_STEPS - 1, i));
  document.querySelectorAll(".ob-step").forEach((n) => { n.hidden = Number(n.dataset.obStep) !== obStep; });
  document.querySelectorAll("#ob-dots span").forEach((d, k) => d.classList.toggle("on", k === obStep));
  $("ob-count").textContent = (obStep === 0 ? "Welcome" : "Getting started") + " · " + (obStep + 1) + " of " + OB_STEPS;
  $("onboard").setAttribute("aria-labelledby", "ob-title-" + obStep);
  const back = $("ob-back");
  if (obStep === 0 && document.activeElement === back) $("ob-next").focus({ preventScroll: true });
  back.hidden = obStep === 0;
  $("ob-next").querySelector(".btn-label").textContent = obStep === OB_STEPS - 1 ? "Get started" : "Next";
}
function startOnboarding(focus) {
  document.body.classList.add("onboarding");
  shell.classList.add("onboarding");
  $("onboard").hidden = false;
  obGo(0);
  if (focus) $("ob-next").focus({ preventScroll: true });
}
async function finishOnboarding() {
  const hadFocus = $("onboard").contains(document.activeElement);
  $("onboard").hidden = true;
  shell.classList.remove("onboarding");
  document.body.classList.remove("onboarding");
  if (hadFocus) document.querySelector(".screen.active .actions .btn:not([disabled])")?.focus({ preventScroll: true });
  try { await invoke("set_onboarded", { value: true }); } catch { /* host without the flag yet */ }
}

// ---- history ------------------------------------------------------------------
const STATUS_LABEL = { lifted: "Lifted", lifted_in_sandbox: "Lifted (sandbox)", inconclusive: "Inconclusive", blocked: "Blocked", error: "Failed" };
const DOT_CLASS = { lifted: "", lifted_in_sandbox: "", inconclusive: "blocked", blocked: "blocked", error: "error" };
function historyRow(r) {
  const li = document.createElement("li");
  const b = document.createElement("button");
  b.type = "button";
  b.className = "hist-row";
  b.dataset.id = r.id;
  const status = r.status in STATUS_LABEL ? r.status : "error";
  const dot = document.createElement("span");
  dot.className = "dot" + (DOT_CLASS[status] ? " " + DOT_CLASS[status] : "");
  dot.setAttribute("aria-hidden", "true");
  const sr = document.createElement("span");
  sr.className = "sr-only";
  sr.textContent = STATUS_LABEL[status] + ": ";
  const main = document.createElement("span");
  main.className = "hist-main";
  const input = document.createElement("span");
  input.className = "hist-input";
  input.textContent = r.input || "Untitled run";
  input.title = r.input || "";
  const meta = document.createElement("span");
  meta.className = "hist-meta";
  meta.textContent = [fmtWhen(r.at), Number.isFinite(r.size) ? fmtBytes(r.size) : "", r.tier ? r.tier + " tier" : ""]
    .filter(Boolean).join(" · ");
  main.append(sr, input, meta);
  b.append(dot, main, icon("i-chevron", "ic hist-go"));
  b.addEventListener("click", () => openHistoryItem(r.id));
  li.append(b);
  return li;
}
async function refreshHistory() {
  let rows = [], failed = null;
  try { rows = await invoke("list_history"); } catch (e) { failed = e; }
  rows = Array.isArray(rows) ? rows.slice(0, HISTORY_CAP) : [];
  $("hist-list").replaceChildren(...rows.map(historyRow));
  $("hist-list").hidden = rows.length === 0;
  $("hist-empty").hidden = rows.length > 0;
  $("hist-empty-text").textContent = failed
    ? "History isn't available: " + errText(failed)
    : "Finished runs show up here, so you can reopen a result later.";
  $("hist-sub").textContent = rows.length
    ? rows.length + (rows.length === 1 ? " run" : " runs") + ", newest first. The last " + HISTORY_CAP + " are kept."
    : "The last " + HISTORY_CAP + " runs are kept here.";
  $("hist-clear").disabled = rows.length === 0;
}
async function openHistory() {
  if (document.body.classList.contains("booting")) return;
  await refreshHistory();
  openSheet("sheet-history");
}
async function openHistoryItem(id) {
  if (clockTimer) { toast("A run is in progress. Stop it or let it finish first.", "warning"); return; }
  let item;
  try { item = await invoke("get_history_item", { id }); }
  catch (e) { toast("Couldn't open that run: " + errText(e), "error"); return; }
  closeSheet({ restore: false });
  renderResult(item?.outcome ?? item, item || {});
  $("btn-hist-back").focus({ preventScroll: true });
}

// ---- save / export --------------------------------------------------------------
let savingOutput = false;
function suggestedName() {
  const d = new Date();
  return "kll-result-" + d.getFullYear() + pad2(d.getMonth() + 1) + pad2(d.getDate()) +
    "-" + pad2(d.getHours()) + pad2(d.getMinutes()) + ".txt";
}
async function saveOutput() {
  if (savingOutput) return;
  const text = $("out-body").textContent;
  if (!text) { toast("There's no output to save", "warning"); return; }
  savingOutput = true;
  $("btn-save").setAttribute("aria-busy", "true");
  try {
    const r = await invoke("save_output", { text, suggestedName: suggestedName() });
    const path = typeof r === "string" ? r : r?.path;
    if (path) toast("Saved to " + path, "success");   // null / empty = cancelled: do nothing
  } catch (e) {
    toast("Couldn't save the file: " + errText(e), "error");
  } finally {
    savingOutput = false;
    $("btn-save").removeAttribute("aria-busy");
  }
}

// ---- custom title bar / window controls -------------------------------------------
function nativeWindow() {
  try { return TAURI?.window?.getCurrentWindow?.() ?? TAURI?.window?.appWindow ?? null; } catch { return null; }
}
// prefer the host command; if the host doesn't have it yet, use the window API
async function winAction(cmd, viaApi) {
  try { return await invoke(cmd); }
  catch {
    const w = IS_NATIVE ? nativeWindow() : null;
    if (w) { try { return await viaApi(w); } catch {} }
    return undefined;
  }
}
function setMaximized(on) {
  const b = $("win-max");
  b.classList.toggle("is-max", on);
  b.setAttribute("aria-label", on ? "Restore" : "Maximize");
  b.title = on ? "Restore" : "Maximize";
}

// ---- splash -> (onboarding) -> setup ------------------------------------------------
const SPLASH_MIN = 700;   // never just a flash
const SPLASH_CAP = 8000;  // never a trap
async function boot() {
  const t0 = performance.now();
  const status = $("splash-status");
  const settingsP = loadSettings();
  const onboardedP = invoke("get_onboarded").then((v) => v === true, () => true); // no flag on the host yet: don't nag
  const phase = setTimeout(() => { status.textContent = "Checking your setup…"; }, 180);
  const checked = checkDeps().then(() => true, () => true);
  const inTime = await Promise.race([checked, sleep(SPLASH_CAP).then(() => false)]);
  clearTimeout(phase);
  status.textContent = inTime ? "Ready" : "Still checking…";
  await Promise.race([settingsP, sleep(1000)]);
  const rest = SPLASH_MIN - (performance.now() - t0);
  if (rest > 0) await sleep(rest);
  const onboarded = await Promise.race([onboardedP, sleep(1000).then(() => true)]);
  leaveSplash(!onboarded);
  // Check for a newer build and auto-install it (non-blocking; never gates startup).
  autoUpdate();
}
function leaveSplash(needsIntro) {
  const splash = $("screen-splash");
  if (!splash) return;
  splash.classList.add("leaving");                // the loading bar stops here
  document.body.classList.add("handoff");
  document.body.classList.remove("booting");
  if (needsIntro) startOnboarding(false);
  afterAnimation(splash.querySelector(".splash-card"), 500, () => splash.remove());
  afterAnimation(shell, 700, () => document.body.classList.remove("handoff"));
}

// ---- keyboard ------------------------------------------------------------------------
function onKeydown(e) {
  if (openLayer) {
    if (e.key === "Escape") {
      e.preventDefault();
      const c = openLayer.querySelector(".confirm:not([hidden])");
      if (c?._cancel) c._cancel(); else closeSheet();
    } else if (e.key === "Tab") trapTab(e);
    return;
  }
  const onboarding = !$("onboard").hidden;
  if ((e.ctrlKey || e.metaKey) && e.key === ",") {
    e.preventDefault();
    if (!onboarding) openSettings();
    return;
  }
  if (onboarding && !e.target.closest?.("input, textarea")) {
    if (e.key === "ArrowRight") { e.preventDefault(); obGo(obStep + 1); }
    else if (e.key === "ArrowLeft") { e.preventDefault(); obGo(obStep - 1); }
  }
}

function wireRelease() {
  const plat = navigator.userAgentData?.platform || navigator.platform || "";
  document.documentElement.dataset.platform = /mac/i.test(plat) ? "mac" : "other";

  // title bar
  $("tb-settings").addEventListener("click", openSettings);
  $("tb-history").addEventListener("click", openHistory);
  $("win-min").addEventListener("click", () => winAction("win_minimize", (w) => w.minimize()));
  $("win-max").addEventListener("click", async () => {
    const r = await winAction("win_toggle_maximize", async (w) => { await w.toggleMaximize(); return w.isMaximized(); });
    if (typeof r === "boolean") setMaximized(r);
  });
  $("win-close").addEventListener("click", () => winAction("win_close", (w) => w.close()));
  if (nativeListen) {
    // double-click on the drag region maximizes natively: keep the icon in sync
    let rz = 0;
    nativeListen("tauri://resize", () => {
      clearTimeout(rz);
      rz = setTimeout(async () => {
        try { const w = nativeWindow(); if (w) setMaximized(!!(await w.isMaximized())); } catch {}
      }, 150);
    }).catch(() => {});
  }

  // sheets
  document.querySelectorAll("[data-sheet-close]").forEach((n) => n.addEventListener("click", () => closeSheet()));
  $("sheet-settings").addEventListener("sheetclose", () => {
    $("set-token").value = "";           // a typed token never outlives the sheet
    setTokenVisible(false);
    testSeq++; testing = false; $("set-test").removeAttribute("aria-busy");
    cancelConfirms($("sheet-settings"));
  });
  $("sheet-history").addEventListener("sheetclose", () => cancelConfirms($("sheet-history")));

  // HWID override: amber while filled, so an override is never silent
  $("in-hwid").addEventListener("input", (e) =>
    e.target.closest(".field").classList.toggle("overriding", e.target.value.trim() !== ""));

  // settings
  $("set-token-toggle").addEventListener("click", () => setTokenVisible($("set-token").type === "password"));
  $("set-endpoint").addEventListener("input", () => setEndpointError(""));
  ["set-endpoint", "set-token"].forEach((id) =>
    $(id).addEventListener("keydown", (e) => { if (e.key === "Enter") { e.preventDefault(); saveSettings(); } }));
  $("set-test").addEventListener("click", testConnection);
  $("set-save").addEventListener("click", saveSettings);
  $("set-intro").addEventListener("click", () => { closeSheet({ restore: false }); startOnboarding(true); });
  $("set-clear-history").addEventListener("click", () => clearHistory($("set-confirm")));
  $("set-reset").addEventListener("click", resetSettings);
  $("about-update").addEventListener("click", checkUpdate);

  // history
  $("hist-clear").addEventListener("click", async () => {
    if (await clearHistory($("hist-confirm"))) { await refreshHistory(); $("hist-close").focus(); }
  });
  $("btn-hist-back").addEventListener("click", openHistory);

  // done: save
  $("btn-save").addEventListener("click", saveOutput);

  // onboarding
  $("ob-next").addEventListener("click", () => (obStep < OB_STEPS - 1 ? obGo(obStep + 1) : finishOnboarding()));
  $("ob-back").addEventListener("click", () => obGo(obStep - 1));
  $("ob-skip").addEventListener("click", finishOnboarding);

  document.addEventListener("keydown", onKeydown);
}

// ---- wiring ----------------------------------------------------------------
$("recheck").addEventListener("click", checkDeps);
$("install-a").addEventListener("click", installDepA);
$("start").addEventListener("click", () => show("input"));
document.querySelectorAll("#srcmode button").forEach((b) =>
  b.addEventListener("click", () => setSource(b.dataset.src)));
$("btn-sample").addEventListener("click", () => runJob("run_example"));
$("btn-run").addEventListener("click", () => runJob("capture"));
$("btn-stop").addEventListener("click", () => {
  runSeq++; runLive = false; clearInterval(jobTimer); stopClock(); show("input");
});
$("btn-new").addEventListener("click", () => show("input"));
$("btn-copy").addEventListener("click", copyOutput);
$("btn-retry").addEventListener("click", () => runJob("capture", true));
$("btn-launch-roblox").addEventListener("click", async () => {
  try { await invoke("launch_roblox", { place: parseInt($("in-id").value.trim() || "0", 10) || 0 }); toast("Launching Roblox…", "success"); }
  catch (e) { toast("Launch failed: " + errText(e), "error"); }
});
$("btn-launch-potassium").addEventListener("click", async () => {
  try { await invoke("launch_potassium"); toast("Launching Potassium…", "success"); }
  catch (e) { toast("Launch failed: " + errText(e), "error"); }
});
$("btn-copy-cmd").addEventListener("click", async () => {
  const btn = $("btn-copy-cmd");
  try { await navigator.clipboard.writeText($("run-cmd").textContent); btn.querySelector(".btn-label").textContent = "Copied"; toast("Command copied", "success"); }
  catch { toast("Copy failed — select it manually", "warning"); }
});
wireFile();
wireRelease();

// Launch: the splash runs the setup checks, then hands off to a ready Setup.
boot();
