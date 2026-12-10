//! Les fichiers : passer de l'app au ploxion et retour.
//!
//! - `lire` : une sauvegarde complète de l'app (Paramètres → Sauvegarde complète, ou `data.json`), un fichier
//!   du ploxion, ou le contenu d'un lien de partage → la prog (légère).
//! - `ecrire` : le fichier du ploxion, `{"irisprog":"prog/1","prog":{…}}`. Il n'a volontairement pas de liste
//!   `artists` à la racine : l'ancien bouton « Restaurer une sauvegarde » de l'app le refuse, au lieu de
//!   remplacer des fiches complètes par des fiches légères.
//! - `lien` : ce qui part dans un lien de partage (la timetable affichée et ses artistes ; cachets, budgets et
//!   statuts de booking seulement si on le demande).
//! - `reporter` : applique la prog du ploxion à une sauvegarde complète de l'app SANS toucher au reste
//!   (contacts, mails, messages, liens, photos, notes, historique restent tels quels).

use crate::json::J;
use crate::modele::{norme, Artiste, Prog};

pub const FORMAT: &str = "prog/1";
pub const FORMAT_LIEN: &str = "lien/1";

/// D'où vient ce qu'on a lu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Origine {
    Sauvegarde,
    Ploxion,
    Lien,
}

pub fn lire(texte: &str) -> Result<(Prog, Origine), String> {
    let j = J::lire(texte.trim_start_matches('\u{feff}').trim()).ok_or("Ce fichier n'est pas du JSON.")?;
    lire_json(&j)
}

pub fn lire_json(j: &J) -> Result<(Prog, Origine), String> {
    if let Some(f) = j.cle("irisprog").and_then(J::texte) {
        let origine = match f {
            FORMAT => Origine::Ploxion,
            FORMAT_LIEN => Origine::Lien,
            _ => return Err(format!("Ce fichier vient d'une version plus récente ({}).", f.chars().take(20).collect::<String>())),
        };
        let p = j.cle("prog").filter(|p| matches!(p, J::Objet(_))).ok_or("Ce fichier est incomplet.")?;
        return Ok((Prog::lire(p), origine));
    }
    if matches!(j.cle("artists"), Some(J::Liste(_))) {
        return Ok((Prog::lire(j), Origine::Sauvegarde));
    }
    Err("Ce fichier n'est pas une sauvegarde IrisProg.".into())
}

pub fn ecrire(p: &Prog) -> String {
    J::objet(vec![("irisprog", J::texte_de(FORMAT)), ("prog", p.ecrire(true))]).ecrire()
}

/// Le contenu d'un lien de partage : la timetable affichée, les artistes qu'elle cite (retenus ou en piste).
/// `avec_booking` ajoute tous les artistes proposés, leurs statuts, les cachets et les budgets.
pub fn lien(p: &Prog, avec_booking: bool) -> J {
    let mut q = Prog { reglages: p.reglages.clone(), active: String::new(), ..Default::default() };
    if let Some(g) = p.grille_active() {
        q.active = g.id.clone();
        q.grilles.push(g.clone());
    }
    let cite = |a: &Artiste| q.grilles.iter().any(|g| g.blocs.iter().any(|b| b.artiste == a.id || b.pistes.contains(&a.id)));
    q.artistes = p.artistes.iter().filter(|a| cite(a) || (avec_booking && !p.statut(&a.id).is_empty())).cloned().collect();
    if avec_booking {
        let e = p.edition();
        q.propositions = p.propositions.iter().filter(|x| x.edition == e).cloned().collect();
    }
    J::objet(vec![("irisprog", J::texte_de(FORMAT_LIEN)), ("prog", q.ecrire(avec_booking))])
}

/// Ce que `reporter` a changé dans la sauvegarde.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Report {
    pub artistes_ajoutes: usize,
    pub artistes_modifies: usize,
    pub statuts: usize,
    pub propositions_retirees: usize,
    pub grilles: usize,
}

impl Report {
    pub fn phrase(&self) -> String {
        let mut l = Vec::new();
        let mut dire = |n: usize, t: &str| {
            if n > 0 {
                l.push(format!("{} {}", n, t));
            }
        };
        dire(self.grilles, "timetable(s) reprise(s)");
        dire(self.artistes_ajoutes, "artiste(s) ajouté(s)");
        dire(self.artistes_modifies, "fiche(s) mise(s) à jour");
        dire(self.statuts, "statut(s) de booking");
        dire(self.propositions_retirees, "proposition(s) retirée(s)");
        if l.is_empty() { "Rien à reprendre : la sauvegarde est déjà à jour.".into() } else { format!("Repris du ploxion : {}.", l.join(", ")) }
    }
}

fn poser(o: &mut J, k: &str, v: J) -> bool {
    let J::Objet(p) = o else { return false };
    match p.iter_mut().find(|(c, _)| c == k) {
        Some((_, x)) if *x == v => false,
        Some((_, x)) => {
            *x = v;
            true
        }
        None => {
            p.push((k.to_string(), v));
            true
        }
    }
}
fn enfant<'a>(o: &'a mut J, k: &str, defaut: J) -> &'a mut J {
    let J::Objet(p) = o else { unreachable!("enfant() sur un objet seulement") };
    if !p.iter().any(|(c, _)| c == k) {
        p.push((k.to_string(), defaut));
    }
    p.iter_mut().find(|(c, _)| c == k).map(|(_, v)| v).unwrap()
}
fn id_txt(j: &J) -> String {
    match j.cle("id") {
        Some(J::Texte(s)) => s.clone(),
        Some(J::Nombre(n)) if n.fract() == 0.0 => format!("{}", *n as i64),
        _ => String::new(),
    }
}
fn ou_nul(n: Option<f64>) -> J {
    n.map(J::Nombre).unwrap_or(J::Nul)
}

/// Une fiche complète et vide, comme `blankArtist()` de l'app.
fn fiche_neuve(a: &Artiste, maintenant: &str) -> J {
    let vide = || J::texte_de("");
    J::objet(vec![
        ("id", J::texte_de(&a.id)),
        ("name", J::texte_de(&a.nom)),
        ("photo", vide()),
        ("styles", J::Liste(a.styles.iter().map(|s| J::texte_de(s)).collect())),
        ("country", J::texte_de(&a.pays)),
        ("city", J::texte_de(&a.ville)),
        ("formation", J::texte_de(&a.formation)),
        ("bio", vide()),
        ("status", J::texte_de("proposition")),
        ("priority", J::Nombre(a.priorite as f64)),
        ("source", vide()),
        ("foundVia", vide()),
        ("availability", vide()),
        ("listeners", J::Nul),
        ("links", J::objet(["spotify", "instagram", "youtube", "soundcloud", "facebook", "tiktok", "website"].iter().map(|k| (*k, vide())).collect())),
        ("contact", J::objet(["agency", "name", "email", "phone"].iter().map(|k| (*k, vide())).collect())),
        (
            "fee",
            J::objet(vec![
                ("amount", ou_nul(a.cachet.montant)),
                ("max", ou_nul(a.cachet.max)),
                ("currency", J::texte_de(&a.cachet.devise)),
                ("type", J::texte_de(&a.cachet.genre)),
                ("includes", J::Objet(Vec::new())),
                ("notes", vide()),
            ]),
        ),
        ("notes", vide()),
        ("tags", J::Liste(Vec::new())),
        ("history", J::Liste(vec![J::objet(vec![("d", J::texte_de(maintenant)), ("t", J::texte_de("Ajouté depuis le ploxion Prog"))])])),
        ("mailLinks", J::Liste(Vec::new())),
        ("messages", J::Liste(Vec::new())),
        ("log", J::Liste(Vec::new())),
        ("createdAt", J::texte_de(maintenant)),
        ("updatedAt", J::texte_de(maintenant)),
    ])
}

/// Applique `prog` (ce que le ploxion a) à `sauvegarde` (le document complet de l'app) et rend le document à jour.
///
/// Le ploxion gagne sur ce qu'il gère : nom, styles, origine, formation, priorité et cachet (montant, max, devise,
/// type) des artistes qu'il connaît, statuts de booking de l'édition, timetables, édition / dates / budget / taux.
/// Tout le reste de la sauvegarde est gardé. Aucun artiste n'est supprimé, aucune timetable non plus.
pub fn reporter(sauvegarde: &J, prog: &Prog, maintenant: &str) -> Result<(J, Report), String> {
    if !matches!(sauvegarde.cle("artists"), Some(J::Liste(_))) {
        return Err("Ce fichier n'est pas une sauvegarde complète d'IrisProg.".into());
    }
    let mut doc = sauvegarde.clone();
    let mut r = Report::default();

    // --- les artistes : id du ploxion → id dans la sauvegarde
    let mut carte: Vec<(String, String)> = Vec::new();
    {
        let J::Liste(fiches) = enfant(&mut doc, "artists", J::Liste(Vec::new())) else { unreachable!() };
        for a in &prog.artistes {
            let n = norme(&a.nom);
            let rang = fiches.iter().position(|f| id_txt(f) == a.id).or_else(|| fiches.iter().position(|f| f.cle("name").and_then(J::texte).map(norme).as_deref() == Some(n.as_str())));
            let Some(i) = rang else {
                fiches.push(fiche_neuve(a, maintenant));
                carte.push((a.id.clone(), a.id.clone()));
                r.artistes_ajoutes += 1;
                continue;
            };
            carte.push((a.id.clone(), id_txt(&fiches[i])));
            let f = &mut fiches[i];
            if !matches!(f, J::Objet(_)) {
                continue;
            }
            let mut change = poser(f, "name", J::texte_de(&a.nom));
            change |= poser(f, "styles", J::Liste(a.styles.iter().map(|s| J::texte_de(s)).collect()));
            change |= poser(f, "country", J::texte_de(&a.pays));
            change |= poser(f, "city", J::texte_de(&a.ville));
            change |= poser(f, "formation", J::texte_de(&a.formation));
            change |= poser(f, "priority", J::Nombre(a.priorite as f64));
            let fee = enfant(f, "fee", J::Objet(Vec::new()));
            if !matches!(fee, J::Objet(_)) {
                *fee = J::Objet(Vec::new());
            }
            // un montant absent des deux côtés (clé manquante ou null) n'est pas un changement
            for (k, v) in [("amount", a.cachet.montant), ("max", a.cachet.max)] {
                let avant = crate::modele::nb(fee, k);
                if avant != v {
                    poser(fee, k, ou_nul(v));
                    change = true;
                }
            }
            change |= poser(fee, "currency", J::texte_de(&a.cachet.devise));
            change |= poser(fee, "type", J::texte_de(&a.cachet.genre));
            if change {
                poser(f, "updatedAt", J::texte_de(maintenant));
                r.artistes_modifies += 1;
            }
        }
    }
    let vers = |id: &str| carte.iter().find(|(de, _)| de == id).map(|(_, a)| a.clone()).unwrap_or_default();

    // --- les réglages (les autres clés restent)
    {
        let s = enfant(&mut doc, "settings", J::Objet(Vec::new()));
        if !matches!(s, J::Objet(_)) {
            *s = J::Objet(Vec::new());
        }
        poser(s, "edition", J::texte_de(&prog.reglages.edition));
        poser(s, "dateStart", J::texte_de(&prog.reglages.date_debut));
        poser(s, "dateEnd", J::texte_de(&prog.reglages.date_fin));
        poser(s, "budget", J::Nombre(prog.reglages.budget));
        let t = enfant(s, "rates", J::Objet(Vec::new()));
        if !matches!(t, J::Objet(_)) {
            *t = J::Objet(Vec::new());
        }
        for (k, v) in &prog.reglages.taux {
            poser(t, k, J::Nombre(*v));
        }
    }

    // --- les propositions de l'édition
    {
        let edition = prog.edition().to_string();
        let l = enfant(&mut doc, "proposals", J::Liste(Vec::new()));
        if !matches!(l, J::Liste(_)) {
            *l = J::Liste(Vec::new());
        }
        let J::Liste(props) = l else { unreachable!() };
        let de = |x: &J| (x.cle("artistId").and_then(J::texte).unwrap_or("").to_string(), x.cle("edition").and_then(J::texte).unwrap_or("").to_string());
        for x in &prog.propositions {
            let artiste = vers(&x.artiste);
            if artiste.is_empty() {
                continue;
            }
            match props.iter_mut().find(|y| de(y) == (artiste.clone(), x.edition.clone())) {
                Some(y) => {
                    if poser(y, "status", J::texte_de(&x.statut)) {
                        r.statuts += 1;
                    }
                }
                None => {
                    let mut n = x.clone();
                    n.artiste = artiste;
                    if n.ajoute.is_empty() {
                        n.ajoute = maintenant.to_string();
                    }
                    props.push(n.ecrire());
                    r.statuts += 1;
                }
            }
        }
        // retiré des propositions dans le ploxion : retiré ici aussi (seulement pour les artistes qu'il connaît)
        let avant = props.len();
        props.retain(|y| {
            let (a, e) = de(y);
            let connu = carte.iter().find(|(_, chez)| *chez == a).map(|(du_ploxion, _)| du_ploxion.clone());
            !(e == edition && connu.map(|id| prog.proposition(&id).is_none()).unwrap_or(false))
        });
        r.propositions_retirees = avant - props.len();
    }

    // --- les timetables du ploxion remplacent celles de même id ; les autres restent
    {
        let l = enfant(&mut doc, "timetables", J::Liste(Vec::new()));
        if !matches!(l, J::Liste(_)) {
            *l = J::Liste(Vec::new());
        }
        let J::Liste(tts) = l else { unreachable!() };
        for g in &prog.grilles {
            let mut g = g.clone();
            for b in &mut g.blocs {
                b.artiste = vers(&b.artiste);
                b.pistes = b.pistes.iter().map(|i| vers(i)).filter(|i| !i.is_empty()).collect();
            }
            let n = g.ecrire(true);
            match tts.iter_mut().find(|t| id_txt(t) == g.id) {
                Some(t) => {
                    if crate::modele::Grille::lire(t).as_ref() != Some(&g) {
                        *t = n;
                        r.grilles += 1;
                    }
                }
                None => {
                    tts.push(n);
                    r.grilles += 1;
                }
            }
        }
    }
    if !prog.active.is_empty() {
        poser(&mut doc, "ttActive", J::texte_de(&prog.active));
    }
    Ok((doc, r))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exemple;

    /// Une sauvegarde complète comme l'app l'écrit : des fiches avec contact, liens, messages, et des clés en plus.
    fn sauvegarde() -> J {
        let p = exemple::prog();
        let mut doc = p.ecrire(true);
        let J::Liste(l) = enfant(&mut doc, "artists", J::Nul) else { panic!() };
        for (i, a) in p.artistes.iter().enumerate() {
            let mut f = fiche_neuve(a, "2026-11-01T10:00:00.000Z");
            poser(enfant(&mut f, "contact", J::Nul), "email", J::texte_de(&format!("booking{}@exemple.example", i)));
            poser(&mut f, "notes", J::texte_de("note interne"));
            poser(&mut f, "messages", J::Liste(vec![J::objet(vec![("text", J::texte_de("bonjour"))])]));
            poser(enfant(&mut f, "fee", J::Nul), "notes", J::texte_de("hors TVA"));
            l[i] = f;
        }
        poser(enfant(&mut doc, "settings", J::Nul), "theme", J::texte_de("dark"));
        poser(&mut doc, "autre", J::texte_de("gardé"));
        doc
    }

    #[test]
    fn lire_les_trois_sortes_de_fichier() {
        let p = exemple::prog();
        let (a, o) = lire(&sauvegarde().ecrire()).unwrap();
        assert_eq!((a, o), (p.clone(), Origine::Sauvegarde));
        let (b, o) = lire(&ecrire(&p)).unwrap();
        assert_eq!((b, o), (p.clone(), Origine::Ploxion));
        let (c, o) = lire(&format!("\u{feff} {}", lien(&p, true).ecrire())).unwrap();
        assert_eq!(o, Origine::Lien);
        assert_eq!(c.grilles, vec![p.grille_active().unwrap().clone()]);
        assert!(lire("pas du json").is_err());
        assert!(lire("{\"x\":1}").unwrap_err().contains("sauvegarde IrisProg"));
        assert!(lire("{\"irisprog\":\"prog/9\",\"prog\":{}}").unwrap_err().contains("plus récente"));
        // le fichier du ploxion n'a pas de liste « artists » à la racine : l'ancien « Restaurer » de l'app le refuse
        assert!(J::lire(&ecrire(&p)).unwrap().cle("artists").is_none());
    }

    #[test]
    fn un_lien_sans_booking_ne_dit_ni_cachet_ni_budget_ni_statut() {
        let p = exemple::prog();
        let t = lien(&p, false).ecrire();
        for mot in ["fee", "amount", "budget", "rates", "proposals", "status", "confirme"] {
            assert!(!t.contains(mot), "« {} » ne doit pas être dans un lien sans booking", mot);
        }
        let (q, _) = lire(&t).unwrap();
        // seulement les artistes cités par la grille (retenus et pistes)
        assert_eq!(q.artistes.len(), 9);
        assert!(q.artiste("ex-ondine").is_none());
        assert!(q.propositions.is_empty());
        assert_eq!(q.grilles[0].blocs.len(), 10);
        let (q, _) = lire(&lien(&p, true).ecrire()).unwrap();
        assert_eq!(q.artistes.len(), 10);
        assert_eq!(q.statut("ex-nayla"), "confirme");
        assert_eq!(q.grilles[0].scenes[0].budget, 20000.0);
    }

    #[test]
    fn reporter_sans_changement_ne_touche_a_rien() {
        let s = sauvegarde();
        let (p, _) = lire_json(&s).unwrap();
        let (doc, r) = reporter(&s, &p, "2026-12-09T12:00:00.000Z").unwrap();
        assert_eq!(r, Report::default());
        assert_eq!(doc, s);
        assert!(r.phrase().starts_with("Rien à reprendre"));
    }

    #[test]
    fn reporter_garde_tout_le_reste() {
        let s = sauvegarde();
        let (mut p, _) = lire_json(&s).unwrap();
        // dans le ploxion : un cachet changé, un statut changé, une proposition retirée, un artiste neuf placé, un bloc déplacé
        p.artistes[0].cachet.montant = Some(2200.0);
        p.propositions.iter_mut().find(|x| x.artiste == "ex-sora").unwrap().statut = "confirme".into();
        p.propositions.retain(|x| x.artiste != "ex-maelys");
        p.artistes.push(Artiste { id: "neuf1".into(), nom: "Cendre Marine".into(), cachet: crate::modele::Cachet { devise: "CHF".into(), genre: "fixe".into(), ..Default::default() }, ..Default::default() });
        p.grilles[0].blocs[5].artiste = "neuf1".into();
        p.grilles[0].blocs[1].debut += 15;
        p.reglages.budget = 35000.0;
        let (doc, r) = reporter(&s, &p, "2026-12-09T12:00:00.000Z").unwrap();
        assert_eq!(r, Report { artistes_ajoutes: 1, artistes_modifies: 1, statuts: 1, propositions_retirees: 1, grilles: 1 });
        // ce que le ploxion ne connaît pas est intact
        let f0 = &doc.cle("artists").unwrap().liste()[0];
        assert_eq!(f0.cle("contact").unwrap().cle("email").and_then(J::texte), Some("booking0@exemple.example"));
        assert_eq!(f0.cle("notes").and_then(J::texte), Some("note interne"));
        assert_eq!(f0.cle("messages").unwrap().liste().len(), 1);
        assert_eq!(f0.cle("fee").unwrap().cle("notes").and_then(J::texte), Some("hors TVA"));
        assert_eq!(f0.cle("fee").unwrap().cle("amount").and_then(J::nombre), Some(2200.0));
        assert_eq!(f0.cle("updatedAt").and_then(J::texte), Some("2026-12-09T12:00:00.000Z"));
        // une fiche non modifiée garde sa date
        assert_eq!(doc.cle("artists").unwrap().liste()[3].cle("updatedAt").and_then(J::texte), Some("2026-11-01T10:00:00.000Z"));
        assert_eq!(doc.cle("settings").unwrap().cle("theme").and_then(J::texte), Some("dark"));
        assert_eq!(doc.cle("autre").and_then(J::texte), Some("gardé"));
        assert_eq!(doc.cle("artists").unwrap().liste().len(), 11);
        // et relu, c'est bien la prog du ploxion
        let (q, _) = lire_json(&doc).unwrap();
        assert_eq!(q, p);
        // une deuxième fois : plus rien à faire
        let (doc2, r2) = reporter(&doc, &p, "2026-12-10T00:00:00.000Z").unwrap();
        assert_eq!(r2, Report::default());
        assert_eq!(doc2, doc);
    }

    #[test]
    fn reporter_ne_supprime_ni_artiste_ni_timetable() {
        let s = sauvegarde();
        let (mut p, _) = lire_json(&s).unwrap();
        p.artistes.retain(|a| a.id != "ex-ondine");
        p.propositions.retain(|x| x.artiste != "ex-ondine");
        p.grilles.clear();
        let (doc, r) = reporter(&s, &p, "t").unwrap();
        assert_eq!(doc.cle("artists").unwrap().liste().len(), 10);
        assert_eq!(doc.cle("timetables").unwrap().liste().len(), 1);
        // un artiste que le ploxion ne connaît plus garde sa proposition
        assert_eq!(doc.cle("proposals").unwrap().liste().len(), 10);
        assert_eq!(r, Report::default());
        assert!(reporter(&J::lire("{\"irisprog\":\"prog/1\"}").unwrap(), &p, "t").is_err());
    }
}
