//! Les heures de la timetable : des minutes depuis minuit du jour (plus de 1440 = après minuit).
//! Mêmes règles que `ui/timetable.js` (toMin, hm, durTxt, range).

use crate::modele::Jour;

/// Pas de la grille, en minutes.
pub const PAS: i64 = 5;

/// « 18:30 » → 1110. Ce qui n'est pas lisible vaut 0, comme dans l'app.
pub fn en_minutes(t: &str) -> i64 {
    let mut p = t.split(':');
    let h = p.next().and_then(|x| x.trim().parse::<i64>().ok()).unwrap_or(0);
    let m = p.next().and_then(|x| x.trim().parse::<i64>().ok()).unwrap_or(0);
    h * 60 + m
}

/// « HH:MM » strict (00:00 à 23:59).
pub fn heure_valide(t: &str) -> bool {
    let o = t.as_bytes();
    o.len() == 5 && o[2] == b':' && [0, 1, 3, 4].iter().all(|i| o[*i].is_ascii_digit()) && en_minutes(t) < 1440 && (o[3] - b'0') < 6
}

/// 1530 → « 01:30 » (l'heure du lendemain s'écrit comme une heure normale).
pub fn hm(m: i64) -> String {
    let m = m.rem_euclid(1440);
    format!("{:02}:{:02}", m / 60, m % 60)
}

/// 90 → « 1 h30 », 60 → « 1 h », 45 → « 45 min ».
pub fn duree_txt(d: i64) -> String {
    if d >= 60 {
        if d % 60 != 0 { format!("{} h{:02}", d / 60, d % 60) } else { format!("{} h", d / 60) }
    } else {
        format!("{} min", d)
    }
}

/// Le début et la fin d'un jour en minutes ; une fin avant (ou égale à) le début est le lendemain.
pub fn plage(j: &Jour) -> (i64, i64) {
    let s = en_minutes(&j.debut);
    let mut e = en_minutes(&j.fin);
    if e <= s {
        e += 1440;
    }
    (s, e)
}

/// Arrondit au pas de la grille.
pub fn au_pas(m: i64) -> i64 {
    ((m as f64) / (PAS as f64)).round() as i64 * PAS
}

/// Une heure saisie (« 00:30 ») placée dans le jour : avant le début du jour = après minuit.
pub fn dans_le_jour(j: &Jour, heure: &str) -> i64 {
    let (s, _) = plage(j);
    let m = en_minutes(heure);
    if m < s { m + 1440 } else { m }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jour(d: &str, f: &str) -> Jour {
        Jour { id: "j".into(), label: "J".into(), date: String::new(), debut: d.into(), fin: f.into() }
    }

    #[test]
    fn minutes_et_heures() {
        assert_eq!(en_minutes("18:30"), 1110);
        assert_eq!(en_minutes(""), 0);
        assert_eq!(en_minutes("7"), 420);
        assert_eq!(hm(1530), "01:30");
        assert_eq!(hm(-30), "23:30");
        assert_eq!(hm(1110), "18:30");
        assert!(heure_valide("03:00") && heure_valide("23:59"));
        assert!(!heure_valide("24:00") && !heure_valide("3:00") && !heure_valide("12:60") && !heure_valide("ab:cd"));
    }

    #[test]
    fn durees() {
        assert_eq!(duree_txt(45), "45 min");
        assert_eq!(duree_txt(60), "1 h");
        assert_eq!(duree_txt(90), "1 h30");
        assert_eq!(duree_txt(125), "2 h05");
    }

    #[test]
    fn un_jour_qui_finit_le_lendemain() {
        assert_eq!(plage(&jour("18:00", "03:00")), (1080, 1620));
        assert_eq!(plage(&jour("10:00", "22:00")), (600, 1320));
        assert_eq!(plage(&jour("18:00", "18:00")), (1080, 2520));
        assert_eq!(dans_le_jour(&jour("18:00", "03:00"), "00:30"), 1470);
        assert_eq!(dans_le_jour(&jour("18:00", "03:00"), "21:00"), 1260);
        assert_eq!(au_pas(1262), 1260);
        assert_eq!(au_pas(1263), 1265);
    }
}
