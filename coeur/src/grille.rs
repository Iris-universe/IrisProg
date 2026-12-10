//! La grille horaire : conflits, enchaînement des passages, artistes placés.
//! Mêmes règles que `ui/timetable.js` (conflicts, pack, placedMap, slotLabel).

use crate::modele::{Artiste, Bloc, Grille, Ids, Prog};

pub const VIDE: &str = "Artiste à définir";

/// L'artiste retenu d'un bloc : seulement un bloc « artist » dont l'artiste existe encore dans la base.
pub fn artiste_de<'a>(p: &'a Prog, b: &Bloc) -> Option<&'a Artiste> {
    if b.genre == "artist" { p.artiste(&b.artiste) } else { None }
}

/// Le texte d'un bloc : l'artiste, sinon le nom du bloc, sinon un texte par défaut.
pub fn titre(p: &Prog, b: &Bloc) -> String {
    if let Some(a) = artiste_de(p, b) {
        return a.nom.clone();
    }
    if !b.label.is_empty() {
        return b.label.clone();
    }
    match b.genre.as_str() {
        "artist" => VIDE.into(),
        "break" => "Changement de plateau".into(),
        _ => "Bloc".into(),
    }
}

/// Les blocs en conflit d'un jour (leurs ids, dans l'ordre de la grille) : deux blocs qui se chevauchent sur une
/// même scène, ou un même artiste à deux endroits en même temps.
pub fn conflits(p: &Prog, g: &Grille, jour: &str) -> Vec<String> {
    let du_jour: Vec<&Bloc> = g.blocs.iter().filter(|b| b.jour == jour).collect();
    let mut mauvais: Vec<String> = Vec::new();
    let mut verifier = |mut l: Vec<&Bloc>| {
        l.sort_by_key(|b| b.debut);
        for i in 0..l.len() {
            for j in i + 1..l.len() {
                if l[j].debut >= l[i].fin() {
                    break;
                }
                mauvais.push(l[i].id.clone());
                mauvais.push(l[j].id.clone());
            }
        }
    };
    for s in &g.scenes {
        verifier(du_jour.iter().filter(|b| b.scene == s.id).copied().collect());
    }
    let mut vus: Vec<&str> = Vec::new();
    for b in &du_jour {
        if artiste_de(p, b).is_none() || vus.contains(&b.artiste.as_str()) {
            continue;
        }
        vus.push(&b.artiste);
        let l: Vec<&Bloc> = du_jour.iter().filter(|x| x.artiste == b.artiste && artiste_de(p, x).is_some()).copied().collect();
        if l.len() > 1 {
            verifier(l);
        }
    }
    du_jour.iter().filter(|b| mauvais.contains(&b.id)).map(|b| b.id.clone()).collect()
}

/// Recale les passages d'une scène les uns après les autres à partir du premier, avec un changement de plateau
/// entre deux artistes. Les changements posés par un enchaînement précédent sont refaits.
pub fn enchainer(g: &mut Grille, jour: &str, scene: &str, ids: &mut Ids) {
    let ici = |b: &Bloc| b.jour == jour && b.scene == scene;
    g.blocs.retain(|b| !(ici(b) && b.auto));
    let mut rangs: Vec<usize> = (0..g.blocs.len()).filter(|i| ici(&g.blocs[*i])).collect();
    rangs.sort_by_key(|i| g.blocs[*i].debut);
    let Some(premier) = rangs.first() else { return };
    let mut m = g.blocs[*premier].debut;
    let mut pauses = Vec::new();
    for (k, i) in rangs.iter().enumerate() {
        g.blocs[*i].debut = m;
        m += g.blocs[*i].duree;
        let suivant_artiste = rangs.get(k + 1).map(|n| g.blocs[*n].genre == "artist").unwrap_or(false);
        if g.blocs[*i].genre == "artist" && suivant_artiste && g.changement > 0 {
            pauses.push(Bloc {
                id: ids.suivant(),
                jour: jour.into(),
                scene: scene.into(),
                debut: m,
                duree: g.changement,
                genre: "break".into(),
                label: "Changement de plateau".into(),
                auto: true,
                ..Default::default()
            });
            m += g.changement;
        }
    }
    g.blocs.extend(pauses);
}

/// Où un artiste est placé dans la grille (les blocs où il est retenu).
pub fn places<'a>(p: &Prog, g: &'a Grille, artiste: &str) -> Vec<&'a Bloc> {
    g.blocs.iter().filter(|b| b.artiste == artiste && artiste_de(p, b).is_some()).collect()
}

/// Le début proposé pour un nouveau bloc sur une scène : après le dernier (avec le changement de plateau s'il suit
/// un artiste), sinon au début du jour.
pub fn debut_suivant(g: &Grille, jour: &str, scene: &str, genre: &str) -> i64 {
    let dernier = g.blocs.iter().filter(|b| b.jour == jour && b.scene == scene).max_by_key(|b| b.fin());
    match dernier {
        Some(b) => b.fin() + if b.genre == "artist" && genre == "artist" { g.changement } else { 0 },
        None => g.jour(jour).map(|j| crate::temps::plage(j).0).unwrap_or(18 * 60),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modele::{Jour, Scene};

    fn bloc(id: &str, scene: &str, debut: i64, duree: i64, artiste: &str) -> Bloc {
        Bloc { id: id.into(), jour: "j".into(), scene: scene.into(), debut, duree, genre: "artist".into(), artiste: artiste.into(), ..Default::default() }
    }
    fn base() -> (Prog, Grille) {
        let mut p = Prog::default();
        for n in ["a", "b", "c"] {
            p.artistes.push(Artiste { id: n.into(), nom: n.to_uppercase(), ..Default::default() });
        }
        let g = Grille {
            id: "g".into(),
            jours: vec![Jour { id: "j".into(), label: "Vendredi".into(), date: String::new(), debut: "18:00".into(), fin: "03:00".into() }],
            scenes: vec![Scene { id: "s1".into(), nom: "Grande".into(), budget: 0.0 }, Scene { id: "s2".into(), nom: "Club".into(), budget: 0.0 }],
            duree_set: 60,
            changement: 15,
            ..Default::default()
        };
        (p, g)
    }

    #[test]
    fn chevauchement_sur_une_scene() {
        let (p, mut g) = base();
        g.blocs = vec![bloc("1", "s1", 1200, 60, "a"), bloc("2", "s1", 1230, 60, "b"), bloc("3", "s1", 1290, 30, "c")];
        assert_eq!(conflits(&p, &g, "j"), vec!["1", "2"]);
        g.blocs[1].debut = 1260;
        assert_eq!(conflits(&p, &g, "j"), vec!["2", "3"]);
        g.blocs[2].debut = 1320;
        assert!(conflits(&p, &g, "j").is_empty());
    }

    #[test]
    fn le_meme_artiste_sur_deux_scenes() {
        let (p, mut g) = base();
        g.blocs = vec![bloc("1", "s1", 1200, 60, "a"), bloc("2", "s2", 1230, 60, "a"), bloc("3", "s2", 1330, 30, "b")];
        assert_eq!(conflits(&p, &g, "j"), vec!["1", "2"]);
        // l'un après l'autre : pas de conflit
        g.blocs[1].debut = 1260;
        assert!(conflits(&p, &g, "j").is_empty());
        // un artiste qui n'est plus dans la base ne compte pas ; un autre jour non plus
        g.blocs = vec![bloc("1", "s1", 1200, 60, "zz"), bloc("2", "s2", 1230, 60, "zz")];
        assert!(conflits(&p, &g, "j").is_empty());
        assert!(conflits(&p, &g, "autre").is_empty());
    }

    #[test]
    fn enchainer_pose_les_changements() {
        let (_, mut g) = base();
        let mut pause = bloc("p", "s1", 1400, 30, "");
        pause.genre = "break".into();
        g.blocs = vec![bloc("2", "s1", 1300, 45, "b"), bloc("1", "s1", 1200, 60, "a"), pause, bloc("3", "s1", 1500, 60, "c"), bloc("x", "s2", 1200, 60, "c")];
        let mut ids = Ids::nouveau(1);
        enchainer(&mut g, "j", "s1", &mut ids);
        let de = |id: &str| g.blocs.iter().find(|b| b.id == id).unwrap().debut;
        assert_eq!((de("1"), de("2"), de("p"), de("3")), (1200, 1275, 1320, 1350));
        let autos: Vec<_> = g.blocs.iter().filter(|b| b.auto).map(|b| (b.debut, b.duree)).collect();
        assert_eq!(autos, vec![(1260, 15)]);
        assert_eq!(de("x"), 1200);
        // une deuxième fois : rien ne bouge, pas de doublon
        let avant: Vec<_> = g.blocs.iter().map(|b| (b.debut, b.duree, b.auto)).collect();
        enchainer(&mut g, "j", "s1", &mut ids);
        assert_eq!(avant, g.blocs.iter().map(|b| (b.debut, b.duree, b.auto)).collect::<Vec<_>>());
    }

    #[test]
    fn titres_et_suite() {
        let (p, mut g) = base();
        let mut b = bloc("1", "s1", 1200, 60, "a");
        assert_eq!(titre(&p, &b), "A");
        b.artiste = "parti".into();
        assert_eq!(titre(&p, &b), VIDE);
        b.label = "Tête d'affiche".into();
        assert_eq!(titre(&p, &b), "Tête d'affiche");
        assert_eq!(debut_suivant(&g, "j", "s1", "artist"), 1080);
        g.blocs.push(bloc("1", "s1", 1200, 60, "a"));
        assert_eq!(debut_suivant(&g, "j", "s1", "artist"), 1275);
        assert_eq!(debut_suivant(&g, "j", "s1", "free"), 1260);
    }
}
