// upload_file: an agent puts files from the PC into a page's file box
// (<input type="file">) without Windows' Open dialog, through the DevTools
// Protocol (DOM.setFileInputFiles), the same way Chrome's own automation does.
//
// Only files inside the folders listed in Settings › AI › Agents › "Folders
// agents can upload from" (setting uploadFolders) are allowed. Hidden file
// boxes and ones inside web components (shadow DOM, also closed ones, as on
// YouTube Studio and TikTok Studio) are found through the DevTools DOM tree.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::{Runtime, Webview};

const MOST_FILES: usize = 50;

/// `\\?\C:\x` (what canonicalize gives on Windows) back to `C:\x`.
fn plain(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    match s.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC\\") => PathBuf::from(rest),
        Some(rest) => PathBuf::from(format!(r"\\{}", &rest[4..])),
        None => p.to_path_buf(),
    }
}

/// For comparing paths: on Windows lower-cased, with one kind of slash.
fn key(p: &Path) -> String {
    if !cfg!(windows) {
        return p.to_string_lossy().trim_end_matches('/').to_string();
    }
    let s = plain(p).to_string_lossy().replace('/', "\\").to_lowercase();
    s.trim_end_matches('\\').to_string()
}

/// Checks each path: a file that exists, inside one of the allowed folders
/// (after resolving `..` and links). Returns the full paths to hand to the page.
pub fn allowed_files(paths: &[String], folders: &[String]) -> Result<Vec<String>, String> {
    if paths.is_empty() {
        return Err("Give path (one file) or paths (a list of files).".into());
    }
    if paths.len() > MOST_FILES {
        return Err(format!("At most {MOST_FILES} files at a time."));
    }
    let roots: Vec<String> = folders
        .iter()
        .map(|f| f.trim())
        .filter(|f| !f.is_empty())
        .filter_map(|f| std::fs::canonicalize(f).ok())
        .map(|f| key(&f))
        .collect();
    if roots.is_empty() {
        return Err("No folders are allowed for uploads yet. In Seek: Settings › AI › Agents › \"Folders agents can upload from\", add the folder the files are in.".into());
    }
    let mut out = vec![];
    for p in paths {
        let p = p.trim().trim_matches('"');
        let real = std::fs::canonicalize(p).map_err(|_| format!("There's no file {p}."))?;
        if !real.is_file() {
            return Err(format!("{p} is a folder, not a file."));
        }
        let k = key(&real);
        if !roots.iter().any(|r| k.starts_with(&format!("{r}{}", std::path::MAIN_SEPARATOR))) {
            return Err(format!(
                "{p} isn't in a folder agents may upload from ({}). The user can add folders in Seek: Settings › AI › Agents.",
                folders.join("; ")
            ));
        }
        out.push(plain(&real).to_string_lossy().into_owned());
    }
    Ok(out)
}

fn cdp<R: Runtime>(wv: &Webview<R>, method: &str, params: Value) -> Result<Value, String> {
    let out = crate::webview2::cdp(wv, method, params.to_string(), Duration::from_secs(20))?;
    serde_json::from_str(&out).map_err(|e| e.to_string())
}

/// The file box an element is, or the first one inside it (also in open
/// shadow roots), or null.
const NEAR_JS: &str = r#"((e) => {
  if (!e) return null;
  const isFile = (x) => x && x.tagName === "INPUT" && (x.type || "").toLowerCase() === "file";
  if (isFile(e)) return e;
  if (e.tagName === "LABEL" && isFile(e.control)) return e.control;
  const walk = (root, d) => {
    const hit = root.querySelector('input[type="file" i]');
    if (hit) return hit;
    if (d > 8) return null;
    for (const h of root.querySelectorAll("*")) if (h.shadowRoot) { const r = walk(h.shadowRoot, d + 1); if (r) return r; }
    return null;
  };
  return walk(e.shadowRoot || e, 0) || (e.shadowRoot ? walk(e, 0) : null);
})"#;

/// Every <input type=file> in the page's DevTools DOM tree: inside shadow
/// roots (open or closed) and same-site frames too. (backendNodeId, accept)
fn all_file_inputs(node: &Value, out: &mut Vec<(u64, String)>) {
    if node["nodeName"].as_str().map(|n| n.eq_ignore_ascii_case("input")) == Some(true) {
        let attrs = node["attributes"].as_array().cloned().unwrap_or_default();
        let get = |name: &str| attrs.chunks(2).find(|kv| kv[0].as_str().map(|k| k.eq_ignore_ascii_case(name)) == Some(true)).and_then(|kv| kv.get(1)).and_then(|v| v.as_str()).map(|s| s.to_string());
        if get("type").map(|t| t.eq_ignore_ascii_case("file")) == Some(true) {
            if let Some(id) = node["backendNodeId"].as_u64() {
                out.push((id, get("accept").unwrap_or_default()));
            }
        }
    }
    for field in ["children", "shadowRoots", "pseudoElements"] {
        if let Some(list) = node[field].as_array() {
            for c in list {
                all_file_inputs(c, out);
            }
        }
    }
    if node["contentDocument"].is_object() {
        all_file_inputs(&node["contentDocument"], out);
    }
}

/// Does a file box's accept="..." take this file?
pub fn accepts(accept: &str, path: &str) -> bool {
    let accept = accept.trim().to_lowercase();
    if accept.is_empty() {
        return true;
    }
    let ext = Path::new(path).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let family = match ext.as_str() {
        "mp4" | "mov" | "m4v" | "webm" | "mkv" | "avi" | "wmv" | "flv" | "3gp" | "mpeg" | "mpg" | "ts" => "video",
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "heic" | "avif" | "svg" | "tif" | "tiff" => "image",
        "mp3" | "wav" | "m4a" | "aac" | "ogg" | "flac" | "opus" => "audio",
        _ => "",
    };
    accept.split(',').map(|a| a.trim()).any(|a| {
        a == "*" || a == "*/*" || a == format!(".{ext}") || (!family.is_empty() && (a == format!("{family}/*") || a.starts_with(&format!("{family}/"))))
    })
}

/// Puts `files` into the file box `find` points at (JavaScript from
/// control::finder), or, with no `find` or nothing found near it, the page's
/// file box that takes these files. Returns what the page now holds.
pub fn set_files<R: Runtime>(wv: &Webview<R>, find: Option<&str>, files: &[String]) -> Result<Value, String> {
    let mut object_id: Option<String> = None;
    let mut backend: Option<u64> = None;
    let first = &files[0];
    let choose = |found: &[(u64, String)]| -> Option<u64> {
        found.iter().find(|(_, a)| !a.is_empty() && accepts(a, first)).or_else(|| found.iter().find(|(_, a)| accepts(a, first))).or(found.first()).map(|f| f.0)
    };
    if let Some(find) = find {
        let v = cdp(wv, "Runtime.evaluate", json!({ "expression": format!("({find})"), "returnByValue": false }))?;
        if let Some(ex) = v.get("exceptionDetails") {
            return Err(ex["exception"]["description"].as_str().unwrap_or("Script error").to_string());
        }
        let el = v["result"]["objectId"].as_str().ok_or("No such element. Call read_page again for fresh refs, or leave out ref/selector to use the page's file box.")?.to_string();
        let near = cdp(wv, "Runtime.callFunctionOn", json!({ "objectId": el, "functionDeclaration": format!("function(){{return {NEAR_JS}(this)}}"), "returnByValue": false }))?;
        object_id = near["result"]["objectId"].as_str().map(|s| s.to_string());
        if object_id.is_none() {
            // Inside a closed shadow root: only the DevTools tree can see it.
            let tree = cdp(wv, "DOM.describeNode", json!({ "objectId": el, "depth": -1, "pierce": true }))?;
            let mut found = vec![];
            all_file_inputs(&tree["node"], &mut found);
            backend = choose(&found);
        }
        let _ = cdp(wv, "Runtime.releaseObject", json!({ "objectId": el }));
    }
    if object_id.is_none() && backend.is_none() {
        let doc = cdp(wv, "DOM.getDocument", json!({ "depth": -1, "pierce": true }))?;
        let mut found = vec![];
        all_file_inputs(&doc["root"], &mut found);
        if found.is_empty() {
            return Err("There's no file box on this page yet. Click the page's Upload or Select files button first (it often opens a dialog), then call upload_file again.".into());
        }
        backend = choose(&found);
    }
    if object_id.is_none() {
        if let Some(b) = backend {
            let r = cdp(wv, "DOM.resolveNode", json!({ "backendNodeId": b }))?;
            object_id = r["object"]["objectId"].as_str().map(|s| s.to_string());
        }
    }
    let oid = object_id.ok_or("Couldn't reach that file box.")?;
    let info = cdp(wv, "Runtime.callFunctionOn", json!({
        "objectId": oid,
        "functionDeclaration": "function(){return {multiple:!!this.multiple,accept:this.accept||'',disabled:!!this.disabled,name:this.name||'',visible:(()=>{const r=this.getBoundingClientRect();return r.width>0&&r.height>0})()}}",
        "returnByValue": true
    }))?["result"]["value"]
        .clone();
    if info["disabled"].as_bool() == Some(true) {
        return Err("That file box is switched off (disabled) right now.".into());
    }
    if files.len() > 1 && info["multiple"].as_bool() != Some(true) {
        return Err("That file box takes only one file. Give one path.".into());
    }
    let mut params = json!({ "files": files });
    match backend {
        Some(b) => params["backendNodeId"] = json!(b),
        None => params["objectId"] = json!(oid),
    }
    cdp(wv, "DOM.setFileInputFiles", params)?;
    let names = cdp(wv, "Runtime.callFunctionOn", json!({
        "objectId": oid,
        "functionDeclaration": "function(){return [...(this.files||[])].map(f=>({name:f.name,size:f.size,type:f.type}))}",
        "returnByValue": true
    }))
    .map(|v| v["result"]["value"].clone())
    .unwrap_or(Value::Null);
    let _ = cdp(wv, "Runtime.releaseObject", json!({ "objectId": oid }));
    Ok(json!({ "files": names, "accept": info["accept"], "hiddenBox": info["visible"].as_bool() == Some(false) }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accept_rules() {
        assert!(accepts("", "a.mp4"));
        assert!(accepts("video/*", "C:\\x\\ep 1.MP4"));
        assert!(accepts("image/png,.mp4", "a.mp4"));
        assert!(!accepts("image/*", "a.mp4"));
        assert!(accepts("video/mp4,video/x-m4v", "a.mov"));
    }

    #[test]
    fn folder_rules() {
        let dir = std::env::temp_dir().join(format!("seek-up-{}", std::process::id()));
        let ok = dir.join("episodes");
        let other = dir.join("episodes-private");
        std::fs::create_dir_all(&ok).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(ok.join("a.mp4"), b"x").unwrap();
        std::fs::write(other.join("b.mp4"), b"x").unwrap();
        let folders = vec![ok.to_string_lossy().into_owned()];
        assert!(allowed_files(&[ok.join("a.mp4").to_string_lossy().into_owned()], &folders).is_ok());
        // A neighbour whose name starts the same isn't inside.
        assert!(allowed_files(&[other.join("b.mp4").to_string_lossy().into_owned()], &folders).is_err());
        // .. can't climb out.
        let sneaky = ok.join("..").join("episodes-private").join("b.mp4");
        assert!(allowed_files(&[sneaky.to_string_lossy().into_owned()], &folders).is_err());
        assert!(allowed_files(&[ok.to_string_lossy().into_owned()], &folders).is_err());
        assert!(allowed_files(&[ok.join("a.mp4").to_string_lossy().into_owned()], &[]).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
