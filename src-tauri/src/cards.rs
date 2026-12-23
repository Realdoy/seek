// Saved payment cards, kept in cards.bin, encrypted with Windows' per-user
// protection (DPAPI) like passwords. The security code (CVV) is never stored.
// A card only goes into a page when you pick it in Seek's own interface;
// a page can never ask for one by itself.

use serde::{Deserialize, Serialize};
use crate::locker::{Gone, Item, Vault};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Card {
    pub id: u64,
    pub nickname: String,
    pub name: String,
    pub number: String,
    pub exp_month: u8,
    pub exp_year: u16,
    /// When it last changed (seconds since 1970); 0 = before Seek kept this.
    pub modified: u64,
}

impl Item for Card {
    /// The same number is the same card on every PC (ids differ). Hashed: the
    /// note about a deleted card must not hold its number.
    fn key(&self) -> String {
        use sha2::Digest;
        sha2::Sha256::digest(self.number.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
    }
    fn modified(&self) -> u64 {
        self.modified
    }
    fn set_modified(&mut self, at: u64) {
        self.modified = at;
    }
    fn same(&self, o: &Self) -> bool {
        (&self.nickname, &self.name, self.exp_month, self.exp_year) == (&o.nickname, &o.name, o.exp_month, o.exp_year)
    }
}

/// What lists and menus show: never the full number.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CardView {
    pub id: u64,
    pub label: String,
    pub brand: String,
    pub last4: String,
    pub name: String,
    pub exp: String,
}

static VAULT: Vault<Card> = Vault::new("cards.bin", "cards-gone.bin", "cards");

fn digits(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_digit()).collect()
}

pub fn brand(number: &str) -> &'static str {
    let n = digits(number);
    let two: u32 = n.get(..2).and_then(|s| s.parse().ok()).unwrap_or(0);
    let four: u32 = n.get(..4).and_then(|s| s.parse().ok()).unwrap_or(0);
    match () {
        _ if n.starts_with('4') => "Visa",
        _ if (51..=55).contains(&two) || (2221..=2720).contains(&four) => "Mastercard",
        _ if two == 34 || two == 37 => "American Express",
        _ if n.starts_with("6011") || n.starts_with("65") => "Discover",
        _ if (3528..=3589).contains(&four) => "JCB",
        _ => "Card",
    }
}

/// The Luhn check every real card number passes.
fn luhn(n: &str) -> bool {
    let mut sum = 0;
    for (i, c) in n.chars().rev().enumerate() {
        let mut d = c.to_digit(10).unwrap_or(0);
        if i % 2 == 1 {
            d *= 2;
            if d > 9 {
                d -= 9;
            }
        }
        sum += d;
    }
    !n.is_empty() && sum % 10 == 0
}

fn view(c: &Card) -> CardView {
    let n = digits(&c.number);
    let last4 = n.get(n.len().saturating_sub(4)..).unwrap_or("").to_string();
    let b = brand(&n).to_string();
    CardView {
        id: c.id,
        label: if c.nickname.is_empty() { format!("{b} •••• {last4}") } else { format!("{} •••• {last4}", c.nickname) },
        brand: b,
        last4,
        name: c.name.clone(),
        exp: format!("{:02}/{:02}", c.exp_month, c.exp_year % 100),
    }
}

pub fn list() -> Vec<CardView> {
    VAULT.open().items().iter().map(view).collect()
}

pub fn get(id: u64) -> Option<Card> {
    VAULT.open().items().iter().find(|c| c.id == id).cloned()
}

/// Adds (id 0) or changes a card. Returns its id.
pub fn upsert(mut card: Card) -> Result<u64, String> {
    card.number = digits(&card.number);
    if !(12..=19).contains(&card.number.len()) || !luhn(&card.number) {
        return Err("That card number doesn't look right.".into());
    }
    if !(1..=12).contains(&card.exp_month) {
        return Err("The month should be 1 to 12.".into());
    }
    if card.exp_year < 100 {
        card.exp_year += 2000;
    }
    VAULT.change(|v| {
        if card.id != 0 {
            let old = v.items().iter().find(|c| c.id == card.id).ok_or("That card is gone.")?.key();
            // Another number: another card, in its place.
            if old != card.key() {
                v.delete(|c| c.key() == old);
            }
        }
        // A number that's already there is that card.
        let key = card.key();
        card.id = match v.items().iter().find(|c| c.key() == key) {
            Some(c) => c.id,
            None if card.id != 0 => card.id,
            None => next_id(v.items()),
        };
        let id = card.id;
        v.put(card);
        Ok(id)
    })?
}

fn next_id(v: &[Card]) -> u64 {
    v.iter().map(|c| c.id).max().unwrap_or(0) + 1
}

/// Cards from another browser: the ones Seek doesn't have yet. Returns how many.
pub fn add(list: Vec<Card>) -> Result<usize, String> {
    VAULT.change(|v| {
        let before = v.items().len();
        for mut card in list {
            let key = card.key();
            if !v.items().iter().any(|c| c.key() == key) {
                card.id = next_id(v.items());
                v.put(card);
            }
        }
        v.items().len() - before
    })
}

/// Every saved card and what was deleted (for sync, encrypted there with your passphrase).
pub fn for_sync() -> (Vec<Card>, Vec<Gone>) {
    VAULT.all()
}

/// Another PC's cards: whichever side changed last counts. Returns how many
/// changed here.
pub fn merge(list: Vec<Card>, gone: Vec<Gone>) -> Result<usize, String> {
    VAULT.change(|v| {
        // Ids are this PC's own: a card it has keeps its id, a new one gets the next.
        let mut next = next_id(v.items());
        let list = list
            .into_iter()
            .map(|mut c| {
                let key = c.key();
                c.id = v.items().iter().find(|x| x.key() == key).map(|x| x.id).unwrap_or_else(|| {
                    next += 1;
                    next - 1
                });
                c
            })
            .collect();
        v.merge(list, gone)
    })
}

/// Err: the file is there but Windows can't open it.
pub fn ready() -> Result<(), String> {
    VAULT.ready()
}

pub fn delete(id: u64) -> Result<(), String> {
    VAULT.change(|v| v.delete(|c| c.id == id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_numbers() {
        assert!(luhn("4242424242424242"));
        assert!(!luhn("4242424242424241"));
        assert_eq!(brand("4242 4242 4242 4242"), "Visa");
        assert_eq!(brand("5555555555554444"), "Mastercard");
        assert_eq!(brand("378282246310005"), "American Express");
    }
}
