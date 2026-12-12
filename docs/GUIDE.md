# Guide d'utilisation

Le [README](../README.md) donne l'essentiel. Ce guide détaille chaque fonction. Pour voir les écrans, voir [L'interface en images](INTERFACE.md).

- [Calibration](#calibration)
- [Vendre et mettre à jour les prix](#vendre-et-mettre-à-jour-les-prix)
- [Sécurité des prix](#sécurité-des-prix)
- [Raccourcis](#raccourcis)
- [Interface](#interface)
- [Profils et multi-compte](#profils-et-multi-compte)
- [Mises à jour](#mises-à-jour)
- [Signaler un problème](#signaler-un-problème)
- [Configuration](#configuration)
- [Données enregistrées](#données-enregistrées)

## Calibration

L'outil doit savoir où se trouvent les zones de l'HDV à l'écran. Tant qu'il manque des zones, la page **Calibration** porte un badge orange dans la barre latérale.

### Calibration automatique

1. Ouvrez l'HDV sur l'onglet **Vente** et sélectionnez une de vos ventes (ou un objet de l'inventaire).
2. Cliquez sur **Calibrer automatiquement** dans la page **Calibration** (ou `Ctrl+Alt+F12` en jeu).
3. Vérifiez le résultat : la liste des zones et le message (échelle trouvée, zones placées, zones manquantes).

Rien n'est cliqué : l'outil lit seulement l'écran. Il trouve l'HDV quelles que soient la résolution et l'échelle de l'interface, et place toutes les zones.

Limite : **Dofus 3 en français**, sur la même version du jeu que le modèle de l'outil. Si l'HDV n'est pas reconnu (autre langue, interface modifiée par une mise à jour du jeu), utilisez la calibration manuelle.

Avec **Recaler si la fenêtre du jeu bouge** (activé par défaut) : si l'HDV a bougé, toutes les zones suivent grâce au repère « Hôtel de vente ». Si la fenêtre du jeu a changé de taille ou si le repère est introuvable, la calibration automatique est refaite d'elle-même (au plus une tentative toutes les 30 secondes).

### Calibration manuelle

Placez la souris sur l'élément dans le jeu, puis appuyez sur sa touche. Pour une zone (×2), appuyez une fois sur un coin, puis une fois sur le coin opposé, dans les 30 secondes. Le résultat s'affiche dans le journal, avec un avertissement si la zone semble couper du texte.

| Zone | Touche | Sert à |
|---|---|---|
| Repère de l'HDV (×2) | `Ctrl+Alt+F10` | Suivre l'HDV quand il bouge |
| Tableau des prix (×2) | `Ctrl+Alt+F1` | Lire les prix par lot (indispensable) |
| Quantité (×2) | `Ctrl+Alt+F2` | Lire le lot sélectionné (indispensable pour vendre) |
| Champ « Prix du lot » | `Ctrl+Alt+F3` | Cliquer dans le champ et relire le prix saisi |
| Bouton « Mettre en vente » | `Ctrl+Alt+F4` | Valider par un clic au lieu d'`Entrée` |
| Prix moyen (×2) | `Ctrl+Alt+F5` | Prix plancher |
| Compteur de lots (×2) | `Ctrl+Alt+F6` | Vérifier chaque vente de `F2` |
| Prix actuel, secours (×2) | `Ctrl+Alt+F7` | Lire votre prix si le champ n'est pas lisible |
| Bouton « Modifier » | `Ctrl+Alt+F8` | Remettre une vente (`F3`) et reconnaître le panneau « Mes ventes » |
| Lignes de « Mes ventes » (×2) | `Ctrl+Alt+F9` | `Ctrl+F3` : centre de la 1re ligne, puis de la 2e |
| Nom de l'objet (×2) | `Ctrl+Alt+F11` | Reconnaître vos propres ventes objet par objet |

## Vendre et mettre à jour les prix

**`F1` : vendre.** Sélectionnez un objet de l'inventaire dans l'HDV. L'outil lit le tableau et la quantité sélectionnée, prend le prix le moins cher de ce lot et calcule un prix juste en dessous (écart, arrondi vers le bas, prix minimum). Par défaut, le prix est **copié** : collez-le avec `Ctrl+V` et validez vous-même. Avec **Coller le prix automatiquement**, l'outil efface l'ancien prix et colle le nouveau ; avec **Mettre en vente automatiquement**, il valide aussi la vente.

Si personne ne vend le lot sélectionné, le prix est estimé depuis les autres lots, et la lecture est considérée comme suspecte (voir [Sécurité des prix](#sécurité-des-prix)).

**`F1` intelligent** (activé par défaut) : si une de vos ventes est sélectionnée (boutons « Retirer | Modifier » visibles), `F1` fait comme `F3`.

**`F2` : tout vendre.** Met en vente le premier lot, puis répète tant que c'est sûr : même lot, votre prix toujours en tête, compteur de lots qui augmente exactement d'un à chaque vente (si la zone **Compteur** est calibrée). Il s'arrête à la limite (20 lots par défaut), quand le stock est épuisé, quand un autre prix passe en tête, quand l'HDV est plein ou sur `Ctrl+Alt+P`. Si la quantité diminue (plus assez pour un lot de 100), le lot plus petit est vendu avec les mêmes contrôles.

**`F4` : meilleur lot.** Choisit le lot au meilleur prix par objet parmi ceux que votre stock permet. Si la quantité affichée n'est pas celle-là, l'outil indique laquelle sélectionner.

**`F3` : remettre une vente.** Dans « Mes ventes », sélectionnez une vente. L'outil lit votre prix actuel et le moins cher du tableau. Si quelqu'un est moins cher, il colle le nouveau prix, relit le champ, clique sur **Modifier** (ou `Entrée`), valide la fenêtre « Confirmer » si elle s'ouvre, puis vérifie que le nouveau prix est bien pris. Si vous êtes déjà le moins cher, rien n'est fait.

**`Ctrl+F3` : toute la liste.** À activer dans **Saisie et vente** (désactivé par défaut, mode le plus risqué vis-à-vis des CGU). Les **Lignes de « Mes ventes »** doivent être calibrées. L'outil clique sur chaque vente, la met à jour comme `F3`, puis fait défiler la liste en mesurant le défilement réel. Placez la souris sur une ligne avant d'appuyer pour commencer à cette ligne. Il s'arrête à la fin de la liste, à la limite (400 ventes par défaut), après 3 lignes douteuses de suite, si une modification n'est pas confirmée, ou sur `Ctrl+Alt+P`. À la fin, le journal indique le nombre de ventes vues et modifiées, les lignes à revoir et la durée.

Pendant un parcours, la barre du haut affiche **Arrêter** et une barre de progression.

## Sécurité des prix

L'outil préfère ne rien faire plutôt que valider un mauvais prix.

- **Lecture douteuse** : confiance de lecture sous le minimum (60 % par défaut), prix incohérent avec les autres lots (écart de plus de 5 fois), prix sous le plancher en mode « S'arrêter », ou quantité non vérifiée. Le prix est alors **copié seulement** ; appuyez à nouveau sur la même touche dans les 3 secondes pour forcer.
- **Prix plancher** : jamais en dessous de 70 % du prix moyen de l'HDV (réglable). Face à un vendeur qui brade, l'outil peut poser au plancher (par défaut), garder votre prix ou s'arrêter.
- **Relecture du champ « Prix du lot »** avant chaque validation (activée par défaut) : si le champ n'affiche pas le bon prix, la vente n'est pas validée.
- **Vos ventes reconnues** : un prix que vous avez posé est mémorisé (30 minutes par défaut, et jusqu'à ce que la vente disparaisse de la liste lors d'un parcours complet). L'outil ne passe pas sous votre propre prix.
- **Jeu au premier plan** : par défaut, les raccourcis de vente sont ignorés si Dofus n'est pas la fenêtre active.
- **Saisie bloquée par Windows** : si Dofus est lancé en administrateur et pas l'outil, Windows bloque les clics et les touches ; l'outil le détecte et ne valide rien. Lancez alors l'outil en administrateur aussi.

## Raccourcis

Les raccourcis sont globaux : ils agissent quand Dofus est au premier plan, sans bloquer la touche pour les autres programmes. Ils se changent dans la page **Raccourcis**.

| Touche | Action |
|---|---|
| `F1` | Vendre ou mettre à jour |
| `F2` | Tout vendre au même prix |
| `F3` | Remettre sous le moins cher |
| `F4` | Lot au meilleur prix |
| `Ctrl+F3` | Mettre à jour toute la liste |
| `Ctrl+Alt+P` | Arrêter le parcours en cours |
| `Ctrl+Alt+U` | Afficher ou masquer le HUD |
| `Ctrl+Alt+O` | Afficher ou masquer la fenêtre |
| `Ctrl+Alt+H` | Ouvrir la page des raccourcis |
| `Ctrl+Alt+V` | Ouvrir la calibration |
| `Ctrl+Alt+Q` | Quitter l'outil |
| `Ctrl+Alt+F12` | Calibration automatique |
| `Ctrl+Alt+F1` à `F11` | Calibration manuelle (voir [Calibration](#calibration-manuelle)) |

Pour changer une touche : **Changer**, puis la nouvelle combinaison. `Échap` annule ; quitter la fenêtre aussi. Pendant ce temps, les raccourcis globaux sont suspendus (20 secondes au plus). Sont refusées : les touches que l'outil utilise pour saisir (`Entrée`, `Fin`, `Retour arrière`, `Ctrl+V`, `Ctrl+A`), une touche seule trop courante (lettre ou chiffre sans `Ctrl`, `Alt` ou `Maj`) et une combinaison déjà prise.

Dans la fenêtre de l'outil : `Ctrl+F` ouvre la recherche, `Ctrl+1` à `Ctrl+9` changent de page, `Échap` ferme un panneau.

## Interface

- **Accueil** : dernier prix posé, état (jeu, HDV, calibration, raccourcis), aperçu du HUD, chiffres du jour (prix posés, ventes remises, kamas mis en vente, part de lectures rapides), actions rapides et activité récente.
- **Ventes en cours** : `F3`, `Ctrl+F3` et les dernières remises de prix.
- **Historique** : tout ce que l'outil a posé, remis ou refusé, filtrable, et **Ouvrir le dossier (CSV)**.
- **Calibration**, **Raccourcis**, **Diagnostic** : voir les sections correspondantes.
- **Réglages** : **Prix et garde-fous**, **Saisie et vente**, **Apparence et HUD**, **Application** (voir [Configuration](#configuration)).
- **Barre du haut** : recherche des réglages, état du jeu et de l'HDV, **Lire l'écran** (test de lecture qui ne touche à rien dans le jeu).
- **HUD** par-dessus le jeu : action en cours, puis le résultat avec le dernier prix posé. Les clics le traversent.
- **Zone de notification** : avec l'icône activée, fermer la fenêtre la réduit dans la zone de notification au lieu de quitter l'outil.

## Profils et multi-compte

Un profil garde ses propres zones de calibration et son repère : utile pour plusieurs personnages ou plusieurs écrans. Le menu du profil, en bas de la barre latérale, permet de changer de profil, d'en créer un (copie du profil actuel), de le renommer ou de le supprimer (pas le profil actif).

**Profil automatique** (réglage **Choisir le profil selon le personnage**, page **Calibration**, activé par défaut) : quand Dofus est au premier plan, l'outil lit le personnage dans le titre de la fenêtre (« Perso - Classe - … ») et active son profil : celui qui lui est associé, sinon un profil qui porte son nom. Le personnage détecté s'affiche dans le menu des profils. Un profil choisi ou créé à la main est associé au personnage en cours. Le changement ne se fait jamais pendant une action.

## Mises à jour

Au démarrage, l'outil regarde si une nouvelle version est publiée (réglage **Vérifier les mises à jour au démarrage**, activé par défaut). Une nouvelle version est annoncée par une pastille dans la barre de titre. Dans la page **Application**, **Mettre à jour** :

1. télécharge la nouvelle version et vérifie sa taille et son empreinte SHA-256 ;
2. version installée : lance l'installeur, qui ferme l'outil, installe et le relance ;
3. version portable : remplace les fichiers de l'outil, puis le relance.

Rien ne s'installe sans votre clic, ni pendant une vente ou un parcours. Vos réglages, votre calibration et votre historique sont conservés. **Vérifier maintenant** relance la vérification à la main.

## Signaler un problème

1. Page **Diagnostic** : vérifiez la version, l'état de Tesseract et le journal de la session.
2. **Copier le journal**, puis ouvrez une discussion dans [Bugs](https://github.com/Jul1111/Auto-Dofus-Price-Update/discussions/categories/bugs) en collant le journal et en décrivant ce qui s'est passé.
3. Si un prix saisi a été refusé à la relecture, l'image du champ est enregistrée dans le dossier `captures` des données (**Ouvrir le dossier des données**) : joignez-la si besoin.

Les discussions sont publiques : relisez ce que vous publiez.

## Configuration

Tous les réglages se changent dans l'outil (et se retrouvent avec `Ctrl+F`). Ils sont enregistrés dans `dofus_price_helper_config.json` (voir [Données enregistrées](#données-enregistrées)).

### Prix et garde-fous

| Réglage | Par défaut | Rôle |
|---|---|---|
| Écart sous le moins cher | 1 kamas | De combien passer sous le prix le plus bas du tableau |
| Type d'écart | Kamas | En kamas ou en pourcentage |
| Arrondi | Aucun | Dizaine ou centaine inférieure, ou « finit par 9 » ; toujours vers le bas |
| Prix minimum | 1 kamas | Jamais en dessous |
| Tolérance d'égalité | 1 % | Écart sous lequel deux prix sont considérés comme égaux (meilleur lot) |
| Prix plancher | 70 % du moyen | Part du prix moyen sous laquelle on ne descend pas |
| Si le prix passe sous le plancher | Poser au plancher | Ou garder mon prix, ou s'arrêter (suspect) |
| Confiance minimale de lecture | 60 % | En dessous, la lecture est refusée |
| Écart maximal entre lots | 5 | Au-delà, un prix est jugé suspect |
| Mémoire de mes prix | 30 min | Durée pendant laquelle un prix posé est reconnu comme le mien |

### Saisie et vente

| Réglage | Par défaut | Rôle |
|---|---|---|
| Coller le prix automatiquement | Non | Sinon, le prix est seulement copié |
| Cliquer sur « Prix du lot » avant de coller | Non | Utile si le champ perd le focus |
| Méthode de saisie | Coller | Ou taper chiffre par chiffre |
| Effacer l'ancien prix avec | Retour arrière | Ou tout sélectionner |
| Restaurer le presse-papiers | Oui | Remet ce que vous aviez copié avant |
| F1 intelligent | Oui | Vend un objet ou met à jour la vente sélectionnée |
| Mettre en vente automatiquement | Non | La vente part sans validation manuelle |
| Relire « Prix du lot » avant de valider | Oui | Bloque la vente si le champ ne contient pas le bon prix |
| Lots au maximum par passage (`F2`) | 20 | |
| Pause entre deux lots (`F2`) | 0,6 s | |
| Vérifier la quantité restante (`F2`) | Oui | Compteur de lots vérifié après chaque vente |
| Activer « Toute la liste » (`Ctrl+F3`) | Non | L'outil clique et fait défiler seul |
| Ventes au maximum par passage (`Ctrl+F3`) | 400 | |
| Pause entre deux ventes (`Ctrl+F3`) | 0,5 s | |
| Valider la confirmation avec Entrée | Oui | Valide la fenêtre « Confirmer » après « Modifier » |

### Apparence et HUD

| Réglage | Rôle |
|---|---|
| Rendu de la fenêtre | OLED (noir pur, le plus léger) ou Translucide (Mica / Acrylic et lumière d'ambiance) |
| Couleurs de la fenêtre | Toujours sombre, ou Automatique (en Translucide, clair si le fond derrière est clair) |
| Couleur d'accent | Or, bleu, vert, rose ou violet |
| Taille de l'interface, Animations | |
| Afficher le HUD | Petit panneau par-dessus le jeu |
| Taille, forme, contenu, opacité du HUD | Carte, pilule ou minimal ; prix et état, prix seulement, état seulement ou point coloré |
| Masquer le HUD après | Jamais, 10 s, 30 s ou 1 min |
| Derniers prix dans le HUD | Ajoute les deux prix précédents sous le dernier |

### Application

| Réglage | Par défaut | Rôle |
|---|---|---|
| N'agir que si Dofus est au premier plan | Oui | Les raccourcis de vente sont ignorés ailleurs |
| Processus du jeu | `dofus` | Partie du nom de l'exe du jeu |
| Titre de la fenêtre du jeu contient | ` - Release` | Autre moyen de reconnaître le jeu |
| Toujours au premier plan | Oui | Fenêtre de l'outil au-dessus des autres |
| Icône dans la zone de notification | Oui | |
| Fermer = réduire dans la zone de notification | Oui | |
| Lecture rapide des chiffres | Oui | Modèle des chiffres appris, Tesseract en secours |
| Vérifier les mises à jour au démarrage | Oui | Voir [Mises à jour](#mises-à-jour) |

## Données enregistrées

Tout est dans `%APPDATA%\Dofus Price Helper` (**Ouvrir le dossier des données** dans la page **Diagnostic**). C'est le même dossier que l'ancienne version Python : réglages, calibration et historique sont repris.

| Fichier | Contenu |
|---|---|
| `dofus_price_helper_config.json` | Réglages, raccourcis, zones de calibration de chaque profil |
| `dofus_price_history.csv` | Historique des prix posés, remis ou refusés |
| `dofus_my_prices.json` | Vos prix en cours (pour ne pas passer sous votre propre prix) |
| `digit_templates.npz` | Modèle des chiffres appris sur votre écran (lecture rapide) |
| `hdv_anchor*.png` | Image du repère « Hôtel de vente » de chaque profil |
| `captures/` | Images du champ « Prix du lot » quand un prix saisi a été refusé |

Rien n'est envoyé sur Internet, à part la vérification des mises à jour auprès de GitHub.
