//! Le cœur Rust donne-t-il la même chose que l'app ? `parite.json` contient des cas tirés au sort et la réponse
//! des vraies fonctions de `ui/timetable.js` (fabriqué par `node coeur/outils/parite.mjs`).

use irisprog_coeur::json::J;
use irisprog_coeur::modele::{Ids, Jour, Prog};
use irisprog_coeur::{budget, grille, montant, temps};

fn donnees() -> J {
    J::lire(include_str!("parite.json")).expect("parite.json")
}
fn n(j: &J) -> f64 {
    j.nombre().expect("un nombre")
}

#[test]
fn heures_durees_montants() {
    let d = donnees();
    for l in d.cle("montants").unwrap().liste() {
        let (texte, attendu) = (l.liste()[0].texte().unwrap(), l.liste()[1].nombre().map(|x| x as i64));
        assert_eq!(montant::lire_chf(texte), attendu, "montant « {} »", texte);
    }
    for l in d.cle("heures").unwrap().liste() {
        assert_eq!(temps::hm(n(&l.liste()[0]) as i64), l.liste()[1].texte().unwrap());
    }
    for l in d.cle("durees").unwrap().liste() {
        assert_eq!(temps::duree_txt(n(&l.liste()[0]) as i64), l.liste()[1].texte().unwrap());
    }
    for l in d.cle("minutes").unwrap().liste() {
        assert_eq!(temps::en_minutes(l.liste()[0].texte().unwrap()) as f64, n(&l.liste()[1]));
    }
    for l in d.cle("plages").unwrap().liste() {
        let j = Jour { id: "j".into(), label: String::new(), date: String::new(), debut: l.liste()[0].texte().unwrap().into(), fin: l.liste()[1].texte().unwrap().into() };
        let (s, e) = temps::plage(&j);
        assert_eq!((s as f64, e as f64), (n(&l.liste()[2].liste()[0]), n(&l.liste()[2].liste()[1])));
    }
}

#[test]
fn conflits_budgets_enchainement_comme_l_app() {
    let d = donnees();
    let cas = d.cle("cas").unwrap().liste();
    assert!(cas.len() >= 100);
    let (mut avec_conflit, mut avec_pause) = (0, 0);
    for (i, c) in cas.iter().enumerate() {
        let p = Prog::lire(c.cle("entree").unwrap());
        let g = &p.grilles[0];
        // conflits, jour par jour
        let J::Objet(par_jour) = c.cle("conflits").unwrap() else { panic!() };
        for (jour, attendu) in par_jour {
            let attendu: Vec<&str> = attendu.liste().iter().map(|x| x.texte().unwrap()).collect();
            assert_eq!(grille::conflits(&p, g, jour), attendu, "cas {} jour {}", i, jour);
            avec_conflit += usize::from(!attendu.is_empty());
        }
        // budget de chaque scène
        for (s, attendu) in g.scenes.iter().zip(c.cle("budgets").unwrap().liste()) {
            let b = budget::scene(&p, g, s);
            let a: Vec<f64> = attendu.liste().iter().map(n).collect();
            let moi = [b.budget, b.prevu, b.cachets, b.enveloppes, b.blocs, b.inconnus as f64, b.vides as f64];
            for (x, y) in moi.iter().zip(&a) {
                assert!((x - y).abs() < 1e-6, "cas {} scène {} : {:?} ≠ {:?}", i, s.id, moi, a);
            }
        }
        // enchaîner une scène
        let e = c.cle("enchainer").unwrap();
        let mut g2 = g.clone();
        grille::enchainer(&mut g2, e.cle("jour").unwrap().texte().unwrap(), e.cle("scene").unwrap().texte().unwrap(), &mut Ids::nouveau(1));
        let mut moi: Vec<String> = g2.blocs.iter().map(|b| J::Liste(vec![J::texte_de(if b.auto { "" } else { &b.id }), J::texte_de(&b.jour), J::texte_de(&b.scene), J::Nombre(b.debut as f64), J::Nombre(b.duree as f64), J::texte_de(&b.genre), J::Bool(b.auto)]).ecrire()).collect();
        let mut app: Vec<String> = e.cle("apres").unwrap().liste().iter().map(J::ecrire).collect();
        moi.sort();
        app.sort();
        assert_eq!(moi, app, "cas {} enchaîner", i);
        avec_pause += usize::from(g2.blocs.iter().any(|b| b.auto));
    }
    // les cas tirés couvrent bien les règles
    assert!(avec_conflit > 20 && avec_pause > 20, "{} conflits, {} pauses", avec_conflit, avec_pause);
}
