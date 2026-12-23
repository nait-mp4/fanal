#!/usr/bin/env bash
# Prépare une version : compile, copie l'exécutable, refait le plan de comparaison, date VERSIONS.md.
# usage : outils/livrer.sh 0.2.0
set -e
V=$1
sed -i "0,/^version = .*/s//version = \"$V\"/" Cargo.toml
cargo build --release 2>&1 | grep -E "^error" -A8 || true
# un joueur peut avoir l'ancienne version ouverte : on la renomme au lieu de l'écraser
rm -f Fanal.ancien*.exe 2>/dev/null || true
[ -f Fanal.exe ] && mv Fanal.exe "Fanal.ancien$$.exe"
cp target/release/fanal.exe Fanal.exe
rm -f Fanal.ancien*.exe 2>/dev/null || true
# mondes jetables : ne jamais toucher au dossier mondes/ du joueur
FANAL_MONDES="$(mktemp -d)" ./Fanal.exe --capture "captures/v$V.png" --graine fanal --pos 26.5,101,-15.5 --regard 0,-12 --heure 9
S=$(( $(date +%s) - $(date -d "2026-12-23 13:34:00" +%s) ))
E=$(printf "%d h %02d" $((S/3600)) $((S%3600/60)))
sed -i "s/@H@/$(date +%H:%M)/; s/@E@/$E/" VERSIONS.md
echo "v$V · écoulé $E"
