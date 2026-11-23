// Recherche d'artiste par IA : à partir d'un simple nom, l'IA (OpenAI, avec recherche web) retrouve l'artiste
// que l'utilisateur cherche vraiment, en privilégiant la scène suisse. Utilise la clé et le modèle d'Orbiz
// (`%APPDATA%\orbiz\chat.json`, clé chiffrée par safeStorage d'Electron) : pas de clé séparée dans IrisProg.
use crate::http::client;
use serde_json::{json, Value};
use std::time::Duration;

const FALLBACK_MODEL: &str = "gpt-5-mini";

fn orbiz_dir() -> Option<std::path::PathBuf> {
    Some(dirs::config_dir()?.join("orbiz"))
}

/// (clé, modèle) d'Orbiz, ou une erreur lisible.
fn orbiz_key() -> Result<(String, String), String> {
    let dir = orbiz_dir().ok_or("Dossier d'Orbiz introuvable.")?;
    let cfg = iris_store::read_json(&dir.join("chat.json")).ok_or("Orbiz n'est pas configuré (aucune clé OpenAI).")?;
    let raw = cfg["key"].as_str().unwrap_or("");
    if raw.is_empty() {
        return Err("Aucune clé OpenAI dans Orbiz : ajoute-la dans les réglages du chat d'Orbiz.".into());
    }
    let key = crate::secrets::unprotect_any(raw, &dir);
    if key.is_empty() {
        return Err("Impossible de lire la clé OpenAI d'Orbiz.".into());
    }
    let model = cfg["model"].as_str().filter(|m| !m.is_empty()).unwrap_or(FALLBACK_MODEL).to_string();
    Ok((key, model))
}

pub fn available() -> bool {
    orbiz_key().is_ok()
}

const SYSTEM: &str = r#"Tu aides le programmateur d'un festival de musique basé à Genève (Suisse) à retrouver un artiste à partir d'un nom tapé rapidement (parfois mal orthographié, sans accents ni majuscules).
Il cherche le plus souvent un artiste SUISSE (surtout romand : Genève, Vaud, Fribourg, Neuchâtel, Valais, Jura), souvent émergent ou local, avec peu d'abonnés. Un homonyme célèbre étranger n'est presque jamais celui qu'il cherche, sauf si aucun artiste suisse ne correspond.
Utilise la recherche web pour trouver les artistes qui portent ce nom (ou un nom très proche), puis classe-les du plus probable au moins probable pour ce programmateur. Vérifie les liens officiels (Spotify, Instagram, SoundCloud, YouTube, Bandcamp, site, Facebook, TikTok) : ne donne un lien que si tu l'as vu dans les résultats, n'en invente jamais.
Réponds UNIQUEMENT avec un objet JSON, sans texte autour :
{"candidates":[{"name":"","country":"pays en français","city":"","genres":["…"],"description":"une phrase en français : qui c'est, pourquoi c'est probablement lui","confidence":"haute|moyenne|faible","links":{"spotify":"","instagram":"","soundcloud":"","youtube":"","bandcamp":"","website":"","facebook":"","tiktok":""}}]}
3 candidats maximum. Liste vide si tu ne trouves rien."#;

/// Premier objet JSON `{…}` d'un texte (l'IA ajoute parfois des ``` autour).
fn extract_json(t: &str) -> Option<Value> {
    let (a, b) = (t.find('{')?, t.rfind('}')?);
    serde_json::from_str(t.get(a..=b)?).ok()
}

fn output_text(r: &Value) -> String {
    let mut s = String::new();
    for item in r["output"].as_array().into_iter().flatten() {
        for c in item["content"].as_array().into_iter().flatten() {
            if c["type"] == "output_text" {
                s.push_str(c["text"].as_str().unwrap_or(""));
            }
        }
    }
    s
}

async fn call(key: &str, model: &str, input: &Value) -> Result<Value, String> {
    let body = json!({ "model": model, "tools": [{ "type": "web_search" }], "input": input });
    let r = client()
        .post("https://api.openai.com/v1/responses")
        .bearer_auth(key)
        .json(&body)
        .timeout(Duration::from_secs(120))
        .send()
        .await
        .map_err(|e| format!("Impossible de joindre OpenAI ({e})."))?;
    let ok = r.status().is_success();
    let j: Value = r.json().await.map_err(|e| format!("Réponse OpenAI illisible ({e})."))?;
    if !ok {
        return Err(j["error"]["message"].as_str().unwrap_or("Erreur OpenAI").to_string());
    }
    Ok(j)
}

/// `ctx` = contexte envoyé par l'interface (festival, styles de la base, artistes proches déjà connus).
pub async fn find(q: &str, ctx: &Value) -> Value {
    let q = q.trim();
    if q.is_empty() {
        return json!({ "candidates": [] });
    }
    let (key, model) = match orbiz_key() {
        Ok(k) => k,
        Err(e) => return json!({ "error": e }),
    };
    let user = format!("Nom tapé : « {q} »\nContexte de la base du programmateur : {ctx}");
    let input = json!([{ "role": "developer", "content": SYSTEM }, { "role": "user", "content": user }]);
    // modèle d'Orbiz ; s'il ne gère pas la recherche web, on réessaie avec un modèle qui la gère
    let r = match call(&key, &model, &input).await {
        Ok(r) => Ok(r),
        Err(e) if model != FALLBACK_MODEL => call(&key, FALLBACK_MODEL, &input).await.map_err(|e2| format!("{e} / {e2}")),
        Err(e) => Err(e),
    };
    match r {
        Ok(r) => match extract_json(&output_text(&r)) {
            Some(mut v) if v["candidates"].is_array() => {
                let cite = regex::Regex::new(r"\s*\(\[[^\]]*\]\([^)]*\)\)").unwrap();
                let utm = regex::Regex::new(r"[?&]utm_[^&#]*").unwrap();
                for c in v["candidates"].as_array_mut().unwrap() {
                    if let Some(d) = c["description"].as_str() {
                        c["description"] = json!(cite.replace_all(d, "").trim());
                    }
                    if let Some(l) = c["links"].as_object_mut() {
                        for u in l.values_mut() {
                            if let Some(s) = u.as_str() {
                                *u = json!(utm.replace_all(s, "").to_string());
                            }
                        }
                    }
                }
                v["model"] = r["model"].clone();
                v
            }
            _ => json!({ "error": "L'IA n'a pas renvoyé de résultat exploitable." }),
        },
        Err(e) => json!({ "error": e }),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn extract() {
        let v = super::extract_json("```json\n{\"candidates\":[{\"name\":\"A\"}]}\n```").unwrap();
        assert_eq!(v["candidates"][0]["name"], "A");
    }
    #[tokio::test]
    #[ignore]
    async fn en_ligne() {
        let v = super::find("ana", &serde_json::json!({ "festival": "test" })).await;
        println!("{}", serde_json::to_string_pretty(&v).unwrap());
    }
}
