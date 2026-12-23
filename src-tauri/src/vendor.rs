//! MAC prefix to vendor lookup, from the table built by scripts/update-oui.mjs.

use std::{collections::HashMap, sync::OnceLock};

static TABLE: &str = include_str!("../resources/oui.tsv");

fn table() -> &'static HashMap<&'static str, &'static str> {
    static MAP: OnceLock<HashMap<&str, &str>> = OnceLock::new();
    MAP.get_or_init(|| TABLE.lines().filter_map(|l| l.split_once('\t')).collect())
}

pub fn lookup(mac: [u8; 6]) -> Option<&'static str> {
    // Locally administered (randomised) addresses carry no vendor.
    if mac[0] & 0x02 != 0 {
        return None;
    }
    let hex: String = mac.iter().map(|b| format!("{b:02X}")).collect();
    // IEEE assigns 36, 28 and 24 bit blocks; the most specific one wins.
    [9, 7, 6].iter().find_map(|len| table().get(&hex[..*len]).copied())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_vendor() {
        assert!(lookup([0x00, 0xe0, 0x4c, 1, 2, 3]).unwrap().contains("REALTEK"));
        assert_eq!(lookup([0x02, 0xe0, 0x4c, 1, 2, 3]), None);
    }
}
