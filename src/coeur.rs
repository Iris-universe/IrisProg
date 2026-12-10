// Pont vers la crate `irisprog-coeur` (dossier coeur/) : le modèle de la programmation, partagé avec le ploxion
// « Prog » du xerboxion. Deux gestes : écrire le fichier à donner au ploxion, et reprendre ce qu'il rend SANS
// toucher au reste des données (contacts, mails, messages, liens, photos, notes).
use irisprog_coeur::fichier;
use irisprog_coeur::json::J;
use irisprog_coeur::modele::Prog;
use serde_json::{json, Value};

fn vers_j(v: &Value) -> Result<J, String> {
    J::lire(&v.to_string()).ok_or_else(|| "Données illisibles.".to_string())
}

/// Le fichier du ploxion (`{"irisprog":"prog/1","prog":{…}}`) : seulement la programmation.
pub fn fichier_ploxion(data: &Value) -> Result<String, String> {
    Ok(fichier::ecrire(&Prog::lire(&vers_j(data)?)))
}

/// Applique un fichier du ploxion aux données de l'app. Rend `{ data, resume, changed }` ; rien n'est enregistré ici.
pub fn reprendre(data: &Value, texte: &str, maintenant: &str) -> Result<Value, String> {
    let (prog, origine) = fichier::lire(texte)?;
    if origine == fichier::Origine::Sauvegarde {
        return Err("C'est une sauvegarde complète : utilise « Restaurer une sauvegarde ».".into());
    }
    if origine == fichier::Origine::Lien {
        return Err("C'est le contenu d'un lien de partage, pas le fichier du ploxion.".into());
    }
    let (doc, r) = fichier::reporter(&vers_j(data)?, &prog, maintenant)?;
    let data: Value = serde_json::from_str(&doc.ecrire()).map_err(|e| e.to_string())?;
    Ok(json!({ "data": data, "resume": r.phrase(), "changed": r != fichier::Report::default() }))
}
