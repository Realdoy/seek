// Skins: a whole look under one name, to put on, take off, make and share.
//
// A skin is only data: some of the look settings and, if it has one, a JPEG for
// the new tab. skins/rules.json says which settings and which values; `clean`
// drops everything else, whoever the skin comes from, so a stranger's skin
// can't run anything, load anything or hide the address field.
//
// The marketplace is the skins/ folder of Seek's GitHub repository. Seek only
// reads it, and only when you open Settings › Skins. Sharing opens GitHub's own form
// with the skin filled in; you send it there yourself.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const MARKET: &str = "https://raw.githubusercontent.com/Realdoy/seek/main/skins/";
const SHARE: &str = "https://github.com/Realdoy/seek/issues/new?template=skin.yml";
const MINE: &str = "skins.json";
/// Your look from before the first skin went on.
const BEFORE: &str = "skin-before.json";
const BEFORE_PICTURE: &str = "skin-before-picture.txt";
const NEW_TAB_PICTURE: &str = "newtab-image.txt";
const JPEG: &str = "data:image/jpeg;base64,";

#[derive(Deserialize)]
struct Rules {
    format: u32,
    text: TextRules,
    tags: Vec<String>,
    #[serde(rename = "maxTags")]
    max_tags: usize,
    picture: PictureRules,
    look: std::collections::BTreeMap<String, Rule>,
}
#[derive(Deserialize)]
struct TextRules {
    name: usize,
    by: usize,
    about: usize,
}
#[derive(Deserialize)]
struct PictureRules {
    bytes: usize,
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct Rule {
    of: Vec<String>,
    names: Vec<String>,
    colour: bool,
    switch: bool,
    from: Option<f64>,
    to: Option<f64>,
    /// One value outside the range that's fine too (0 = "automatic").
    or: Option<f64>,
    /// Where things are, not what they look like: you choose if a skin may change it.
    layout: bool,
    /// Stays as you have it if the skin doesn't say.
    yours: bool,
    /// What you moved in edit mode.
    arrange: Option<Arrange>,
}
/// Edit mode's arrangement: known parts and numbers only. ui/arrange.js then
/// fits every part to its own limits.
#[derive(Deserialize)]
struct Arrange {
    layouts: Vec<String>,
    parts: Vec<String>,
    /// Parts a skin can't put away.
    keep: Vec<String>,
    start: Vec<String>,
    align: Vec<String>,
    sides: Vec<String>,
    size: std::collections::BTreeMap<String, [f64; 2]>,
    place: [f64; 2],
}

impl Arrange {
    fn names(&self, v: Option<&Value>) -> Vec<Value> {
        let mut out: Vec<Value> = vec![];
        for n in v.and_then(Value::as_array).into_iter().flatten() {
            if n.as_str().map_or(false, |s| self.parts.iter().any(|p| p == s)) && !out.contains(n) {
                out.push(n.clone());
            }
        }
        out
    }

    fn sizes(&self, v: &Value) -> Map<String, Value> {
        self.size.iter().filter_map(|(k, r)| Some((k.clone(), v.get(k)?.as_f64()?.clamp(r[0], r[1]).into()))).collect()
    }

    fn clean(&self, v: &Value) -> Option<Value> {
        v.as_object()?;
        let mut out = Map::new();
        for l in &self.layouts {
            let Some(raw) = v.get(l).filter(|r| r.is_object()) else { continue };
            let mut col: Vec<Value> = vec![];
            for line in raw.get("col").and_then(Value::as_array).into_iter().flatten().take(self.parts.len()) {
                let i = self.names(line.get("i"));
                let a = line.get("a").and_then(Value::as_str).filter(|a| self.align.iter().any(|x| x == a)).unwrap_or("");
                if !i.is_empty() {
                    col.push(serde_json::json!({ "i": i, "a": a }));
                }
            }
            let mut size = Map::new();
            for n in &self.parts {
                let mut z = raw.get("size").and_then(|s| s.get(n)).map(|s| self.sizes(s)).unwrap_or_default();
                if n == "address" {
                    z.remove("w"); // it always has room to say where you are
                }
                if !z.is_empty() {
                    size.insert(n.clone(), z.into());
                }
            }
            let mut hide = self.names(raw.get("hide"));
            hide.retain(|n| !self.keep.iter().any(|k| n == k));
            out.insert(l.clone(), serde_json::json!({ "col": col, "bar": self.names(raw.get("bar")), "size": size, "hide": hide }));
        }
        if let Some(raw) = v.get("start").filter(|r| r.is_object()) {
            let mut start = Map::new();
            for n in &self.start {
                let Some(p) = raw.get(n).filter(|p| p.is_object()) else { continue };
                let mut one = self.sizes(p);
                for k in ["x", "y"] {
                    if let Some(at) = p.get(k).and_then(Value::as_f64) {
                        one.insert(k.into(), at.clamp(self.place[0], self.place[1]).into());
                    }
                }
                for k in ["ax", "ay"] {
                    if let Some(side) = p.get(k).and_then(Value::as_str).filter(|a| self.sides.iter().any(|x| x == a)) {
                        one.insert(k.into(), side.into());
                    }
                }
                start.insert(n.clone(), one.into());
            }
            out.insert("start".into(), start.into());
        }
        Some(out.into())
    }
}

fn rules() -> &'static Rules {
    static RULES: OnceLock<Rules> = OnceLock::new();
    RULES.get_or_init(|| serde_json::from_str(include_str!("../../skins/rules.json")).expect("skins/rules.json"))
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Skin {
    pub format: u32,
    pub id: String,
    pub name: String,
    pub by: String,
    pub about: String,
    pub tags: Vec<String>,
    pub look: Map<String, Value>,
    /// It has a picture for the new tab.
    pub picture: bool,
    /// You made it here (only ever set by `keep`, never read from a file).
    pub own: bool,
}

/// One value, if the rules allow it.
fn allowed(rule: &Rule, v: &Value) -> Option<Value> {
    if rule.colour {
        let c = v.as_str()?;
        let ok = c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit());
        return ok.then(|| Value::from(c.to_ascii_lowercase()));
    }
    if rule.switch {
        return v.as_bool().map(Value::from);
    }
    if let Some(a) = &rule.arrange {
        return a.clean(v);
    }
    if !rule.of.is_empty() {
        return v.as_str().filter(|s| rule.of.iter().any(|o| o == s)).map(Value::from);
    }
    if !rule.names.is_empty() {
        let mut out: Vec<&str> = vec![];
        for n in v.as_array()?.iter().filter_map(Value::as_str) {
            if rule.names.iter().any(|x| x == n) && !out.contains(&n) {
                out.push(n);
            }
        }
        return Some(out.into());
    }
    let n = v.as_f64().filter(|n| n.is_finite())?;
    if rule.or == Some(n) {
        return Some(n.into());
    }
    Some(n.clamp(rule.from?, rule.to?).into())
}

/// One line of plain text, not longer than `max`. Characters that turn text
/// around or hide in it go too, so a name can't pretend to be another.
fn line(text: &str, max: usize) -> String {
    let plain: String = text
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| !c.is_control() && !matches!(*c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}'))
        .collect();
    plain.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(max).collect::<String>().trim().to_string()
}

pub fn good_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 40 && !id.starts_with('-') && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// A name as an id: "Neon Night!" is "neon-night".
fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let s: String = out.chars().take(32).collect();
    let s = s.trim_matches('-');
    if s.is_empty() { "skin".into() } else { s.into() }
}

fn luminance(hex: &str) -> f64 {
    let part = |i: usize| {
        let v = f64::from(u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(0)) / 255.0;
        if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * part(1) + 0.7152 * part(3) + 0.0722 * part(5)
}

fn contrast(a: &str, b: &str) -> f64 {
    let (x, y) = (luminance(a), luminance(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// The look with only what the rules allow. Text that couldn't be read on its
/// background loses its colour (Seek then picks one that can).
fn clean_look(look: &Map<String, Value>) -> Map<String, Value> {
    let mut out = Map::new();
    for (key, rule) in &rules().look {
        if let Some(v) = look.get(key).and_then(|v| allowed(rule, v)) {
            out.insert(key.clone(), v);
        }
    }
    for (bg, fg, usual) in [("bgLight", "fgLight", "#f3f2ef"), ("bgDark", "fgDark", "#161618")] {
        let back = out.get(bg).and_then(Value::as_str).unwrap_or(usual).to_string();
        if out.get(fg).and_then(Value::as_str).map_or(false, |f| contrast(&back, f) < 3.0) {
            out.remove(fg);
        }
    }
    out
}

/// A skin from outside, made safe. None if it isn't one, or is for a newer Seek.
fn clean(v: &Value) -> Option<Skin> {
    let r = rules();
    let text = |k: &str, max| line(v.get(k).and_then(Value::as_str).unwrap_or(""), max);
    if v.get("format")?.as_u64()? != u64::from(r.format) {
        return None;
    }
    let name = text("name", r.text.name);
    let look = clean_look(v.get("look")?.as_object()?);
    if name.is_empty() || look.is_empty() {
        return None;
    }
    let id = v.get("id").and_then(Value::as_str).filter(|i| good_id(i)).map_or_else(|| slug(&name), String::from);
    let mut tags: Vec<String> = vec![];
    for t in v.get("tags").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
        if r.tags.iter().any(|x| x == t) && !tags.iter().any(|x| x == t) && tags.len() < r.max_tags {
            tags.push(t.into());
        }
    }
    let picture = v.get("picture").map_or(false, |p| p.as_bool().unwrap_or(p.is_string()));
    Some(Skin { format: r.format, id, name, by: text("by", r.text.by), about: text("about", r.text.about), tags, look, picture, own: false })
}

// ---------------------------------------------------------------- pictures

fn picture_path(id: &str) -> PathBuf {
    crate::store::path(&format!("skin-{id}.txt"))
}

fn is_jpeg(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0xff, 0xd8, 0xff])
}

/// A picture as text, if it is a JPEG of a sensible size.
fn picture_ok(data: &str) -> bool {
    data.len() <= rules().picture.bytes * 4 / 3 + 64
        && data.strip_prefix(JPEG).map_or(false, |b| b.bytes().all(|c| c.is_ascii_alphanumeric() || b"+/=".contains(&c)))
        && data.strip_prefix(JPEG).and_then(crate::import::base64).map_or(false, |b| is_jpeg(&b))
}

pub fn picture(id: &str) -> Option<String> {
    if !good_id(id) {
        return None;
    }
    std::fs::read_to_string(picture_path(id)).ok().filter(|d| picture_ok(d))
}

fn write(path: &std::path::Path, data: &str) -> Result<(), String> {
    if crate::store::write(path, data.as_bytes()) { Ok(()) } else { Err("Seek couldn't write that file. Is the disk full?".into()) }
}

// ---------------------------------------------------------------- yours

static LOCK: Mutex<()> = Mutex::new(());

/// The skins you have, newest first. Read through the rules each time, so an
/// edited file or older rules can't bring anything else in.
pub fn mine() -> Vec<Skin> {
    let list: Vec<Value> = crate::store::load(MINE);
    list.iter()
        .filter_map(|v| {
            let mut s = clean(v)?;
            s.own = v.get("own").and_then(Value::as_bool).unwrap_or(false);
            Some(s)
        })
        .collect()
}

fn keep(skin: Skin, picture: Option<&str>) -> Result<(), String> {
    if let Some(p) = picture {
        write(&picture_path(&skin.id), p)?;
    }
    let mut list = mine();
    list.retain(|s| s.id != skin.id);
    list.insert(0, skin);
    crate::store::save(MINE, &list);
    Ok(())
}

/// `id`, or `id-2`, `id-3`... if you have a skin called that.
fn free_id(id: &str) -> String {
    let list = mine();
    let taken = |i: &str| list.iter().any(|s| s.id == i);
    if !taken(id) {
        return id.into();
    }
    let short: String = id.chars().take(35).collect();
    (2..).map(|n| format!("{short}-{n}")).find(|i| !taken(i)).unwrap()
}

/// The part of the settings a skin may hold.
fn look_now() -> Map<String, Value> {
    let all = serde_json::to_value(crate::settings::get()).unwrap_or_default();
    rules().look.keys().filter_map(|k| Some((k.clone(), all.get(k)?.clone()))).collect()
}

/// What to change in the settings to wear `skin`: the looks it doesn't mention
/// go back to Seek's own, so it looks the same for everyone; the layout stays
/// yours (as it was before any skin) unless it brings one and you want it.
fn patch_for(skin: &Skin, before: &Map<String, Value>, layout: bool) -> Map<String, Value> {
    let usual = serde_json::to_value(crate::settings::Settings::default()).unwrap_or_default();
    let mut patch = Map::new();
    for (key, rule) in &rules().look {
        let own = before.get(key).cloned();
        let from_skin = skin.look.get(key).filter(|_| layout || !rule.layout).cloned();
        let base = if rule.layout || rule.yours { own } else { usual.get(key).cloned() };
        if let Some(v) = from_skin.or(base) {
            patch.insert(key.clone(), v);
        }
    }
    if patch.get("newTabLook").and_then(Value::as_str) == Some("image") && !skin.picture {
        patch.insert("newTabLook".into(), "gradient".into());
    }
    patch.insert("accentMode".into(), "one".into());
    patch.insert("skin".into(), skin.id.clone().into());
    patch
}

/// Puts a skin on. Returns the change for the settings.
pub fn wear(id: &str, layout: bool) -> Result<Value, String> {
    let _one = LOCK.lock().unwrap();
    let skin = mine().into_iter().find(|s| s.id == id).ok_or("That skin isn't here any more.")?;
    let pic = if skin.picture { Some(picture(id).ok_or("This skin's picture is missing. Remove the skin and get it again.")?) } else { None };
    let new_tab = crate::store::path(NEW_TAB_PICTURE);
    if crate::settings::get().skin.is_empty() || !crate::store::path(BEFORE).exists() {
        let mut before = look_now();
        before.insert("accentMode".into(), crate::settings::get().accent_mode.into());
        crate::store::save(BEFORE, &before);
        match std::fs::read_to_string(&new_tab) {
            Ok(p) => write(&crate::store::path(BEFORE_PICTURE), &p)?,
            Err(_) => drop(std::fs::remove_file(crate::store::path(BEFORE_PICTURE))),
        }
    }
    if let Some(p) = pic {
        write(&new_tab, &p)?;
    }
    let before: Map<String, Value> = crate::store::load(BEFORE);
    Ok(Value::Object(patch_for(&skin, &before, layout)))
}

/// Takes the skin off: your look from before comes back, picture and all.
pub fn off() -> Result<Value, String> {
    let _one = LOCK.lock().unwrap();
    let mut before: Map<String, Value> = crate::store::load(BEFORE);
    if let Ok(p) = std::fs::read_to_string(crate::store::path(BEFORE_PICTURE)) {
        write(&crate::store::path(NEW_TAB_PICTURE), &p)?;
    }
    before.insert("skin".into(), "".into());
    let _ = std::fs::remove_file(crate::store::path(BEFORE));
    let _ = std::fs::remove_file(crate::store::path(BEFORE_PICTURE));
    Ok(Value::Object(before))
}

pub fn remove(id: &str) {
    let _one = LOCK.lock().unwrap();
    let mut list = mine();
    let had = list.len();
    list.retain(|s| s.id != id);
    if list.len() != had {
        crate::store::save(MINE, &list);
        let _ = std::fs::remove_file(picture_path(id));
    }
}

/// How Seek looks right now, as a skin of yours. `accent` is the colour on
/// screen (it may be the space's, which the settings don't know).
pub fn save_mine(name: &str, by: &str, about: &str, tags: Vec<String>, accent: &str, layout: bool) -> Result<Skin, String> {
    let _one = LOCK.lock().unwrap();
    let usual = serde_json::to_value(crate::settings::Settings::default()).unwrap_or_default();
    let mut look = look_now();
    // Only the layout on screen and the new tab, not how you arranged the others.
    let shown = look.get("layout").cloned().unwrap_or_default();
    if let Some(a) = look.get_mut("arrange").and_then(Value::as_object_mut) {
        a.retain(|k, _| k == "start" || shown == k.as_str());
    }
    look.retain(|k, v| {
        let same = usual.get(k) == Some(v);
        k == "theme" || (!same && (layout || !rules().look[k].layout))
    });
    look.insert("accent".into(), accent.into());
    // "By time" is about your evenings, not about the skin.
    if look.get("theme").and_then(Value::as_str) == Some("time") {
        look.insert("theme".into(), "system".into());
    }
    let wants_picture = look.get("newTabLook").and_then(Value::as_str) == Some("image");
    let pic = if wants_picture { Some(small_enough(NEW_TAB_PICTURE)?) } else { None };
    let raw = serde_json::json!({ "format": rules().format, "name": name, "by": by, "about": about, "tags": tags, "look": look, "picture": pic.is_some() });
    let mut skin = clean(&raw).ok_or("Give your skin a name first.")?;
    skin.id = free_id(&skin.id);
    skin.own = true;
    keep(skin.clone(), pic.as_deref())?;
    Ok(skin)
}

fn small_enough(file: &str) -> Result<String, String> {
    let p = std::fs::read_to_string(crate::store::path(file)).map_err(|_| "Your new tab picture isn't there any more. Pick it again.")?;
    if picture_ok(&p) { Ok(p) } else { Err("Your new tab picture is too big for a skin. Pick a smaller one.".into()) }
}

// ---------------------------------------------------------------- files

/// Your Downloads folder, with a name in it that isn't taken.
fn download_name(name: &str, ext: &str) -> Result<PathBuf, String> {
    let dir = crate::os::home().map(|h| h.join("Downloads")).filter(|d| d.is_dir()).ok_or("Couldn't find the Downloads folder.")?;
    Ok((1..).map(|n| dir.join(if n == 1 { format!("{name}.{ext}") } else { format!("{name} ({n}).{ext}") })).find(|p| !p.exists()).unwrap())
}

/// The skin as one file to give to someone.
pub fn export(id: &str) -> Result<PathBuf, String> {
    let skin = mine().into_iter().find(|s| s.id == id).ok_or("That skin isn't here any more.")?;
    let mut v = public(&skin);
    if skin.picture {
        v["picture"] = picture(id).ok_or("This skin's picture is missing.")?.into();
    }
    let file = download_name(&skin.id, "seekskin")?;
    write(&file, &serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?)?;
    Ok(file)
}

/// A skin file someone gave you.
pub fn import(text: &str) -> Result<Skin, String> {
    let _one = LOCK.lock().unwrap();
    let bad = "That isn't a Seek skin, or it's for a newer Seek.";
    if text.len() > 4_000_000 {
        return Err(bad.into());
    }
    let v: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| bad)?;
    let mut skin = clean(&v).ok_or(bad)?;
    let pic = v.get("picture").and_then(Value::as_str);
    if pic.map_or(false, |p| !picture_ok(p)) {
        return Err("The picture in that skin can't be used.".into());
    }
    skin.picture = pic.is_some();
    skin.id = free_id(&skin.id);
    keep(skin.clone(), pic)?;
    Ok(skin)
}

/// The skin without what only this PC needs to know.
fn public(skin: &Skin) -> Value {
    let mut v = serde_json::to_value(skin).unwrap_or_default();
    if let Some(m) = v.as_object_mut() {
        m.remove("own");
    }
    v
}

#[derive(Serialize)]
pub struct Sharing {
    /// GitHub's form with the skin filled in.
    pub url: String,
    /// The picture to drop into it, now in Downloads.
    #[serde(skip)]
    pub file: Option<PathBuf>,
    pub picture: bool,
}

pub fn share(id: &str) -> Result<Sharing, String> {
    let skin = mine().into_iter().find(|s| s.id == id && s.own).ok_or("You can share skins you made yourself.")?;
    let json = serde_json::to_string(&public(&skin)).map_err(|e| e.to_string())?;
    let url = format!("{SHARE}&title={}&skin={}", enc(&format!("Skin: {}", skin.name)), enc(&json));
    if url.len() > 8000 {
        return Err("This skin is too long for GitHub's form. Save it without its layout and share that.".into());
    }
    let file = if skin.picture {
        let bytes = picture(id).and_then(|p| crate::import::base64(&p[JPEG.len()..])).ok_or("This skin's picture is missing.")?;
        let file = download_name(&format!("{} picture", skin.id), "jpg")?;
        if !crate::store::write(&file, &bytes) {
            return Err("Seek couldn't save the picture to Downloads.".into());
        }
        Some(file)
    } else {
        None
    };
    Ok(Sharing { url, picture: file.is_some(), file })
}

fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
}

// ---------------------------------------------------------------- the marketplace

static SHELF: Mutex<Option<(Instant, Vec<Skin>)>> = Mutex::new(None);

fn fetch(what: &str, max: usize) -> Result<Vec<u8>, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::NativeTls)
                .root_certs(ureq::tls::RootCerts::PlatformVerifier)
                .build(),
        )
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .into();
    let mut res = agent.get(format!("{MARKET}{what}")).call().map_err(|_| "The marketplace can't be reached right now. Check your internet connection.")?;
    res.body_mut().with_config().limit(max as u64).read_to_vec().map_err(|_| "The marketplace didn't answer properly. Try again in a moment.".into())
}

fn shelf_from(bytes: &[u8]) -> Option<Vec<Skin>> {
    let v: Value = serde_json::from_slice(bytes).ok()?;
    // Only skins that name a proper id of their own: the picture's address is made from it.
    let named = |s: &&Value| s.get("id").and_then(Value::as_str).map_or(false, good_id);
    Some(v.get("skins")?.as_array()?.iter().filter(named).filter_map(clean).collect())
}

/// What's in the marketplace. Asked for again after ten minutes, or when you say so.
pub fn market(again: bool) -> Result<Vec<Skin>, String> {
    if let Some((at, list)) = &*SHELF.lock().unwrap() {
        if !again && at.elapsed() < Duration::from_secs(600) {
            return Ok(list.clone());
        }
    }
    let list = shelf_from(&fetch("index.json", 4_000_000)?).ok_or("The marketplace didn't answer properly. Try again in a moment.")?;
    *SHELF.lock().unwrap() = Some((Instant::now(), list.clone()));
    Ok(list)
}

/// Gets a skin from the marketplace, picture included, and keeps it.
pub fn get(id: &str) -> Result<Skin, String> {
    let skin = market(false)?.into_iter().find(|s| s.id == id).ok_or("That skin isn't in the marketplace any more.")?;
    let pic = if skin.picture {
        let bytes = fetch(&format!("{id}/picture.jpg"), rules().picture.bytes)?;
        if !is_jpeg(&bytes) {
            return Err("This skin's picture can't be used.".into());
        }
        Some(format!("{JPEG}{}", crate::music::base64(&bytes, false)))
    } else {
        None
    };
    let _one = LOCK.lock().unwrap();
    // One of your own with the same name keeps its place.
    if mine().iter().any(|s| s.id == id && s.own) {
        return Err("You made a skin with this name. Remove yours first.".into());
    }
    keep(skin.clone(), pic.as_deref())?;
    Ok(skin)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn skin(look: Value) -> Value {
        json!({ "format": 1, "id": "neon", "name": "Neon", "by": "Ann", "look": look })
    }

    #[test]
    fn only_known_looks_get_in() {
        let s = clean(&skin(json!({
            "accent": "#FF00AA", "bgDark": "url(https://evil.example/x)", "fontName": "x", "css": "body{}", "uploadFolders": ["C:\\"],
            "claudeControl": true, "customSearch": "https://evil.example/%s", "syncFolder": "x", "adblock": false, "folded": true,
            "tint": 9000, "blur": "3", "tabHeight": 0, "layout": "nope", "hiddenParts": ["address", "clock", "clock", "pins"], "gradient": 1
        }))).unwrap();
        assert_eq!(Value::Object(s.look), json!({ "accent": "#ff00aa", "tint": 400.0, "tabHeight": 0.0, "hiddenParts": ["clock"] }));
    }

    #[test]
    fn every_rule_is_a_setting_and_takes_its_default() {
        let usual = serde_json::to_value(crate::settings::Settings::default()).unwrap();
        for (key, rule) in &rules().look {
            let v = usual.get(key).unwrap_or_else(|| panic!("{key} isn't a setting"));
            assert!(v == "" || rule.yours || allowed(rule, v).as_ref() == Some(v), "{key}: {v}");
        }
    }

    #[test]
    fn names_and_ids_are_plain() {
        let mut v = skin(json!({ "accent": "#ff00aa" }));
        v["name"] = "  A\u{202e}b\n<b>c</b>  ".into();
        v["id"] = "../../x".into();
        v["own"] = true.into();
        v["tags"] = json!(["dark", "dark", "junk", "neon"]);
        let s = clean(&v).unwrap();
        assert_eq!((s.name.as_str(), s.id.as_str(), s.own), ("Ab <b>c</b>", "ab-b-c-b", false));
        assert_eq!(s.tags, ["dark", "neon"]);
        for bad in ["", "-a", "A", "a/b", "a.b", "..", "é"] {
            assert!(!good_id(bad), "{bad}");
        }
        assert_eq!(slug("日本"), "skin");
        v["name"] = " ".into();
        assert!(clean(&v).is_none());
        v["name"] = "x".into();
        v["format"] = 2.into();
        assert!(clean(&v).is_none());
    }

    #[test]
    fn an_arrangement_holds_known_parts_only() {
        let s = clean(&skin(json!({ "arrange": {
            "side": { "col": [{ "i": ["address", "evil", "address", 3], "a": "x" }, 5, { "i": [] }], "bar": "no", "css": "x",
                "size": { "address": { "w": 1, "h": 9e9 }, "tabs": { "w": "url(x)" }, "music": { "w": 40, "z": 1 } }, "hide": ["address", "music", "tabs"] },
            "nope": {}, "start": { "clock": { "ax": "l", "x": 1e9, "ay": "}", "s": 2 }, "evil": { "x": 1 } } } }))).unwrap();
        assert_eq!(s.look["arrange"], json!({
            "side": { "col": [{ "i": ["address"], "a": "" }], "bar": [], "size": { "address": { "h": 110.0 }, "music": { "w": 40.0 } }, "hide": ["music"] },
            "start": { "clock": { "ax": "l", "x": 3000.0, "s": 2.0 } } }));
    }

    #[test]
    fn unreadable_text_is_dropped() {
        let s = clean(&skin(json!({ "bgDark": "#101010", "fgDark": "#151515", "bgLight": "#ffffff", "fgLight": "#222222" }))).unwrap();
        assert!(s.look.get("fgDark").is_none() && s.look.get("fgLight").is_some());
    }

    #[test]
    fn a_skin_resets_looks_and_leaves_the_layout() {
        let before = json!({ "layout": "top", "theme": "dark", "tint": 300.0, "columnWidth": 300.0 }).as_object().unwrap().clone();
        let s = clean(&skin(json!({ "accent": "#ff00aa", "layout": "island", "newTabLook": "image" }))).unwrap();
        let p = patch_for(&s, &before, false);
        assert_eq!((&p["layout"], &p["theme"], &p["tint"], &p["skin"]), (&json!("top"), &json!("dark"), &json!(100.0), &json!("neon")));
        assert_eq!(p["newTabLook"], "gradient"); // says picture, has none
        let p = patch_for(&s, &before, true);
        assert_eq!((&p["layout"], &p["columnWidth"]), (&json!("island"), &json!(300.0)));
    }

    #[test]
    fn pictures_are_jpegs() {
        let jpg = format!("{JPEG}{}", crate::music::base64(&[0xff, 0xd8, 0xff, 0xe0, 1, 2], false));
        assert!(picture_ok(&jpg));
        assert!(!picture_ok(&format!("{JPEG}{}", crate::music::base64(b"<svg onload=1>", false))));
        assert!(!picture_ok("data:image/jpeg;base64,/9j/\") x"));
        assert!(!picture_ok("data:image/svg+xml;base64,/9j/"));
    }

    /// Goes online: cargo test --bin seek live_marketplace -- --ignored
    #[test]
    #[ignore]
    fn live_marketplace() {
        let list = market(true).unwrap();
        assert!(!list.is_empty());
        let s = list.iter().find(|s| s.picture).unwrap();
        assert!(is_jpeg(&fetch(&format!("{}/picture.jpg", s.id), rules().picture.bytes).unwrap()));
    }

    #[test]
    fn the_marketplace_in_this_version_is_good() {
        let raw = include_bytes!("../../skins/index.json");
        let v: Value = serde_json::from_slice(raw).unwrap();
        let list = shelf_from(raw).unwrap();
        assert_eq!(list.len(), v["skins"].as_array().unwrap().len());
        for (s, raw) in list.iter().zip(v["skins"].as_array().unwrap()) {
            assert_eq!(s.look.len(), raw["look"].as_object().unwrap().len(), "{} lost something", s.id);
        }
    }
}
