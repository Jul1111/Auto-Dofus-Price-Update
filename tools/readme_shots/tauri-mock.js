// Faux window.__TAURI__ pour les captures de docs/img (tools/readme_shots/shots.sh) : l'interface
// réelle avec des données d'exemple, sans le moteur. Aucune action réelle, rien ne touche au jeu.
// Paramètres de l'adresse : ?upd=1 (mise à jour disponible), ?kind=portable, ?mode=cinema, ?empty=1.
(function(){
  const q = new URLSearchParams(location.search);
  const L = {};
  const emit = (ev, p) => (L[ev] || []).forEach((f) => f({ payload: p }));
  const HK = {sell:"f1",sell_all:"f2",optimize:"f4",calibrate_table:"ctrl+alt+f1",calibrate_qty:"ctrl+alt+f2",calibrate_field:"ctrl+alt+f3",calibrate_button:"ctrl+alt+f4",calibrate_avg:"ctrl+alt+f5",calibrate_count:"ctrl+alt+f6",relist:"f3",relist_all:"ctrl+f3",calibrate_mine:"ctrl+alt+f7",calibrate_modify:"ctrl+alt+f8",calibrate_rows:"ctrl+alt+f9",calibrate_anchor:"ctrl+alt+f10",calibrate_name:"ctrl+alt+f11",calibrate_auto:"ctrl+alt+f12",show_zones:"ctrl+alt+v",pause:"ctrl+alt+p",cheatsheet:"ctrl+alt+h",hud:"ctrl+alt+u",toggle_window:"ctrl+alt+o",quit:"ctrl+alt+q"};
  let cfg = {UNDERCUT_MODE:"fixed",UNDERCUT_VALUE:1,MIN_PRICE:1,ROUNDING:"none",TIE_TOLERANCE:0.01,MIN_CONFIDENCE:60,MAX_RATIO:5,OWN_PRICE_TTL:1800,FLOOR_MODE:"floor",FLOOR_RATIO:0.7,
    AUTO_PASTE:false,CLICK_FIELD:false,INPUT_METHOD:"paste",CLEAR_METHOD:"backspace",RESTORE_CLIPBOARD:true,SMART_F1:true,AUTO_VALIDATE:false,VERIFY_BEFORE_ENTER:true,
    SELL_ALL_MAX:20,SELL_ALL_DELAY:0.6,VERIFY_COUNT:true,RELIST_AUTO:false,RELIST_MAX:400,RELIST_DELAY:0.5,RELIST_CONFIRM_ENTER:true,RELIST_SUMMARY:true,
    UI_STYLE:q.get("mode")==="cinema"?"glass":"classic",THEME:q.get("tone")==="auto"?"auto":"dark",ACCENT:q.get("accent")||"amber",UI_SCALE:1,ANIMATIONS:true,
    HUD:true,HUD_SIZE:"normal",HUD_SHAPE:"card",HUD_CONTENT:"both",HUD_OPACITY:0.9,HUD_AUTOHIDE:0,HUD_HISTORY:true,
    REQUIRE_FOCUS:true,WINDOW_PROCESS:"dofus",WINDOW_TITLE:" - Release",ALWAYS_ON_TOP:true,TRAY:true,TRAY_MINIMIZE:true,FAST_DIGITS:true,AUTO_RECALIBRATE:true,AUTO_PROFILE:true,
    PROFILE:"Principal",PROFILE_COLORS:{},HOTKEYS:HK};
  let profiles = ["Principal","Mule Cra","Portable"], paused = q.get("paused")==="1";
  const empty = q.get("empty")==="1";
  const cal = {table:true,qty:true,avg:true,count:true,mine:false,anchor:true,name:true,price_field:true,sell_button:true,modify_button:true,rows:true};
  const header = ["ts","datetime","action","lot","selected_qty","read_price","confidence","new_price","status","mode","value","rounding","item"];
  const rows = empty ? [] : [
    ["1","2026-12-12 14:32:05","sell","100","100","3390","94","3389","pasted","fixed","1","none","Laine de Bouftou"],
    ["1","2026-12-12 14:31:10","sell","100","100","12450","97","12449","pasted","fixed","1","none","Bois de Frêne"],
    ["1","2026-12-12 14:29:40","relist","10","10","1200","92","1199","ok","fixed","1","none","Cuir de Bouftou"],
    ["1","2026-12-12 14:27:02","copy","100","100","2210","90","2209","copied","fixed","1","none","Plume de Tofu"],
    ["1","2026-12-12 14:26:30","read","10","10","","41","","suspect","fixed","1","none","Scalp de Pissenlit"],
    ["1","2026-12-12 14:20:12","relist","100","100","8900","95","8899","not_validated","fixed","1","none","Minerai de Fer"],
    ["1","2026-12-12 14:12:12","observe","100","100","8900","95","8899","cheapest","fixed","1","none","Minerai de Fer"]];
  const snap = () => ({version:"2.0.0",config:cfg,profiles,profile:cfg.PROFILE,tesseract:{ok:q.get("tess")!=="0",warn:q.get("tess")==="0"?"Tesseract introuvable : installez-le pour la lecture de secours.":null},busy:false,paused,calibrated:cal,data_dir:String.raw`C:\Users\Vous\AppData\Roaming\Dofus Price Helper`,config_path:String.raw`C:\Users\Vous\AppData\Roaming\Dofus Price Helper\dofus_price_helper_config.json`, install_kind: q.get("kind")||"installer", update: q.get("upd")==="1" ? UPD : null});
  const UPD = {tag:"v2.1.0",page_url:"https://github.com/Jul1111/Auto-Dofus-Price-Update/releases/tag/v2.1.0",notes:"## Nouveautés\n- Mise à jour en un clic depuis l'outil\n- Lecture plus rapide sur les écrans 4K\n\n## Corrections\n- Le HUD revient à l'écran après avoir débranché un moniteur",kind:q.get("kind")||"installer",installable:true,size:9123456};
  const lum = parseFloat(q.get("lum")||"0.12");
  const handlers = {
    get_state: () => snap(),
    set_config: ({patch}) => { cfg = Object.assign({}, cfg, patch); setTimeout(()=>emit("config", cfg), 10); return cfg; },
    stats: () => empty ? {sold:0,relisted:0,kamas:0,fast_pct:null} : {sold:37,relisted:12,kamas:1284500,fast_pct:98},
    history: ({limit}) => ({header, rows: rows.slice(0, limit||200)}),
    preview_price: ({price}) => { let p = cfg.UNDERCUT_MODE==="percent" ? Math.floor(price*(1-cfg.UNDERCUT_VALUE/100)) : price - cfg.UNDERCUT_VALUE; if (cfg.ROUNDING==="down_10") p=Math.floor(p/10)*10; return Math.max(p, cfg.MIN_PRICE); },
    set_glass: () => cfg.UI_STYLE==="glass" ? "mica" : "none",
    backdrop_sample: () => ({r: lum>0.3?200:60, g: lum>0.3?220:50, b: lum>0.3?190:90, lum, sd:0.1}),
    toggle_hud: () => { cfg = Object.assign({}, cfg, {HUD: !cfg.HUD}); setTimeout(()=>emit("config", cfg),10); return cfg.HUD; },
    set_paused: ({paused: p}) => { paused = p; setTimeout(()=>emit("status",{watched:true,found:true,focus:true,panel:"sell",paused}),10); },
    run_action: ({action}) => { setTimeout(()=>emit("busy",{busy:true,action}),5);
      if (action==="read_test") setTimeout(()=>{ emit("reading",{at:"14:33:05",rows:[{lot:1,value:38,confidence:96,new:37,floor:null},{lot:10,value:352,confidence:94,new:351,floor:null},{lot:100,value:3390,confidence:95,new:3389,floor:null}],selected:100,selected_raw:"100",avg:36,listed:[42,100],mine:null,engine:"modèle des chiffres"}); emit("busy",{busy:false,action}); }, 250);
      else setTimeout(()=>emit("busy",{busy:false,action}),300); },
    profile: ({op,name,newName}) => { if (op==="switch") cfg.PROFILE=name; if (op==="new") { profiles.push(name); cfg.PROFILE=name; } if (op==="rename") { profiles = profiles.map(p=>p===name?newName:p); cfg.PROFILE=newName; } if (op==="delete") { profiles = profiles.filter(p=>p!==name); cfg.PROFILE=profiles[0]; } return snap(); },
    update_check: () => { setTimeout(()=>emit("update",{state:"none",message:"Vous avez la dernière version (v2.0.0)."}),400); },
    update_install: () => { let d=0; const t=setInterval(()=>{ d+=1500000; emit("update_progress",{done:Math.min(d,UPD.size),total:UPD.size}); if (d>=UPD.size) clearInterval(t); },200); },
    open_release_page: () => null,
    reset_hotkeys: () => cfg, hotkey_capture: () => null, open_data_dir: () => null, stop: () => null, quit: () => null,
  };
  window.__TAURI__ = {
    core: { invoke: (cmd, args) => { const h = handlers[cmd]; if (!h) return Promise.reject("mock: commande inconnue " + cmd); try { return Promise.resolve(h(args||{})); } catch (e) { return Promise.reject(String(e)); } } },
    event: { listen: (ev, cb) => { (L[ev] = L[ev] || []).push(cb); return Promise.resolve(() => {}); } },
    window: { getCurrentWindow: () => ({ minimize(){}, toggleMaximize(){}, close(){} }) },
    webview: { getCurrentWebview: () => ({ setZoom(){ return Promise.resolve(); } }) },
  };
  setTimeout(() => emit("status", {watched:true, found:true, focus:true, panel: empty ? null : "sell", paused, character: "Mule"}), 60);
  window.__mockEmit = emit;
})();
// « #read » : ouvre le tiroir de lecture une fois la page prête (clic dans la page simulée).
if (location.hash === "#read") setTimeout(() => document.getElementById("readBtn").click(), 600);
// « #maj-dl » : simule un clic sur « Mettre à jour » (téléchargement en cours).
if (location.hash === "#maj-dl") setTimeout(() => { document.querySelector('[data-nav="application"]').click(); setTimeout(() => document.querySelector('[data-act="update-install"]').click(), 300); }, 500);
// HUD : un résultat de vente pour la capture.
if (location.pathname.endsWith("hud.html")) setTimeout(() => { window.__mockEmit("busy", { busy: true, action: "sell" }); setTimeout(() => window.__mockEmit("result", { action: "sell", at: "14:32:05", result: { level: "ok", lot: 100, new_price: 3389, hint: "", message: "" } }), 100); }, 500);
// Diagnostic : quelques lignes de journal d'exemple.
if (location.hash === "#diagnostic") setTimeout(() => [
  ["14:26:30", "warn", "[VENTE] Lot 10 | Lu: 3125 -> 3124 | SUSPECT (confiance OCR 41 < 60). Copié seulement. Appuyer à nouveau dans les 3 s pour forcer."],
  ["14:29:40", "ok", "[MAJ] Lot 10 | prix actuel 1210 | moins cher 1200 -> 1199 | modifié (confirmation validée)"],
  ["14:31:10", "ok", "[VENTE] Lot 100 | Lu: 12450 -> 12449 | saisi"],
  ["14:32:05", "ok", "[VENTE] Lot 100 | Lu: 3390 -> 3389 | saisi"],
].forEach(([at, level, text]) => window.__mockEmit("log", { at, level, text })), 400);
