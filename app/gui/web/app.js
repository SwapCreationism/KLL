// KLL GUI logic — event-driven, no polling loop. Calls the Tauri `capture`
// command (kll-core pipeline) and renders the result. The lift is server-side;
// this only shows what the backend returns.
const invoke = (cmd, args) =>
  (window.__TAURI__?.core?.invoke ?? window.__TAURI__?.invoke)(cmd, args);

const screens = ["target", "progress", "results"];
function show(name) {
  for (const s of screens)
    document.getElementById("screen-" + s).classList.toggle("active", s === name);
}
function markStep(step, state) {
  const li = document.querySelector(`.steps li[data-step="${step}"]`);
  if (li) li.className = state || "";
}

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
  // Outcome is tagged by `status` (serde): lifted_in_sandbox | inconclusive |
  // blocked | lifted | error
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

document.getElementById("go").addEventListener("click", runCapture);
document.getElementById("again").addEventListener("click", () => show("target"));
