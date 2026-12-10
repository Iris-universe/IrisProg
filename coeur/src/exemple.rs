//! Une programmation d'exemple, entièrement inventée (les mêmes artistes fictifs que les exemples de l'app).

use crate::json::J;
use crate::modele::Prog;

pub const EXEMPLE: &str = r#"{
"settings":{"edition":"Mon festival 2027","dateStart":"2027-07-02","dateEnd":"2027-07-03","budget":32000,"rates":{"CHF":1,"EUR":0.93,"USD":0.8,"GBP":1.06}},
"artists":[
{"id":"ex-fracas","name":"Grand Fracas","styles":["Punk / Métal","Rock / Indie"],"country":"Suisse","city":"Genève","formation":"Groupe","priority":3,"fee":{"amount":1800,"currency":"CHF","type":"fixe"}},
{"id":"ex-sora","name":"Sora Vex","styles":["Techno"],"country":"Allemagne","city":"Berlin","formation":"DJ","priority":3,"fee":{"amount":4500,"max":6000,"currency":"EUR","type":"fourchette"}},
{"id":"ex-rimbo","name":"Rimbo 22","styles":["Rap / Hip-hop"],"country":"France","city":"Marseille","formation":"Solo","priority":2,"fee":{"amount":7000,"currency":"EUR","type":"fixe"}},
{"id":"ex-tamaru","name":"Tamaru","styles":["Afro / Amapiano","House"],"country":"Sénégal","city":"Dakar","formation":"DJ","priority":2,"fee":{"currency":"EUR","type":"negocier"}},
{"id":"ex-kestrel","name":"Kestrel & The Tides","styles":["Rock / Indie","Pop"],"country":"Royaume-Uni","city":"Bristol","formation":"Groupe","priority":1,"fee":{"amount":3500,"currency":"GBP","type":"fixe"}},
{"id":"ex-nayla","name":"Nayla Rhodes","styles":["R&B / Soul"],"country":"Belgique","city":"Bruxelles","formation":"Solo","priority":3,"fee":{"amount":5200,"currency":"EUR","type":"fixe"}},
{"id":"ex-vortex","name":"Vortex Uptempo Crew","styles":["Hardcore / Uptempo"],"country":"Pays-Bas","city":"Rotterdam","formation":"Collectif","priority":2,"fee":{"amount":2500,"currency":"EUR","type":"fixe"}},
{"id":"ex-ondine","name":"Ondine Saez","styles":["Jazz / Funk","R&B / Soul"],"country":"Espagne","city":"Barcelone","formation":"Groupe","priority":1,"fee":{"amount":4000,"currency":"EUR","type":"fixe"}},
{"id":"ex-maelys","name":"Maëlys Orno","styles":["Chanson","Pop"],"country":"France","city":"Lyon","formation":"Solo","priority":1,"fee":{"amount":1500,"currency":"EUR","type":"fixe"}},
{"id":"ex-lowkey","name":"Lowkey Atlas","styles":["DnB / Bass","Électro"],"country":"Suisse","city":"Lausanne","formation":"Duo","priority":2,"fee":{"amount":1200,"currency":"CHF","type":"fixe"}}
],
"proposals":[
{"id":"ex-p1","artistId":"ex-fracas","edition":"Mon festival 2027","status":"shortlist"},
{"id":"ex-p2","artistId":"ex-sora","edition":"Mon festival 2027","status":"negociation"},
{"id":"ex-p3","artistId":"ex-rimbo","edition":"Mon festival 2027","status":"contacte"},
{"id":"ex-p4","artistId":"ex-tamaru","edition":"Mon festival 2027","status":"proposition"},
{"id":"ex-p5","artistId":"ex-kestrel","edition":"Mon festival 2027","status":"proposition"},
{"id":"ex-p6","artistId":"ex-nayla","edition":"Mon festival 2027","status":"confirme"},
{"id":"ex-p7","artistId":"ex-vortex","edition":"Mon festival 2027","status":"shortlist"},
{"id":"ex-p8","artistId":"ex-ondine","edition":"Mon festival 2027","status":"refuse"},
{"id":"ex-p9","artistId":"ex-maelys","edition":"Mon festival 2027","status":"proposition"},
{"id":"ex-p10","artistId":"ex-lowkey","edition":"Mon festival 2027","status":"confirme"}
],
"timetables":[{"id":"ex-tt","name":"Version 1","edition":"Mon festival 2027","setDur":60,"changeover":15,
"days":[{"id":"ex-ven","label":"Vendredi 2 juil.","date":"2027-07-02","start":"18:00","end":"03:00"},{"id":"ex-sam","label":"Samedi 3 juil.","date":"2027-07-03","start":"16:00","end":"04:00"}],
"stages":[{"id":"ex-grande","name":"Grande scène","budget":20000},{"id":"ex-club","name":"Club","budget":11000}],
"slots":[
{"id":"ex-b1","dayId":"ex-ven","stageId":"ex-grande","start":1110,"dur":30,"kind":"free","label":"Ouverture des portes"},
{"id":"ex-b2","dayId":"ex-ven","stageId":"ex-grande","start":1170,"dur":60,"kind":"artist","artistId":"ex-maelys","budget":1500},
{"id":"ex-b3","dayId":"ex-ven","stageId":"ex-grande","start":1245,"dur":60,"kind":"artist","artistId":"ex-fracas","budget":2000},
{"id":"ex-b4","dayId":"ex-ven","stageId":"ex-grande","start":1320,"dur":75,"kind":"artist","artistId":"ex-nayla","label":"Tête d'affiche","budget":5000},
{"id":"ex-b5","dayId":"ex-ven","stageId":"ex-club","start":1380,"dur":90,"kind":"artist","artistId":"ex-lowkey","budget":1500},
{"id":"ex-b6","dayId":"ex-ven","stageId":"ex-club","start":1470,"dur":90,"kind":"artist","label":"Fin de nuit","cands":["ex-tamaru","ex-vortex"],"budget":2500},
{"id":"ex-b7","dayId":"ex-sam","stageId":"ex-grande","start":1200,"dur":60,"kind":"artist","artistId":"ex-kestrel","budget":4000},
{"id":"ex-b8","dayId":"ex-sam","stageId":"ex-grande","start":1275,"dur":75,"kind":"artist","artistId":"ex-rimbo","label":"Tête d'affiche","budget":6000},
{"id":"ex-b9","dayId":"ex-sam","stageId":"ex-club","start":1380,"dur":120,"kind":"artist","artistId":"ex-sora","budget":4500},
{"id":"ex-b10","dayId":"ex-sam","stageId":"ex-club","start":1500,"dur":90,"kind":"artist","artistId":"ex-vortex","note":"clôture"}
]}],
"ttActive":"ex-tt"}"#;

pub fn prog() -> Prog {
    Prog::lire(&J::lire(EXEMPLE).unwrap_or(J::Nul))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{budget, grille};

    #[test]
    fn l_exemple_se_lit_et_tient_debout() {
        let p = prog();
        assert_eq!(p.artistes.len(), 10);
        assert_eq!(p.propositions.len(), 10);
        let g = p.grille_active().expect("une timetable");
        assert_eq!((g.jours.len(), g.scenes.len(), g.blocs.len()), (2, 2, 10));
        for j in &g.jours {
            assert!(grille::conflits(&p, g, &j.id).is_empty());
        }
        let (prevu, total) = budget::grille(&p, g);
        assert_eq!(total, 31000.0);
        assert!(prevu > 20000.0 && prevu < total);
        // aller-retour : ce qu'on écrit se relit à l'identique
        assert_eq!(Prog::lire(&J::lire(&p.ecrire(true).ecrire()).unwrap()), p);
    }
}
