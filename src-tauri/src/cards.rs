// Saved payment cards, kept in cards.bin, encrypted with Windows' per-user
// protection (DPAPI) like passwords. The security code (CVV) is never stored.
// A card only goes into a page when you pick it in Seek's own interface;
// a page can never ask for one by itself.

use serde::{Deserialize, Serialize};
use std::sync::{Mutex, OnceLock};

const FILE: &str = "cards.bin";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Card {
    pub id: u64,
    pub nickname: String,
    pub name: String,
    pub number: String,
    pub exp_month: u8,
    pub exp_year: u16,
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

static VAULT: OnceLock<Mutex<Vec<Card>>> = OnceLock::new();

fn cell() -> &'static Mutex<Vec<Card>> {
    VAULT.get_or_init(|| {
        let v = std::fs::read(crate::store::path(FILE))
            .ok()
            .and_then(|b| crate::passwords::unprotect(&b))
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Mutex::new(v)
    })
}

fn save(list: &[Card]) {
    let Ok(json) = serde_json::to_vec(list) else { return };
    if let Some(sealed) = crate::passwords::protect(&json) {
        crate::store::write(&crate::store::path(FILE), &sealed);
    }
}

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
    cell().lock().unwrap().iter().map(view).collect()
}

pub fn get(id: u64) -> Option<Card> {
    cell().lock().unwrap().iter().find(|c| c.id == id).cloned()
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
    let mut v = cell().lock().unwrap();
    if card.id == 0 {
        card.id = v.iter().map(|c| c.id).max().unwrap_or(0) + 1;
        v.push(card.clone());
    } else if let Some(c) = v.iter_mut().find(|c| c.id == card.id) {
        *c = card.clone();
    } else {
        return Err("That card is gone.".into());
    }
    save(&v);
    Ok(card.id)
}

/// Every saved card (for sync, encrypted there with your passphrase).
pub fn all_cards() -> Vec<Card> {
    cell().lock().unwrap().clone()
}

/// Cards from another PC: ones with a new number are added. Returns how many.
pub fn merge(list: Vec<Card>) -> usize {
    let mut v = cell().lock().unwrap();
    let mut n = 0;
    for mut c in list {
        if v.iter().any(|x| x.number == c.number) {
            continue;
        }
        c.id = v.iter().map(|x| x.id).max().unwrap_or(0) + 1;
        v.push(c);
        n += 1;
    }
    if n > 0 {
        save(&v);
    }
    n
}

pub fn delete(id: u64) {
    let mut v = cell().lock().unwrap();
    v.retain(|c| c.id != id);
    save(&v);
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
