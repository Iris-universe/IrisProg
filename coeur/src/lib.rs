//! Le cœur d'IrisProg : le modèle de la programmation et ses règles, sans aucune dépendance (ni Tauri, ni
//! Windows, ni serde), pour servir à la fois à l'app et au ploxion « Prog » du xerboxion (compilé en WASM).
//!
//! - `modele` : réglages, artistes, propositions (booking), timetables, au format de `data.json`
//! - `temps`, `montant` : heures et montants (mêmes règles que `ui/timetable.js`)
//! - `grille` : conflits d'horaires, enchaînement des passages
//! - `budget` : prévu par scène et pour la grille, engagé du booking
//! - `fusion` : ajouter la prog d'un autre sans rien écraser
//! - `fichier` : sauvegarde de l'app ↔ fichier du ploxion, lien de partage, report dans une sauvegarde
//! - `exemple` : une programmation inventée
//!
//! Les fichiers de ce dossier (sauf celui-ci) sont copiés tels quels dans le cœur du ploxion
//! (`tools/prog/src` du labo) : les modifier ici, puis `coeur/outils/vers-ploxion.sh`.

pub mod budget;
pub mod exemple;
pub mod fichier;
pub mod fusion;
pub mod grille;
pub mod json;
pub mod modele;
pub mod montant;
pub mod temps;
