//! Le modèle d'IrisProg, tel qu'il est écrit dans `data.json` (les clés restent celles de l'app) :
//! réglages de l'édition, base d'artistes, propositions (le booking), timetables.
//!
//! Version « légère » : seulement ce qui fait la programmation. Les contacts, mails, messages, liens, photos
//! et notes d'une fiche ne sont ni lus ni gardés ici ; `fichier::reporter` les laisse intacts dans la sauvegarde.

use crate::json::J;

/// Les statuts de booking, dans l'ordre du pipeline (clé de l'app, libellé).
pub const STATUTS: [(&str, &str); 6] = [
    ("proposition", "Proposition"),
    ("shortlist", "Shortlist"),
    ("contacte", "Contacté"),
    ("negociation", "En négo"),
    ("confirme", "Confirmé"),
    ("refuse", "Refusé"),
];
/// L'ordre d'affichage des artistes : les plus avancés d'abord, les refusés à la fin.
pub const ORDRE: [&str; 6] = ["confirme", "negociation", "contacte", "shortlist", "proposition", "refuse"];
pub const DEVISES: [&str; 4] = ["CHF", "EUR", "USD", "GBP"];
pub const GENRES_CACHET: [&str; 3] = ["fixe", "fourchette", "negocier"];
pub const GENRES_BLOC: [&str; 3] = ["artist", "break", "free"];

pub const NOM_MAX: usize = 120;
pub const NOTE_MAX: usize = 500;
pub const ARTISTES_MAX: usize = 3000;
pub const BLOCS_MAX: usize = 2000;
pub const JOURS_MAX: usize = 14;
pub const SCENES_MAX: usize = 12;
pub const GRILLES_MAX: usize = 30;

pub fn statut_connu(s: &str) -> bool {
    STATUTS.iter().any(|(k, _)| *k == s)
}
pub fn libelle_statut(s: &str) -> &'static str {
    STATUTS.iter().find(|(k, _)| *k == s).map(|(_, l)| *l).unwrap_or("")
}
/// Rang d'affichage d'un statut (1 = confirmé … 6 = refusé, 9 = pas proposé).
pub fn rang_statut(s: &str) -> usize {
    ORDRE.iter().position(|k| *k == s).map(|i| i + 1).unwrap_or(9)
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Cachet {
    pub montant: Option<f64>,
    pub max: Option<f64>,
    pub devise: String,
    /// fixe | fourchette | negocier
    pub genre: String,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Artiste {
    pub id: String,
    pub nom: String,
    pub styles: Vec<String>,
    pub pays: String,
    pub ville: String,
    pub formation: String,
    pub priorite: u8,
    pub cachet: Cachet,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Proposition {
    pub id: String,
    pub artiste: String,
    pub edition: String,
    pub statut: String,
    pub ajoute: String,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Jour {
    pub id: String,
    pub label: String,
    pub date: String,
    /// « 18:00 »
    pub debut: String,
    /// « 03:00 » (avant le début = le lendemain)
    pub fin: String,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Scene {
    pub id: String,
    pub nom: String,
    /// CHF, tous jours confondus ; 0 = aucun
    pub budget: f64,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Bloc {
    pub id: String,
    pub jour: String,
    pub scene: String,
    /// minutes depuis minuit du jour (plus de 1440 = après minuit)
    pub debut: i64,
    pub duree: i64,
    /// artist | break | free
    pub genre: String,
    /// l'artiste retenu (vide = « Artiste à définir »)
    pub artiste: String,
    pub label: String,
    pub note: String,
    /// changement de plateau posé par « Enchaîner »
    pub auto: bool,
    /// les artistes envisagés pour ce créneau
    pub pistes: Vec<String>,
    /// CHF ; 0 = aucun
    pub budget: f64,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Grille {
    pub id: String,
    pub nom: String,
    pub edition: String,
    pub jours: Vec<Jour>,
    pub scenes: Vec<Scene>,
    pub duree_set: i64,
    pub changement: i64,
    pub blocs: Vec<Bloc>,
    pub cree: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Reglages {
    pub edition: String,
    pub date_debut: String,
    pub date_fin: String,
    /// budget artistique, CHF
    pub budget: f64,
    /// 1 unité de la devise = tant de CHF
    pub taux: Vec<(String, f64)>,
}

impl Default for Reglages {
    fn default() -> Self {
        Reglages { edition: String::new(), date_debut: String::new(), date_fin: String::new(), budget: 0.0, taux: taux_defaut() }
    }
}

pub fn taux_defaut() -> Vec<(String, f64)> {
    vec![("CHF".into(), 1.0), ("EUR".into(), 0.93), ("USD".into(), 0.8), ("GBP".into(), 1.06)]
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Prog {
    pub reglages: Reglages,
    pub artistes: Vec<Artiste>,
    pub propositions: Vec<Proposition>,
    pub grilles: Vec<Grille>,
    pub active: String,
}

/// Des identifiants neufs, sans horloge ni hasard dans le cœur : l'appelant donne l'heure (ms).
#[derive(Clone, Debug, Default)]
pub struct Ids {
    pub base: u64,
    pub n: u32,
}

impl Ids {
    pub fn nouveau(base_ms: u64) -> Ids {
        Ids { base: base_ms, n: 0 }
    }
    pub fn suivant(&mut self) -> String {
        self.n += 1;
        format!("{}x{}", base36(self.base), base36(self.n as u64))
    }
}

fn base36(mut n: u64) -> String {
    if n == 0 {
        return "0".into();
    }
    let mut v = Vec::new();
    while n > 0 {
        v.push(b"0123456789abcdefghijklmnopqrstuvwxyz"[(n % 36) as usize]);
        n /= 36;
    }
    v.reverse();
    String::from_utf8(v).unwrap_or_default()
}

// ---------------------------------------------------------------- lire

/// Un texte nettoyé (sans caractères de contrôle), coupé à `max` caractères.
pub fn propre(s: &str, max: usize) -> String {
    s.trim().chars().filter(|c| !c.is_control()).take(max).collect()
}
pub(crate) fn txt(j: &J, k: &str, max: usize) -> String {
    j.cle(k).and_then(J::texte).map(|s| propre(s, max)).unwrap_or_default()
}
/// Un nombre, comme `Number(x)` de l'app : un nombre, ou un texte qui en est un ; sinon rien.
pub(crate) fn nb(j: &J, k: &str) -> Option<f64> {
    match j.cle(k) {
        Some(J::Nombre(n)) if n.is_finite() => Some(*n),
        Some(J::Texte(s)) if !s.trim().is_empty() => s.trim().parse::<f64>().ok().filter(|n| n.is_finite()),
        _ => None,
    }
}
fn entier(j: &J, k: &str, defaut: i64) -> i64 {
    nb(j, k).map(|n| n.round() as i64).unwrap_or(defaut)
}
fn id_de(j: &J, k: &str) -> String {
    match j.cle(k) {
        Some(J::Texte(s)) => propre(s, 60),
        Some(J::Nombre(n)) if n.fract() == 0.0 => format!("{}", *n as i64),
        _ => String::new(),
    }
}
fn textes(j: &J, k: &str, max_n: usize, max: usize) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for x in j.cle(k).map(J::liste).unwrap_or(&[]) {
        if let Some(s) = x.texte() {
            let s = propre(s, max);
            if !s.is_empty() && !v.contains(&s) && v.len() < max_n {
                v.push(s);
            }
        }
    }
    v
}

impl Cachet {
    pub fn lire(j: &J) -> Cachet {
        let genre = txt(j, "type", 20);
        let devise = txt(j, "currency", 3).to_uppercase();
        Cachet {
            montant: nb(j, "amount").filter(|n| *n >= 0.0),
            max: nb(j, "max").filter(|n| *n >= 0.0),
            devise: if DEVISES.contains(&devise.as_str()) { devise } else { "CHF".into() },
            genre: if GENRES_CACHET.contains(&genre.as_str()) { genre } else { "fixe".into() },
        }
    }
    pub fn ecrire(&self) -> J {
        let mut p = Vec::new();
        if let Some(m) = self.montant {
            p.push(("amount", J::Nombre(m)));
        }
        if let Some(m) = self.max {
            p.push(("max", J::Nombre(m)));
        }
        p.push(("currency", J::texte_de(&self.devise)));
        p.push(("type", J::texte_de(&self.genre)));
        J::objet(p)
    }
    pub fn vide(&self) -> bool {
        self.montant.is_none() && self.max.is_none() && self.genre != "negocier"
    }
}

impl Artiste {
    pub fn lire(j: &J) -> Option<Artiste> {
        let id = id_de(j, "id");
        let nom = txt(j, "name", NOM_MAX);
        if id.is_empty() || nom.is_empty() {
            return None;
        }
        Some(Artiste {
            id,
            nom,
            styles: textes(j, "styles", 8, 40),
            pays: txt(j, "country", 60),
            ville: txt(j, "city", 60),
            formation: txt(j, "formation", 30),
            priorite: nb(j, "priority").map(|n| n.clamp(0.0, 3.0) as u8).unwrap_or(0),
            cachet: j.cle("fee").map(Cachet::lire).unwrap_or_else(|| Cachet { devise: "CHF".into(), genre: "fixe".into(), ..Default::default() }),
        })
    }
    pub fn ecrire(&self, avec_cachet: bool) -> J {
        let mut p = vec![("id", J::texte_de(&self.id)), ("name", J::texte_de(&self.nom))];
        if !self.styles.is_empty() {
            p.push(("styles", J::Liste(self.styles.iter().map(|s| J::texte_de(s)).collect())));
        }
        for (k, v) in [("country", &self.pays), ("city", &self.ville), ("formation", &self.formation)] {
            if !v.is_empty() {
                p.push((k, J::texte_de(v)));
            }
        }
        if self.priorite > 0 {
            p.push(("priority", J::Nombre(self.priorite as f64)));
        }
        if avec_cachet && !self.cachet.vide() {
            p.push(("fee", self.cachet.ecrire()));
        }
        J::objet(p)
    }
    pub fn origine(&self) -> String {
        [self.ville.as_str(), self.pays.as_str()].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(", ")
    }
}

impl Proposition {
    pub fn lire(j: &J) -> Option<Proposition> {
        let artiste = id_de(j, "artistId");
        let statut = txt(j, "status", 20);
        if artiste.is_empty() || !statut_connu(&statut) {
            return None;
        }
        Some(Proposition { id: id_de(j, "id"), artiste, edition: txt(j, "edition", NOM_MAX), statut, ajoute: txt(j, "addedAt", 40) })
    }
    pub fn ecrire(&self) -> J {
        let mut p = vec![
            ("id", J::texte_de(&self.id)),
            ("artistId", J::texte_de(&self.artiste)),
            ("edition", J::texte_de(&self.edition)),
            ("status", J::texte_de(&self.statut)),
        ];
        if !self.ajoute.is_empty() {
            p.push(("addedAt", J::texte_de(&self.ajoute)));
        }
        J::objet(p)
    }
}

impl Jour {
    pub fn lire(j: &J) -> Option<Jour> {
        let id = id_de(j, "id");
        if id.is_empty() {
            return None;
        }
        let h = |k: &str, d: &str| {
            let s = txt(j, k, 5);
            if crate::temps::heure_valide(&s) { s } else { d.to_string() }
        };
        Some(Jour { id, label: txt(j, "label", 60), date: txt(j, "date", 10), debut: h("start", "18:00"), fin: h("end", "03:00") })
    }
    pub fn ecrire(&self) -> J {
        let mut p = vec![("id", J::texte_de(&self.id)), ("label", J::texte_de(&self.label))];
        if !self.date.is_empty() {
            p.push(("date", J::texte_de(&self.date)));
        }
        p.push(("start", J::texte_de(&self.debut)));
        p.push(("end", J::texte_de(&self.fin)));
        J::objet(p)
    }
}

impl Scene {
    pub fn lire(j: &J) -> Option<Scene> {
        let id = id_de(j, "id");
        if id.is_empty() {
            return None;
        }
        Some(Scene { id, nom: txt(j, "name", 60), budget: nb(j, "budget").filter(|n| *n > 0.0).unwrap_or(0.0) })
    }
    pub fn ecrire(&self, avec_budget: bool) -> J {
        let mut p = vec![("id", J::texte_de(&self.id)), ("name", J::texte_de(&self.nom))];
        if avec_budget && self.budget > 0.0 {
            p.push(("budget", J::Nombre(self.budget)));
        }
        J::objet(p)
    }
}

impl Bloc {
    pub fn lire(j: &J) -> Option<Bloc> {
        let id = id_de(j, "id");
        if id.is_empty() {
            return None;
        }
        let genre = txt(j, "kind", 10);
        Some(Bloc {
            id,
            jour: id_de(j, "dayId"),
            scene: id_de(j, "stageId"),
            debut: entier(j, "start", 0).clamp(0, 2 * 1440),
            duree: entier(j, "dur", 60).clamp(5, 1440),
            genre: if GENRES_BLOC.contains(&genre.as_str()) { genre } else { "free".into() },
            artiste: id_de(j, "artistId"),
            label: txt(j, "label", NOM_MAX),
            note: txt(j, "note", NOTE_MAX),
            auto: j.cle("auto").map(J::vrai).unwrap_or(false),
            pistes: {
                let mut v = Vec::new();
                for x in j.cle("cands").map(J::liste).unwrap_or(&[]) {
                    let s = match x {
                        J::Texte(s) => propre(s, 60),
                        _ => String::new(),
                    };
                    if !s.is_empty() && !v.contains(&s) && v.len() < 40 {
                        v.push(s);
                    }
                }
                v
            },
            budget: nb(j, "budget").filter(|n| *n > 0.0).unwrap_or(0.0),
        })
    }
    pub fn ecrire(&self, avec_budget: bool) -> J {
        let mut p = vec![
            ("id", J::texte_de(&self.id)),
            ("dayId", J::texte_de(&self.jour)),
            ("stageId", J::texte_de(&self.scene)),
            ("start", J::Nombre(self.debut as f64)),
            ("dur", J::Nombre(self.duree as f64)),
            ("kind", J::texte_de(&self.genre)),
        ];
        if !self.artiste.is_empty() {
            p.push(("artistId", J::texte_de(&self.artiste)));
        }
        if !self.label.is_empty() {
            p.push(("label", J::texte_de(&self.label)));
        }
        if !self.note.is_empty() {
            p.push(("note", J::texte_de(&self.note)));
        }
        if self.auto {
            p.push(("auto", J::Bool(true)));
        }
        if !self.pistes.is_empty() {
            p.push(("cands", J::Liste(self.pistes.iter().map(|s| J::texte_de(s)).collect())));
        }
        if avec_budget && self.budget > 0.0 {
            p.push(("budget", J::Nombre(self.budget)));
        }
        J::objet(p)
    }
    pub fn fin(&self) -> i64 {
        self.debut + self.duree
    }
}

impl Grille {
    pub fn lire(j: &J) -> Option<Grille> {
        let id = id_de(j, "id");
        if id.is_empty() {
            return None;
        }
        Some(Grille {
            id,
            nom: txt(j, "name", 60),
            edition: txt(j, "edition", NOM_MAX),
            jours: j.cle("days").map(J::liste).unwrap_or(&[]).iter().filter_map(Jour::lire).take(JOURS_MAX).collect(),
            scenes: j.cle("stages").map(J::liste).unwrap_or(&[]).iter().filter_map(Scene::lire).take(SCENES_MAX).collect(),
            duree_set: entier(j, "setDur", 60).clamp(5, 600),
            changement: entier(j, "changeover", 15).clamp(0, 240),
            blocs: j.cle("slots").map(J::liste).unwrap_or(&[]).iter().filter_map(Bloc::lire).take(BLOCS_MAX).collect(),
            cree: txt(j, "createdAt", 40),
        })
    }
    pub fn ecrire(&self, avec_budget: bool) -> J {
        let mut p = vec![
            ("id", J::texte_de(&self.id)),
            ("name", J::texte_de(&self.nom)),
            ("edition", J::texte_de(&self.edition)),
            ("days", J::Liste(self.jours.iter().map(Jour::ecrire).collect())),
            ("stages", J::Liste(self.scenes.iter().map(|s| s.ecrire(avec_budget)).collect())),
            ("setDur", J::Nombre(self.duree_set as f64)),
            ("changeover", J::Nombre(self.changement as f64)),
            ("slots", J::Liste(self.blocs.iter().map(|b| b.ecrire(avec_budget)).collect())),
        ];
        if !self.cree.is_empty() {
            p.push(("createdAt", J::texte_de(&self.cree)));
        }
        J::objet(p)
    }
    pub fn jour(&self, id: &str) -> Option<&Jour> {
        self.jours.iter().find(|d| d.id == id)
    }
    pub fn scene(&self, id: &str) -> Option<&Scene> {
        self.scenes.iter().find(|s| s.id == id)
    }
}

impl Reglages {
    pub fn lire(j: &J) -> Reglages {
        let mut taux = taux_defaut();
        if let Some(J::Objet(p)) = j.cle("rates") {
            for (k, v) in p {
                if let (Some(t), Some(n)) = (taux.iter_mut().find(|(d, _)| d == k), v.nombre()) {
                    if n > 0.0 && n.is_finite() && t.0 != "CHF" {
                        t.1 = n;
                    }
                }
            }
        }
        Reglages {
            edition: txt(j, "edition", NOM_MAX),
            date_debut: txt(j, "dateStart", 10),
            date_fin: txt(j, "dateEnd", 10),
            budget: nb(j, "budget").filter(|n| *n > 0.0).unwrap_or(0.0),
            taux,
        }
    }
    pub fn ecrire(&self, avec_budget: bool) -> J {
        let mut p = vec![("edition", J::texte_de(&self.edition))];
        if !self.date_debut.is_empty() {
            p.push(("dateStart", J::texte_de(&self.date_debut)));
        }
        if !self.date_fin.is_empty() {
            p.push(("dateEnd", J::texte_de(&self.date_fin)));
        }
        if avec_budget {
            p.push(("budget", J::Nombre(self.budget)));
            p.push(("rates", J::Objet(self.taux.iter().map(|(k, v)| (k.clone(), J::Nombre(*v))).collect())));
        }
        J::objet(p)
    }
    /// Le nom de l'édition, comme l'app : « Festival » s'il est vide.
    pub fn nom_edition(&self) -> &str {
        if self.edition.is_empty() { "Festival" } else { &self.edition }
    }
    pub fn taux_de(&self, devise: &str) -> f64 {
        let d = if devise.is_empty() { "CHF" } else { devise };
        self.taux.iter().find(|(k, _)| k == d).map(|(_, v)| *v).filter(|v| *v != 0.0).unwrap_or(1.0)
    }
}

impl Prog {
    /// Lit un document au format de `data.json` (ce qui manque ou est mal formé est ignoré, jamais d'erreur).
    pub fn lire(j: &J) -> Prog {
        let mut p = Prog {
            reglages: j.cle("settings").map(Reglages::lire).unwrap_or_default(),
            artistes: Vec::new(),
            propositions: Vec::new(),
            grilles: j.cle("timetables").map(J::liste).unwrap_or(&[]).iter().filter_map(Grille::lire).take(GRILLES_MAX).collect(),
            active: id_de(j, "ttActive"),
        };
        for a in j.cle("artists").map(J::liste).unwrap_or(&[]).iter().filter_map(Artiste::lire) {
            if p.artistes.len() < ARTISTES_MAX && p.artiste(&a.id).is_none() {
                p.artistes.push(a);
            }
        }
        for x in j.cle("proposals").map(J::liste).unwrap_or(&[]).iter().filter_map(Proposition::lire) {
            if p.artiste(&x.artiste).is_some() && !p.propositions.iter().any(|y| y.artiste == x.artiste && y.edition == x.edition) {
                p.propositions.push(x);
            }
        }
        p
    }
    /// Écrit le document (clés de l'app). `avec_budget` faux = ni cachets, ni budgets, ni statuts de booking.
    pub fn ecrire(&self, avec_budget: bool) -> J {
        let mut p = vec![
            ("settings", self.reglages.ecrire(avec_budget)),
            ("artists", J::Liste(self.artistes.iter().map(|a| a.ecrire(avec_budget)).collect())),
        ];
        if avec_budget {
            p.push(("proposals", J::Liste(self.propositions.iter().map(Proposition::ecrire).collect())));
        }
        p.push(("timetables", J::Liste(self.grilles.iter().map(|g| g.ecrire(avec_budget)).collect())));
        p.push(("ttActive", J::texte_de(&self.active)));
        J::objet(p)
    }
    pub fn artiste(&self, id: &str) -> Option<&Artiste> {
        if id.is_empty() {
            return None;
        }
        self.artistes.iter().find(|a| a.id == id)
    }
    pub fn edition(&self) -> &str {
        self.reglages.nom_edition()
    }
    /// La proposition d'un artiste pour l'édition en cours.
    pub fn proposition(&self, artiste: &str) -> Option<&Proposition> {
        let e = self.edition();
        self.propositions.iter().find(|p| p.artiste == artiste && p.edition == e)
    }
    /// Le statut de booking d'un artiste pour l'édition en cours (« » = pas proposé).
    pub fn statut(&self, artiste: &str) -> &str {
        self.proposition(artiste).map(|p| p.statut.as_str()).unwrap_or("")
    }
    /// Les timetables de l'édition en cours (ou sans édition), comme `versions()` de l'app.
    pub fn versions(&self) -> Vec<&Grille> {
        let e = self.edition();
        self.grilles.iter().filter(|g| g.edition.is_empty() || g.edition == e).collect()
    }
    /// La timetable affichée : l'active si elle est de l'édition, sinon la première.
    pub fn grille_active(&self) -> Option<&Grille> {
        let v = self.versions();
        v.iter().find(|g| g.id == self.active).or(v.first()).copied()
    }
    pub fn rang_active(&self) -> Option<usize> {
        let id = self.grille_active()?.id.clone();
        self.grilles.iter().position(|g| g.id == id)
    }
    pub fn vide(&self) -> bool {
        self.artistes.is_empty() && self.grilles.iter().all(|g| g.blocs.is_empty())
    }
}

/// Minuscules, sans accents ni ligatures courantes, pour comparer et trier des noms (le `norm()` de l'app).
pub fn norme(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.trim().chars().flat_map(|c| c.to_lowercase()) {
        match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' => o.push('a'),
            'ç' | 'ć' | 'č' => o.push('c'),
            'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' => o.push('e'),
            'ì' | 'í' | 'î' | 'ï' | 'ī' => o.push('i'),
            'ñ' | 'ń' => o.push('n'),
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ō' => o.push('o'),
            'ù' | 'ú' | 'û' | 'ü' | 'ū' => o.push('u'),
            'ý' | 'ÿ' => o.push('y'),
            'š' | 'ś' => o.push('s'),
            'ž' | 'ź' | 'ż' => o.push('z'),
            '\u{300}'..='\u{36f}' => {}
            c => o.push(c),
        }
    }
    o
}
