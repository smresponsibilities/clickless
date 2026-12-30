//! Bounded AT-SPI (bus name, object path) identity; no bus I/O or input.
//! The Linux adapter must obtain sender and owner PID from the bus transport,
//! not from accessible attributes or from the provider's reply body.
use super::{Coordinates, Refusal, Scope, check_scope};
use std::fmt;
use std::num::{NonZeroU32, NonZeroU64};

const MAX_BUS_NAME: usize = 255;
const MAX_OBJECT_PATH: usize = 1024;
const NULL_OBJECT_PATH: &str = "/org/a11y/atspi/null";

#[derive(Clone, Copy)]
pub struct BusObservation<'a> {
    /// Generation of the accessibility bus connection owning this observation.
    pub connection: NonZeroU64,
    /// Unique sender header from the received D-Bus message, not its body.
    pub sender: &'a str,
    /// Independently queried GetConnectionUnixProcessID(sender).
    pub unix_pid: NonZeroU32,
}

/// One provider object on one proven scope. Never convertible to a click or
/// global hit: Component.GetAccessibleAtPoint can report an occluded child.
#[derive(PartialEq, Eq)]
pub struct AtSpiReference {
    scope: Scope,
    owner: Box<str>,
    path: Box<str>,
}

impl fmt::Debug for AtSpiReference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AtSpiReference { identity: <local> }")
    }
}

fn valid_unique_name(owner: &str) -> bool {
    owner.len() <= MAX_BUS_NAME
        && owner.strip_prefix(':').is_some_and(|v| {
            v.contains('.')
                && v.split('.').all(|part| {
                    !part.is_empty()
                        && part
                            .bytes()
                            .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c))
                })
        })
}

fn valid_target_path(path: &str) -> bool {
    path.len() <= MAX_OBJECT_PATH
        && path != NULL_OBJECT_PATH
        && path.strip_prefix('/').is_some_and(|parts| {
            parts.split('/').all(|part| {
                !part.is_empty() && part.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
            })
        })
}

fn validate(
    scope: Scope,
    bus: BusObservation<'_>,
    reported_owner: &str,
    object_path: &str,
) -> Result<(), Refusal> {
    if !scope.allowed || scope.coordinates != Coordinates::AtSpiX11ScreenPixels {
        return Err(Refusal::PermissionOrScope);
    }
    if bus.connection != scope.connection || bus.unix_pid != scope.process {
        return Err(Refusal::Changed);
    }
    if !valid_unique_name(reported_owner) || !valid_target_path(object_path) {
        return Err(Refusal::MalformedTree);
    }
    if bus.sender != reported_owner {
        return Err(Refusal::Changed);
    }
    Ok(())
}

impl AtSpiReference {
    pub fn from_object_reply(
        scope: Scope,
        bus: BusObservation<'_>,
        reported_owner: &str,
        object_path: &str,
    ) -> Result<Self, Refusal> {
        validate(scope, bus, reported_owner, object_path)?;
        Ok(Self {
            scope,
            owner: reported_owner.into(),
            path: object_path.into(),
        })
    }

    /// Verify the same local component object, not global visibility. A path
    /// without the same unique owner and connection is not the same object.
    pub fn verify_component_reply(
        &self,
        current: Scope,
        bus: BusObservation<'_>,
        reported_owner: &str,
        object_path: &str,
    ) -> Result<(), Refusal> {
        check_scope(current, self.scope)?;
        validate(current, bus, reported_owner, object_path)?;
        if reported_owner == self.owner.as_ref() && object_path == self.path.as_ref() {
            Ok(())
        } else {
            Err(Refusal::Changed)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::ObjectToken;
    use super::*;
    use clickless_core::grid::Rect;

    const PATH: &str = "/org/a11y/atspi/accessible/42";
    const NAME: &str = ":1.42";

    fn token(n: u64) -> NonZeroU64 {
        NonZeroU64::new(n).unwrap()
    }
    fn scope() -> Scope {
        Scope {
            connection: token(9),
            process: NonZeroU32::new(888).unwrap(),
            process_instance: token(900),
            foreground_window: ObjectToken(token(77)),
            foreground_revision: token(99),
            layout_revision: token(123),
            coordinates: Coordinates::AtSpiX11ScreenPixels,
            foreground_bounds: Rect::new(-100, 0, 600, 800),
            allowed: true,
        }
    }
    fn current<'a>(s: Scope, sender: &'a str) -> BusObservation<'a> {
        BusObservation {
            connection: s.connection,
            sender,
            unix_pid: s.process,
        }
    }

    #[test]
    fn validates_exact_unique_owner_pid_and_path_and_redacts_debug() {
        let s = scope();
        let r = AtSpiReference::from_object_reply(s, current(s, NAME), NAME, PATH).unwrap();
        assert_eq!(
            r.verify_component_reply(s, current(s, NAME), NAME, PATH),
            Ok(())
        );
        assert!(!format!("{r:?}").contains(PATH));
        assert!(!format!("{r:?}").contains(NAME));
    }

    #[test]
    fn refuses_malformed_bounded_names_paths_and_null_sentinel() {
        let s = scope();
        let long_name = format!(":1.{}", "v".repeat(253));
        for invalid in [
            "org.example.App",
            "",
            ":no-dot",
            ":1.",
            ":1..2",
            ":1/2.x",
            ":1.é",
            &long_name,
        ] {
            assert_eq!(
                AtSpiReference::from_object_reply(s, current(s, invalid), invalid, PATH),
                Err(Refusal::MalformedTree)
            );
        }
        let long_path = format!("/{}", "v".repeat(MAX_OBJECT_PATH));
        for invalid in [
            "",
            "/",
            NULL_OBJECT_PATH,
            "//42",
            "/bad/",
            "relative",
            "/a-b",
            "/a space",
            "/é",
            &long_path,
        ] {
            assert_eq!(
                AtSpiReference::from_object_reply(s, current(s, NAME), NAME, invalid),
                Err(Refusal::MalformedTree)
            );
        }
    }

    #[test]
    fn foreign_sender_pid_path_and_bus_are_not_interchangeable() {
        let s = scope();
        let bus = current(s, NAME);
        let r = AtSpiReference::from_object_reply(s, bus, NAME, PATH).unwrap();
        assert_eq!(
            AtSpiReference::from_object_reply(s, current(s, ":1.77"), NAME, PATH),
            Err(Refusal::Changed)
        );
        assert_eq!(
            r.verify_component_reply(s, current(s, ":1.77"), ":1.77", PATH),
            Err(Refusal::Changed)
        );
        assert_eq!(
            r.verify_component_reply(s, bus, NAME, "/org/a11y/atspi/accessible/43"),
            Err(Refusal::Changed)
        );
        assert_eq!(
            r.verify_component_reply(
                s,
                BusObservation {
                    unix_pid: NonZeroU32::new(889).unwrap(),
                    ..bus
                },
                NAME,
                PATH
            ),
            Err(Refusal::Changed)
        );
        assert_eq!(
            r.verify_component_reply(
                s,
                BusObservation {
                    connection: token(10),
                    ..bus
                },
                NAME,
                PATH
            ),
            Err(Refusal::Changed)
        );
    }

    #[test]
    fn rejects_stale_pid_reuse_and_reconnect_even_with_identical_strings() {
        let s = scope();
        let r = AtSpiReference::from_object_reply(s, current(s, NAME), NAME, PATH).unwrap();
        for expired in [
            Scope {
                process_instance: token(901),
                ..s
            },
            Scope {
                connection: token(10),
                ..s
            },
            Scope {
                foreground_revision: token(80),
                ..s
            },
            Scope {
                layout_revision: token(55),
                ..s
            },
        ] {
            assert_eq!(
                r.verify_component_reply(expired, current(expired, NAME), NAME, PATH),
                Err(Refusal::Changed)
            );
        }
        let denied = Scope {
            allowed: false,
            ..s
        };
        assert_eq!(
            r.verify_component_reply(denied, current(denied, NAME), NAME, PATH),
            Err(Refusal::PermissionOrScope)
        );
        let wrong_space = Scope {
            coordinates: Coordinates::AxGlobalPoints,
            ..s
        };
        assert_eq!(
            AtSpiReference::from_object_reply(wrong_space, current(wrong_space, NAME), NAME, PATH),
            Err(Refusal::PermissionOrScope)
        );
    }
}
