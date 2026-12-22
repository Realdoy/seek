// What passwords.rs and cards.rs share: a list kept in one encrypted file
// (vault.rs does the encrypting), and merging it with another PC's.
//
// - A file that is there but can't be opened is never replaced by an empty
//   one: nothing is saved until it opens again (tried each time) or you
//   remove everything yourself. A copy stays beside it as "….bad".
// - Every entry knows when it last changed, and deleted ones leave a note, so
//   sync takes the newest side and doesn't bring back what you deleted.

use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::sync::{Mutex, MutexGuard, OnceLock};

pub trait Item: Clone + Serialize + DeserializeOwned {
    /// What makes it the same entry on every PC.
    fn key(&self) -> String;
    fn modified(&self) -> u64;
    fn set_modified(&mut self, at: u64);
    /// The same contents (when they changed doesn't count)?
    fn same(&self, other: &Self) -> bool;
}

/// A note that an entry was deleted, and when.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Gone {
    pub key: String,
    pub when: u64,
}

/// Notes about deleted entries are kept this long (seconds).
const REMEMBER: u64 = 365 * 24 * 3600;

pub struct List<T> {
    items: Vec<T>,
    gone: Vec<Gone>,
    /// The file is there but couldn't be opened.
    locked: bool,
}

pub struct Vault<T: 'static> {
    file: &'static str,
    gone_file: &'static str,
    what: &'static str,
    list: OnceLock<Mutex<List<T>>>,
}

enum Loaded<V> {
    Empty,
    Got(V),
    Locked,
}

fn load<V: DeserializeOwned>(file: &str) -> Loaded<V> {
    let bytes = match crate::store::read(file) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Loaded::Empty,
        Err(_) => return Loaded::Locked,
    };
    match crate::vault::unprotect(&bytes).and_then(|b| serde_json::from_slice(&b).ok()) {
        Some(v) => Loaded::Got(v),
        None => {
            // No key at all right now (a locked keyring): nothing is wrong with the file.
            if crate::vault::ready() {
                crate::store::set_aside(file);
            }
            Loaded::Locked
        }
    }
}

fn write<V: Serialize>(file: &str, v: &V) -> Result<(), String> {
    let json = serde_json::to_vec(v).map_err(|e| e.to_string())?;
    let sealed = crate::vault::protect(&json).ok_or(if cfg!(windows) { "Windows couldn't encrypt it, so nothing was saved." } else { crate::vault::NOT_READY })?;
    crate::store::try_write(&crate::store::path(file), &sealed).map_err(|e| format!("It couldn't be saved: {e}"))
}

impl<T: Item> List<T> {
    pub fn items(&self) -> &[T] {
        &self.items
    }

    /// Adds an entry, or changes the one with the same key. Unchanged: nothing.
    pub fn put(&mut self, mut item: T) {
        let key = item.key();
        let old = self.items.iter().position(|x| x.key() == key);
        if old.is_some_and(|i| self.items[i].same(&item)) {
            return;
        }
        // Always later than what it replaces, also after the clock was set back.
        let before = old.map(|i| self.items[i].modified()).into_iter().chain(self.gone.iter().filter(|g| g.key == key).map(|g| g.when)).max();
        item.set_modified(crate::history::now().max(before.map_or(0, |b| b + 1)));
        self.gone.retain(|g| g.key != key);
        match old {
            Some(i) => self.items[i] = item,
            None => self.items.push(item),
        }
    }

    /// Deletes what matches, and remembers that it did.
    pub fn delete(&mut self, which: impl Fn(&T) -> bool) {
        let now = crate::history::now();
        for x in self.items.iter().filter(|x| which(x)) {
            let key = x.key();
            self.gone.retain(|g| g.key != key);
            self.gone.push(Gone { key, when: now.max(x.modified()) });
        }
        self.items.retain(|x| !which(x));
        self.gone.retain(|g| g.when + REMEMBER > now);
    }

    /// Takes over what another PC changed or deleted later than this one did.
    /// Returns how many entries changed here.
    pub fn merge(&mut self, theirs: Vec<T>, their_gone: Vec<Gone>) -> usize {
        let mut n = 0;
        for g in their_gone {
            match self.gone.iter_mut().find(|x| x.key == g.key) {
                Some(x) => x.when = x.when.max(g.when),
                None => self.gone.push(g),
            }
        }
        for t in theirs {
            let key = t.key();
            if self.gone.iter().any(|g| g.key == key && g.when >= t.modified()) {
                continue;
            }
            match self.items.iter_mut().find(|x| x.key() == key) {
                Some(x) => {
                    // Same age (from before Seek kept times): this PC's stays.
                    if t.modified() > x.modified() {
                        n += !x.same(&t) as usize;
                        *x = t;
                    }
                }
                None => {
                    self.items.push(t);
                    n += 1;
                }
            }
        }
        let (gone, before) = (&self.gone, self.items.len());
        self.items.retain(|x| !gone.iter().any(|g| g.key == x.key() && g.when >= x.modified()));
        n += before - self.items.len();
        let items = &self.items;
        self.gone.retain(|g| !items.iter().any(|x| x.key() == g.key));
        n
    }
}

impl<T: Item> Vault<T> {
    pub const fn new(file: &'static str, gone_file: &'static str, what: &'static str) -> Self {
        Vault { file, gone_file, what, list: OnceLock::new() }
    }

    fn read(&self) -> List<T> {
        let gone = match load(self.gone_file) {
            Loaded::Got(g) => g,
            _ => vec![],
        };
        match load(self.file) {
            Loaded::Got(items) => List { items, gone, locked: false },
            Loaded::Empty => List { items: vec![], gone, locked: false },
            Loaded::Locked => List { items: vec![], gone, locked: true },
        }
    }

    pub fn open(&self) -> MutexGuard<'_, List<T>> {
        let mut l = self.list.get_or_init(|| Mutex::new(self.read())).lock().unwrap();
        if l.locked {
            *l = self.read();
        }
        l
    }

    /// Err: the file is there but can't be opened right now.
    pub fn ready(&self) -> Result<(), String> {
        if self.open().locked { Err(self.problem()) } else { Ok(()) }
    }

    fn problem(&self) -> String {
        format!("Your saved {0} can't be opened right now, so nothing is changed. Restart the computer and try again; or remove all {0} to start fresh (the old file is kept).", self.what)
    }

    /// Changes the list and saves it. If saving fails, the list stays as it was.
    pub fn change<O>(&self, f: impl FnOnce(&mut List<T>) -> O) -> Result<O, String> {
        self.edit(false, f)
    }

    fn edit<O>(&self, anyway: bool, f: impl FnOnce(&mut List<T>) -> O) -> Result<O, String> {
        let mut l = self.open();
        if l.locked && !anyway {
            return Err(self.problem());
        }
        let before = (l.items.clone(), l.gone.clone());
        let out = f(&mut l);
        let text = |v: &[T]| serde_json::to_string(v).unwrap_or_default();
        // The notes first: an entry without its note would come back with sync.
        // Nothing changed (most syncs): nothing is written.
        let saved = if l.gone != before.1 { write(self.gone_file, &l.gone) } else { Ok(()) }
            .and_then(|_| if l.locked || text(&l.items) != text(&before.0) { write(self.file, &l.items) } else { Ok(()) });
        if let Err(e) = saved {
            (l.items, l.gone) = before;
            return Err(e);
        }
        l.locked = false;
        Ok(out)
    }

    /// Removes everything, also when the file can't be opened.
    pub fn clear(&self) -> Result<(), String> {
        self.edit(true, |l| l.delete(|_| true))
    }

    /// Everything, and the notes about what was deleted (for sync).
    pub fn all(&self) -> (Vec<T>, Vec<Gone>) {
        let l = self.open();
        (l.items.clone(), l.gone.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::passwords::Login;

    fn login(user: &str, pass: &str, modified: u64) -> Login {
        Login { host: "a.com".into(), user: user.into(), pass: pass.into(), modified }
    }
    fn list(items: Vec<Login>) -> List<Login> {
        List { items, gone: vec![], locked: false }
    }
    fn pass<'a>(l: &'a List<Login>, user: &str) -> Option<&'a str> {
        l.items.iter().find(|x| x.user == user).map(|x| x.pass.as_str())
    }

    #[test]
    fn a_changed_password_survives_sync() {
        let mut here = list(vec![login("me", "old", 0)]);
        let file = here.items.clone();
        here.put(login("me", "new", 0));
        // The file still has the old one from the last sync.
        assert_eq!(here.merge(file, vec![]), 0);
        assert_eq!(pass(&here, "me"), Some("new"));
        // The other PC then takes the new one.
        let mut there = list(vec![login("me", "old", 0)]);
        assert_eq!(there.merge(here.items.clone(), here.gone.clone()), 1);
        assert_eq!(pass(&there, "me"), Some("new"));
        // Nothing left to do either way.
        assert_eq!(here.merge(there.items.clone(), there.gone.clone()), 0);
    }

    #[test]
    fn a_deleted_password_stays_deleted_everywhere() {
        let mut here = list(vec![login("me", "x", 5), login("you", "y", 5)]);
        let file = here.items.clone();
        here.delete(|l| l.user == "me");
        assert_eq!(here.merge(file.clone(), vec![]), 0);
        assert_eq!(pass(&here, "me"), None);
        let mut there = list(file);
        assert_eq!(there.merge(here.items.clone(), here.gone.clone()), 1);
        assert_eq!(pass(&there, "me"), None);
        assert_eq!(pass(&there, "you"), Some("y"));
        // Saved again later: it's back on both.
        there.put(login("me", "again", 0));
        assert_eq!(here.merge(there.items.clone(), there.gone.clone()), 1);
        assert_eq!(pass(&here, "me"), Some("again"));
        assert!(here.gone.is_empty());
    }

    #[test]
    fn unchanged_is_left_alone() {
        let mut l = list(vec![login("me", "x", 5)]);
        l.put(login("me", "x", 0));
        assert_eq!(l.items[0].modified, 5);
    }
}
