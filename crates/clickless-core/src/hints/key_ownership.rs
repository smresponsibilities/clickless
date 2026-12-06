//! Input ownership primitive for future platform integration.
//! It does not install hooks or synthesize events.
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owner {
    Passthrough,
    Captured,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Decision {
    pub owner: Owner,
    pub fresh: bool,
}

/// Platform supplies physical key identity (including extended-key bits).
/// A mode transition must not clear held ownership. Injected keys must be
/// filtered before reaching this table. Hook loss is a separate recovery
/// protocol; this table cannot guarantee releases after a hook disappears.
#[derive(Debug, Default)]
pub struct KeyOwnership {
    held: HashMap<u16, Owner>,
}

impl KeyOwnership {
    pub fn down(&mut self, key: u16, requested: Owner) -> Decision {
        use std::collections::hash_map::Entry;
        match self.held.entry(key) {
            Entry::Occupied(entry) => Decision {
                owner: *entry.get(),
                fresh: false,
            },
            Entry::Vacant(entry) => {
                entry.insert(requested);
                Decision {
                    owner: requested,
                    fresh: true,
                }
            }
        }
    }

    pub fn up(&mut self, key: u16) -> Owner {
        self.held.remove(&key).unwrap_or(Owner::Passthrough)
    }

    pub fn is_empty(&self) -> bool {
        self.held.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeats_and_mode_exit_preserve_original_owner() {
        let mut keys = KeyOwnership::default();
        assert!(keys.down(42, Owner::Passthrough).fresh);
        assert_eq!(
            keys.down(42, Owner::Captured),
            Decision {
                owner: Owner::Passthrough,
                fresh: false,
            }
        );
        assert_eq!(keys.up(42), Owner::Passthrough);
        assert!(keys.down(30, Owner::Captured).fresh);
        assert_eq!(keys.down(30, Owner::Passthrough).owner, Owner::Captured);
        assert_eq!(keys.up(30), Owner::Captured);
        assert_eq!(keys.up(99), Owner::Passthrough);
        assert!(keys.is_empty());
    }

    #[test]
    fn ten_thousand_seeded_traces_preserve_down_up_ownership() {
        let mut seed = 0x9e3779b9_u32;
        for _ in 0..10_000 {
            let mut keys = KeyOwnership::default();
            let mut expected = [None; 16];
            for _ in 0..64 {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                let index = (seed & 15) as usize;
                let key = index as u16;
                if seed & 16 == 0 {
                    let requested = if seed & 32 == 0 {
                        Owner::Captured
                    } else {
                        Owner::Passthrough
                    };
                    let fresh = expected[index].is_none();
                    let owner = *expected[index].get_or_insert(requested);
                    assert_eq!(keys.down(key, requested), Decision { owner, fresh });
                } else {
                    let owner = expected[index].take().unwrap_or(Owner::Passthrough);
                    assert_eq!(keys.up(key), owner);
                }
            }
            for (index, owner) in expected.into_iter().enumerate() {
                assert_eq!(keys.up(index as u16), owner.unwrap_or(Owner::Passthrough));
            }
            assert!(keys.is_empty());
        }
    }
}
