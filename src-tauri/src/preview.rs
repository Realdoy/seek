// Small pictures of tabs, for the card that shows when you hover a tab.
// A tab's picture is taken when it leaves the screen (and once its page has
// loaded), so even a tab that has since gone to sleep still has one. Kept in
// memory only, about 15 KB each, never written to disk.

use std::collections::HashMap;
use std::sync::Mutex;

/// Picture width in pixels.
pub const WIDTH: f64 = 360.0;

static THUMBS: Mutex<Option<HashMap<u64, String>>> = Mutex::new(None);

pub fn keep(id: u64, jpeg_base64: String) {
    let mut t = THUMBS.lock().unwrap();
    let map = t.get_or_insert_with(HashMap::new);
    map.insert(id, format!("data:image/jpeg;base64,{jpeg_base64}"));
}

pub fn get(id: u64) -> Option<String> {
    THUMBS.lock().unwrap().as_ref().and_then(|m| m.get(&id).cloned())
}

/// A closed tab's picture goes.
pub fn forget(id: u64) {
    if let Some(m) = THUMBS.lock().unwrap().as_mut() {
        m.remove(&id);
    }
}
