"""
Motifs en relief des bandeaux de titre. Tracés originaux et volontairement simples (aucune image
du jeu) : chacun est dessiné pour le côté GAUCHE dans une boîte de 300 x h, le côté droit est le
même chemin retourné.
"""
from __future__ import annotations

from PySide6.QtCore import QPointF, QRectF
from PySide6.QtGui import QPainterPath, QTransform


def _motif_blade(h: float) -> QPainterPath:
    cy = h / 2
    p = QPainterPath()
    p.moveTo(30, cy); p.lineTo(285, cy)                                   # tige
    p.moveTo(70, cy); p.lineTo(95, cy - 8); p.lineTo(140, cy); p.lineTo(95, cy + 8); p.closeSubpath()
    for s in (-1, 1):                                                     # ailettes
        p.moveTo(140, cy); p.cubicTo(170, cy + s * 2, 190, cy + s * 14, 230, cy + s * 19)
        p.moveTo(160, cy); p.cubicTo(185, cy + s * 4, 200, cy + s * 10, 215, cy + s * 9)
    p.addEllipse(QPointF(52, cy), 4, 4)
    return p


def _motif_swirl(h: float) -> QPainterPath:
    cy = h / 2
    p = QPainterPath()
    for x0, r in ((120, 11), (205, 8)):
        p.moveTo(x0 + r, cy)
        p.arcTo(QRectF(x0 - r, cy - r, 2 * r, 2 * r), 0, 300)
        p.moveTo(x0 + r * 0.45, cy)
        p.arcTo(QRectF(x0 - r * 0.45, cy - r * 0.45, r * 0.9, r * 0.9), 0, 270)
    p.moveTo(10, h + 2); p.cubicTo(60, cy + 6, 80, cy - 16, 120, cy - 11)
    p.moveTo(131, cy); p.cubicTo(150, cy + 14, 180, cy + 12, 197, cy + 3)
    p.moveTo(213, cy); p.cubicTo(240, cy - 14, 270, cy - 18, 300, -2)
    return p


def _motif_arch(h: float) -> QPainterPath:
    cy = h / 2
    p = QPainterPath()
    p.moveTo(40, h + 2); p.cubicTo(110, h - 6, 150, cy - 20, 300, -4)
    p.moveTo(95, h + 2); p.cubicTo(150, h - 8, 190, cy, 290, cy - 6)
    p.moveTo(150, -2); p.cubicTo(165, cy - 4, 185, cy + 2, 215, cy - 1)
    p.addEllipse(QPointF(232, cy - 3), 3.5, 3.5)
    return p


def _motif_leaf(h: float) -> QPainterPath:
    cy = h / 2
    p = QPainterPath()
    for x, ang, ln in ((115, -25, 42), (150, 20, 36), (200, -35, 48), (240, 15, 30)):
        leaf = QPainterPath()
        leaf.moveTo(0, 0); leaf.quadTo(ln / 2, -9, ln, 0); leaf.quadTo(ln / 2, 9, 0, 0)
        leaf.moveTo(0, 0); leaf.lineTo(ln * 0.85, 0)
        p.addPath(QTransform().translate(x, cy).rotate(ang).map(leaf))
    p.addEllipse(QPointF(275, cy - 4), 9, 9)
    p.addEllipse(QPointF(275, cy - 4), 4, 4)
    p.moveTo(40, h + 2); p.cubicTo(70, cy, 90, cy + 4, 115, cy)
    return p


def _motif_wave(h: float) -> QPainterPath:
    cy = h / 2
    p = QPainterPath()
    p.moveTo(50, cy); p.lineTo(80, cy - 8); p.lineTo(105, cy); p.lineTo(80, cy + 8); p.closeSubpath()
    p.moveTo(105, cy); p.lineTo(280, cy)
    for x, up in ((150, True), (190, False), (230, True)):            # vaguelettes enroulées
        r = 7
        y = cy - r if up else cy + r
        p.moveTo(x - r, cy)
        p.arcTo(QRectF(x - r, y - r, 2 * r, 2 * r), 180 if up else 180, -270 if up else 270)
    p.moveTo(160, cy + 10); p.cubicTo(180, cy + 16, 210, cy + 16, 225, cy + 9)
    return p


MOTIFS = {"blade": _motif_blade, "swirl": _motif_swirl, "arch": _motif_arch,
          "leaf": _motif_leaf, "wave": _motif_wave}
