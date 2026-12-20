// KLL GUI logic — event-driven, no polling loop. Launch runs the prereq check
// (Fishstrap + Potassium); capture calls the Tauri `capture` command (kll-core
// pipeline). The lift is server-side; this only shows what the backend returns.
const invoke = (cmd, args) =>
  (window.__TAURI__?.core?.invoke ?? window.__TAURI__?.invoke)?.(cmd, args);

const screens = ["setup", "target", "progress", "results"];
function show(name) {
  for (const s of screens)
    document.getElementById("screen-" + s).classList.toggle("active", s === name);
}
function markStep(step, state) {
  const li = document.querySelector(`.steps li[data-step="${step}"]`);
  if (li) li.className = state || "";
}

// ---- Setup / prereqs (runs at launch) ----
function setCheck(id, state, text) {
  const li = document.getElementById(id);
  if (!li) return;
  li.className = state; // ok | bad | checking
  li.querySelector(".cstate").textContent = text;
}

async function checkPrereqs() {
  const note = document.getElementById("setup-note");
  const cont = document.getElementById("continue");
  const installBtn = document.getElementById("install-fishstrap");
  setCheck("chk-fishstrap", "checking", "checking…");
  setCheck("chk-potassium", "checking", "checking…");
  note.textContent = "";
  installBtn.hidden = true;
  cont.disabled = true;

  const fail = (msg) => {
    setCheck("chk-fishstrap", "bad", "unknown");
    setCheck("chk-potassium", "bad", "unknown");
    note.textContent = msg;
  };
  if (!window.__TAURI__) {
    // opened outside the app (plain browser) — the Tauri bridge isn't present
    fail("Run the KLL app to check your setup (no Tauri bridge here).");
    return;
  }
  let r;
  try {
    r = await invoke("check_prereqs");
  } catch (e) {
    fail("check failed: " + e);
    return;
  }
  if (!r) {
    fail("check returned nothing — the backend bridge may be unavailable.");
    return;
  }

  // Fishstrap
  if (r.fishstrap) {
    setCheck("chk-fishstrap", "ok", "installed");
  } else {
    setCheck("chk-fishstrap", "bad", "not installed");
    installBtn.hidden = false;
  }

  // Potassium (fingerprint-only; no public installer)
  if (r.potassium?.found) {
    setCheck("chk-potassium", "ok", "found");
    cont.disabled = false;
  } else if (r.potassium?.weak) {
    setCheck("chk-potassium", "bad", "weak match");
    note.textContent = "A Potassium data dir was found but didn't fingerprint cleanly. Open Potassium once, then Re-check.";
  } else {
    setCheck("chk-potassium", "bad", "not found");
    note.textContent = "Potassium has no public installer — install it yourself, open it once, then Re-check. Capture needs it.";
  }
}

async function installFishstrap() {
  const note = document.getElementById("setup-note");
  note.textContent = "Downloading and running the Fishstrap installer…";
  try {
    const path = await invoke("install_fishstrap");
    note.textContent = "Fishstrap installed: " + path;
  } catch (e) {
    note.textContent = "install failed: " + e;
  }
  checkPrereqs();
}

// ---- Capture ----
async function runCapture() {
  const target = document.getElementById("target").value.trim();
  if (!target) return;
  const place = parseInt(document.getElementById("place").value.trim() || "0", 10) || 0;

  show("progress");
  for (const s of ["prescreen", "capture", "scrub", "upload", "lift"]) markStep(s, "");
  markStep("prescreen", "active");
  document.getElementById("progress-note").textContent = "";

  let outcome;
  try {
    outcome = await invoke("capture", { target, place });
  } catch (e) {
    document.getElementById("progress-note").textContent = "error: " + e;
    return;
  }
  renderResult(outcome);
}

function renderResult(o) {
  const statusEl = document.getElementById("result-status");
  const srcEl = document.getElementById("result-source");
  srcEl.textContent = "";
  switch (o?.status) {
    case "lifted":
      ["prescreen", "capture", "scrub", "upload", "lift"].forEach((s) => markStep(s, "done"));
      statusEl.textContent = `Lifted (tier ${o.tier}) — ${o.result?.summary ?? ""}`;
      srcEl.textContent = o.result?.source ?? "";
      break;
    case "lifted_in_sandbox":
      statusEl.textContent = "Lifted in sandbox (no executor needed).";
      break;
    case "blocked":
      markStep("capture", "warn");
      statusEl.textContent = "Blocked: " + (o.Blocked ?? o.message ?? "no local Potassium bridge");
      break;
    case "inconclusive":
      statusEl.textContent = "Inconclusive — the sandbox neither lifted nor hit a clear gate.";
      break;
    case "error":
      markStep("scrub", "warn");
      statusEl.textContent = "Error: " + (o.Error ?? o.message ?? "see logs");
      break;
    default:
      statusEl.textContent = "Unexpected result: " + JSON.stringify(o);
  }
  show("results");
}

document.getElementById("recheck").addEventListener("click", checkPrereqs);
document.getElementById("install-fishstrap").addEventListener("click", installFishstrap);
document.getElementById("continue").addEventListener("click", () => show("target"));
async function runExample() {
  show("progress");
  for (const s of ["prescreen", "capture", "scrub", "upload", "lift"]) markStep(s, "");
  document.getElementById("progress-note").textContent = "bundled example — offline demo";
  try {
    renderResult(await invoke("run_example"));
  } catch (e) {
    document.getElementById("progress-note").textContent = "error: " + e;
  }
}

document.getElementById("example").addEventListener("click", runExample);
document.getElementById("go").addEventListener("click", runCapture);
document.getElementById("again").addEventListener("click", () => show("target"));

// Launch: run setup immediately.
checkPrereqs();
