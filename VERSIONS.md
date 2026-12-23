# Versions de FANAL

Départ du défi : **23 décembre 2026, 13:34:00** (heure de Paris). Échéance : 18:34:00.

**Rejouer une version** sans toucher au dossier courant : chaque tag contient l'exécutable prêt à lancer. La commande crée un dossier voisin, avec ses propres mondes.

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
