"""
Thèmes de la future interface Qt (PySide6), inspirés des bandeaux d'interface de Dofus 3.

Chaque thème décrit un bandeau de titre en dégradé (bords sombres, centre clair) orné d'un
motif en relief, un fond de panneau en dégradé vertical et une couleur d'accent (onglet actif,
bouton principal). Les motifs sont dessinés à la main (QPainterPath), aucune image du jeu.
"""
from __future__ import annotations

from dataclasses import dataclass


@dataclass(frozen=True)
class Theme:
    key: str
    name: str
    band_edge: str        # bords du bandeau de titre
    band_mid: str         # centre du bandeau de titre
    body_top: str         # haut du panneau
    body_bottom: str      # bas du panneau
    accent: str           # onglet actif, bouton principal, interrupteur actif
    motif: str            # "blade", "swirl", "arch", "leaf", "wave"
    text: str = "#ecebe6"
    muted: str = "#a9a7a2"
    on_accent: str = "#17161a"
    gold: str = "#f2c46b"
    green: str = "#7fd99a"
    red: str = "#f07a7a"


THEMES = {t.key: t for t in (
    Theme("brakmar", "Brâkmar", "#4f1824", "#8e3a4b", "#302c2e", "#232123", "#f0c48a", "blade"),
    Theme("bonta", "Bonta", "#26355e", "#5976a6", "#393e4c", "#2a2d37", "#f0c88a", "blade"),
    Theme("standard", "Standard", "#35335a", "#6b6896", "#3b3a5e", "#2b2a47", "#e2f55c", "arch",
          muted="#b3b1dc", on_accent="#1d1c33"),
    Theme("tribute", "Tribut", "#3f3f3b", "#7b7a74", "#3a3b36", "#292a26", "#cdea78", "swirl"),
    Theme("gold", "Or et acier", "#5a321c", "#9c7a52", "#333231", "#252423", "#f0bd7a", "arch"),
    Theme("emerald", "Mine d'émeraude", "#1f3f43", "#4f8b86", "#29343a", "#1e2529", "#8ef0d2", "blade"),
    Theme("sour", "Lavande", "#3a3052", "#7c6b98", "#393247", "#29243a", "#dcf27a", "blade"),
    Theme("unicorn", "Licorne", "#45254a", "#8b5189", "#3a3236", "#2a2427", "#f3a6e6", "arch"),
    Theme("sufokia", "Sufokia", "#233f6a", "#4a90a2", "#363b45", "#272b33", "#f2d28e", "wave"),
    Theme("pandala", "Pandala", "#34452a", "#6f8b52", "#353534", "#262626", "#f2d98e", "leaf"),
    Theme("wabbit", "Wabbit", "#8a3a1c", "#b8622e", "#323a31", "#232923", "#c9f07a", "swirl"),
)}

DEFAULT = "standard"


def get(key: str) -> Theme:
    return THEMES.get(key, THEMES[DEFAULT])
