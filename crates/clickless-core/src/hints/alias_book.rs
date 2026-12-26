//! Editable semantic label rules. This module has no UIA access or action
//! authority: providers must attest scope and a unique live control route.
use super::snapshot::{DiscoverySnapshot, PointOrigin, SemanticRole, WindowIdentity};
use super::{ALPHABET, MAX_TARGETS};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_ALIAS_FILE_BYTES: usize = 16_384;
pub const MAX_RULES: usize = 64;

pub type ResolvedLabels = Vec<(u64, String)>;
const MAX_SEGMENTS: usize = 8;

/// Privacy-minimized result of a read-only attempt to resolve the local
/// rule file against a native scope. Never includes labels, paths or IDs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AliasPreview {
    FileUnavailable,
    InvalidRules,
    UnattestedApp,
    NoRulesForAppBuild,
    UnattestedRoot,
    IncompleteDiscovery,
    AmbiguousTarget,
    RulesChanged,
    Routes { configured: u8, eligible: u8 },
}

impl AliasPreview {
    pub fn encode(self) -> [u8; 3] {
        match self {
            Self::Routes {
                configured,
                eligible,
            } => [8, configured, eligible],
            Self::FileUnavailable => [1, 0, 0],
            Self::InvalidRules => [2, 0, 0],
            Self::UnattestedApp => [3, 0, 0],
            Self::NoRulesForAppBuild => [4, 0, 0],
            Self::UnattestedRoot => [5, 0, 0],
            Self::IncompleteDiscovery => [6, 0, 0],
            Self::AmbiguousTarget => [7, 0, 0],
            Self::RulesChanged => [9, 0, 0],
        }
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        Some(match bytes {
            [1, 0, 0] => Self::FileUnavailable,
            [2, 0, 0] => Self::InvalidRules,
            [3, 0, 0] => Self::UnattestedApp,
            [4, 0, 0] => Self::NoRulesForAppBuild,
            [5, 0, 0] => Self::UnattestedRoot,
            [6, 0, 0] => Self::IncompleteDiscovery,
            [7, 0, 0] => Self::AmbiguousTarget,
            [9, 0, 0] => Self::RulesChanged,
            [8, configured, eligible]
                if (1..=MAX_RULES).contains(&usize::from(*configured))
                    && eligible <= configured =>
            {
                Self::Routes {
                    configured: *configured,
                    eligible: *eligible,
                }
            }
            _ => return None,
        })
    }
}

/// Rule ordinal and fixed status only: no AutomationId, label, app or path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum AliasRouteStatus {
    Ready = 1,
    MissingRoute = 2,
    RepeatedSiblingId = 3,
    IneligibleControl = 4,
    Incomplete = 5,
}
impl AliasRouteStatus {
    fn decode(code: u8) -> Option<Self> {
        match code {
            1 => Some(Self::Ready),
            2 => Some(Self::MissingRoute),
            3 => Some(Self::RepeatedSiblingId),
            4 => Some(Self::IneligibleControl),
            5 => Some(Self::Incomplete),
            _ => None,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AliasRouteRow {
    /// One-based array entry in the whole file, not a scoped-list index.
    pub number: u8,
    pub status: AliasRouteStatus,
}

#[derive(Debug, PartialEq, Eq)]
pub struct AliasPreviewReport {
    summary: AliasPreview,
    rows: Vec<AliasRouteRow>,
}

impl AliasPreviewReport {
    pub fn summary_only(summary: AliasPreview) -> Self {
        Self {
            summary,
            rows: Vec::new(),
        }
    }

    pub fn from_rows(rows: Vec<AliasRouteRow>) -> Option<Self> {
        if rows.is_empty()
            || rows.len() > MAX_RULES
            || rows
                .iter()
                .any(|row| !(1..=MAX_RULES as u8).contains(&row.number))
            || rows.windows(2).any(|pair| pair[0].number >= pair[1].number)
        {
            return None;
        }
        let eligible = rows
            .iter()
            .filter(|row| row.status == AliasRouteStatus::Ready)
            .count();
        Some(Self {
            summary: AliasPreview::Routes {
                configured: rows.len() as u8,
                eligible: eligible as u8,
            },
            rows,
        })
    }

    pub fn summary(&self) -> AliasPreview {
        self.summary
    }
    pub fn rows(&self) -> &[AliasRouteRow] {
        &self.rows
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut bytes = self.summary.encode().to_vec();
        for row in &self.rows {
            bytes.extend_from_slice(&[row.number, row.status as u8]);
        }
        bytes
    }

    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let (header, wire_rows) = bytes.split_at_checked(3)?;
        let summary = AliasPreview::decode(header)?;
        if wire_rows.is_empty() {
            return Some(Self::summary_only(summary));
        }
        let AliasPreview::Routes { configured, .. } = summary else {
            return None;
        };
        if wire_rows.len() != usize::from(configured) * 2 {
            return None;
        }
        let (pairs, []) = wire_rows.as_chunks::<2>() else {
            return None;
        };
        let rows: Vec<_> = pairs
            .iter()
            .map(|pair| {
                Some(AliasRouteRow {
                    number: pair[0],
                    status: AliasRouteStatus::decode(pair[1])?,
                })
            })
            .collect::<Option<_>>()?;
        let report = Self::from_rows(rows)?;
        (report.summary == summary).then_some(report)
    }
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppScope {
    app: String,
    profile: String,
    build: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Role {
    Button,
    Link,
    Toggle,
    MenuItem,
    Tab,
}

/// A rule preview for a provider that already independently attested the scope.
pub struct ScopedRule<'a> {
    pub route: &'a [String],
    pub label: &'a str,
    role: Role,
}

pub fn can_label(candidate: &super::snapshot::Candidate) -> bool {
    !candidate.prohibits_future_name_index()
        && candidate.point_origin == PointOrigin::ProviderPoint
        && matches!(
            candidate.role,
            SemanticRole::Button
                | SemanticRole::Link
                | SemanticRole::Toggle
                | SemanticRole::MenuItem
                | SemanticRole::Tab
        )
}

impl ScopedRule<'_> {
    pub fn matches_candidate(&self, candidate: &super::snapshot::Candidate) -> bool {
        matches!(
            (self.role, candidate.role),
            (Role::Button, SemanticRole::Button)
                | (Role::Link, SemanticRole::Link)
                | (Role::Toggle, SemanticRole::Toggle)
                | (Role::MenuItem, SemanticRole::MenuItem)
                | (Role::Tab, SemanticRole::Tab)
        ) && can_label(candidate)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rule {
    scope: AppScope,
    route: Vec<String>,
    role: Role,
    label: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AliasBook {
    version: u8,
    labels: Vec<Rule>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DraftError {
    TooLarge,
    BadFormat,
    UnsupportedVersion,
    TooManyRules,
    InvalidSelector,
    InvalidLabel,
    DuplicateSelector,
    LabelConflict,
}

/// Safe repair coordinates, never TOML excerpts, keys, labels, or any native IDs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DraftLocation {
    Line(usize),
    Rule(usize),
    RulePair { first: usize, second: usize },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DraftIssue {
    pub error: DraftError,
    pub location: Option<DraftLocation>,
}

impl From<DraftError> for DraftIssue {
    fn from(error: DraftError) -> Self {
        Self {
            error,
            location: None,
        }
    }
}

fn identifier(s: &str) -> bool {
    s.len() <= 96
        && s.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}

impl AppScope {
    /// Values for a provider to corroborate, not proof of native identity.
    pub fn new(app: &str, profile: &str, build: &str) -> Option<Self> {
        let app_valid = identifier(app)
            || (app.len() <= 128
                && app
                    .split_once('!')
                    .is_some_and(|(family, id)| identifier(family) && identifier(id)));
        (app_valid && identifier(profile) && identifier(build)).then(|| Self {
            app: app.to_owned(),
            profile: profile.to_owned(),
            build: build.to_owned(),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FreshGeneration {
    pub worker_epoch: u64,
    pub generation: u64,
    pub window: WindowIdentity,
}

/// Dynamic IDs cannot act as a durable selector, even if a product falsely
/// finds their string value in a later provider traversal.
pub enum ObservedSelector<'a> {
    AppOwnedRoute(&'a [&'a str]),
    SessionLocalOnly,
    Missing,
}

pub struct Observation<'a> {
    pub target_id: u64,
    pub selector: ObservedSelector<'a>,
    /// True only when fresh provider evidence explicitly says non-password.
    pub explicitly_unprotected: bool,
}

pub struct Survey<'a> {
    /// Must originate with the native observer, not the editable draft.
    pub scope: &'a AppScope,
    pub snapshot: &'a DiscoverySnapshot,
    pub observations: &'a [Observation<'a>],
    /// False if any part of the same-window selector survey was not read.
    pub complete: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceError {
    Stale,
    Incomplete,
    InvalidRows,
}

/// A suggestion carries only the current snapshot ID and display text.
/// It is intentionally not a SelectionToken or callable native action.
pub struct LabelSuggestions<'a> {
    pub labels: Vec<(u64, &'a str)>,
    pub ambiguous_rules: usize,
}

impl AliasBook {
    pub fn parse(text: &str) -> Result<Self, DraftError> {
        Self::parse_with_location(text).map_err(|issue| issue.error)
    }

    pub fn parse_with_location(text: &str) -> Result<Self, DraftIssue> {
        if text.len() > MAX_ALIAS_FILE_BYTES {
            return Err(DraftError::TooLarge.into());
        }
        // Parser excerpts can contain arbitrary data; keep only a line number.
        let book: Self = toml::from_str(text).map_err(|error: toml::de::Error| DraftIssue {
            error: DraftError::BadFormat,
            location: error.span().map(|span| {
                let line = text
                    .as_bytes()
                    .iter()
                    .take(span.start)
                    .filter(|&&b| b == b'\n')
                    .count()
                    + 1;
                DraftLocation::Line(line)
            }),
        })?;
        if book.version != 1 {
            return Err(DraftError::UnsupportedVersion.into());
        }
        if book.labels.len() > MAX_RULES {
            return Err(DraftError::TooManyRules.into());
        }
        for (i, rule) in book.labels.iter().enumerate() {
            let at = |error| DraftIssue {
                error,
                location: Some(DraftLocation::Rule(i + 1)),
            };
            if AppScope::new(&rule.scope.app, &rule.scope.profile, &rule.scope.build).is_none()
                || !(2..=MAX_SEGMENTS).contains(&rule.route.len())
                || !rule.route.iter().all(|segment| identifier(segment))
            {
                return Err(at(DraftError::InvalidSelector));
            }
            if !(1..=3).contains(&rule.label.len())
                || !rule.label.bytes().all(|key| ALPHABET.contains(&key))
            {
                return Err(at(DraftError::InvalidLabel));
            }
            for (j, previous) in book.labels[..i]
                .iter()
                .enumerate()
                .filter(|(_, p)| p.scope == rule.scope)
            {
                let pair = |error| DraftIssue {
                    error,
                    location: Some(DraftLocation::RulePair {
                        first: j + 1,
                        second: i + 1,
                    }),
                };
                if previous.route == rule.route {
                    return Err(pair(DraftError::DuplicateSelector));
                }
                if previous.label.starts_with(&rule.label)
                    || rule.label.starts_with(&previous.label)
                {
                    return Err(pair(DraftError::LabelConflict));
                }
            }
        }
        Ok(book)
    }

    pub fn rule_count(&self) -> usize {
        self.labels.len()
    }

    pub fn scoped_rules<'a>(&'a self, scope: &'a AppScope) -> impl Iterator<Item = ScopedRule<'a>> {
        self.scoped_numbered_rules(scope).map(|(_, rule)| rule)
    }

    pub fn scoped_numbered_rules<'a>(
        &'a self,
        scope: &'a AppScope,
    ) -> impl Iterator<Item = (u8, ScopedRule<'a>)> {
        self.labels
            .iter()
            .enumerate()
            .filter(move |(_, rule)| &rule.scope == scope)
            .map(|(i, rule)| {
                (
                    (i + 1) as u8,
                    ScopedRule {
                        route: &rule.route,
                        label: &rule.label,
                        role: rule.role,
                    },
                )
            })
    }

    pub fn suggest<'a>(
        &'a self,
        expected: FreshGeneration,
        survey: &Survey<'_>,
    ) -> Result<LabelSuggestions<'a>, EvidenceError> {
        let snap = survey.snapshot;
        if snap.generation() != expected.generation
            || snap.worker_epoch() != expected.worker_epoch
            || snap.window() != expected.window
        {
            return Err(EvidenceError::Stale);
        }
        if !survey.complete
            || snap.truncated()
            || survey.observations.len() != snap.candidates().len()
        {
            return Err(EvidenceError::Incomplete);
        }
        if survey.observations.len() > MAX_TARGETS {
            return Err(EvidenceError::InvalidRows);
        }
        let by_id: BTreeMap<_, _> = snap.candidates().iter().map(|c| (c.target.id, c)).collect();
        let mut ids = BTreeSet::new();
        for observed in survey.observations {
            if !by_id.contains_key(&observed.target_id) || !ids.insert(observed.target_id) {
                return Err(EvidenceError::InvalidRows);
            }
            if let ObservedSelector::AppOwnedRoute(route) = observed.selector
                && (!(2..=MAX_SEGMENTS).contains(&route.len())
                    || !route.iter().all(|id| identifier(id)))
            {
                return Err(EvidenceError::InvalidRows);
            }
        }
        let mut resolved = LabelSuggestions {
            labels: Vec::new(),
            ambiguous_rules: 0,
        };
        for rule in self.labels.iter().filter(|r| &r.scope == survey.scope) {
            // Check even candidates with the wrong role/protection. Reusing
            // the same route is ambiguous before applying eligibility.
            let mut matches = survey.observations.iter().filter(|row| {
                matches!(row.selector, ObservedSelector::AppOwnedRoute(route)
                    if rule.route.len() == route.len()
                        && rule.route.iter().zip(route).all(|(a, b)| a.as_str() == *b))
            });
            let Some(row) = matches.next() else { continue };
            if matches.next().is_some() {
                resolved.ambiguous_rules += 1;
                continue;
            }
            let candidate = by_id[&row.target_id];
            let scoped = ScopedRule {
                route: &rule.route,
                label: &rule.label,
                role: rule.role,
            };
            if row.explicitly_unprotected && scoped.matches_candidate(candidate) {
                resolved.labels.push((row.target_id, &rule.label));
            }
        }
        Ok(resolved)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        grid::Rect,
        hints::{
            Target,
            snapshot::{Candidate, CoordinateSpace, Monitor},
        },
    };

    const RULE: &str = r#"
version = 1
[[labels]]
scope = { app = "org.example.editor", profile = "lab", build = "v2.1" }
route = ["PreferencesWindow", "GeneralGroup", "SaveButton"]
role = "button"
label = "asd"
"#;

    #[test]
    fn preview_report_keeps_file_ordinals_and_rejects_noncanonical_wire_rows() {
        let row = |number, status| AliasRouteRow { number, status };
        use AliasRouteStatus::*;
        let expected = AliasPreviewReport::from_rows(vec![
            row(2, Ready),
            row(4, RepeatedSiblingId),
            row(64, Incomplete),
        ])
        .unwrap();
        let bytes = expected.encode();
        assert_eq!(bytes, [8, 3, 1, 2, 1, 4, 3, 64, 5]);
        assert_eq!(AliasPreviewReport::decode(&bytes), Some(expected));
        assert!(AliasPreview::decode(&bytes).is_none()); // Older reader fails closed.
        for mutated in [
            vec![8, 3, 2, 2, 1, 4, 3, 64, 5], // false eligible count
            vec![8, 3, 1, 2, 1, 2, 3, 64, 5], // repeated ordinal
            vec![8, 3, 1, 2, 1, 1, 3, 64, 5], // reversed ordinal
            vec![8, 3, 1, 0, 1, 4, 3, 64, 5], // zero ordinal
            vec![8, 3, 1, 2, 1, 4, 3, 65, 5], // out of file envelope
            vec![8, 3, 1, 2, 1, 4, 3, 64, 6], // invented code
            vec![8, 3, 1, 2, 1, 4, 3, 64],    // truncated
            vec![7, 0, 0, 2, 1],              // rejection cannot carry detail
            vec![8, 2, 1, 2, 1, 4, 3, 64, 5], // excess rows
        ] {
            assert!(
                AliasPreviewReport::decode(&mutated).is_none(),
                "{mutated:?}"
            );
        }
        let max = AliasPreviewReport::from_rows((1..=64).map(|n| row(n, Ready)).collect()).unwrap();
        assert_eq!(max.encode().len(), 131);
        let fixed = max.encode();
        assert_eq!(AliasPreviewReport::decode(&fixed), Some(max));
        let legacy = AliasPreviewReport::summary_only(AliasPreview::Routes {
            configured: 3,
            eligible: 1,
        });
        assert_eq!(AliasPreviewReport::decode(&[8, 3, 1]), Some(legacy));
    }

    #[test]
    fn scoped_rules_keep_original_interleaved_draft_ordinals() {
        let off_scope = r#"
[[labels]]
scope = { app = "org.example.other", profile = "lab", build = "v2.1" }
route = ["ExampleRoot", "Control"]
role = "button"
label = "a"
"#;
        let same_scope = r#"
[[labels]]
scope = { app = "org.example.editor", profile = "lab", build = "v2.1" }
route = ["ExampleRoot", "Different"]
role = "button"
label = "g"
"#;
        let book = AliasBook::parse(&format!("{RULE}{off_scope}{same_scope}")).unwrap();
        assert_eq!(
            book.scoped_numbered_rules(&scope("lab", "v2.1"))
                .map(|(number, _)| number)
                .collect::<Vec<_>>(),
            vec![1, 3],
        );
    }

    #[test]
    fn preview_wire_never_admits_extra_or_impossible_native_evidence() {
        for expected in [
            AliasPreview::FileUnavailable,
            AliasPreview::InvalidRules,
            AliasPreview::UnattestedApp,
            AliasPreview::NoRulesForAppBuild,
            AliasPreview::UnattestedRoot,
            AliasPreview::IncompleteDiscovery,
            AliasPreview::AmbiguousTarget,
            AliasPreview::RulesChanged,
            AliasPreview::Routes {
                configured: 1,
                eligible: 0,
            },
            AliasPreview::Routes {
                configured: 64,
                eligible: 64,
            },
        ] {
            assert_eq!(AliasPreview::decode(&expected.encode()), Some(expected));
        }
        for malformed in [
            [0, 0, 0],
            [1, 1, 0],
            [8, 0, 0],
            [8, 1, 2],
            [8, 65, 1],
            [9, 1, 0], // RulesChanged cannot carry counts.
            [10, 0, 0],
        ] {
            assert!(AliasPreview::decode(&malformed).is_none());
        }
        assert!(AliasPreview::decode(&[1, 0]).is_none());
        assert!(AliasPreview::decode(&[1, 0, 0, 1]).is_none());
    }

    #[test]
    fn packaged_rules_require_the_exact_os_scope_and_build() {
        let draft = RULE
            .replace("org.example.editor", "Example.Editor_publisher!App")
            .replace("\"lab\"", "\"windows-user\"")
            .replace("v2.1", "Example.Editor_2.1.0.0_x64__publisher");
        let book = AliasBook::parse(&draft).unwrap();
        let scope = |app, profile, build| AppScope::new(app, profile, build).unwrap();
        let app = "Example.Editor_publisher!App";
        let build = "Example.Editor_2.1.0.0_x64__publisher";
        assert_eq!(
            book.scoped_rules(&scope(app, "windows-user", build))
                .count(),
            1
        );
        for wrong in [
            scope("Example.Editor_publisher!Other", "windows-user", build),
            scope(app, "another-user", build),
            scope(app, "windows-user", "Example.Editor_2.2.0.0_x64__publisher"),
        ] {
            assert_eq!(book.scoped_rules(&wrong).count(), 0);
        }
        assert!(AppScope::new("Example.Editor!App!Other", "windows-user", build).is_none());
        assert!(AppScope::new("Example.Editor!App/Other", "windows-user", build).is_none());
    }

    fn scope(profile: &str, build: &str) -> AppScope {
        AppScope::new("org.example.editor", profile, build).unwrap()
    }

    fn snapshot(session: u64, ids: &[(u64, bool)]) -> DiscoverySnapshot {
        DiscoverySnapshot::new(
            session,
            session,
            WindowIdentity {
                token: session,
                process_id: session as u32,
                process_creation: session,
                revision: 1,
            },
            CoordinateSpace::WindowsPhysicalPixels,
            vec![Monitor {
                bounds: Rect::new(0, 0, 200, 200),
                scale_percent: 100,
            }],
            ids.iter()
                .map(|&(id, is_password)| Candidate {
                    target: Target {
                        id,
                        bounds: Rect::new(10, 10, 20, 20),
                    },
                    point: (15, 15),
                    point_origin: PointOrigin::ProviderPoint,
                    role: SemanticRole::Button,
                    is_password,
                })
                .collect(),
        )
        .unwrap()
    }

    fn stamp(snap: &DiscoverySnapshot) -> FreshGeneration {
        FreshGeneration {
            worker_epoch: snap.worker_epoch(),
            generation: snap.generation(),
            window: snap.window(),
        }
    }

    const SAVE: &[&str] = &["PreferencesWindow", "GeneralGroup", "SaveButton"];

    #[test]
    fn edited_label_persists_in_toml_and_resolves_only_against_fresh_exact_scope() {
        let book = AliasBook::parse(&RULE.replace("asd", "fgh")).unwrap();
        for (session, id) in [(4, 47), (5, 21)] {
            let snap = snapshot(session, &[(id, false)]);
            let observations = [Observation {
                target_id: id,
                selector: ObservedSelector::AppOwnedRoute(SAVE),
                explicitly_unprotected: true,
            }];
            let allow = scope("lab", "v2.1");
            let survey = Survey {
                scope: &allow,
                snapshot: &snap,
                observations: &observations,
                complete: true,
            };
            assert_eq!(
                book.suggest(stamp(&snap), &survey).unwrap().labels,
                [(id, "fgh")]
            );
            for denied in [
                scope("other", "v2.1"),
                scope("lab", "v2.2"),
                AppScope::new("org.example.other", "lab", "v2.1").unwrap(),
            ] {
                let survey = Survey {
                    scope: &denied,
                    snapshot: &snap,
                    observations: &observations,
                    complete: true,
                };
                assert!(
                    book.suggest(stamp(&snap), &survey)
                        .unwrap()
                        .labels
                        .is_empty()
                );
            }
        }
    }

    #[test]
    fn refuses_stale_truncated_duplicate_and_dynamic_only_inputs() {
        let book = AliasBook::parse(RULE).unwrap();
        let allow = scope("lab", "v2.1");
        let snap = snapshot(4, &[(47, false), (48, true)]);
        let routes = [
            Observation {
                target_id: 47,
                selector: ObservedSelector::AppOwnedRoute(SAVE),
                explicitly_unprotected: true,
            },
            Observation {
                target_id: 48,
                selector: ObservedSelector::AppOwnedRoute(SAVE),
                explicitly_unprotected: true,
            },
        ];
        let mut survey = Survey {
            scope: &allow,
            snapshot: &snap,
            observations: &routes,
            complete: true,
        };
        let result = book.suggest(stamp(&snap), &survey).unwrap();
        assert!(result.labels.is_empty());
        assert_eq!(
            result.ambiguous_rules, 1,
            "a protected duplicate does not make a route unique"
        );
        assert_eq!(
            book.suggest(
                FreshGeneration {
                    generation: 3,
                    ..stamp(&snap)
                },
                &survey
            )
            .err(),
            Some(EvidenceError::Stale)
        );
        survey.complete = false;
        assert_eq!(
            book.suggest(stamp(&snap), &survey).err(),
            Some(EvidenceError::Incomplete)
        );
        survey.complete = true;
        let dynamic = [
            Observation {
                target_id: 47,
                selector: ObservedSelector::SessionLocalOnly,
                explicitly_unprotected: true,
            },
            Observation {
                target_id: 48,
                selector: ObservedSelector::Missing,
                explicitly_unprotected: true,
            },
        ];
        survey.observations = &dynamic;
        assert!(
            book.suggest(stamp(&snap), &survey)
                .unwrap()
                .labels
                .is_empty()
        );
        let malformed = [
            Observation {
                target_id: 47,
                selector: ObservedSelector::AppOwnedRoute(SAVE),
                explicitly_unprotected: true,
            },
            Observation {
                target_id: 47,
                selector: ObservedSelector::Missing,
                explicitly_unprotected: true,
            },
        ];
        survey.observations = &malformed;
        assert_eq!(
            book.suggest(stamp(&snap), &survey).err(),
            Some(EvidenceError::InvalidRows)
        );
    }

    #[test]
    fn unique_protected_target_or_truncated_snapshot_never_suggests_alias() {
        let book = AliasBook::parse(RULE).unwrap();
        let scope = scope("lab", "v2.1");
        let observations = [Observation {
            target_id: 47,
            selector: ObservedSelector::AppOwnedRoute(SAVE),
            explicitly_unprotected: true,
        }];
        let protected = snapshot(4, &[(47, true)]);
        let exposed = Survey {
            scope: &scope,
            snapshot: &protected,
            observations: &observations,
            complete: true,
        };
        assert!(
            book.suggest(stamp(&protected), &exposed)
                .unwrap()
                .labels
                .is_empty()
        );
        let unknown_status = snapshot(5, &[(47, false)]);
        let unconfirmed = [Observation {
            target_id: 47,
            selector: ObservedSelector::AppOwnedRoute(SAVE),
            explicitly_unprotected: false,
        }];
        let insufficient = Survey {
            scope: &scope,
            snapshot: &unknown_status,
            observations: &unconfirmed,
            complete: true,
        };
        assert!(
            book.suggest(stamp(&unknown_status), &insufficient)
                .unwrap()
                .labels
                .is_empty()
        );
        let truncated = snapshot(5, &[(47, false)]).with_truncated(true);
        let claimed_complete = Survey {
            scope: &scope,
            snapshot: &truncated,
            observations: &observations,
            complete: true,
        };
        assert_eq!(
            book.suggest(stamp(&truncated), &claimed_complete).err(),
            Some(EvidenceError::Incomplete)
        );
    }

    #[test]
    fn parser_refuses_persisted_dynamic_fields_and_same_scope_prefix_conflicts() {
        assert_eq!(
            AliasBook::parse(&(RULE.to_owned() + "runtime_id = 17\n")).err(),
            Some(DraftError::BadFormat)
        );
        assert_eq!(
            AliasBook::parse(&RULE.replace("PreferencesWindow", "9421335")).err(),
            Some(DraftError::InvalidSelector)
        );
        let tail = RULE.split_once("[[labels]]").unwrap().1;
        let collision = format!(
            "{RULE}[[labels]]{}",
            tail.replace("SaveButton", "OpenButton")
                .replace("asd", "as")
        );
        assert_eq!(
            AliasBook::parse(&collision).err(),
            Some(DraftError::LabelConflict)
        );
        let independent = collision.replacen("profile = \"lab\"", "profile = \"other\"", 1);
        assert_eq!(AliasBook::parse(&independent).unwrap().rule_count(), 2);
    }
}
