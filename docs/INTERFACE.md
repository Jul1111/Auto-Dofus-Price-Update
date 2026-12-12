# L'interface en images

Une visite rapide de Dofus Price Helper, écran par écran. Le détail de chaque réglage est dans le [guide d'utilisation](GUIDE.md). Les captures montrent l'interface réelle avec des données d'exemple.

- [Par-dessus le jeu](#par-dessus-le-jeu)
- [La fenêtre principale](#la-fenêtre-principale)
- [Ventes en cours](#ventes-en-cours)
- [Historique](#historique)
- [Calibration](#calibration)
- [Raccourcis](#raccourcis)
- [Prix et garde-fous](#prix-et-garde-fous)
- [Saisie et vente](#saisie-et-vente)
- [Apparence et HUD](#apparence-et-hud)
- [Application et mises à jour](#application-et-mises-à-jour)
- [Diagnostic](#diagnostic)

## Par-dessus le jeu

Le **HUD** affiche, sans quitter le jeu, l'action en cours puis son résultat : le nom de l'objet, le dernier prix posé et, en option, les deux prix précédents. Le point de couleur indique l'état (vert : fait, orange : à vérifier, rouge : erreur). Les clics le traversent. `Ctrl+Alt+U` l'affiche ou le cache.

<p align="center"><img width="560" alt="HUD par-dessus le jeu : nom de l'objet, dernier prix posé et prix précédents" src="img/hud.png" /></p>

Sa forme (carte, pilule, minimal), sa taille, son contenu, son opacité et son masquage automatique se règlent dans [Apparence et HUD](#apparence-et-hud).

## La fenêtre principale

<p align="center"><img width="860" alt="Accueil : dernier prix posé, état, aperçu du HUD, chiffres du jour, actions rapides et activité récente" src="img/accueil-oled.png" /></p>

- **Barre latérale** : les pages en trois sections (*Général*, *Outils*, *Réglages*). En bas, les interrupteurs **HUD** et **Pause** (la pause fait ignorer les raccourcis de vente), puis le **profil** actif.
- **Barre du haut** : la recherche (`Ctrl+F`), l'état du jeu et de l'HDV, et le bouton **Lire l'écran**.
- **Accueil** : le dernier prix posé (avec **Copier le prix**), l'état du jeu, de l'HDV, de la calibration et des raccourcis, les chiffres du jour, les actions rapides et l'activité récente.

Le bouton **Lire l'écran** fait un test de lecture de l'HDV sans rien toucher dans le jeu : quantité sélectionnée, confiance de la lecture, prix moyen, prix lu et prix proposé pour chaque lot, et meilleur lot.

<p align="center"><img width="860" alt="Lecture de l'écran : quantité, confiance, prix moyen, prix proposé par lot et meilleur lot" src="img/lecture.png" /></p>

La **recherche** (`Ctrl+F`) trouve n'importe quel réglage ou page, même sans accents, et affiche sa valeur actuelle. `Entrée` ouvre le réglage et le met en surbrillance.

<p align="center"><img width="860" alt="Recherche des réglages qui contiennent « plancher »" src="img/search.png" /></p>

Le **menu des profils**, en bas de la barre latérale, permet de changer de profil, d'en créer un, de le renommer ou de le supprimer. Chaque profil garde ses propres zones de calibration. Le personnage détecté s'y affiche : avec le profil automatique, son profil est activé tout seul.

<p align="center"><img width="860" alt="Menu des profils : Principal, Mule Cra, Portable, nouveau, renommer, supprimer" src="img/profils.png" /></p>

En mode **Translucide**, Windows pose Mica (Windows 11) ou Acrylic (Windows 10) sous la fenêtre, et une lumière d'ambiance reprend la couleur de ce qu'il y a derrière.

<p align="center"><img width="860" alt="Accueil en mode Translucide" src="img/accueil-translucide.png" /></p>

## Ventes en cours

`F3` remet la vente sélectionnée sous le moins cher. `Ctrl+F3` parcourt toute la liste « Mes ventes » ; ce mode est désactivé par défaut (risque vis-à-vis des CGU) et s'active dans [Saisie et vente](#saisie-et-vente). En dessous, les dernières remises de prix.

<p align="center"><img width="860" alt="Ventes en cours : F3, Ctrl+F3 et dernières remises" src="img/ventes.png" /></p>

## Historique

Tout ce que l'outil a posé, remis ou refusé, avec la raison de chaque refus. Les filtres séparent les ventes, les remises et les refus. **Ouvrir le dossier (CSV)** donne accès au fichier d'historique.

<p align="center"><img width="860" alt="Historique : ventes posées, remises, prix copiés, refusés et non validés" src="img/historique.png" /></p>

## Calibration

**Calibrer automatiquement** trouve l'HDV à l'écran et place toutes les zones (HDV ouvert, onglet Vente, un objet sélectionné). La liste des 11 zones montre celles qui sont faites et le raccourci de chacune pour la calibration manuelle ; le schéma indique où se trouve chaque zone dans l'HDV.

<p align="center"><img width="860" alt="Calibration automatique, schéma de l'HDV et liste des 11 zones" src="img/calibration.png" /></p>

## Raccourcis

Chaque touche globale se change en un clic : **Changer**, puis la nouvelle combinaison (`Échap` annule). Les touches que l'outil utilise lui-même et les combinaisons déjà prises sont refusées. **Rétablir par défaut** remet toutes les touches d'origine.

<p align="center"><img width="860" alt="Raccourcis : vendre, divers et calibration" src="img/raccourcis.png" /></p>

## Prix et garde-fous

Comment le prix proposé est calculé (écart, arrondi, prix minimum) et les limites qui évitent de vendre à perte (prix plancher, confiance minimale, écart entre lots). L'**aperçu du calcul**, à droite, montre en direct le prix proposé pour un prix donné.

<p align="center"><img width="860" alt="Prix et garde-fous avec l'aperçu du calcul" src="img/prix.png" /></p>

## Saisie et vente

Comment le prix est saisi dans le jeu et quand la vente part : collage automatique, méthode d'effacement, F1 intelligent, mise en vente automatique, relecture du champ, réglages de `F2` et de `Ctrl+F3`. À droite, les étapes de ce qui se passe quand vous appuyez sur `F1`, selon vos réglages.

<p align="center"><img width="860" alt="Saisie et vente : saisie du prix, validation et étapes de F1" src="img/saisie.png" /></p>

## Apparence et HUD

Rendu de la fenêtre (OLED ou Translucide), couleurs, couleur d'accent, taille de l'interface et animations, puis tous les réglages du HUD avec un aperçu en direct.

<p align="center"><img width="860" alt="Apparence et HUD avec l'aperçu du HUD" src="img/apparence.png" /></p>

## Application et mises à jour

Détection du jeu, comportement de la fenêtre et lecture des chiffres. En haut, la **mise à jour de l'outil** : quand une version sort, elle est annoncée dans la barre de titre ; **Mettre à jour** la télécharge, la vérifie, l'installe et relance l'outil.

<p align="center"><img width="860" alt="Page Application : nouvelle version disponible, notes de version et bouton Mettre à jour" src="img/mise-a-jour.png" /></p>

## Diagnostic

Le journal de la session, filtrable, et les informations utiles en cas de souci : version, profil, zones calibrées, Tesseract, effet verre et emplacement des réglages. **Copier le journal** le met dans le presse-papier pour le joindre à un rapport de bug.

<p align="center"><img width="860" alt="Diagnostic : informations de session et journal" src="img/diagnostic.png" /></p>
