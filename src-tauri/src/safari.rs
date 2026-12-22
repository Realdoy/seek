// Bringing things over from Safari. macOS lets no other app open Safari's own
// files or its passwords, so this reads the file Safari makes itself: File >
// Export Browsing Data to File on the Mac, Settings > Apps > Safari > Export on
// an iPhone. It's a zip with bookmarks (HTML), passwords (CSV), history and
// cards (JSON). The names inside are in the person's language, so each file is
// known by what's in it. The format: developer.apple.com, "Importing data
// exported from Safari". It works on every system.

use crate::bookmarks::Bookmark;
use crate::cards::Card;
use crate::history::Visit;
use crate::import::Report;
use std::io::Read;

/// The most the files in the zip may unpack to together, and how many there may be.
const MOST: u64 = 512 << 20;
const FILES: usize = 200;

/// Is Safari here? (Only a Mac has it.)
pub fn here() -> bool {
    cfg!(target_os = "macos")
}

/// Brings in an export: the zip, or one of the files that were in it.
pub fn import(file: &[u8]) -> Result<Report, String> {
    let files = if file.starts_with(b"PK") { unzip(file)? } else { vec![file.to_vec()] };
    let mut report = Report::default();
    let mut known = false;
    for f in files {
        let Ok(text) = String::from_utf8(f) else { continue };
        let text = text.trim_start_matches('\u{feff}').trim_start();
        if text.starts_with('{') {
            let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else { continue };
            if v["history"].is_array() {
                known = true;
                report.history += crate::history::import(visits(&v));
            } else if v["payment_cards"].is_array() {
                known = true;
                match crate::cards::add(cards(&v)) {
                    Ok(n) => report.cards += n,
                    Err(e) => report.errors.push(e),
                }
            } else if v["extensions"].is_array() {
                known = true; // Safari's extensions only work in Safari
            }
        } else if text.starts_with('<') {
            if text.get(..400).unwrap_or(text).to_ascii_uppercase().contains("NETSCAPE-BOOKMARK") {
                known = true;
                report.bookmarks += crate::bookmarks::import(bookmarks(text));
            }
        } else {
            match crate::passwords::import_csv(text) {
                Ok(n) => {
                    known = true;
                    report.passwords += n;
                }
                // Not a list of passwords, unless it's Seek that can't save them.
                Err(e) => {
                    if crate::passwords::ready().is_err() || !crate::vault::ready() {
                        known = true;
                        report.errors.push(e);
                    }
                }
            }
        }
    }
    if known { Ok(report) } else { Err("This isn't a file that Safari exported.".into()) }
}

fn visits(v: &serde_json::Value) -> Vec<Visit> {
    let list = v["history"].as_array().map(Vec::as_slice).unwrap_or_default();
    list.iter()
        .filter(|h| h["latest_visit_was_load_failure"] != true)
        .filter_map(|h| {
            Some(Visit {
                url: h["url"].as_str().filter(|u| u.starts_with("http"))?.into(),
                title: h["title"].as_str().unwrap_or_default().into(),
                count: h["visits_count"].as_u64().unwrap_or(1).clamp(1, u32::MAX as u64) as u32,
                last: h["time_usec"].as_u64().unwrap_or(0) / 1_000_000,
                retitled: 0,
            })
        })
        .collect()
}

fn cards(v: &serde_json::Value) -> Vec<Card> {
    let list = v["payment_cards"].as_array().map(Vec::as_slice).unwrap_or_default();
    list.iter()
        .filter_map(|c| {
            let number: String = c["card_number"].as_str()?.chars().filter(char::is_ascii_digit).collect();
            // Without a date a card can't pay, and Seek has no "none" for it.
            let month = c["card_expiration_month"].as_u64().filter(|m| (1..=12).contains(m))?;
            let year = c["card_expiration_year"].as_u64().filter(|y| (2000..=2100).contains(y))?;
            (12..=19).contains(&number.len()).then(|| Card {
                id: 0,
                nickname: c["card_name"].as_str().unwrap_or_default().into(),
                name: c["cardholder_name"].as_str().unwrap_or_default().into(),
                number,
                exp_month: month as u8,
                exp_year: year as u16,
                modified: 0,
            })
        })
        .collect()
}

/// The bookmarks file every browser can write: <H3> names a folder, the <DL>
/// after it holds what's in it, and each <A HREF> is a bookmark.
fn bookmarks(html: &str) -> Vec<Bookmark> {
    let mut out = Vec::new();
    let mut folders: Vec<String> = Vec::new();
    let mut next = String::new();
    let mut rest = html;
    while let Some(at) = rest.find('<') {
        rest = &rest[at + 1..];
        let Some(end) = tag_end(rest) else { break };
        let (tag, after) = (&rest[..end], &rest[end + 1..]);
        rest = after;
        let name = tag.split_whitespace().next().unwrap_or_default().to_ascii_uppercase();
        let text = || unescape(after[..after.find('<').unwrap_or(after.len())].trim());
        match name.as_str() {
            "H3" => next = text(),
            "DL" => folders.push(std::mem::take(&mut next)),
            "/DL" => {
                folders.pop();
            }
            "A" => {
                let Some(url) = attribute(tag, "HREF").filter(|u| u.starts_with("http")) else { continue };
                let path: Vec<&str> = std::iter::once("Safari").chain(folders.iter().map(String::as_str)).filter(|f| !f.is_empty()).collect();
                out.push(Bookmark { url, title: text(), folder: path.join(" / ") });
            }
            _ => {}
        }
    }
    out
}

/// Where a tag closes: the first > outside quotes.
fn tag_end(s: &str) -> Option<usize> {
    let mut quoted = false;
    s.bytes().position(|b| {
        quoted ^= b == b'"';
        b == b'>' && !quoted
    })
}

fn attribute(tag: &str, name: &str) -> Option<String> {
    let at = tag.to_ascii_uppercase().find(&format!("{name}=\""))? + name.len() + 2;
    let value = &tag[at..];
    Some(unescape(&value[..value.find('"')?]))
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let one = rest.find(';').filter(|e| *e < 12).and_then(|e| {
            let c = match &rest[1..e] {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => ' ',
                n => {
                    let n = n.strip_prefix('#')?;
                    let code = match n.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                        None => n.parse().ok()?,
                    };
                    char::from_u32(code)?
                }
            };
            Some((c, e + 1))
        });
        let (c, len) = one.unwrap_or(('&', 1));
        out.push(c);
        rest = &rest[len..];
    }
    out + rest
}

/// The files in a zip, by its list at the end (plain or deflated ones).
fn unzip(zip: &[u8]) -> Result<Vec<Vec<u8>>, String> {
    let broken = || "This zip file is damaged or not complete.".to_string();
    let n16 = |at: usize| zip.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize);
    let n32 = |at: usize| zip.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let end = zip.windows(4).rposition(|w| w == b"PK\x05\x06").ok_or_else(broken)?;
    let count = n16(end + 10).ok_or_else(broken)?;
    let mut at = n32(end + 16).ok_or_else(broken)?;
    let too_big = || "This zip file is too big to be an export from Safari.".to_string();
    if count > FILES {
        return Err(too_big());
    }
    let mut left = MOST;
    let mut out = Vec::new();
    for _ in 0..count {
        let entry = (|| {
            if zip.get(at..at + 4)? != b"PK\x01\x02" {
                return None;
            }
            let (how, size, local) = (n16(at + 10)?, n32(at + 20)?, n32(at + 42)?);
            let start = local + 30 + n16(local + 26)? + n16(local + 28)?;
            let data = zip.get(start..start.checked_add(size)?)?;
            at += 46 + n16(at + 28)? + n16(at + 30)? + n16(at + 32)?;
            Some((how, data))
        })();
        let (how, data) = entry.ok_or_else(broken)?;
        match how {
            0 if data.len() as u64 > left => return Err(too_big()),
            0 => out.push(data.to_vec()),
            8 => {
                let mut file = Vec::new();
                flate2::read::DeflateDecoder::new(data).take(left + 1).read_to_end(&mut file).map_err(|_| broken())?;
                if file.len() as u64 > left {
                    return Err(too_big());
                }
                out.push(file);
            }
            _ => return Err("This zip file is packed in a way Seek can't open.".into()),
        }
        left -= out.last().map_or(0, |f| f.len() as u64);
    }
    Ok(out)
}

/// Safari's own export window where macOS lets an app open it (27 and up),
/// otherwise Safari itself, where it's in the File menu. True for the first.
#[cfg(target_os = "macos")]
pub fn open_export() -> bool {
    use objc2::runtime::{AnyClass, AnyObject, Bool};
    use objc2::{msg_send, sel};
    unsafe {
        let bundle = objc2_foundation::NSBundle::bundleWithPath(objc2_foundation::ns_string!("/System/Library/Frameworks/SafariServices.framework"));
        if bundle.is_some_and(|b| b.load()) {
            if let Some(settings) = AnyClass::get(c"SFSafariSettings") {
                let open = sel!(openExportBrowsingDataSettingsWithCompletionHandler:);
                let can: Bool = msg_send![settings, respondsToSelector: open];
                if can.as_bool() {
                    let done = block2::RcBlock::new(|_: *mut AnyObject| {});
                    let _: () = msg_send![settings, openExportBrowsingDataSettingsWithCompletionHandler: &*done];
                    return true;
                }
            }
        }
    }
    let _ = std::process::Command::new("open").args(["-a", "Safari"]).spawn();
    false
}

#[cfg(not(target_os = "macos"))]
pub fn open_export() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_bookmarks_in_folders() {
        let b = bookmarks(
            r#"<!DOCTYPE NETSCAPE-Bookmark-file-1><HTML><BODY><H1>Bookmarks</H1>
            <DT><H3 FOLDED>Favoris</H3><DL><p>
              <DT><A HREF="https://a.example/?x=1&amp;y=2">Caf&#233; &lt;3 &amp; more</A>
              <DT><H3>In<!-- --></H3><DL><p><DT><A HREF="https://b.example/">B > b</A></DL><p>
              <DT><A HREF="javascript:alert(1)">no</A></DL><p>
            <DT><H3 id="com.apple.ReadingList">Reading List</H3><DL><p><DT><A HREF="https://c.example/">C</A></DL><p>"#,
        );
        let got: Vec<_> = b.iter().map(|b| (b.url.as_str(), b.title.as_str(), b.folder.as_str())).collect();
        assert_eq!(
            got,
            [
                ("https://a.example/?x=1&y=2", "Café <3 & more", "Safari / Favoris"),
                ("https://b.example/", "B > b", "Safari / Favoris / In"),
                ("https://c.example/", "C", "Safari / Reading List"),
            ]
        );
    }

    #[test]
    fn reads_history_and_cards() {
        let v = serde_json::json!({"metadata": {"data_type": "history"}, "history": [
            {"url": "https://maps.apple.com/", "time_usec": 1722367302951213u64, "visits_count": 3, "title": "Maps"},
            {"url": "https://gone.example/", "time_usec": 1, "visits_count": 1, "latest_visit_was_load_failure": true},
            {"url": "file:///x", "time_usec": 1, "visits_count": 1}]});
        let h = visits(&v);
        assert_eq!(h.len(), 1);
        assert_eq!((h[0].count, h[0].last, h[0].title.as_str()), (3, 1722367302, "Maps"));
        let v = serde_json::json!({"payment_cards": [
            {"card_number": "4242 4242 4242 4242", "card_name": "Mine", "cardholder_name": "Mei Chen", "card_expiration_month": 11, "card_expiration_year": 2027},
            {"card_number": "4242424242424242"}]});
        let c = cards(&v);
        assert_eq!(c.len(), 1);
        assert_eq!((c[0].number.as_str(), c[0].exp_month, c[0].exp_year), ("4242424242424242", 11, 2027));
    }

    #[test]
    fn opens_a_zip() {
        // Made with Python's zipfile: a.txt stored ("hello"), "b é.txt" deflated ("seek " x 40).
        let zip = include_bytes!("../testdata/two.zip");
        let files = unzip(zip).unwrap();
        assert_eq!(files, [b"hello".to_vec(), b"seek ".repeat(40)]);
        // Cut short or changed: an error, never a panic.
        for n in 0..zip.len() {
            let _ = unzip(&zip[..n]);
            let mut bad = zip.to_vec();
            bad[n] ^= 0xff;
            let _ = unzip(&bad);
        }
    }
}
