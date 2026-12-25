# Versions de FANAL

Départ du défi : **23 décembre 2026, 13:34:00** (heure de Paris). Échéance : 18:34:00.

**Rejouer une version** sans toucher au dossier courant : chaque tag contient l'exécutable prêt à lancer. La commande crée un dossier voisin, avec ses propres mondes. (Le dépôt GitHub ne contient pas ces exécutables : `cargo build --release` après avoir choisi le tag.)

**Plan de comparaison** (même graine, même point de vue, toutes versions) :

```powershell
.\Fanal.exe --capture captures\essai.png --graine fanal --pos 26.5,101,-15.5 --regard 0,-12 --heure 9
```

---

## v0.1.0 — Terrain et déplacements

- **Heure** : 14:05 · **écoulé** : 0 h 31
- **Visible** : monde procédural infini (9 biomes, relief, océans, rivières, grottes, filons, îles suspendues), terrain lointain jusqu'à 2 km, soleil et ombres en cascade, eau avec réflexions et réfraction, feuillage touffu animé par le vent, nuages, aurores. Marche, course, saut, nage, échelles, vol en créatif. Casser et poser au bloc près, 8 formes par matériau (touche R). Lanternes et portes actionnables. Menus, création de mondes, réglages, sauvegarde.
- **Tests** : `--test base` 14/14 (déplacement, collision, saut, casse, pose, forme, lumière, sauvegarde puis rechargement) ; fenêtre réelle 1600x900 à 165 i/s (limite de l'écran, RTX 4060) pendant 10 s.
- **Défauts connus** : pas encore de survie, de créatures, de son ni d'écran d'inventaire ; l'eau ne coule pas.
- **Rejouer** :

```powershell
git worktree add ..\fanal-v0.1.0 v0.1.0; & ..\fanal-v0.1.0\Fanal.exe
```

## v0.2.0 — Survivre une nuit

- **Heure** : 14:15 · **écoulé** : 0 h 41
- **Visible** : départ les mains vides ; santé (flammes), faim (épis), souffle ; sac de 36 cases, artisanat à la main et à l'établi, fourneau, coffres, catalogue créatif ; outils en bois, pierre, cuivre, fer et cristal qui s'usent ; objets qui tombent au sol ; fanal porté. La nuit, la **marée d'encre** monte et noie les basses terres : il faut gagner les hauteurs, s'abriter ou s'entourer de lumière. Une couche permet de dormir jusqu'au matin. L'eau coule et se retire. Mort, affaires au sol, renaissance.
- **Tests** : `--test base` 14/14, `--test survie` 19/19 (récolte à la main, outils, usure, fourneau, repas, chute, encre, torche protectrice, sommeil, mort, coffre conservé après rechargement, écoulement).
- **Défauts connus** : aucune créature et aucun son ; ruines absentes ; aube et crépuscule un peu brumeux.
- **Rejouer** :

```powershell
git worktree add ..\fanal-v0.2.0 v0.2.0; & ..\fanal-v0.2.0\Fanal.exe
```

## v0.3.0 — Créatures, combat et sons

- **Heure** : 14:27 · **écoulé** : 0 h 53
- **Visible** : huit créatures sculptées en voxels fins et animées membre par membre. Paisibles : la moutelle broute, fuit en troupeau et vous suit contre des baies ; l'échassier dort sur une patte et s'enfuit en planant ; lampyres, bancs d'argentines, raies géantes dans le ciel. Hostiles : le **rôdeur d'encre** tourne à la lisière de votre lumière puis s'y jette ; le **souffleur** éteint torches, lanternes et fanal porté ; le **carapier** charge dans les grottes et se sonne contre les murs. Combat au rythme des coups, coups critiques, recul, butin. Bruitages, ambiances et musique entièrement synthétisés.
- **Tests** : `--test base` 14/14, `--test survie` 19/19, `--test betes` 11/11 ; fenêtre réelle 1600x900 à 165 i/s avec le son ; extraits sonores contrôlés par niveaux et spectrogrammes (pas d'écoute humaine).
- **Défauts connus** : pas de ruines, pierres de veille encore sans décor à explorer ; herbes hautes trop pâles de près ; horizon laiteux en fin de journée.
- **Rejouer** :

```powershell
git worktree add ..\fanal-v0.3.0 v0.3.0; & ..\fanal-v0.3.0\Fanal.exe
```

## v0.4.0 — La lumière est une matière

- **Heure** : 14:35 · **écoulé** : 1 h 01
- **Visible** : la mécanique maîtresse. Des **phares éteints** jalonnent le monde, le premier à 74 blocs du départ. Leur escalier est rompu : les marches manquantes, en **pierre de veille**, n'existent que si vous portez une lumière. Quatre éclats de luminite rallument le foyer : ses faisceaux balaient la nuit, l'encre recule à 96 blocs, les bêtes d'encre fondent, et l'on voyage d'un phare éveillé à l'autre. Des **caveaux** fermés par une dalle d'ombre, solide dans le noir, qui cède à la lumière. Autels sur les îles suspendues. Boussole, conseils de départ, silhouettes des phares à l'horizon.
- **Tests** : `--test base` 14/14, `--test survie` 19/19, `--test betes` 11/11, `--test phare` 11/11 (un robot échoue à grimper sans lumière à 5 blocs, atteint le sommet avec le fanal, rallume, vérifie le reflux de l'encre sur 400 points, voyage, traverse la dalle d'ombre, recharge).
- **Défauts connus** : les vestiges n'apparaissent que dans les régions créées depuis cette version ; herbes hautes trop pâles de près ; horizon laiteux en fin de journée.
- **Rejouer** :

```powershell
git worktree add ..\fanal-v0.4.0 v0.4.0; & ..\fanal-v0.4.0\Fanal.exe
```

## v0.5.0 — Ce que vous bâtissez peut voler

- **Heure** : 14:41 · **écoulé** : 1 h 07
- **Visible** : la **nef**. Un Cœur d'aéronef posé sur une construction soulève tous les blocs façonnés qui la composent, jusqu'à 2 400 : planches, pierre taillée, verre, laine, tuiles, coffres et fourneaux avec leur contenu. On pilote, on lâche la barre pour marcher sur le pont en plein vol, on vire par quarts de tour, on écarte les feuillages, on heurte le relief. **C** amarre : la nef redevient des blocs ordinaires, que l'on modifie avant de repartir. Vue extérieure (**T**) et veilleur encapuchonné sculpté pour le jeu.
- **Capture en plus** : `captures/v0.5.0-nef.png`.
- **Tests** : `--test base` 14/14, `survie` 19/19, `betes` 11/11, `phare` 11/11, `nef` 11/11 (décollage de 418 blocs, montée, 21 blocs/s, marche en vol, virage, sauvegarde en plein ciel, atterrissage sans traverser le sol, amarrage, contenu du coffre, rechargement).
- **Défauts connus** : les troncs bruts et la pierre naturelle restent au sol (il faut des blocs façonnés) ; une nef ne porte pas de lumière sur le décor au-delà d'une seule source ; herbes hautes pâles de près ; horizon laiteux en fin de journée.
- **Rejouer** :

```powershell
git worktree add ..\fanal-v0.5.0 v0.5.0; & ..\fanal-v0.5.0\Fanal.exe
```

## v0.6.0 — Le ciel et la mer

- **Heure** : 14:51 · **écoulé** : 1 h 17
- **Visible** : une **météo** complète, déduite de la graine : averses, orages avec éclairs et tonnerre retardé par la distance, neige en altitude, sols qui se mouillent, flaques où tombent des ronds, arc-en-ciel après la pluie. La pluie lave l'encre et abaisse la marée. **Fonds marins** refaits : laminaires, reflets dansants sur le sable, rais de lumière, brume bleue. Midi moins surexposé, ciel plus franc.
- **Captures en plus** : `captures/v0.6.0-pluie.png`, `captures/v0.6.0-mer.png`, `captures/v0.6.0-arc.png`.
- **Tests** : les cinq scénarios précédents sans échec, plus `--test temps` 7/7 (fréquence des averses, toit étanche, encre abaissée, foudre, algue arrachée). Vol à pleine vitesse (`--perf`) : médiane 4,9 ms en 1920×1080, 99 % des images sous 10 ms.
- **Corrigé** : chaque algue creusait un trou d'air carré dans l'océan.
- **Défauts connus** : pas d'accumulation de neige au sol ; léger grain dans les rais sous-marins.
- **Rejouer** :

```powershell
git worktree add ..\fanal-v0.6.0 v0.6.0; & ..\fanal-v0.6.0\Fanal.exe
```

## v0.7.0 — Le carnet et les hameaux

- **Heure** : 14:58 · **écoulé** : 1 h 24
- **Visible** : le **carnet du veilleur** (**J**) : quatorze étapes, du premier arbre aux trois phares, et une **carte** qui se dessine là où vous passez, avec phares, hameaux, caveaux, épaves et nefs. Des **hameaux** abandonnés : maisons percées, puits, lampadaires, champs de blé, coffres. Des **épaves de nef** : la première gît à 105 blocs du départ, deux éclats de luminite raniment son cœur et l'on s'envole dès le premier jour. Les feuillages donnent des **pousses** qui redeviennent des arbres.
- **Captures en plus** : `captures/v0.7.0-epave.png`, `captures/v0.7.0-hameau.png`, `captures/v0.7.0-carte.png`.
- **Tests** : les six scénarios précédents sans échec, plus `--test carnet` 8/8 (étapes, carte, quatre pousses, épave ranimée qui décolle, coffres du hameau, conservation au rechargement).
- **Corrigé** : des pans de voile détachés retenaient l'épave au sol.
- **Défauts connus** : hameaux et épaves n'apparaissent que dans les régions créées depuis cette version ; pas d'accumulation de neige au sol.
- **Rejouer** :

```powershell
git worktree add ..\fanal-v0.7.0 v0.7.0; & ..\fanal-v0.7.0\Fanal.exe
```

## v0.8.0 — Le Léviathan d'encre

- **Heure** : 15:06 · **écoulé** : 1 h 32
- **Visible** : trois phares rallumés éveillent le **Léviathan**, un serpent volant de soixante-dix blocs qui a avalé cinq lumières. Il tourne, crache, ajuste sa charge gueule ouverte ; une torche, une lanterne ou un dard sur sa route l'aveugle et le fait descendre à portée de lame. Chaque lumière délivrée le fait plonger puis ressurgir ailleurs. À sa mort, l'aube se lève aussitôt et il laisse un **cœur d'aube** qui protège 48 blocs pour toujours. Nouvelle arme, le **lance-lueur** : ses dards brûlent l'encre et se fichent dans les murs comme des braises, ce qui rend solides à distance les ponts de voile.
- **Captures en plus** : `captures/v0.8.0-leviathan.png`, `captures/v0.8.0-brume.png`.
- **Tests** : les sept scénarios précédents sans échec, plus `--test levi` 9/9 (un robot tend un pont de voile à 14 blocs, abat un rôdeur, réveille la bête, l'aveugle avec des torches, la défait, voit l'aube, pose le cœur et recharge).
- **Défauts connus** : pendant sa charge, le Léviathan peut traverser un relief ; combat mis au point avec un robot, pas encore éprouvé par un joueur ; sons mesurés, jamais écoutés.
- **Rejouer** :

```powershell
git worktree add ..\fanal-v0.8.0 v0.8.0; & ..\fanal-v0.8.0\Fanal.exe
```

## v0.9.0 — Le monde d'en dessous

- **Heure** : 15:22 · **écoulé** : 1 h 48
- **Visible** : les cavernes ont maintenant quatre **milieux** : jardins de lampignons géants sous des **lianes luisantes** couleur laiton, **géodes** d'améthe, coulées de **roche ardente** qui brûlent qui s'y attarde debout (accroupi, on passe), salles à **concrétions** et piliers. Une brume froide laisse deviner les volumes. Six blocs nouveaux à rapporter pour bâtir. En surface, la **neige tient au sol** et sur les branches pendant les averses froides, puis fond.
- **Captures en plus** : `captures/v0.9.0-dessous.png`, `captures/v0.9.0-jardin.png`, `captures/v0.9.0-neige.png`.
- **Tests** : les huit scénarios précédents sans échec, plus `--test grotte` 5/5 et surtout `--test partie` 13/13 : un robot part les mains vides dans le vrai monde, abat ses arbres, fabrique ses outils à la souris, creuse, bâtit un refuge de 45 blocs, y passe la nuit, quitte par le menu, reprend et retrouve chaque bloc. Vol rapide : médiane 4,5 ms en 1920×1080, 7,6 ms en 3440×1440.
- **Corrigé** : la faim vidait la jauge en une seule journée, même sans effort ; elle laisse maintenant finir le premier jour sans manger.
- **Défauts connus** : les milieux souterrains n'apparaissent que dans les régions créées depuis cette version ; la neige au sol est un manteau visuel, elle ne se ramasse pas ; sons mesurés, jamais écoutés.
- **Rejouer** :

```powershell
git worktree add ..\fanal-v0.9.0 v0.9.0; & ..\fanal-v0.9.0\Fanal.exe
```

## v0.10.0 — Les mains du bâtisseur

- **Heure** : 15:28 · **écoulé** : 1 h 54
- **Visible** : on voit enfin son **bras** : poing nu qui frappe, main qui serre l'outil. Nouvel outil, la **truelle** : un clic droit prolonge toute la face visée avec le même bloc et la même forme, jusqu'à 32 d'un coup, puisés dans le sac ; un contour doré et le nombre annoncent la pose, et s'accroupir la limite à une rangée. Clic du milieu pour prendre en main le bloc visé, même en survie. Des **feuilles** tombent des arbres et se posent.
- **Captures en plus** : `captures/v0.10.0-truelle.png`, `captures/v0.10.0-bras.png`.
- **Tests** : les dix scénarios précédents sans échec, plus `--test batir` 5/5 (rang de mur, réserve jamais dépassée, rangée accroupie, joueur jamais emmuré, clic du milieu).
- **Corrigé** : les herbes hautes bouchaient la vue au départ, elles s'effacent maintenant devant l'œil ; les conseils chevauchaient la boussole ; trame visible dans les rais sous-marins. README complet avec commandes et première journée.
- **Défauts connus** : la pose à la truelle ne s'annule pas ; sons mesurés, jamais écoutés.
- **Rejouer** :

```powershell
git worktree add ..\fanal-v0.10.0 v0.10.0; & ..\fanal-v0.10.0\Fanal.exe
```

## v0.11.0 — La lumière canalisée

- **Heure** : 15:41 · **écoulé** : 2 h 07
- **Visible** : la **lentille** concentre la lumière reçue dans son dos et la projette en **rayon** jusqu'à 24 blocs. Le rayon est fait de vraie lumière : il compose la pierre de veille au loin, chasse l'encre, passe de lentille en lentille, envoie le soleil au fond d'une grotte, et se coupe quand un corps le traverse. La **veilleuse** s'allume seule à la tombée du jour. De quoi bâtir ponts à distance, portes de nuit et trappes. Seizième étape du carnet. Les **herbes se couchent** autour du promeneur.
- **Captures en plus** : `captures/v0.11.0-rayon.png`, `captures/v0.11.0-rayon-nuit.png`.
- **Tests** : les onze scénarios précédents sans échec, plus `--test rayon` 10/10 et un **singe** (`--test singe1`, `singe2`…) qui joue au hasard 45 secondes à toute allure : sur onze passages, plus de 530 000 pas de jeu, 220 voyages et 180 sauvegardes reprises sans plantage ni fuite de mémoire.
- **Corrigé** : la pierre de veille prenait la teinte verte du biome ; midi un peu trop clair.
- **Défauts connus** : la lentille vise le long des axes seulement ; un rayon ne traverse pas l'eau ; sons mesurés, jamais écoutés.
- **Rejouer** :

```powershell
git worktree add ..\fanal-v0.11.0 v0.11.0; & ..\fanal-v0.11.0\Fanal.exe
```

## v0.12.0 — Ramener la vie

- **Heure** : 15:48 · **écoulé** : 2 h 14
- **Visible** : les hameaux en ruine sont éteints. Rallumez leurs lampadaires et **trois habitants reviennent**, lampe à la main : ils flânent le jour, veillent autour du puits la nuit, vous saluent d'un mot. L'encre n'approche plus du lieu. Quatre métiers (moulin, forge, optique, cartes) proposent un **troc** renouvelé chaque aube ; le cartographe situe phares et épaves inconnus. Dix-septième étape du carnet.
- **Captures en plus** : `captures/v0.12.0-hameau.png`, `captures/v0.12.0-hameau-nuit.png`, `captures/v0.12.0-troc.png`.
- **Tests** : `--test hameau` 9/9 (rallumage, promenade, conversation, prix et limite du jour, renseignements, reprise) et les douze scénarios précédents sans échec.
- **Défauts connus** : les habitants ne réparent pas leurs maisons et ne dorment pas ; sons mesurés, jamais écoutés.
- **Rejouer** :

```powershell
git worktree add ..\fanal-v0.12.0 v0.12.0; & ..\fanal-v0.12.0\Fanal.exe
```

## v0.13.0 — La mer

- **Heure** : 15:56 · **écoulé** : 2 h 22
- **Visible** : une **barque** à rames avec sa lampe de proue, qui file, vire, tangue et cogne. Sous l'eau, des **récifs** de corail lumineux en trois teintes, des **temples noyés** avec trésor, des **évents** qui rendent le souffle (et permettent de bâtir au fond), des bancs de **méduses veilleuses** qui montent briller en surface la nuit. Vagues redessinées : plus de carreaux visibles. Neige au soleil moins brûlée. Dix-huitième étape du carnet.
- **Captures en plus** : `captures/v0.13.0-barque.png`, `captures/v0.13.0-meduses.png`, `captures/v0.13.0-recif.png`, `captures/v0.13.0-temple-nuit.png`.
- **Tests** : `--test mer` 12/12 (mise à l'eau, rame, virage, choc, descente, souffle, coffre, méduses, reprise) et les treize scénarios précédents sans échec.
- **Défauts connus** : dans un monde plus ancien, seules les colonnes modifiées par le joueur gardent leur ancien fond marin ; sons mesurés, jamais écoutés.
- **Rejouer** :

```powershell
git worktree add ..\fanal-v0.13.0 v0.13.0; & ..\fanal-v0.13.0\Fanal.exe
```

## v0.14.0 — L'œil libre

- **Heure** : 16:03 · **écoulé** : 2 h 29
- **Visible** : **mode photo** (P) : monde figé, caméra libre, focale, heure du jour, repères des tiers. L'objet tenu apparaît dans la main du personnage en vue extérieure. Page des **commandes** complète, depuis les réglages et la pause. Un nom est proposé pour chaque nouveau monde.
- **Captures en plus** : `captures/v0.14.0-personnage.png`, `captures/v0.14.0-commandes.png`.
- **Tests** : `--test photo` 8/8, les quatorze scénarios précédents sans échec, trois singes de plus sur les nouveautés de la mer (133 000 pas de jeu, sans plantage).
- **Corrigé** : le texte d'aide débordait du panneau des réglages ; deux images prises dans la même seconde s'écrasaient.
- **Défauts connus** : touches non réassignables ; sons mesurés, jamais écoutés.
- **Rejouer** :

```powershell
git worktree add ..\fanal-v0.14.0 v0.14.0; & ..\fanal-v0.14.0\Fanal.exe
```

## v0.15.0 — Miroirs et vitraux

- **Heure** : 16:17 · **écoulé** : 2 h 43
- **Visible** : **miroirs** qui coudent les rayons (six orientations, clic droit) ; **vitraux** garance, mousse et azur. Le soleil peint leurs couleurs au sol et dans l'air. Un rayon teint change de nature : le rouge **brûle** les bêtes, le vert **fait pousser**, l'azur **porte le joueur** et tourne avec les miroirs. Fenêtres des phares en vitrail. Carnet sur deux colonnes, dix-neuf étapes.
- **Captures en plus** : `captures/v0.15.0-rayons.png`, `captures/v0.15.0-chapelle.png`.
- **Tests** : `--test vitrail` 10/10, les quinze scénarios précédents sans échec.
- **Corrigé** : les blocs de la mer (coraux, évent) manquaient dans l'inventaire créatif.
- **Défauts connus** : les rayons suivent les axes ; le miroir montre le ciel, pas la scène ; dans un monde ancien, les phares déjà modifiés gardent leurs fenêtres claires.
- **Rejouer** :

```powershell
git worktree add ..\fanal-v0.15.0 v0.15.0; & ..\fanal-v0.15.0\Fanal.exe
```

## v0.16.0 — À votre main

- **Heure** : 16:22 · **écoulé** : 2 h 48
- **Visible** : **touches réassignables** (Réglages → Commandes ; les aides à l'écran suivent). Chaque monde garde une **vignette** de l'endroit où on l'a quitté. Réglages : balancement de la vue, taille de l'interface.
- **Captures en plus** : `captures/v0.16.0-commandes.png`, `captures/v0.16.0-mondes.png`.
- **Tests** : `--test touches` 8/8, vignette vérifiée dans la partie complète, les seize autres scénarios sans échec. `--perf` en 1920×1080 : médiane 5,5 ms, 99 % sous 11,3 ms.
- **Défauts connus** : les boutons de la souris ne se réassignent pas ; un monde jamais mis en pause n'a pas encore de vignette ; sons mesurés, jamais écoutés.
- **Rejouer** :

```powershell
git worktree add ..\fanal-v0.16.0 v0.16.0; & ..\fanal-v0.16.0\Fanal.exe
```

## v0.17.0 — L'équerre

- **Heure** : 16:30 · **écoulé** : 2 h 56
- **Visible** : **l'équerre du bâtisseur**, un bloc qui reflète ce qu'on bâtit autour de lui, d'un côté, de l'autre ou en croix : un quart de pavillon posé, le pavillon entier debout. Aperçu bleu des reflets, truelle comprise. Midi plus vif et plus profond. Vingtième étape au carnet.
- **Captures en plus** : `captures/v0.17.0-pavillon.png`, `captures/v0.17.0-apercu.png`.
- **Tests** : `--test equerre` 11/11 (dont le reflet géométrique des 56 formes orientées) et les dix-sept autres scénarios sans échec.
- **Corrigé** : filets vert pâle au bas des blocs d'herbe et petits traits gris au-dessus des herbes hautes.
- **Défauts connus** : l'équerre ne reflète ni les coffres, ni les fourneaux, ni les lits ; sons mesurés, jamais écoutés.
- **Rejouer** :

```powershell
git worktree add ..\fanal-v0.17.0 v0.17.0; & ..\fanal-v0.17.0\Fanal.exe
```

## v0.18.0 — La lumière chante

- **Heure** : 16:47 · **écoulé** : 3 h 13
- **Visible** : **les carillons**. Une impulsion parcourt chaque rayon et fait sonner ceux qu'elle traverse : la distance fait le rythme, la couleur du vitrail le timbre, la longueur du rayon la boucle. La musique du jeu se tait pour écouter et les moutelles dansent. **U annule la dernière pose**, reflets et truelle compris, et rend les blocs. Vingt et unième étape au carnet.
- **Captures en plus** : `captures/v0.18.0-chant.png`.
- **Tests** : `--test chant` 10/10 (ordre, mesure, timbre, annulation sans duplication, rechargement), justesse des 60 notes mesurée par analyse de fréquence, les dix-huit autres scénarios sans échec.
- **Corrigé** : la pose à la truelle ne s'annulait pas (défaut noté en v0.10) ; explications du carnet coupées quand elles étaient longues.
- **Défauts connus** : l'annulation oublie les gestes à la fermeture du monde ; sons mesurés, jamais écoutés.
- **Rejouer** :

```powershell
git worktree add ..\fanal-v0.18.0 v0.18.0; & ..\fanal-v0.18.0\Fanal.exe
```

## v0.19.0 — La lanterne vivante

- **Heure** : 16:56 · **écoulé** : 3 h 22
- **Visible** : **le gobe-lueur**, un batracien des grottes qui avale les torches d'un coup de langue ; son ventre s'allume d'autant. Frappé, il les rend et détale ; nourri de trois lumières, il devient un compagnon qui remplace le fanal, retient l'encre et rend solide la pierre de veille. Vingt-deuxième étape au carnet.
- **Captures en plus** : `captures/v0.19.0-gobe-lueur.png`.
- **Tests** : `--test gobe` 9/9 (vol, fuite, apprivoisement, suite, lumière, rechargement, apparition sous terre), les dix-neuf autres scénarios sans échec.
- **Corrigé** : le surcroît de couleur de midi annoncé en v0.17 n'agissait pas (seule la brume avait changé) ; il agit maintenant.
- **Défauts connus** : deux gobe-lueurs au plus éclairent le décor en même temps ; sons mesurés, jamais écoutés.
- **Rejouer** :

```powershell
git worktree add ..\fanal-v0.19.0 v0.19.0; & ..\fanal-v0.19.0\Fanal.exe
```

## v0.20.0 — Les hameaux se relèvent

- **Heure** : 17:08 · **écoulé** : 3 h 34
- **Visible** : une fois leurs lampadaires rallumés, **les habitants rebâtissent leur hameau pierre après pierre**, sous vos yeux ou en votre absence, jusqu'à la porte et à la lanterne de chaque maison ; le catalogue créatif est classé en rayons ; l'équerre reflète aussi coffres, fourneaux et couches.
- **Captures en plus** : `captures/v0.20.0-hameau-avant.png` et `captures/v0.20.0-hameau-apres.png`, même point de vue.
- **Tests** : `--test hameau` 12/12 (travail sur place, rattrapage après deux jours, respect des blocs du joueur, reprise), `--test equerre` 12/12, les dix-huit autres scénarios sans échec.
- **Corrigé** : les coraux figuraient deux fois au catalogue ; les conseils d'artisanat trop longs étaient coupés, ils passent sur deux lignes.
- **Défauts connus** : les habitants travaillent depuis la façade, sans échelle ni échafaudage ; ils ne dorment pas ; sons mesurés, jamais écoutés.
- **Rejouer** :

```powershell
git worktree add ..\fanal-v0.20.0 v0.20.0; & ..\fanal-v0.20.0\Fanal.exe
```

## v0.21.0 — Les lanternes célestes

- **Heure** : 17:16 · **écoulé** : 3 h 42
- **Visible** : **des lanternes de papier qui montent dans la nuit.** Les habitants d'un hameau rebâti en lâchent chaque soir ; le joueur peut en fabriquer pour baliser un refuge, visible à des centaines de blocs, ou pour éclairer une salle : sous un plafond, elles s'arrêtent et repoussent l'encre.
- **Captures en plus** : `captures/v0.21.0-lanternes.png` (mise en scène : hameau achevé et 60 lanternes lâchées par l'outil de capture).
- **Tests** : `--test celeste` 6/6 (fabrication, lâcher, montée, plafond, rechargement, extinction), `--test hameau` 13/13 (fête du soir), les dix-neuf autres scénarios sans échec.
- **Défauts connus** : une lanterne céleste ne compose pas la pierre de veille ; sa dérive ne contourne pas les îles du ciel ; sons mesurés, jamais écoutés.
- **Rejouer** :

```powershell
git worktree add ..\fanal-v0.21.0 v0.21.0; & ..\fanal-v0.21.0\Fanal.exe
```

## v1.0.0 — Version finale

- **Heure** : 17:42 · **écoulé** : 4 h 08
- **Visible** : même contenu que la v0.21.0, vérifié de bout en bout ; les bâtisseurs des hameaux travaillent plus régulièrement ; limites connues réunies dans le README.
- **Tests** : partie complète du départ mains vides au rechargement (`--test partie`, construction retrouvée bloc pour bloc), les vingt autres scénarios, le lancement en fenêtre, et `--test anciens` : des mondes créés par les v0.2.0, v0.5.0, v0.9.0, v0.12.0, v0.15.0, v0.18.0 et v0.20.0 s'ouvrent, se réécrivent et se rouvrent sans écart.
- **Corrigé** : un bâtisseur coincé derrière une maison ralentissait le chantier de moitié ; ils convergent maintenant à deux, par deux côtés (8 à 10 pierres en 90 s sur six tirages, contre 3 à 7).
- **Défauts connus** : voir « Limites connues » dans le README ; sons mesurés, jamais écoutés.
- **Rejouer** :

```powershell
git worktree add ..\fanal-v1.0.0 v1.0.0; & ..\fanal-v1.0.0\Fanal.exe
```

## v1.0.1 — La nef retrouvée, et des installateurs

- **Date** : 24 décembre 2026 (hors défi)
- **Visible** : la nef en vol se voit de nouveau. Installateur Windows et image disque macOS.
- **Corrigé** : la réserve de modèles de la carte graphique avait une taille fixe ; objets et créatures ajoutés depuis la v0.5.0 l'avaient remplie, et la coque de la nef, arrivée la dernière, était ignorée sans un mot. Elle s'agrandit maintenant au besoin. L'exécutable n'exige plus la bibliothèque Visual C++. Toute sortie enregistre le monde, Cmd+Q sous macOS compris.
- **Tests** : `--test nef` vérifie désormais que la coque, les objets et les créatures sont bien sur la carte graphique.
- **Rejouer** :

```powershell
git worktree add ..\fanal-v1.0.1 v1.0.1; & ..\fanal-v1.0.1\Fanal.exe
```

## v1.0.2 — Une mémoire qui ne déborde plus

- **Date** : 25 décembre 2026 (hors défi)
- **Visible** : rien de nouveau. Première version avec des installateurs à télécharger : ceux de la v1.0.1 n'ont jamais été publiés.
- **Corrigé** : sur une carte graphique très lente ou absente, les images s'empilaient en mémoire jusqu'à l'épuiser. Le jeu garde maintenant deux images d'avance au plus. La mesure de mémoire des essais, propre à Windows, ne gêne plus la compilation sous macOS. Chaque paquet se publie dès que son essai passe, sans attendre l'autre.
- **Tests** : les 22 scénarios passent sur RTX 4060. `FANAL_API=logiciel` joue sans carte graphique, comme les machines de GitHub ; le robot y simule tout mais ne dessine qu'une image sur vingt. `--test nef` y passe aussi.
- **Rejouer** :

```powershell
git worktree add ..\fanal-v1.0.2 v1.0.2; & ..\fanal-v1.0.2\Fanal.exe
```
