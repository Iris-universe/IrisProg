//! Ajouter la prog de quelqu'un d'autre à la sienne, sans rien écraser : ce qui existe déjà chez soi reste
//! tel quel, seul ce qui manque est ajouté (artistes, propositions, jours, scènes, blocs, timetables).

use crate::modele::{norme, Bloc, Ids, Prog, ARTISTES_MAX, BLOCS_MAX, GRILLES_MAX, JOURS_MAX, SCENES_MAX};

/// Ce qu'une fusion a ajouté, et ce qu'elle a laissé parce que ça existait déjà autrement.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Bilan {
    pub artistes: usize,
    pub propositions: usize,
    pub grilles: usize,
    pub jours: usize,
    pub scenes: usize,
    pub blocs: usize,
    /// blocs présents des deux côtés mais différents : la version d'ici est gardée
    pub gardes: usize,
}

impl Bilan {
    pub fn rien(&self) -> bool {
        self.artistes + self.propositions + self.grilles + self.jours + self.scenes + self.blocs == 0
    }
    pub fn phrase(&self) -> String {
        let mut l = Vec::new();
        let mut dire = |n: usize, un: &str, des: &str| {
            if n > 0 {
                l.push(format!("{} {}", n, if n > 1 { des } else { un }));
            }
        };
        dire(self.artistes, "artiste", "artistes");
        dire(self.grilles, "timetable", "timetables");
        dire(self.jours, "jour", "jours");
        dire(self.scenes, "scène", "scènes");
        dire(self.blocs, "bloc", "blocs");
        dire(self.propositions, "statut de booking", "statuts de booking");
        let mut s = if l.is_empty() { "Rien de nouveau : tu avais déjà tout.".to_string() } else { format!("Ajouté : {}.", l.join(", ")) };
        if self.gardes > 0 {
            s.push_str(&format!(" {} bloc{} différent{} chez toi : ta version est gardée.", self.gardes, if self.gardes > 1 { "s" } else { "" }, if self.gardes > 1 { "s" } else { "" }));
        }
        s
    }
}

/// Ajoute à `mien` ce que `autre` a en plus. Un artiste est reconnu par son id, sinon par son nom.
pub fn fusionner(mien: &mut Prog, autre: &Prog, ids: &mut Ids) -> Bilan {
    let mut b = Bilan::default();
    // une prog vide prend aussi les réglages de l'autre (le nom de l'édition, les dates)
    if mien.vide() && mien.propositions.is_empty() {
        let budget = mien.reglages.budget;
        mien.reglages = autre.reglages.clone();
        if mien.reglages.budget <= 0.0 {
            mien.reglages.budget = budget;
        }
    }
    let edition_mienne = mien.edition().to_string();
    let edition_autre = autre.edition().to_string();
    let traduire = |e: &str| if e == edition_autre { edition_mienne.clone() } else { e.to_string() };

    // les artistes : id de l'autre → id chez moi
    let mut carte: Vec<(String, String)> = Vec::new();
    for a in &autre.artistes {
        let chez_moi = mien.artiste(&a.id).map(|x| x.id.clone()).or_else(|| {
            let n = norme(&a.nom);
            mien.artistes.iter().find(|x| norme(&x.nom) == n).map(|x| x.id.clone())
        });
        match chez_moi {
            Some(id) => carte.push((a.id.clone(), id)),
            None if mien.artistes.len() < ARTISTES_MAX => {
                mien.artistes.push(a.clone());
                carte.push((a.id.clone(), a.id.clone()));
                b.artistes += 1;
            }
            None => {}
        }
    }
    let vers = |id: &str| carte.iter().find(|(de, _)| de == id).map(|(_, a)| a.clone()).unwrap_or_default();

    for x in &autre.propositions {
        let artiste = vers(&x.artiste);
        let edition = traduire(&x.edition);
        if artiste.is_empty() || mien.propositions.iter().any(|y| y.artiste == artiste && y.edition == edition) {
            continue;
        }
        let mut n = x.clone();
        n.id = ids.suivant();
        n.artiste = artiste;
        n.edition = edition;
        mien.propositions.push(n);
        b.propositions += 1;
    }

    let adapter = |x: &Bloc| {
        let mut n = x.clone();
        n.artiste = vers(&x.artiste);
        n.pistes = x.pistes.iter().map(|i| vers(i)).filter(|i| !i.is_empty()).collect();
        n
    };
    for g in &autre.grilles {
        let place = mien.grilles.len() < GRILLES_MAX;
        match mien.grilles.iter_mut().find(|x| x.id == g.id) {
            None if place => {
                let mut n = g.clone();
                n.edition = if g.edition.is_empty() { String::new() } else { traduire(&g.edition) };
                n.blocs = g.blocs.iter().map(adapter).collect();
                b.grilles += 1;
                b.jours += n.jours.len();
                b.scenes += n.scenes.len();
                b.blocs += n.blocs.len();
                mien.grilles.push(n);
            }
            None => {}
            Some(m) => {
                for j in &g.jours {
                    if m.jour(&j.id).is_none() && m.jours.len() < JOURS_MAX {
                        m.jours.push(j.clone());
                        b.jours += 1;
                    }
                }
                for s in &g.scenes {
                    if m.scene(&s.id).is_none() && m.scenes.len() < SCENES_MAX {
                        m.scenes.push(s.clone());
                        b.scenes += 1;
                    }
                }
                for x in &g.blocs {
                    let n = adapter(x);
                    match m.blocs.iter().find(|y| y.id == n.id) {
                        Some(y) => {
                            if (y.debut, y.duree, &y.jour, &y.scene, &y.artiste) != (n.debut, n.duree, &n.jour, &n.scene, &n.artiste) {
                                b.gardes += 1;
                            }
                        }
                        None if m.blocs.len() < BLOCS_MAX && m.jour(&n.jour).is_some() && m.scene(&n.scene).is_some() => {
                            m.blocs.push(n);
                            b.blocs += 1;
                        }
                        None => {}
                    }
                }
            }
        }
    }
    if mien.grille_active().is_none() || (b.grilles > 0 && mien.grilles.len() == b.grilles) {
        mien.active = autre.active.clone();
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exemple;

    #[test]
    fn dans_une_prog_vide_tout_arrive() {
        let autre = exemple::prog();
        let mut mien = Prog::default();
        let b = fusionner(&mut mien, &autre, &mut Ids::nouveau(7));
        assert_eq!(b.artistes, autre.artistes.len());
        assert_eq!(b.grilles, 1);
        assert_eq!(b.blocs, autre.grilles[0].blocs.len());
        assert_eq!(mien.edition(), autre.edition());
        assert_eq!(mien.grille_active().map(|g| g.id.clone()), autre.grille_active().map(|g| g.id.clone()));
        assert_eq!(mien.statut(&autre.artistes[0].id), autre.statut(&autre.artistes[0].id));
    }

    #[test]
    fn deux_fois_le_meme_lien_ne_change_rien() {
        let autre = exemple::prog();
        let mut mien = Prog::default();
        fusionner(&mut mien, &autre, &mut Ids::nouveau(7));
        let avant = mien.clone();
        let b = fusionner(&mut mien, &autre, &mut Ids::nouveau(8));
        assert!(b.rien() && b.gardes == 0);
        assert_eq!(mien, avant);
        assert!(b.phrase().starts_with("Rien de nouveau"));
    }

    #[test]
    fn ce_qui_est_a_moi_n_est_pas_ecrase() {
        let mut mien = exemple::prog();
        let mut autre = mien.clone();
        // chez moi : j'ai déplacé un bloc et changé un statut ; chez l'autre : un bloc et un artiste en plus
        mien.grilles[0].blocs[0].debut += 30;
        let a0 = mien.artistes[0].id.clone();
        mien.propositions.iter_mut().find(|p| p.artiste == a0).unwrap().statut = "refuse".into();
        let mut neuf = autre.grilles[0].blocs[1].clone();
        neuf.id = "neuf".into();
        neuf.debut += 600;
        neuf.artiste = "x9".into();
        autre.grilles[0].blocs.push(neuf);
        let mut art = autre.artistes[0].clone();
        art.id = "x9".into();
        art.nom = "Brume Polaire".into();
        autre.artistes.push(art);
        autre.artistes[1].nom = "Autre Nom".into();
        let moi = mien.clone();
        let b = fusionner(&mut mien, &autre, &mut Ids::nouveau(9));
        assert_eq!((b.artistes, b.blocs, b.gardes, b.grilles), (1, 1, 1, 0));
        assert_eq!(mien.grilles[0].blocs[0], moi.grilles[0].blocs[0]);
        assert_eq!(mien.statut(&a0), "refuse");
        assert_eq!(mien.artistes[1].nom, moi.artistes[1].nom);
        assert!(mien.grilles[0].blocs.iter().any(|x| x.id == "neuf" && x.artiste == "x9"));
        assert!(b.phrase().contains("ta version est gardée"));
    }

    #[test]
    fn un_artiste_est_reconnu_par_son_nom() {
        let mut mien = exemple::prog();
        let mut autre = Prog::default();
        autre.reglages.edition = "Autre fête".into();
        let mut a = mien.artistes[2].clone();
        let mon_id = a.id.clone();
        a.id = "ailleurs".into();
        a.nom = a.nom.to_uppercase();
        autre.artistes.push(a);
        let mut g = mien.grilles[0].clone();
        g.id = "g-autre".into();
        g.edition = "Autre fête".into();
        g.blocs.truncate(1);
        g.blocs[0].artiste = "ailleurs".into();
        autre.grilles.push(g);
        let n = mien.artistes.len();
        let b = fusionner(&mut mien, &autre, &mut Ids::nouveau(3));
        assert_eq!((b.artistes, b.grilles), (0, 1));
        assert_eq!(mien.artistes.len(), n);
        let g = mien.grilles.iter().find(|g| g.id == "g-autre").unwrap();
        assert_eq!(g.blocs[0].artiste, mon_id);
        // la timetable reçue est rangée dans MON édition : elle se voit
        assert_eq!(g.edition, mien.edition());
    }
}
