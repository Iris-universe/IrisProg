//! Un JSON minuscule, sans dépendance : lire une charge du bus, écrire une réponse.
//! Ce fichier ne change pas d'un ploxion à l'autre.

#[derive(Clone, Debug, PartialEq)]
pub enum J {
    Nul,
    Bool(bool),
    Nombre(f64),
    Texte(String),
    Liste(Vec<J>),
    Objet(Vec<(String, J)>),
}

const PROFONDEUR_MAX: usize = 64;

impl J {
    /// Lit un texte JSON entier ; `None` s'il est mal formé.
    pub fn lire(s: &str) -> Option<J> {
        let mut l = Lecteur { o: s.as_bytes(), i: 0 };
        let v = l.valeur(0)?;
        l.blancs();
        if l.i == l.o.len() { Some(v) } else { None }
    }

    pub fn objet(paires: Vec<(&str, J)>) -> J {
        J::Objet(paires.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    pub fn texte_de(s: &str) -> J {
        J::Texte(s.to_string())
    }

    /// La valeur d'une clé d'un objet.
    pub fn cle(&self, k: &str) -> Option<&J> {
        match self {
            J::Objet(p) => p.iter().find(|(c, _)| c == k).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn texte(&self) -> Option<&str> {
        match self { J::Texte(s) => Some(s), _ => None }
    }

    pub fn nombre(&self) -> Option<f64> {
        match self { J::Nombre(n) => Some(*n), _ => None }
    }

    /// Un entier positif ou nul (un rang, un compte).
    pub fn rang(&self) -> Option<usize> {
        match self {
            J::Nombre(n) if *n >= 0.0 && n.fract() == 0.0 && *n < 9.0e15 => Some(*n as usize),
            _ => None,
        }
    }

    pub fn vrai(&self) -> bool {
        matches!(self, J::Bool(true))
    }

    pub fn liste(&self) -> &[J] {
        match self { J::Liste(l) => l, _ => &[] }
    }

    /// Écrit la valeur en JSON compact.
    pub fn ecrire(&self) -> String {
        let mut s = String::new();
        self.vers(&mut s);
        s
    }

    fn vers(&self, s: &mut String) {
        match self {
            J::Nul => s.push_str("null"),
            J::Bool(b) => s.push_str(if *b { "true" } else { "false" }),
            J::Nombre(n) => {
                if !n.is_finite() {
                    s.push_str("null");
                } else if n.fract() == 0.0 && n.abs() < 9.0e15 {
                    s.push_str(&format!("{}", *n as i64));
                } else {
                    s.push_str(&format!("{}", n));
                }
            }
            J::Texte(t) => texte_vers(t, s),
            J::Liste(l) => {
                s.push('[');
                for (i, v) in l.iter().enumerate() {
                    if i > 0 { s.push(','); }
                    v.vers(s);
                }
                s.push(']');
            }
            J::Objet(p) => {
                s.push('{');
                for (i, (k, v)) in p.iter().enumerate() {
                    if i > 0 { s.push(','); }
                    texte_vers(k, s);
                    s.push(':');
                    v.vers(s);
                }
                s.push('}');
            }
        }
    }
}

fn texte_vers(t: &str, s: &mut String) {
    s.push('"');
    for c in t.chars() {
        match c {
            '"' => s.push_str("\\\""),
            '\\' => s.push_str("\\\\"),
            '\n' => s.push_str("\\n"),
            '\r' => s.push_str("\\r"),
            '\t' => s.push_str("\\t"),
            c if (c as u32) < 0x20 => s.push_str(&format!("\\u{:04x}", c as u32)),
            c => s.push(c),
        }
    }
    s.push('"');
}

struct Lecteur<'a> {
    o: &'a [u8],
    i: usize,
}

impl Lecteur<'_> {
    fn blancs(&mut self) {
        while self.i < self.o.len() && matches!(self.o[self.i], b' ' | b'\n' | b'\r' | b'\t') {
            self.i += 1;
        }
    }

    fn mot(&mut self, m: &str, v: J) -> Option<J> {
        if self.o[self.i..].starts_with(m.as_bytes()) {
            self.i += m.len();
            Some(v)
        } else {
            None
        }
    }

    fn valeur(&mut self, prof: usize) -> Option<J> {
        if prof > PROFONDEUR_MAX {
            return None;
        }
        self.blancs();
        match *self.o.get(self.i)? {
            b'n' => self.mot("null", J::Nul),
            b't' => self.mot("true", J::Bool(true)),
            b'f' => self.mot("false", J::Bool(false)),
            b'"' => self.texte().map(J::Texte),
            b'[' => {
                self.i += 1;
                let mut l = Vec::new();
                self.blancs();
                if self.o.get(self.i) == Some(&b']') {
                    self.i += 1;
                    return Some(J::Liste(l));
                }
                loop {
                    l.push(self.valeur(prof + 1)?);
                    self.blancs();
                    match *self.o.get(self.i)? {
                        b',' => self.i += 1,
                        b']' => { self.i += 1; return Some(J::Liste(l)); }
                        _ => return None,
                    }
                }
            }
            b'{' => {
                self.i += 1;
                let mut p = Vec::new();
                self.blancs();
                if self.o.get(self.i) == Some(&b'}') {
                    self.i += 1;
                    return Some(J::Objet(p));
                }
                loop {
                    self.blancs();
                    if self.o.get(self.i) != Some(&b'"') {
                        return None;
                    }
                    let k = self.texte()?;
                    self.blancs();
                    if self.o.get(self.i) != Some(&b':') {
                        return None;
                    }
                    self.i += 1;
                    let v = self.valeur(prof + 1)?;
                    p.push((k, v));
                    self.blancs();
                    match *self.o.get(self.i)? {
                        b',' => self.i += 1,
                        b'}' => { self.i += 1; return Some(J::Objet(p)); }
                        _ => return None,
                    }
                }
            }
            b'-' | b'0'..=b'9' => {
                let d = self.i;
                while self.i < self.o.len() && matches!(self.o[self.i], b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9') {
                    self.i += 1;
                }
                std::str::from_utf8(&self.o[d..self.i]).ok()?.parse::<f64>().ok().filter(|n| n.is_finite()).map(J::Nombre)
            }
            _ => None,
        }
    }

    fn hex4(&mut self) -> Option<u32> {
        let h = self.o.get(self.i..self.i + 4)?;
        self.i += 4;
        u32::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok()
    }

    fn texte(&mut self) -> Option<String> {
        self.i += 1; // le guillemet ouvrant
        let mut s: Vec<u8> = Vec::new();
        loop {
            let c = *self.o.get(self.i)?;
            self.i += 1;
            match c {
                b'"' => return String::from_utf8(s).ok(),
                b'\\' => {
                    let e = *self.o.get(self.i)?;
                    self.i += 1;
                    let ch = match e {
                        b'"' => '"',
                        b'\\' => '\\',
                        b'/' => '/',
                        b'b' => '\u{8}',
                        b'f' => '\u{c}',
                        b'n' => '\n',
                        b'r' => '\r',
                        b't' => '\t',
                        b'u' => {
                            let mut u = self.hex4()?;
                            if (0xD800..0xDC00).contains(&u) {
                                // une paire : \uD83D\uDE00
                                if self.o.get(self.i..self.i + 2) != Some(b"\\u") {
                                    return None;
                                }
                                self.i += 2;
                                let bas = self.hex4()?;
                                if !(0xDC00..0xE000).contains(&bas) {
                                    return None;
                                }
                                u = 0x10000 + ((u - 0xD800) << 10) + (bas - 0xDC00);
                            }
                            char::from_u32(u)?
                        }
                        _ => return None,
                    };
                    let mut t = [0u8; 4];
                    s.extend_from_slice(ch.encode_utf8(&mut t).as_bytes());
                }
                c if c < 0x20 => return None,
                c => s.push(c),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::J;

    #[test]
    fn aller_retour() {
        let t = r#"{"a":[1,2.5,-3,true,false,null],"b":"é\"\\\n\u00e9\ud83d\ude00","c":{}}"#;
        let v = J::lire(t).unwrap();
        assert_eq!(v.cle("a").unwrap().liste().len(), 6);
        assert_eq!(v.cle("a").unwrap().liste()[1].nombre(), Some(2.5));
        assert_eq!(v.cle("b").unwrap().texte(), Some("é\"\\\né😀"));
        assert_eq!(J::lire(&v.ecrire()), Some(v));
    }

    #[test]
    fn refuse_le_mal_forme() {
        for t in ["", "{", "[1,]", "{\"a\"}", "tru", "\"a", "1 2", "{\"a\":1,}", "\"\\x\"", "nul", "\"\\ud83d\"", "1e999"] {
            assert_eq!(J::lire(t), None, "{t}");
        }
        assert!(J::lire(&("[".repeat(100) + &"]".repeat(100))).is_none());
    }

    #[test]
    fn rangs_et_nombres() {
        assert_eq!(J::lire("3").unwrap().rang(), Some(3));
        assert_eq!(J::lire("-1").unwrap().rang(), None);
        assert_eq!(J::lire("1.5").unwrap().rang(), None);
        assert_eq!(J::Nombre(4.0).ecrire(), "4");
        assert_eq!(J::Nombre(0.25).ecrire(), "0.25");
        assert_eq!(J::Nombre(f64::NAN).ecrire(), "null");
    }
}
