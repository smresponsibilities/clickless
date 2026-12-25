//! Worker-local evidence for the latest submitted search. It carries no names
//! or queries across IPC and never grants input authority.
use std::collections::HashMap;
use std::hash::{BuildHasher, RandomState};

pub const NAME_CHANGED: &str = "Semantic search result changed; search again";

#[derive(Default)]
pub struct SearchWitnesses {
    keys: [RandomState; 2],
    fingerprints: HashMap<u64, [u64; 2]>,
}

impl SearchWitnesses {
    fn fingerprint(&self, name: &str) -> [u64; 2] {
        [self.keys[0].hash_one(name), self.keys[1].hash_one(name)]
    }

    pub fn record(&mut self, id: u64, name: &str) {
        self.fingerprints.insert(id, self.fingerprint(name));
    }

    pub fn includes(&self, id: u64) -> bool {
        self.fingerprints.contains_key(&id)
    }

    pub fn matches(&self, id: u64, live_name: Option<&str>) -> bool {
        live_name.is_some_and(|name| self.fingerprints.get(&id) == Some(&self.fingerprint(name)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_id_does_not_validate_a_renamed_or_unreadable_control() {
        let mut search = SearchWitnesses::default();
        search.record(7, "Delete draft");
        assert!(search.matches(7, Some("Delete draft")));
        assert!(!search.matches(7, Some("Delete account")));
        assert!(!search.matches(7, Some("")));
        assert!(!search.matches(7, None));
        assert!(!search.matches(8, Some("Delete draft")));
    }

    #[test]
    fn replacement_search_and_visually_equivalent_text_do_not_inherit_authority() {
        let mut previous = SearchWitnesses::default();
        previous.record(7, "Tést");
        assert!(previous.matches(7, Some("Tést")));
        assert!(!previous.matches(7, Some("Te\u{301}st")));
        assert!(!previous.matches(7, Some("tést")));
        let mut current = SearchWitnesses::default();
        assert!(!current.matches(7, Some("Tést")));
        current.record(7, "Archive");
        assert!(current.matches(7, Some("Archive")));
        assert!(!current.matches(7, Some("Tést")));
    }
}
