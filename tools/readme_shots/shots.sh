#!/bin/bash
# Captures de docs/img : l'interface réelle (crates/dph-app/ui) avec un faux window.__TAURI__
# et des données d'exemple (tauri-mock.js), dans Chrome sans affichage. Le moteur n'est pas lancé :
# rien ne touche au jeu, ni la souris ni le clavier.
# Usage (Git Bash sous Windows, Chrome installé) : tools/readme_shots/shots.sh
# accueil-translucide.png n'est pas refaite : elle demande un vrai fond derrière la fenêtre.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
HERE="$ROOT/tools/readme_shots"
OUT="$ROOT/docs/img"
CHROME=${CHROME:-"/c/Program Files/Google/Chrome/Application/chrome.exe"}
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

UI="file:///$(cygpath -m "$ROOT/crates/dph-app/ui")/"
MOCK="file:///$(cygpath -m "$HERE/tauri-mock.js")"
# Pages de l'outil, servies depuis crates/dph-app/ui, avec le faux __TAURI__ chargé avant le script.
for f in index hud; do
  sed -e "s#<head>#<head>\n<base href=\"$UI\">#" \
      -e "s#^\(\s*\)<script src=\"\(app\|hud\)\.js\"></script>#\1<script src=\"$MOCK\"></script>\n\1<script src=\"\2.js\"></script>#" \
      "$ROOT/crates/dph-app/ui/$f.html" > "$WORK/$f.html"
done
# Le HUD est transparent : un fond sombre teinté, comme le jeu derrière.
sed -i 's#</head>#<style>html,body{background:radial-gradient(120% 140% at 30% 20%,\#3a4a3a,\#1a2018 70%) !important}</style>\n</head>#' "$WORK/hud.html"

shot() { # page, ?requête#ancre, nom de l'image, [largeur,hauteur]
  "$CHROME" --headless=new --disable-gpu --user-data-dir="$(cygpath -w "$WORK/chrome")" --allow-file-access-from-files \
    --hide-scrollbars --window-size="${4:-1200,780}" --virtual-time-budget=4000 \
    --screenshot="$(cygpath -w "$OUT/$3.png")" "file:///$(cygpath -m "$WORK")/$1$2" >/dev/null 2>&1
  echo "docs/img/$3.png"
}

shot index.html "#accueil" accueil-oled
shot index.html "#ventes" ventes
shot index.html "#historique" historique
shot index.html "#calibration" calibration
shot index.html "#raccourcis" raccourcis
shot index.html "#prix" prix
shot index.html "#saisie" saisie
shot index.html "#apparence" apparence
shot index.html "#diagnostic" diagnostic
shot index.html "#search" search
shot index.html "#read" lecture
shot index.html "#profil" profils
shot index.html "?upd=1#application" mise-a-jour
shot hud.html "" hud 560,150
