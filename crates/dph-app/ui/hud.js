// HUD : dernier résultat, état de l'action en cours.
"use strict";
const T = window.__TAURI__;
const listen = (ev, cb) => T.event.listen(ev, (e) => cb(e.payload));
const $ = (s) => document.querySelector(s);
const fmt = (n) => Number(n).toLocaleString("fr-FR").replace(/ | /g, " ");
const SIZES = { small: 11, normal: 12, large: 15 };
const NAMES = { sell: "Vendre", optimize: "Meilleur lot", sell_all: "Tout vendre", relist: "Remettre une vente",
  relist_all: "Toute la liste", read_test: "Lecture", calibrate_auto: "Calibration" };
let cfg = {};
let hideTimer = null;

function apply() {
  document.documentElement.style.setProperty("--fs", (SIZES[cfg.HUD_SIZE] || 12) + "px");
  document.documentElement.style.setProperty("--op", String(cfg.HUD_OPACITY ?? 0.9));
  document.documentElement.dataset.accent = cfg.ACCENT || "blue";
  $("#hud").className = "hud " + (cfg.HUD_SHAPE || "card");
}

function wake() {
  $("#hud").classList.remove("gone");
  clearTimeout(hideTimer);
  const s = Number(cfg.HUD_AUTOHIDE || 0);
  if (s > 0) hideTimer = setTimeout(() => $("#hud").classList.add("gone"), s * 1000);
}

function countTo(el, end, ms = 380) {
  const start = Number(el.dataset.v || end);
  const t0 = performance.now();
  const step = (t) => {
    const f = Math.min(1, (t - t0) / ms);
    const e = 1 - Math.pow(1 - f, 3);
    el.innerHTML = fmt(Math.round(start + (end - start) * e)) + "<small>k</small>";
    if (f < 1) requestAnimationFrame(step);
  };
  el.dataset.v = end;
  requestAnimationFrame(step);
}

listen("config", (c) => { cfg = c; apply(); });
listen("busy", (b) => {
  if (b.busy) {
    $("#dot").className = "dot busy";
    $("#top").textContent = (NAMES[b.action] || "En cours") + "…";
    wake();
  }
});
listen("result", (p) => {
  const r = p.result;
  $("#dot").className = "dot " + r.level + " pulse";
  $("#top").textContent = (r.hint || NAMES[p.action] || "") + (r.lot ? ` · lot ${r.lot}` : "");
  if (r.new_price != null) countTo($("#price"), r.new_price);
  else { $("#price").textContent = ""; delete $("#price").dataset.v; }
  wake();
});
listen("status", (s) => {
  if (s.paused) { $("#dot").className = "dot warn"; $("#top").textContent = "En pause"; }
});
T.core.invoke("get_state").then((s) => { cfg = s.config; apply(); wake(); });
