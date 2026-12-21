use serde_json::{json, Value};

#[derive(Clone)]
pub struct Entry {
    pub id: i64,
    pub anime: bool,
    pub title: String,
    pub url: String,
    status: String,
    progress: i64,
    unit: i64,
    available: i64,
    score: i64,
    adult: bool,
}

const FIELDS: &str = "lists{entries{status progress media{id type title{romaji english} duration episodes chapters averageScore isAdult status siteUrl nextAiringEpisode{episode}}}}";

pub fn load(user: &str) -> Result<Vec<Entry>, String> {
    let part = |alias: &str, kind: &str| format!("{alias}:MediaListCollection(userName:$u,type:{kind},status_in:[CURRENT,REPEATING,PLANNING]){{{FIELDS}}}");
    let query = format!("query($u:String){{{} {}}}", part("a", "ANIME"), part("m", "MANGA"));
    let res: Value = ureq::post("https://graphql.anilist.co")
        .timeout(std::time::Duration::from_secs(25))
        .send_json(json!({ "query": query, "variables": { "u": user } }))
        .map_err(|e| match e {
            ureq::Error::Status(404, _) => "User not found, or the list is private.".to_string(),
            ureq::Error::Status(429, _) => "AniList is busy. Try again in a minute.".to_string(),
            e => e.to_string(),
        })?
        .into_json()
        .map_err(|e| e.to_string())?;

    let mut out: Vec<Entry> = Vec::new();
    for key in ["a", "m"] {
        for list in res["data"][key]["lists"].as_array().into_iter().flatten() {
            for e in list["entries"].as_array().into_iter().flatten() {
                let m = &e["media"];
                let id = m["id"].as_i64().unwrap_or(0);
                // custom lists repeat entries; unreleased titles never count
                if m["status"] == "NOT_YET_RELEASED" || out.iter().any(|x| x.id == id) {
                    continue;
                }
                let anime = m["type"] == "ANIME";
                let total = m[if anime { "episodes" } else { "chapters" }].as_i64();
                let aired = m["nextAiringEpisode"]["episode"].as_i64().map(|n| n - 1);
                out.push(Entry {
                    id,
                    anime,
                    title: m["title"]["english"].as_str().or(m["title"]["romaji"].as_str()).unwrap_or("?").into(),
                    url: m["siteUrl"].as_str().unwrap_or("").into(),
                    status: e["status"].as_str().unwrap_or("").into(),
                    progress: e["progress"].as_i64().unwrap_or(0),
                    unit: if anime { m["duration"].as_i64().unwrap_or(24).max(1) } else { 6 },
                    available: aired.or(total).unwrap_or(i64::MAX),
                    score: m["averageScore"].as_i64().unwrap_or(60),
                    adult: m["isAdult"].as_bool().unwrap_or(false),
                });
            }
        }
    }
    Ok(out)
}

pub struct Pick {
    pub entry: Entry,
    pub action: String,
}

// Same rules as the Android app's plan() and candidates()
pub fn pick(items: &[Entry], time: i64, anime: bool, manga: bool, adult: bool, skipped: &[i64]) -> Option<Pick> {
    items
        .iter()
        .filter(|e| if e.anime { anime } else { manga })
        .filter(|e| (adult || !e.adult) && !skipped.contains(&e.id))
        .filter_map(|e| {
            let left = e.available.saturating_sub(e.progress);
            let n = (time / e.unit).min(left).min(if e.anime { 8 } else { 30 });
            if n < 1 {
                return None;
            }
            let (from, to) = (e.progress + 1, e.progress + n);
            let range = if n == 1 { from.to_string() } else { format!("{from}–{to}") };
            let verb = if e.anime { "Watch episode" } else { "Read chapter" };
            let base = match e.status.as_str() { "PLANNING" => 50.0, "REPEATING" => 40.0, _ => 100.0 };
            let rank = base + e.score as f32 / 2.0 + fastrand::f32() * 30.0;
            let action = format!("{verb} {range} · {} min", n * e.unit);
            Some((rank, Pick { entry: e.clone(), action }))
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|x| x.1)
}
