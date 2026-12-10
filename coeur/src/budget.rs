//! Les budgets : le prévu d'une scène et de la grille, l'engagé du booking.
//! Mêmes règles que l'app (`stageBudget` de timetable.js, tableau de bord de app.js).

use crate::grille::artiste_de;
use crate::modele::{Grille, Prog, Scene, STATUTS};
use crate::montant::en_chf;

/// Le budget d'une scène, tous jours confondus.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct BudgetScene {
    /// le budget fixé pour la scène (0 = aucun)
    pub budget: f64,
    /// prévu = cachets + enveloppes
    pub prevu: f64,
    /// cachets connus des artistes retenus
    pub cachets: f64,
    /// budgets des blocs dont le cachet n'est pas (encore) connu
    pub enveloppes: f64,
    /// somme des budgets des blocs
    pub blocs: f64,
    /// artistes retenus sans cachet ni budget de bloc
    pub inconnus: usize,
    /// blocs vides sans budget
    pub vides: usize,
}

impl BudgetScene {
    pub fn depasse(&self) -> bool {
        self.budget > 0.0 && self.prevu > self.budget
    }
}

pub fn scene(p: &Prog, g: &Grille, s: &Scene) -> BudgetScene {
    let mut b = BudgetScene { budget: s.budget, ..Default::default() };
    for x in g.blocs.iter().filter(|x| x.scene == s.id && x.genre == "artist") {
        let a = artiste_de(p, x);
        let f = a.and_then(|a| en_chf(&a.cachet, &p.reglages));
        b.blocs += x.budget;
        match f {
            Some(f) => b.cachets += f,
            None if x.budget > 0.0 => b.enveloppes += x.budget,
            None if a.is_some() => b.inconnus += 1,
            None => b.vides += 1,
        }
    }
    b.prevu = b.cachets + b.enveloppes;
    b
}

/// Le prévu de toute la grille face à son budget : la somme des budgets des scènes, sinon le budget artistique.
pub fn grille(p: &Prog, g: &Grille) -> (f64, f64) {
    let l: Vec<BudgetScene> = g.scenes.iter().map(|s| scene(p, g, s)).collect();
    let prevu = l.iter().map(|b| b.prevu).sum();
    let scenes: f64 = l.iter().map(|b| b.budget).sum();
    (prevu, if scenes > 0.0 { scenes } else { p.reglages.budget })
}

/// L'état d'un bloc face à son budget : « ok » (cachet connu, dans le budget), « over » (dépasse), « » sinon.
pub fn etat_bloc(p: &Prog, b: &crate::modele::Bloc) -> &'static str {
    if b.budget <= 0.0 {
        return "";
    }
    match artiste_de(p, b).and_then(|a| en_chf(&a.cachet, &p.reglages)) {
        Some(f) if f > b.budget => "over",
        Some(_) => "ok",
        None => "",
    }
}

/// Le booking de l'édition en cours : par statut, le nombre d'artistes et la somme des cachets (CHF).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Booking {
    pub par_statut: Vec<(&'static str, usize, f64)>,
    pub proposes: usize,
    pub confirme: f64,
    pub nego: f64,
    pub budget: f64,
}

impl Booking {
    pub fn reste(&self) -> f64 {
        self.budget - self.confirme
    }
}

pub fn booking(p: &Prog) -> Booking {
    let mut b = Booking { par_statut: STATUTS.iter().map(|(k, _)| (*k, 0, 0.0)).collect(), budget: p.reglages.budget, ..Default::default() };
    for a in &p.artistes {
        let st = p.statut(&a.id);
        if st.is_empty() {
            continue;
        }
        b.proposes += 1;
        let f = en_chf(&a.cachet, &p.reglages).unwrap_or(0.0);
        if let Some(l) = b.par_statut.iter_mut().find(|l| l.0 == st) {
            l.1 += 1;
            l.2 += f;
        }
    }
    b.confirme = b.par_statut.iter().find(|l| l.0 == "confirme").map(|l| l.2).unwrap_or(0.0);
    b.nego = b.par_statut.iter().find(|l| l.0 == "negociation").map(|l| l.2).unwrap_or(0.0);
    b
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modele::{Artiste, Bloc, Cachet, Proposition};

    fn prog() -> (Prog, Grille) {
        let mut p = Prog::default();
        let art = |id: &str, m: Option<f64>, d: &str| Artiste { id: id.into(), nom: id.into(), cachet: Cachet { montant: m, max: None, devise: d.into(), genre: "fixe".into() }, ..Default::default() };
        p.artistes = vec![art("a", Some(2000.0), "CHF"), art("b", Some(1000.0), "EUR"), art("c", None, "CHF")];
        let bloc = |id: &str, artiste: &str, budget: f64| Bloc { id: id.into(), jour: "j".into(), scene: "s".into(), debut: 0, duree: 60, genre: "artist".into(), artiste: artiste.into(), budget, ..Default::default() };
        let mut g = Grille { id: "g".into(), scenes: vec![Scene { id: "s".into(), nom: "S".into(), budget: 5000.0 }], ..Default::default() };
        g.blocs = vec![bloc("1", "a", 1500.0), bloc("2", "b", 0.0), bloc("3", "c", 800.0), bloc("4", "c", 0.0), bloc("5", "", 0.0), bloc("6", "", 300.0)];
        let mut pause = bloc("7", "", 999.0);
        pause.genre = "break".into();
        g.blocs.push(pause);
        (p, g)
    }

    #[test]
    fn prevu_d_une_scene() {
        let (p, g) = prog();
        let b = scene(&p, &g, &g.scenes[0]);
        assert_eq!(b.cachets, 2930.0);
        assert_eq!(b.enveloppes, 1100.0);
        assert_eq!(b.prevu, 4030.0);
        assert_eq!(b.blocs, 2600.0);
        assert_eq!((b.inconnus, b.vides), (1, 1));
        assert!(!b.depasse());
        assert_eq!(grille(&p, &g), (4030.0, 5000.0));
        assert_eq!(etat_bloc(&p, &g.blocs[0]), "over");
        assert_eq!(etat_bloc(&p, &g.blocs[2]), "");
        assert_eq!(etat_bloc(&p, &g.blocs[1]), "");
    }

    #[test]
    fn sans_budget_de_scene_le_budget_artistique() {
        let (mut p, mut g) = prog();
        g.scenes[0].budget = 0.0;
        p.reglages.budget = 3000.0;
        assert_eq!(grille(&p, &g), (4030.0, 3000.0));
    }

    #[test]
    fn engage_du_booking() {
        let (mut p, _) = prog();
        p.reglages.edition = "Fête 2027".into();
        p.reglages.budget = 10000.0;
        let prop = |a: &str, e: &str, s: &str| Proposition { id: a.into(), artiste: a.into(), edition: e.into(), statut: s.into(), ajoute: String::new() };
        p.propositions = vec![prop("a", "Fête 2027", "confirme"), prop("b", "Fête 2027", "negociation"), prop("c", "Fête 2026", "confirme")];
        let b = booking(&p);
        assert_eq!(b.proposes, 2);
        assert_eq!((b.confirme, b.nego), (2000.0, 930.0));
        assert_eq!(b.reste(), 8000.0);
        assert_eq!(p.statut("c"), "");
    }
}
