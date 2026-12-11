// Dofus Price Helper : logique de la fenêtre principale.
"use strict";

const T = window.__TAURI__;
const invoke = (cmd, args) => T.core.invoke(cmd, args);
const listen = (ev, cb) => T.event.listen(ev, (e) => cb(e.payload));
const win = T.window.getCurrentWindow();

const $ = (s, el = document) => el.querySelector(s);
const $$ = (s, el = document) => [...el.querySelectorAll(s)];
const fmt = (n) => (n === null || n === undefined ? "-" : Number(n).toLocaleString("fr-FR").replace(/ | /g, " "));
const esc = (s) => String(s ?? "").replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));

let cfg = {};
let snapshot = {};
const logLines = [];

const ACCENTS = { blue: "#5b7cfa", violet: "#7c5ce6", green: "#2fa36f", amber: "#d08a1e", pink: "#d9508f", cyan: "#1fa3c2" };

const HOTKEY_LABELS = {
  sell: "Vendre (objet de l'inventaire) ou mettre à jour (vente en cours)",
  sell_all: "Tout vendre : répète la mise en vente tant que c'est sûr",
  optimize: "Meilleur lot (prix par objet le plus haut)",
  relist: "Remettre la vente sélectionnée sous le moins cher",
  relist_all: "Toute la liste (interrupteur dans « Ventes en cours »)",
  pause: "Arrêter le parcours en cours",
  show_zones: "Afficher la calibration",
  cheatsheet: "Afficher les raccourcis",
  hud: "HUD par-dessus le jeu (afficher / cacher)",
  toggle_window: "Afficher / cacher la fenêtre de l'outil",
  quit: "Quitter l'outil",
  calibrate_auto: "Calibration automatique (HDV ouvert, onglet Vente)",
  calibrate_anchor: "Repère : titre « Hôtel de vente » (×2)",
  calibrate_table: "Tableau « Actuellement en vente » (×2)",
  calibrate_qty: "Menu « Quantité » (×2)",
  calibrate_field: "Champ « Prix du lot »",
  calibrate_avg: "Prix moyen (×2)",
  calibrate_count: "Compteur « x/100 lots » (×2)",
  calibrate_modify: "Bouton « Modifier »",
  calibrate_rows: "Lignes de « mes ventes » (×2)",
  calibrate_button: "Bouton « Mettre en vente »",
  calibrate_name: "Nom de l'objet (×2)",
  calibrate_mine: "Prix actuel (secours) (×2)",
};
const HK_GROUPS = {
  "hk-sell": ["sell", "sell_all", "optimize"],
  "hk-sales": ["relist", "relist_all"],
  "hk-misc": ["pause", "hud", "toggle_window", "cheatsheet", "show_zones", "quit"],
  "hk-calib": ["calibrate_auto", "calibrate_anchor", "calibrate_table", "calibrate_qty", "calibrate_field", "calibrate_button",
    "calibrate_avg", "calibrate_count", "calibrate_mine", "calibrate_modify", "calibrate_rows", "calibrate_name"],
};
const ZONES = [
  ["anchor", "Repère HDV", "calibrate_anchor"], ["table", "Tableau des prix", "calibrate_table"],
  ["qty", "Quantité", "calibrate_qty"], ["avg", "Prix moyen", "calibrate_avg"],
  ["price_field", "Champ « Prix du lot »", "calibrate_field"], ["sell_button", "Bouton « Mettre en vente »", "calibrate_button"],
  ["count", "Compteur de lots", "calibrate_count"], ["mine", "Prix actuel", "calibrate_mine"],
  ["modify_button", "Bouton « Modifier »", "calibrate_modify"], ["rows", "Lignes de mes ventes", "calibrate_rows"],
  ["name", "Nom de l'objet", "calibrate_name"],
];
const ACTION_NAMES = { sell: "Vendre", optimize: "Meilleur lot", sell_all: "Tout vendre", relist: "Remettre une vente",
  relist_all: "Toute la liste", read_test: "Test de lecture", calibrate_auto: "Calibration automatique" };

// ------------------------------------------------------------------ navigation
function go(page) {
  $$("#nav a").forEach((a) => {
    const on = a.dataset.page === page;
    a.classList.toggle("active", on);
    if (on) a.setAttribute("aria-current", "page"); else a.removeAttribute("aria-current");
  });
  $$(".page").forEach((p) => p.classList.toggle("active", p.id === "page-" + page));
  $("main").scrollTop = 0;
  if (page === "journal") loadHistory();
}
$$("#nav a").forEach((a, i) => {
  const name = a.querySelector("span").textContent;
  a.href = "#" + a.dataset.page;
  a.title = name + (i < 7 ? `  (Ctrl+${i + 1})` : "");
  a.addEventListener("click", (e) => { e.preventDefault(); go(a.dataset.page); });
});
// Icônes décoratives hors de l'arbre d'accessibilité ; éléments « bouton » activables au clavier.
$$("svg").forEach((s) => { s.setAttribute("aria-hidden", "true"); s.setAttribute("focusable", "false"); });
$$('[role="button"]').forEach((el) => el.addEventListener("keydown", (e) => {
  if (e.key === "Enter" || e.key === " ") { e.preventDefault(); el.click(); }
}));
document.addEventListener("keydown", (e) => {
  if (capturing) return;
  if (e.ctrlKey && !e.altKey && /^Digit[1-7]$/.test(e.code)) {
    const pages = ["home", "prices", "sales", "calibration", "shortcuts", "journal", "options"];
    go(pages[Number(e.code.slice(5)) - 1]);
    e.preventDefault();
  }
});

// ------------------------------------------------------------------ barre de titre
$("#wc-min").onclick = () => win.minimize();
$("#wc-max").onclick = () => win.toggleMaximize();
$("#wc-close").onclick = () => win.close();
$(".topbar .drag").addEventListener("dblclick", () => win.toggleMaximize());
$("#me").onclick = () => go("calibration");
$("#quit").onclick = () => invoke("quit");
$("#btn-journal").onclick = () => go("journal");
$("#see-journal").onclick = () => go("journal");
$("#go-shortcuts").onclick = () => go("shortcuts");
$("#btn-hud").onclick = () => invoke("toggle_hud");

// ------------------------------------------------------------------ apparence
function applyLook() {
  const accent = ACCENTS[cfg.ACCENT] || ACCENTS.blue;
  document.documentElement.style.setProperty("--accent", accent);
  document.body.style.setProperty("--glass-alpha", String((cfg.GLASS_OPACITY ?? 0.6) * 0.6));
  document.body.classList.toggle("no-anim", cfg.ANIMATIONS === false);
}
function setGlass(mode) {
  document.body.classList.toggle("no-glass", mode === "none");
}

function buildAccents() {
  const box = $("#accents");
  box.innerHTML = "";
  for (const [name, color] of Object.entries(ACCENTS)) {
    const b = document.createElement("button");
    b.style.background = color;
    b.title = { blue: "Bleu", violet: "Violet", green: "Vert", amber: "Ambre", pink: "Rose", cyan: "Cyan" }[name];
    b.classList.toggle("on", cfg.ACCENT === name);
    b.onclick = () => save({ ACCENT: name });
    box.appendChild(b);
  }
}

// ------------------------------------------------------------------ réglages liés (data-key)
let saveTimer = null;
let pending = {};
function save(patch, now = true) {
  Object.assign(pending, patch);
  clearTimeout(saveTimer);
  const flush = async () => {
    const p = pending;
    pending = {};
    try {
      cfg = await invoke("set_config", { patch: p });
      render();
    } catch (e) {
      toast(String(e), "error");
    }
  };
  if (now) flush();
  else saveTimer = setTimeout(flush, 400);
}

function bindSettings() {
  for (const el of $$("[data-key]")) {
    const key = el.dataset.key;
    if (el.classList.contains("seg")) {
      $$("button", el).forEach((b) => (b.onclick = () => save({ [key]: b.dataset.v })));
    } else if (el.type === "checkbox") {
      el.onchange = () => save({ [key]: el.checked });
    } else if (el.type === "range") {
      el.oninput = () => {
        cfg[key] = Number(el.value);
        applyLook();
        save({ [key]: Number(el.value) }, false);
      };
    } else if (el.tagName === "SELECT") {
      el.onchange = () => save({ [key]: "num" in el.dataset ? Number(el.value) : el.value });
    } else if (el.type === "number") {
      el.onchange = () => {
        if (el.value === "") return;
        const scale = Number(el.dataset.scale || 1);
        save({ [key]: Number(el.value) / scale });
      };
    } else {
      el.onchange = () => save({ [key]: el.value.trim() });
    }
  }
}

function renderSettings() {
  for (const el of $$("[data-key]")) {
    const v = cfg[el.dataset.key];
    if (el.classList.contains("seg")) {
      $$("button", el).forEach((b) => b.classList.toggle("on", b.dataset.v === v));
    } else if (el.type === "checkbox") {
      el.checked = !!v;
    } else if (document.activeElement !== el) {
      const scale = Number(el.dataset.scale || 1);
      el.value = v === null || v === undefined ? "" : el.type === "number" ? +(v * scale).toFixed(4) : v;
    }
  }
}

// ------------------------------------------------------------------ raccourcis
let capturing = null;

function comboFromEvent(e) {
  const mods = [];
  if (e.ctrlKey) mods.push("ctrl");
  if (e.altKey) mods.push("alt");
  if (e.shiftKey) mods.push("shift");
  if (["Control", "Alt", "Shift", "Meta", "AltGraph"].includes(e.key)) return null;
  let k;
  if (e.key === "Escape" && !mods.length) return "esc";
  if (/^F\d{1,2}$/.test(e.key)) k = e.key.toLowerCase();
  else if (/^Key[A-Z]$/.test(e.code) && e.key.length === 1 && /\p{L}/u.test(e.key)) k = e.key.toLowerCase();
  else if (/^Digit\d$/.test(e.code)) k = e.code.slice(5);
  else if (/^Numpad\d$/.test(e.code)) k = e.code.slice(6);
  else {
    const named = { Insert: "insert", Home: "home", PageUp: "page up", PageDown: "page down", Pause: "pause", ScrollLock: "scroll lock",
      Delete: "delete", End: "end", Enter: "enter", Backspace: "backspace", Tab: "tab", " ": "space", ArrowLeft: "left",
      ArrowRight: "right", ArrowUp: "up", ArrowDown: "down", NumpadMultiply: "*" };
    k = named[e.key] || named[e.code] || (e.key.length === 1 ? e.key.toLowerCase() : null);
  }
  return k ? [...mods, k].join("+") : null;
}

async function startCapture(name, btn) {
  if (capturing) return;
  capturing = { name, btn };
  btn.textContent = "En attente…";
  btn.classList.add("capturing");
  await invoke("hotkey_capture", { name, combo: null });
}

document.addEventListener("keydown", async (e) => {
  if (!capturing) return;
  e.preventDefault();
  e.stopPropagation();
  const combo = comboFromEvent(e);
  if (!combo) return;
  const { name, btn } = capturing;
  capturing = null;
  btn.textContent = "Changer";
  btn.classList.remove("capturing");
  try {
    const res = await invoke("hotkey_capture", { name, combo });
    if (res) {
      cfg = res;
      render();
      toast(`« ${HOTKEY_LABELS[name]} » : ${combo.toUpperCase()}`, "ok");
    }
  } catch (err) {
    toast(String(err), "error");
  }
}, true);

function renderHotkeys() {
  const hk = cfg.HOTKEYS || {};
  for (const [box, names] of Object.entries(HK_GROUPS)) {
    const el = document.getElementById(box);
    el.innerHTML = "";
    for (const n of names) {
      if (!(n in hk)) continue;
      const row = document.createElement("div");
      row.className = "hk";
      row.innerHTML = `<span class="kbd">${esc((hk[n] || "-").toUpperCase())}</span><span>${esc(HOTKEY_LABELS[n] || n)}</span>`;
      const b = document.createElement("button");
      b.className = "btn small";
      b.textContent = "Changer";
      b.onclick = () => startCapture(n, b);
      row.appendChild(b);
      el.appendChild(row);
    }
  }
  $$("[data-hk]").forEach((k) => (k.textContent = (hk[k.dataset.hk] || "-").toUpperCase()));
}
$("#hk-reset").onclick = async () => {
  cfg = await invoke("reset_hotkeys");
  render();
  toast("Raccourcis par défaut rétablis.", "ok");
};
let paused = false;
async function setPaused(v) {
  paused = v;
  await invoke("set_paused", { paused });
  renderPaused();
}
$("#hk-pause").onclick = () => setPaused(!paused);
$("#pause-switch").onchange = (e) => setPaused(e.target.checked);
function renderPaused() {
  $("#hk-pause").textContent = paused ? "Réactiver" : "Mettre en pause";
  $("#pause-switch").checked = paused;
  $("#me-sub").textContent = paused ? "Raccourcis en pause" : "Profil actif";
}

// ------------------------------------------------------------------ calibration & profils
function renderZones() {
  const cal = snapshot.calibrated || {};
  const hk = cfg.HOTKEYS || {};
  $("#zones").innerHTML = ZONES.map(([k, label, h]) => `
    <div class="zone ${cal[k] ? "set" : ""}">
      <div class="chk">${cal[k] ? '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3"><path d="M5 12l5 5 9-10"/></svg>' : ""}</div>
      <div class="name">${esc(label)}<small>${cal[k] ? "Calibré" : "Non calibré"}</small></div>
      <span class="kbd">${esc((hk[h] || "-").toUpperCase())}</span>
    </div>`).join("");
}

function renderProfiles() {
  const sel = $("#profile-select");
  sel.innerHTML = (snapshot.profiles || []).map((p) => `<option ${p === cfg.PROFILE ? "selected" : ""}>${esc(p)}</option>`).join("");
  $("#profile-name").textContent = cfg.PROFILE || "Principal";
  $("#me-av").textContent = (cfg.PROFILE || "P").trim().charAt(0).toUpperCase();
}
async function profileOp(op, name, newName) {
  try {
    snapshot = await invoke("profile", { op, name, newName });
    cfg = snapshot.config;
    render();
  } catch (e) {
    toast(String(e), "error");
  }
}
$("#profile-select").onchange = (e) => profileOp("switch", e.target.value);
$("#profile-add").onclick = () => {
  const n = $("#profile-new").value.trim();
  if (n) profileOp("new", n).then(() => ($("#profile-new").value = ""));
};
$("#profile-rename").onclick = () => {
  const n = $("#profile-new").value.trim();
  if (n) profileOp("rename", cfg.PROFILE, n).then(() => ($("#profile-new").value = ""));
};
$("#profile-del").onclick = () => profileOp("delete", cfg.PROFILE);

// ------------------------------------------------------------------ actions
$$("[data-action]").forEach((b) => (b.onclick = () => invoke("run_action", { action: b.dataset.action })));
$("#btn-stop").onclick = () => invoke("stop");

function setBusy(busy, action) {
  const p = $("#st-busy");
  p.className = "pill " + (busy ? "busy" : "ok");
  $("span", p).textContent = busy ? (ACTION_NAMES[action] || "En cours") + "…" : "Prêt";
  $("#btn-stop").classList.toggle("hidden", !busy || !["sell_all", "relist_all"].includes(action));
  const prog = $("#loop-progress");
  if (busy && ["sell_all", "relist_all"].includes(action)) {
    prog.classList.remove("hidden");
    prog.classList.add("indeterminate");
  } else if (!busy) {
    prog.classList.add("hidden");
  }
}

function showResult(p) {
  const r = p.result;
  const lvl = r.level;
  let html = `<div class="result">`;
  if (r.new_price != null) {
    html += `<div class="big">${fmt(r.new_price)}<small>k</small></div>`;
    if (r.old_price != null && r.old_price !== r.new_price) html += `<div class="from">${fmt(r.old_price)}</div>`;
  }
  html += `<span class="badge ${lvl}">${lvl === "ok" ? "OK" : lvl === "warn" ? "Attention" : "Erreur"}</span>`;
  if (r.lot) html += `<span class="pill">Lot ${fmt(r.lot)}</span>`;
  html += `<div class="msg">${esc(ACTION_NAMES[p.action] || p.action)} · ${esc(p.at)} · ${esc(r.message)}</div></div>`;
  $("#last-result").innerHTML = html;
  recent.unshift(p);
  if (recent.length > 6) recent.pop();
  renderRecent();
  refreshStats();
  addLog({ at: p.at, level: lvl, text: r.message });
  for (const c of r.changes || []) addLog({ at: p.at, level: c.modified ? "ok" : "warn", text: "   " + changeText(c) });
  if (r.summary || (r.changes && r.changes.length)) renderChanges(r);
  if (lvl === "error" && document.hidden) toast(r.message, "error");
}

const recent = [];
const TONE = { ok: "green", warn: "yellow", error: "red" };
function renderRecent() {
  if (!recent.length) return;
  $("#recent").innerHTML = recent.map((p) => {
    const r = p.result;
    const title = r.new_price != null ? `${fmt(r.new_price)} k${r.lot ? " · lot " + fmt(r.lot) : ""}` : (r.hint || ACTION_NAMES[p.action] || p.action);
    const badge = r.level === "ok" ? "OK" : r.level === "warn" ? "Attention" : "Erreur";
    return `<div class="item tone ${TONE[r.level] || "blue"}">
      <div class="meta"><span>${esc(p.at)} · ${esc(ACTION_NAMES[p.action] || p.action)}</span><span class="badge ${r.level}">${badge}</span></div>
      <b>${esc(title)}</b><p>${esc(r.message)}</p></div>`;
  }).join("");
}

const QUICK = [
  ["sell", "Vendre", "Juste sous le moins cher, ou met à jour la vente sélectionnée."],
  ["optimize", "Meilleur lot", "Choisit le lot au prix par objet le plus haut."],
  ["sell_all", "Tout vendre", "Répète la mise en vente tant que c'est sûr."],
  ["relist", "Remettre une vente", "Repasse la vente sélectionnée sous le prix le plus bas."],
  ["relist_all", "Toute la liste", "Parcourt toutes les ventes en cours une à une."],
];
function renderQuick() {
  const hk = cfg.HOTKEYS || {};
  $("#quick").innerHTML = QUICK.map(([a, name, desc]) => {
    const on = a !== "relist_all" || cfg.RELIST_AUTO;
    return `<button class="item" data-quick="${a}">
      <div class="meta"><kbd>${esc((hk[a] || "-").toUpperCase())}</kbd><span class="badge ${on ? "ok" : "off"}">${on ? "Actif" : "Désactivé"}</span></div>
      <b>${esc(name)}</b><p>${esc(desc)}</p></button>`;
  }).join("");
  $$("[data-quick]").forEach((b) => (b.onclick = () => {
    const a = b.dataset.quick;
    if (a === "relist_all" && !cfg.RELIST_AUTO) return go("sales");
    invoke("run_action", { action: a });
  }));
}

async function refreshStats() {
  const s = await invoke("stats");
  if (!s) return;
  $("#s-sold").textContent = fmt(s.sold);
  $("#s-relist").textContent = fmt(s.relisted);
  $("#s-kamas").textContent = s.kamas >= 1e6 ? (s.kamas / 1e6).toFixed(1).replace(".", ",") + " M" : fmt(s.kamas);
  $("#s-fast").textContent = s.fast_pct == null ? "-" : s.fast_pct + " %";
}

function changeText(c) {
  const lot = c.lot ? `lot ${c.lot}` : "lot ?";
  if (c.modified && c.old && c.new) {
    const pct = (((c.new - c.old) / c.old) * 100).toFixed(1).replace(".", ",");
    return `ligne ${c.row} · ${lot} : ${fmt(c.old)} → ${fmt(c.new)} (${pct > 0 ? "+" : ""}${pct} %)`;
  }
  return `ligne ${c.row} · ${lot} : non modifiée (${c.note})`;
}

function renderChanges(r) {
  const s = r.summary;
  let html = "";
  if (s) html += `<p class="sub">${s.seen} vue(s) · ${s.changed} modifiée(s) · ${s.same} déjà bien placée(s) · ${s.bad} à revoir · ${s.seconds.toFixed(0)} s${s.stop ? " · " + esc(s.stop) : ""}</p>`;
  if (r.changes && r.changes.length) {
    html += `<div class="table-wrap"><table class="data"><tr><th>Ligne</th><th>Lot</th><th class="num">Avant</th><th class="num">Après</th><th>Note</th></tr>`;
    for (const c of r.changes) html += `<tr><td>${c.row}</td><td>${c.lot ?? "?"}</td><td class="num">${fmt(c.old)}</td><td class="num">${c.modified ? fmt(c.new) : "-"}</td><td>${esc(c.modified ? "" : c.note)}</td></tr>`;
    html += `</table></div>`;
  }
  $("#changes").innerHTML = html || '<p class="empty">Aucune vente modifiée.</p>';
}

function showReading(p) {
  let html = `<p class="sub">${esc(p.at)} · lecture ${esc(p.engine || "?")} · quantité ${p.selected ?? "non lue"} · prix moyen ${p.avg ? fmt(p.avg) : "non lu"}${p.mine != null ? " · prix actuel " + fmt(p.mine) : ""}${p.listed ? ` · ${p.listed[0]}/${p.listed[1]} lots` : ""}</p>`;
  if (p.rows.length) {
    html += `<div class="table-wrap"><table class="data"><tr><th>Lot</th><th class="num">Moins cher</th><th class="num">Confiance</th><th class="num">Prix proposé</th></tr>`;
    for (const r of p.rows) html += `<tr><td>${fmt(r.lot)}</td><td class="num">${fmt(r.value)}</td><td class="num">${r.confidence >= 0 ? r.confidence.toFixed(0) : "-"}</td><td class="num">${fmt(r.new)}${r.floor ? ` <span class="badge warn">plancher ${fmt(r.floor)}</span>` : ""}</td></tr>`;
    html += `</table></div>`;
  } else html += `<p class="empty">Aucun prix lu : la calibration du tableau est à vérifier.</p>`;
  $("#reading").innerHTML = html;
  const body = $("#drawer-body");
  body.insertAdjacentHTML("beforeend", `<div class="bubble me">Lire l'écran · ${esc(p.at)}</div><div class="bubble">${html}</div>`);
  body.scrollTop = body.scrollHeight;
}

function showCalibration(p) {
  const found = (p.found || []).join(", ") || "aucune";
  const missing = (p.missing || []).length ? `<br>Manquantes : ${esc(p.missing.join(", "))}` : "";
  $("#calib-result").innerHTML = `<div class="callout ${p.ok ? "info" : "err"}"><div><b>${esc(p.message)}</b><br>Zones placées : ${esc(found)}${missing}<br><small>Échelle ${(p.scale * 100).toFixed(0)} % · score ${(p.score * 100).toFixed(0)} %</small></div></div>`;
  refresh();
}

// ------------------------------------------------------------------ journal
function addLog(line) {
  logLines.push(line);
  if (logLines.length > 500) logLines.shift();
  renderLog();
}
function renderLog() {
  const row = (l) => `<div class="l"><span class="t">${esc(l.at)}</span><span class="${esc(l.level)}">${esc(l.text)}</span></div>`;
  $("#full-log").innerHTML = logLines.length ? logLines.slice().reverse().map(row).join("") : '<p class="empty">Rien pour l\'instant.</p>';
}
$("#log-clear").onclick = () => {
  logLines.length = 0;
  renderLog();
};
$("#open-data").onclick = () => invoke("open_data_dir");

async function loadHistory() {
  const h = await invoke("history", { limit: 150 });
  if (!h.rows.length) {
    $("#history").innerHTML = '<p class="empty">Aucun prix enregistré.</p>';
    return;
  }
  const cols = h.header.slice(0, 9);
  $("#history").innerHTML = `<table class="data"><tr>${cols.map((c) => `<th>${esc(c)}</th>`).join("")}</tr>${h.rows
    .map((r) => `<tr>${cols.map((_, i) => `<td>${esc(r[i] ?? "")}</td>`).join("")}</tr>`)
    .join("")}</table>`;
}

// ------------------------------------------------------------------ aperçu du prix
async function preview() {
  const v = Number($("#pv-in").value);
  $("#pv-out").textContent = v > 0 ? fmt(await invoke("preview_price", { price: v })) + " k" : "-";
}
$("#pv-in").oninput = preview;

// ------------------------------------------------------------------ statut du jeu
function showStatus(s) {
  const g = $("#st-game");
  g.className = "pill " + (!s.watched ? "" : s.found ? (s.focus ? "ok" : "warn") : "err");
  $("span", g).textContent = !s.watched ? "Jeu : non surveillé" : s.found ? (s.focus ? "Jeu actif" : "Jeu en arrière-plan") : "Jeu introuvable";
  const h = $("#st-panel");
  const names = { sell: "HDV : vente", relist: "HDV : mes ventes" };
  h.className = "pill " + (s.panel ? "ok" : "");
  $("span", h).textContent = s.panel ? names[s.panel] || "HDV ouvert" : "HDV fermé";
  if (s.paused !== undefined && s.paused !== paused) {
    paused = s.paused;
    renderPaused();
  }
}

// ------------------------------------------------------------------ notifications
function toast(text, level = "info") {
  const t = document.createElement("div");
  t.className = "toast " + level;
  t.innerHTML = `<i></i><div>${esc(text)}</div>`;
  $("#toasts").appendChild(t);
  setTimeout(() => t.remove(), 4200);
}

// ------------------------------------------------------------------ rendu
function render() {
  applyLook();
  renderSettings();
  renderHotkeys();
  renderZones();
  renderProfiles();
  buildAccents();
  renderQuick();
  preview();
}

async function refresh() {
  snapshot = await invoke("get_state");
  cfg = snapshot.config;
  render();
}

// ------------------------------------------------------------------ tiroir de lecture
let drawerReturn = null;
function openDrawer() {
  const d = $("#drawer");
  if (!d.classList.contains("open")) drawerReturn = document.activeElement;
  d.classList.add("open");
  d.setAttribute("aria-hidden", "false");
  d.inert = false;
  $("#drawer-close").focus();
}
function closeDrawer() {
  const d = $("#drawer");
  if (!d.classList.contains("open")) return;
  d.classList.remove("open");
  d.setAttribute("aria-hidden", "true");
  d.inert = true;
  if (drawerReturn && drawerReturn.focus) drawerReturn.focus();
}
$("#btn-read").onclick = () => {
  openDrawer();
  invoke("run_action", { action: "read_test" });
};
$("#drawer-close").onclick = closeDrawer;

// ------------------------------------------------------------------ recherche
const PAGE_NAMES = { home: "Accueil", prices: "Prix", sales: "Ventes en cours", calibration: "Calibration", shortcuts: "Raccourcis", journal: "Journal", options: "Options" };
function searchIndex() {
  const out = Object.entries(PAGE_NAMES).map(([id, n]) => ({ label: n, where: "Page", page: id }));
  for (const f of $$(".page .field")) {
    const lbl = f.querySelector(".lbl");
    const label = (lbl.childNodes[0]?.textContent || lbl.textContent).trim();
    const page = f.closest(".page").id.slice(5);
    out.push({ label, where: PAGE_NAMES[page], page, el: f });
  }
  for (const v of Object.values(HOTKEY_LABELS)) out.push({ label: v, where: "Raccourcis", page: "shortcuts" });
  return out;
}
const norm = (t) => t.toLowerCase().normalize("NFD").replace(/\p{M}/gu, "");
let hits = [];
let sel = 0;
function runSearch() {
  const q = norm($("#search").value.trim());
  const box = $("#search-results");
  if (!q) {
    box.classList.remove("open");
    return;
  }
  hits = searchIndex().filter((h) => norm(h.label).includes(q)).slice(0, 8);
  sel = 0;
  box.innerHTML = hits.length
    ? hits.map((h, i) => `<a data-i="${i}" class="${i === 0 ? "sel" : ""}">${esc(h.label)}<small>${esc(h.where)}</small></a>`).join("")
    : '<p class="empty" style="padding:8px 10px">Aucun résultat.</p>';
  box.classList.add("open");
  $$("a", box).forEach((a) => (a.onmousedown = () => pick(Number(a.dataset.i))));
}
function pick(i) {
  const h = hits[i];
  if (!h) return;
  go(h.page);
  $("#search").value = "";
  $("#search-results").classList.remove("open");
  $("#search").blur();
  if (h.el) {
    setTimeout(() => h.el.scrollIntoView({ block: "center", behavior: "smooth" }), 60);
    h.el.classList.add("flash");
    setTimeout(() => h.el.classList.remove("flash"), 1400);
  }
}
$("#search").addEventListener("input", runSearch);
$("#search").addEventListener("blur", () => setTimeout(() => $("#search-results").classList.remove("open"), 120));
$("#search").addEventListener("keydown", (e) => {
  const n = hits.length;
  if (e.key === "ArrowDown" || e.key === "ArrowUp") {
    e.preventDefault();
    sel = (sel + (e.key === "ArrowDown" ? 1 : n - 1)) % Math.max(n, 1);
    $$("#search-results a").forEach((a, i) => a.classList.toggle("sel", i === sel));
  } else if (e.key === "Enter") pick(sel);
  else if (e.key === "Escape") {
    $("#search").value = "";
    runSearch();
    $("#search").blur();
  }
});
document.addEventListener("keydown", (e) => {
  if (capturing) return;
  if (e.ctrlKey && !e.altKey && e.key.toLowerCase() === "f") {
    e.preventDefault();
    $("#search").focus();
  }
  if (e.key === "Escape") closeDrawer();
});

(async function init() {
  bindSettings();
  await refresh();
  $("#version").textContent = "v" + snapshot.version;
  paused = snapshot.paused;
  renderPaused();
  setBusy(snapshot.busy, null);
  refreshStats();
  setInterval(refreshStats, 15000);
  if (!snapshot.tesseract.ok || snapshot.tesseract.warn) {
    const w = $("#tess-warn");
    w.textContent = snapshot.tesseract.warn || "Tesseract introuvable.";
    w.className = "callout " + (snapshot.tesseract.ok ? "warn" : "err");
  }
  setGlass(await invoke("set_glass"));
  listen("glass", setGlass);
  listen("config", (c) => {
    cfg = c;
    invoke("get_state").then((s) => {
      snapshot = s;
      render();
    });
  });
  listen("busy", (b) => setBusy(b.busy, b.action));
  listen("result", showResult);
  listen("row", (r) => addLog({ at: new Date().toLocaleTimeString("fr-FR"), level: r.level, text: r.message }));
  listen("loop", (p) => {
    const prog = $("#loop-progress");
    if (p.total) {
      prog.classList.remove("indeterminate");
      $("div", prog).style.width = Math.min(100, (p.done / p.total) * 100) + "%";
    }
    if (p.finished) prog.classList.add("hidden");
  });
  listen("log", addLog);
  listen("reading", showReading);
  listen("calibration", showCalibration);
  listen("status", showStatus);
  listen("nav", go);
})();
