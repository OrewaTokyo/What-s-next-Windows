use serde_json::{json, Value};

#[derive(Clone)]
pub struct Entry {
    pub id: i64,
    pub anime: bool,
    pub title: String,
    pub cover: String,
    pub my_score: i64,
    pub notes: String,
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

const FIELDS: &str = "lists{entries{status progress score(format:POINT_100) notes media{id type title{romaji english} duration episodes chapters averageScore isAdult status siteUrl coverImage{medium} nextAiringEpisode{episode timeUntilAiring}}}}";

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
                    cover: m["coverImage"]["medium"].as_str().unwrap_or("").into(),
                    my_score: e["score"].as_f64().unwrap_or(0.0).round() as i64,
                    notes: e["notes"].as_str().unwrap_or("").into(),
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

// Sends only what changed, so edits made elsewhere to other fields are kept
pub fn update(old: &Entry, new: Entry, token: &str) -> Result<Entry, String> {
    let mut vars = json!({ "id": new.id });
    if new.status != old.status { vars["s"] = json!(new.status); }
    if new.progress != old.progress { vars["p"] = json!(new.progress); }
    if new.my_score != old.my_score { vars["r"] = json!(new.my_score); }
    if new.notes != old.notes { vars["n"] = json!(new.notes); }
    gql("mutation($id:Int,$s:MediaListStatus,$p:Int,$r:Int,$n:String){SaveMediaListEntry(mediaId:$id,status:$s,progress:$p,scoreRaw:$r,notes:$n){id}}", vars, token)?;
    Ok(new)
}

pub fn add_planning(id: i64, token: &str) -> Result<i64, String> {
    gql("mutation($id:Int){SaveMediaListEntry(mediaId:$id,status:PLANNING){id}}", json!({ "id": id }), token)?;
    Ok(id)
}

pub struct Media {
    pub id: i64,
    pub title: String,
    pub url: String,
    pub cover: String,
    pub info: String,
}

fn season() -> (&'static str, i64) {
    let days = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64 / 86400);
    let z = days + 719468;
    let (era, doe) = (z / 146097, z % 146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let mp = (5 * (doe - (365 * yoe + yoe / 4 - yoe / 100)) + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (["WINTER", "SPRING", "SUMMER", "FALL"][(month as usize - 1) / 3], year)
}

// Empty search means trending; seasonal lists this season's anime by popularity
pub fn browse(search: &str, anime: bool, seasonal: bool) -> Result<Vec<Media>, String> {
    let mut vars = json!({ "type": if anime || seasonal { "ANIME" } else { "MANGA" }, "sort": ["TRENDING_DESC"] });
    if seasonal {
        let (name, year) = season();
        vars["season"] = json!(name);
        vars["year"] = json!(year);
        vars["sort"] = json!(["POPULARITY_DESC"]);
    } else if !search.is_empty() {
        vars["search"] = json!(search);
        vars["sort"] = json!(["SEARCH_MATCH"]);
    }
    let res = gql("query($type:MediaType,$sort:[MediaSort],$season:MediaSeason,$year:Int,$search:String){Page(perPage:30){media(type:$type,sort:$sort,season:$season,seasonYear:$year,search:$search,isAdult:false){id siteUrl averageScore format title{romaji english} coverImage{medium}}}}", vars, "")?;
    let text = |v: &Value| v.as_str().unwrap_or("").to_string();
    Ok(res["data"]["Page"]["media"].as_array().into_iter().flatten().map(|m| Media {
        id: m["id"].as_i64().unwrap_or(0),
        title: text(if m["title"]["english"].is_string() { &m["title"]["english"] } else { &m["title"]["romaji"] }),
        url: text(&m["siteUrl"]),
        cover: text(&m["coverImage"]["medium"]),
        info: format!("{} · {}%", text(&m["format"]), m["averageScore"].as_i64().map_or("?".into(), |n| n.to_string())),
    }).collect())
}
