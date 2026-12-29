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

/// Scan code zero is used by some remappers and virtual input sources.
/// Keep those virtual identities distinct from actual hardware keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PhysicalKeyId {
    Hardware { scan_code: u16, extended: bool },
    Virtual(u32),
}

impl PhysicalKeyId {
    pub fn from_windows(scan_code: u16, extended: bool, vk: u32) -> Self {
        if scan_code == 0 {
            Self::Virtual(vk)
        } else {
            Self::Hardware {
                scan_code,
                extended,
            }
        }
    }
}

/// Platform supplies physical key identity (including extended-key bits).
/// A mode transition must not clear held ownership. Injected keys must be
/// filtered before reaching this table. Hook loss is a separate recovery
/// protocol; this table cannot guarantee releases after a hook disappears.
#[derive(Debug, Default)]
pub struct KeyOwnership {
    held: HashMap<PhysicalKeyId, Owner>,
}

impl KeyOwnership {
    pub fn down(&mut self, key: PhysicalKeyId, requested: Owner) -> Decision {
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

    pub fn up(&mut self, key: PhysicalKeyId) -> Owner {
        self.held.remove(&key).unwrap_or(Owner::Passthrough)
    }

    pub fn is_empty(&self) -> bool {
        self.held.is_empty()
    }
}

/// Tracks the physically held Ctrl without taking ownership of its up event.
#[derive(Debug, Default)]
pub struct ControlClickKeys {
    held: Option<PhysicalKeyId>,
    released_before_confirmation: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ControlRelease {
    NotTracked,
    DisarmPaintedPrimary,
    Retire,
}

impl ControlClickKeys {
    pub fn track(&mut self, key: PhysicalKeyId) {
        self.held = Some(key);
    }

    pub fn held(&self) -> Option<PhysicalKeyId> {
        self.held
    }

    /// The matching physical up must still go to the application, including
    /// after a session has already closed or the foreground has changed.
    pub fn release(&mut self, key: PhysicalKeyId, unconfirmed_paint: bool) -> ControlRelease {
        if self.held != Some(key) {
            return ControlRelease::NotTracked;
        }
        self.held = None;
        if unconfirmed_paint {
            self.released_before_confirmation = true;
            ControlRelease::DisarmPaintedPrimary
        } else {
            ControlRelease::Retire
        }
    }

    pub fn must_rearm(&self) -> bool {
        self.released_before_confirmation
    }

    /// Only a new intentional arming command or a retired board clears
    /// this fence. It cannot manufacture a key-up for someone else's Ctrl.
    pub fn clear_disarm(&mut self) {
        self.released_before_confirmation = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hardware(scan_code: u16) -> PhysicalKeyId {
        PhysicalKeyId::from_windows(scan_code, false, 0)
    }

    #[test]
    fn left_control_release_is_matched_and_keeps_the_disarm_until_fresh_intent() {
        let left = PhysicalKeyId::from_windows(29, false, 0xa2);
        let right = PhysicalKeyId::from_windows(29, true, 0xa3);
        let mut keys = ControlClickKeys::default();
        keys.track(left);
        assert_eq!(keys.release(right, true), ControlRelease::NotTracked);
        assert_eq!(keys.held(), Some(left));
        assert_eq!(
            keys.release(left, true),
            ControlRelease::DisarmPaintedPrimary
        );
        assert!(keys.held().is_none());
        assert!(keys.must_rearm());
        assert_eq!(keys.release(left, false), ControlRelease::NotTracked);
        assert!(keys.must_rearm());
        keys.clear_disarm();
        assert!(!keys.must_rearm());
        keys.track(left);
        keys.clear_disarm(); // scope ended, not authority to release the physical key.
        assert_eq!(keys.held(), Some(left));
        assert_eq!(keys.release(left, false), ControlRelease::Retire);
        assert_eq!(keys.held(), None);
    }

    #[test]
    fn virtual_keys_and_extended_keys_do_not_collide() {
        let mut keys = KeyOwnership::default();
        let a = PhysicalKeyId::from_windows(0, false, 65);
        let b = PhysicalKeyId::from_windows(0, false, 66);
        let main = PhysicalKeyId::from_windows(28, false, 13);
        let pad = PhysicalKeyId::from_windows(28, true, 13);
        for key in [a, b, main, pad] {
            assert!(keys.down(key, Owner::Captured).fresh);
        }
        for key in [a, b, main, pad] {
            assert_eq!(keys.up(key), Owner::Captured);
        }
        assert!(keys.is_empty());
    }

    #[test]
    fn repeats_and_mode_exit_preserve_original_owner() {
        let mut keys = KeyOwnership::default();
        assert!(keys.down(hardware(42), Owner::Passthrough).fresh);
        assert_eq!(
            keys.down(hardware(42), Owner::Captured),
            Decision {
                owner: Owner::Passthrough,
                fresh: false,
            }
        );
        assert_eq!(keys.up(hardware(42)), Owner::Passthrough);
        assert!(keys.down(hardware(30), Owner::Captured).fresh);
        assert_eq!(
            keys.down(hardware(30), Owner::Passthrough).owner,
            Owner::Captured
        );
        assert_eq!(keys.up(hardware(30)), Owner::Captured);
        assert_eq!(keys.up(hardware(99)), Owner::Passthrough);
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
                let key = PhysicalKeyId::from_windows(
                    if index < 4 { 0 } else { (index / 2) as u16 },
                    index % 4 == 1 || index % 4 == 3,
                    index as u32,
                );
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
                let key = PhysicalKeyId::from_windows(
                    if index < 4 { 0 } else { (index / 2) as u16 },
                    index % 4 == 1 || index % 4 == 3,
                    index as u32,
                );
                assert_eq!(keys.up(key), owner.unwrap_or(Owner::Passthrough));
            }
            assert!(keys.is_empty());
        }
    }
}
