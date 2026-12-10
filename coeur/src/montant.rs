//! Les montants : lire ce qu'on tape, convertir un cachet en CHF, l'écrire.
//! Mêmes règles que l'app (`parseCHF` de timetable.js, `toCHF` / `feeText` de app.js).

use crate::modele::{Cachet, Reglages};

/// Un montant saisi : « 5000 », « 5'000 », « 5 000 », « 4,5k », « 5000 CHF ».
/// Vide = `Some(0)` (aucun budget) ; illisible ou négatif = `None`.
pub fn lire_chf(v: &str) -> Option<i64> {
    let mut s = v.trim().to_lowercase().replace("chf", "");
    // « fr » ou « fr. »
    while let Some(i) = s.find("fr") {
        let fin = if s[i + 2..].starts_with('.') { i + 3 } else { i + 2 };
        s.replace_range(i..fin, "");
    }
    let mut s: String = s.chars().filter(|c| !c.is_whitespace() && !matches!(c, '\'' | '’' | '_' | '\u{a0}' | '\u{202f}')).collect();
    if s.is_empty() {
        return Some(0);
    }
    let mut k = 1.0;
    if s.ends_with('k') {
        k = 1000.0;
        s.pop();
    }
    let s = if milliers(&s) { s.replace(['.', ','], "") } else { s.replacen(',', ".", 1) };
    let n = nombre_simple(&s)?;
    Some((n * k + 0.5).floor() as i64)
}

/// `^\d{1,3}([.,]\d{3})+$` : « 5.000 », « 12,500,000 ».
fn milliers(s: &str) -> bool {
    let mut groupes = s.split(['.', ',']);
    let Some(tete) = groupes.next() else { return false };
    if tete.is_empty() || tete.len() > 3 || !tete.bytes().all(|c| c.is_ascii_digit()) {
        return false;
    }
    let mut n = 0;
    for g in groupes {
        if g.len() != 3 || !g.bytes().all(|c| c.is_ascii_digit()) {
            return false;
        }
        n += 1;
    }
    n > 0
}

/// Des chiffres avec au plus un point (« 5 », « 4.5 », « .5 », « 5. »), positif et fini.
fn nombre_simple(s: &str) -> Option<f64> {
    if s.is_empty() {
        return Some(0.0); // « k » tout seul : `Number('')` vaut 0 dans l'app
    }
    if s == "." || s.bytes().filter(|c| *c == b'.').count() > 1 || !s.bytes().all(|c| c.is_ascii_digit() || c == b'.') {
        return None;
    }
    let t = if s.starts_with('.') { format!("0{}", s) } else { s.to_string() };
    t.trim_end_matches('.').parse::<f64>().ok().filter(|n| n.is_finite() && *n >= 0.0)
}

/// Le cachet d'un artiste en CHF (son montant, ou le bas de la fourchette) ; `None` s'il n'est pas renseigné.
pub fn en_chf(c: &Cachet, r: &Reglages) -> Option<f64> {
    c.montant.map(|m| m * r.taux_de(&c.devise))
}

/// 5200 → « 5’200 ».
pub fn milliers_txt(n: f64) -> String {
    let n = (n + 0.5).floor() as i64;
    let s = n.abs().to_string();
    let mut o = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            o.push('’');
        }
        o.push(c);
    }
    if n < 0 { format!("-{}", o) } else { o }
}

/// 5200 → « 5’200 CHF ».
pub fn argent(n: f64, devise: &str) -> String {
    format!("{} {}", milliers_txt(n), if devise.is_empty() { "CHF" } else { devise })
}

/// Court, pour une pastille : 4500 → « 4.5k », 800 → « 800 ».
pub fn court(n: f64) -> String {
    if n >= 1000.0 {
        let k = (n / 100.0).round() / 10.0;
        if k.fract() == 0.0 { format!("{}k", k as i64) } else { format!("{}k", k) }
    } else {
        milliers_txt(n)
    }
}

/// Le cachet comme il s'affiche : « 1’800 CHF », « 4’500–6’000 EUR », « À négocier », ou rien.
pub fn cachet_txt(c: &Cachet) -> String {
    match (c.genre.as_str(), c.montant, c.max) {
        ("negocier", _, _) => "À négocier".into(),
        (_, None, _) => String::new(),
        ("fourchette", Some(a), Some(b)) if b > 0.0 => format!("{}–{} {}", milliers_txt(a), milliers_txt(b), c.devise),
        (_, Some(a), _) => argent(a, &c.devise),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ce_qu_on_tape() {
        assert_eq!(lire_chf("5000"), Some(5000));
        assert_eq!(lire_chf("5'000"), Some(5000));
        assert_eq!(lire_chf("5’000 CHF"), Some(5000));
        assert_eq!(lire_chf("5 000"), Some(5000));
        assert_eq!(lire_chf("4,5k"), Some(4500));
        assert_eq!(lire_chf("4.5 K"), Some(4500));
        assert_eq!(lire_chf("5.000"), Some(5000));
        assert_eq!(lire_chf("12,500"), Some(12500));
        assert_eq!(lire_chf("1.5"), Some(2));
        assert_eq!(lire_chf("Fr. 800"), Some(800));
        assert_eq!(lire_chf(""), Some(0));
        assert_eq!(lire_chf("   "), Some(0));
        assert_eq!(lire_chf("beaucoup"), None);
        assert_eq!(lire_chf("-50"), None);
        assert_eq!(lire_chf("1.2.3"), None);
        assert_eq!(lire_chf("k"), Some(0));
    }

    #[test]
    fn cachets() {
        let r = Reglages::default();
        let c = Cachet { montant: Some(4500.0), max: Some(6000.0), devise: "EUR".into(), genre: "fourchette".into() };
        assert_eq!(en_chf(&c, &r), Some(4185.0));
        assert_eq!(cachet_txt(&c), "4’500–6’000 EUR");
        let n = Cachet { montant: None, max: None, devise: "CHF".into(), genre: "negocier".into() };
        assert_eq!(en_chf(&n, &r), None);
        assert_eq!(cachet_txt(&n), "À négocier");
        let f = Cachet { montant: Some(1800.0), max: None, devise: "CHF".into(), genre: "fixe".into() };
        assert_eq!(cachet_txt(&f), "1’800 CHF");
        assert_eq!(cachet_txt(&Cachet::default()), "");
        assert_eq!(court(4500.0), "4.5k");
        assert_eq!(court(12000.0), "12k");
        assert_eq!(court(800.0), "800");
        assert_eq!(milliers_txt(1234567.0), "1’234’567");
    }
}
