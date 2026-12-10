#!/bin/bash
# Copie le modèle (les fichiers de coeur/src sauf lib.rs) dans le cœur du ploxion Prog du xerboxion.
#   coeur/outils/vers-ploxion.sh <chemin de tools/prog/src dans le labo>
# json.rs n'est pas copié : c'est celui du gabarit des ploxions, il doit être identique des deux côtés.
set -euo pipefail
ici="$(cd "$(dirname "$0")/.." && pwd)"
dest="${1:?usage : vers-ploxion.sh <tools/prog/src>}"
[ -f "$dest/plc.rs" ] || { echo "✗ $dest n'est pas le cœur d'un ploxion (pas de plc.rs)" >&2; exit 1; }
cmp -s "$ici/src/json.rs" "$dest/json.rs" || { echo "✗ json.rs diffère entre la crate et le ploxion" >&2; exit 1; }
for f in budget exemple fichier fusion grille modele montant temps; do cp "$ici/src/$f.rs" "$dest/$f.rs"; done
echo "✓ modèle copié dans $dest (puis : cargo test, et le .wasm)"
