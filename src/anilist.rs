use serde_json::{json, Value};

#[derive(Clone)]
pub struct Entry {
    pub id: i64,
    pub anime: bool,
    pub title: String,
    pub url: String,
    pub status: String,
    released: bool,
    pub airs: Option<(i64, i64)>,
    pub progress: i64,
    pub total: Option<i64>,
    unit: i64,
    available: i64,
    score: i64,
    adult: bool,
}

const FIELDS: &str = "lists{entries{status progress media{id type title{romaji english} duration episodes chapters averageScore isAdult status siteUrl nextAiringEpisode{episode timeUntilAiring}}}}";

pub const LOGIN_URL: &str = "https://anilist.co/api/v2/oauth/authorize?client_id=60964&response_type=token";

fn gql(query: &str, vars: Value, token: &str) -> Result<Value, String> {
    let mut req = ureq::post("https://graphql.anilist.co").timeout(std::time::Duration::from_secs(25));
    if !token.is_empty() {
        req = req.set("Authorization", &format!("Bearer {token}"));
    }
    req.send_json(json!({ "query": query, "variables": vars }))
        .map_err(|e| match e {
            ureq::Error::Status(400 | 401, _) if !token.is_empty() => "AniList refused the request. Log out and log in again.".to_string(),
            ureq::Error::Status(404, _) => "Not found, or the list is private.".to_string(),
            ureq::Error::Status(429, _) => "AniList is busy. Try again in a minute.".to_string(),
            e => e.to_string(),
        })?
        .into_json()
        .map_err(|e| e.to_string())
}

pub fn load(user: &str, token: &str) -> Result<(String, Vec<Entry>), String> {
    let name = if token.is_empty() {
        user.to_string()
    } else {
        gql("{Viewer{name}}", json!({}), token)?["data"]["Viewer"]["name"].as_str().ok_or("Login failed.")?.to_string()
    };
    let part = |alias: &str, kind: &str| format!("{alias}:MediaListCollection(userName:$u,type:{kind}){{{FIELDS}}}");
    let query = format!("query($u:String){{{} {}}}", part("a", "ANIME"), part("m", "MANGA"));
    let res = gql(&query, json!({ "u": name }), token)?;

    let mut out: Vec<Entry> = Vec::new();
    for key in ["a", "m"] {
        for list in res["data"][key]["lists"].as_array().into_iter().flatten() {
            for e in list["entries"].as_array().into_iter().flatten() {
                let m = &e["media"];
                let id = m["id"].as_i64().unwrap_or(0);
                // custom lists repeat entries; unreleased titles never count
                if out.iter().any(|x| x.id == id) {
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
                    total,
                    released: m["status"] != "NOT_YET_RELEASED",
                    airs: m["nextAiringEpisode"]["episode"].as_i64().zip(m["nextAiringEpisode"]["timeUntilAiring"].as_i64()),
                    progress: e["progress"].as_i64().unwrap_or(0),
                    unit: if anime { m["duration"].as_i64().unwrap_or(24).max(1) } else { 6 },
                    available: aired.or(total).unwrap_or(i64::MAX),
                    score: m["averageScore"].as_i64().unwrap_or(60),
                    adult: m["isAdult"].as_bool().unwrap_or(false),
                });
            }
        }
    }
    Ok((name, out))
}

// Marks the next episode or chapter. Reads AniList first so progress made elsewhere is never lowered.
pub fn add_one(entry: &Entry, token: &str) -> Result<Entry, String> {
    let now = gql("query($id:Int){Media(id:$id){mediaListEntry{progress status}}}", json!({ "id": entry.id }), token)?;
    let server = &now["data"]["Media"]["mediaListEntry"];
    let mut next = entry.clone();
    next.progress += 1;
    if let Some(status) = server["status"].as_str() {
        next.status = status.into();
    }
    if let Some(p) = server["progress"].as_i64().filter(|p| *p >= next.progress) {
        next.progress = p;
        return Ok(next);
    }
    if next.total == Some(next.progress) {
        next.status = "COMPLETED".into();
    } else if matches!(next.status.as_str(), "PLANNING" | "PAUSED" | "DROPPED") {
        next.status = "CURRENT".into();
    }
    gql(
        "mutation($id:Int,$p:Int,$s:MediaListStatus){SaveMediaListEntry(mediaId:$id,progress:$p,status:$s){id}}",
        json!({ "id": next.id, "p": next.progress, "s": next.status }),
        token,
    )?;
    Ok(next)
}

impl Entry {
    pub fn active(&self) -> bool {
        matches!(self.status.as_str(), "CURRENT" | "REPEATING" | "PLANNING")
    }
    pub fn can_add(&self) -> bool {
        self.released && self.progress < self.available
    }
}

pub struct Pick {
    pub entry: Entry,
    pub action: String,
}

// Same rules as the Android app's plan() and candidates()
pub fn pick(items: &[Entry], time: i64, anime: bool, manga: bool, adult: bool, skipped: &[i64]) -> Option<Pick> {
    items
        .iter()
        .filter(|e| e.released && e.active())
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
