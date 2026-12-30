//! Platform-neutral Settings presentation metadata.
//! Native hosts render this model; parsing, validation, and persistence remain
//! in `Config` and `SettingsEditor`.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsPage {
    General,
    Movement,
    Grid,
    Shortcuts,
    Appearance,
    About,
}

impl SettingsPage {
    /// Every page, in sidebar order. About carries no settings and stays last.
    pub const ALL: [SettingsPage; 6] = [
        SettingsPage::General,
        SettingsPage::Movement,
        SettingsPage::Grid,
        SettingsPage::Shortcuts,
        SettingsPage::Appearance,
        SettingsPage::About,
    ];

    /// Sidebar label shown by native hosts.
    pub fn title(self) -> &'static str {
        match self {
            SettingsPage::General => "General",
            SettingsPage::Movement => "Movement",
            SettingsPage::Grid => "Grid",
            SettingsPage::Shortcuts => "Shortcuts",
            SettingsPage::Appearance => "Appearance",
            SettingsPage::About => "About",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingKind {
    Toggle,
    Text,
    Number,
    Choice,
    Shortcut,
    Color,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettingDescriptor {
    pub key: &'static str,
    pub page: SettingsPage,
    pub title: &'static str,
    pub description: &'static str,
    pub example: &'static str,
    pub kind: SettingKind,
}

/// Capability is supplied by the host, not inferred from saved TOML.
pub fn semantic_activation_access(
    windows: bool,
    feature: bool,
    attached: bool,
    overridden: bool,
) -> (bool, &'static str) {
    if !windows {
        (
            false,
            "Semantic navigation is unsupported on this platform.",
        )
    } else if !feature {
        (false, "This build does not include semantic navigation.")
    } else if overridden {
        (
            false,
            "A developer environment override controls activation.",
        )
    } else if attached {
        (
            false,
            "Quit Clickless, open standalone Settings, save and restart to change activation.",
        )
    } else {
        (
            true,
            "Starts in Move. Quit Clickless before saving; restart to activate.",
        )
    }
}

pub fn semantic_mode_guide(windows: bool, feature: bool) -> Option<&'static str> {
    (windows && feature).then_some(
        "Hints: Enter left, F4 right, F5 middle, F10 Focus. F6 scrolls; F7 searches; Esc closes.",
    )
}

/// Read-only first-run instructions: no training control can move or click
/// anything. The host omits the walkthrough when semantics are unavailable.
pub fn semantic_quick_start(
    windows: bool,
    feature: bool,
) -> Option<&'static [(&'static str, &'static str)]> {
    (windows && feature).then_some(&[
        ("1. Turn on hints", "Quit Clickless. In standalone Settings, choose an activation option, save, then restart. Off stays off."),
        ("2. Find a control", "In the combined option F8 opens hints and F9 opens search directly. Otherwise press your chosen key; type a visible label to move only, or press F7, type a name, then Enter. Try “wor set” or “ws” for Workspace Settings. After searching, Tab or Up/Down highlights a visible match; Enter acts only on that highlight."),
        ("3. Correct or stop", "Left/Right and Home/End move the caret. Backspace/Delete edit a character, F2 erases a word, and F7 clears. Enter on an empty search shows all labels. Esc closes without acting."),
        ("4. Act on a label", "Before highlighting, Enter arms left click. With a result highlighted, F1 arms left click without acting; then Enter confirms. F4 right click, F5 middle click. F10 arms Focus: select a label, then type normally. For scroll, press F6, choose a direction, then type a region label. Wait for fresh labels before another step. F4/F5 choose half-pages."),
    ])
}

pub const SETTINGS: &[SettingDescriptor] = &[
    SettingDescriptor {
        key: "enabled",
        page: SettingsPage::General,
        title: "Enabled",
        description: "Turn keyboard pointer control on or off.",
        example: "On",
        kind: SettingKind::Toggle,
    },
    SettingDescriptor {
        key: "leader",
        page: SettingsPage::General,
        title: "Activation key",
        description: "Hold this key to open the grid; release the leader to close it.",
        example: "CapsLock",
        kind: SettingKind::Shortcut,
    },
    SettingDescriptor {
        key: "hold_ms",
        page: SettingsPage::General,
        title: "Hold delay",
        description: "Wait before pointer mode starts.",
        example: "200 ms",
        kind: SettingKind::Number,
    },
    SettingDescriptor {
        key: "semantic_hotkey",
        page: SettingsPage::General,
        title: "Semantic navigation",
        description: "Choose a shortcut that opens hints or search first. Selecting or clicking a control always requires a separate action. Off by default.",
        example: "Off",
        kind: SettingKind::Choice,
    },
    SettingDescriptor {
        key: "start_speed",
        page: SettingsPage::Movement,
        title: "Start speed",
        description: "Pointer speed when movement begins.",
        example: "300 px/s",
        kind: SettingKind::Number,
    },
    SettingDescriptor {
        key: "max_speed",
        page: SettingsPage::Movement,
        title: "Maximum speed",
        description: "Fastest pointer speed after ramp-up.",
        example: "3000 px/s",
        kind: SettingKind::Number,
    },
    SettingDescriptor {
        key: "ramp_ms",
        page: SettingsPage::Movement,
        title: "Ramp duration",
        description: "Time to accelerate from start to maximum speed.",
        example: "500 ms",
        kind: SettingKind::Number,
    },
    SettingDescriptor {
        key: "layout",
        page: SettingsPage::Grid,
        title: "Grid style",
        description: "Choose the grid workflow used for target selection.",
        example: "Simple",
        kind: SettingKind::Choice,
    },
    SettingDescriptor {
        key: "nested_size",
        page: SettingsPage::Grid,
        title: "Subgrid size",
        description: "Rows and columns in the fine-selection grid.",
        example: "3 × 3",
        kind: SettingKind::Number,
    },
    SettingDescriptor {
        key: "nudge_enabled",
        page: SettingsPage::Grid,
        title: "Nudge after selection",
        description: "Make small pointer adjustments before clicking.",
        example: "On",
        kind: SettingKind::Toggle,
    },
    SettingDescriptor {
        key: "mouse_bindings",
        page: SettingsPage::Shortcuts,
        title: "Pointer shortcuts",
        description: "One key = action per line. Actions include move_left, move_down, move_up, move_right, click_left, click_right, scroll_up, scroll_down, speed_up, speed_down and enter_grid.",
        example: "J → move right",
        kind: SettingKind::Shortcut,
    },
    SettingDescriptor {
        key: "color_panel",
        page: SettingsPage::Appearance,
        title: "Panel color",
        description: "Background behind grid labels.",
        example: "181C26",
        kind: SettingKind::Color,
    },
    SettingDescriptor {
        key: "color_label",
        page: SettingsPage::Appearance,
        title: "Label color",
        description: "Color used for grid letters.",
        example: "F0F6FF",
        kind: SettingKind::Color,
    },
    SettingDescriptor {
        key: "about",
        page: SettingsPage::About,
        title: "About Clickless",
        description: "Keyboard-driven pointer control. Built with Rust and GPUI.",
        example: "Clickless v0.1.3 – a lightweight pointer control application.",
        kind: SettingKind::Text,
    },
    SettingDescriptor {
        key: "scroll_step",
        page: SettingsPage::Movement,
        title: "Scroll step",
        description: "Wheel steps for each scroll action.",
        example: "1",
        kind: SettingKind::Number,
    },
    SettingDescriptor {
        key: "nested_keys",
        page: SettingsPage::Grid,
        title: "Target keys",
        description: "Space-separated keys, in reading order. Count must match subgrid size.",
        example: "u i o j k l m comma dot",
        kind: SettingKind::Text,
    },
    SettingDescriptor {
        key: "column_keys",
        page: SettingsPage::Grid,
        title: "Column keys",
        description: "Dense grid column labels, in left-to-right order.",
        example: "a s d f g h j k l semicolon",
        kind: SettingKind::Text,
    },
    SettingDescriptor {
        key: "row_keys",
        page: SettingsPage::Grid,
        title: "Row keys",
        description: "Dense grid row labels, in top-to-bottom order.",
        example: "q w e r t y u i o p",
        kind: SettingKind::Text,
    },
    SettingDescriptor {
        key: "nudge_step",
        page: SettingsPage::Grid,
        title: "Nudge distance",
        description: "Pixels moved by each fine-adjustment key.",
        example: "1",
        kind: SettingKind::Number,
    },
    SettingDescriptor {
        key: "drag_after_select",
        page: SettingsPage::Grid,
        title: "Drag after selection",
        description: "Keep the left button held after selecting a target. Esc releases it.",
        example: "Off",
        kind: SettingKind::Toggle,
    },
    SettingDescriptor {
        key: "auto_free_mode",
        page: SettingsPage::Grid,
        title: "Continue in free mode",
        description: "Switch to continuous movement after a grid target.",
        example: "Off",
        kind: SettingKind::Toggle,
    },
    SettingDescriptor {
        key: "shift_tap_grid",
        page: SettingsPage::Grid,
        title: "Shift tap opens grid",
        description: "Open the grid on a quick Left Shift tap when Shift is not the activation key.",
        example: "Off",
        kind: SettingKind::Toggle,
    },
    SettingDescriptor {
        key: "panel_opacity",
        page: SettingsPage::Appearance,
        title: "Panel opacity",
        description: "Background opacity from 0 to 255.",
        example: "150",
        kind: SettingKind::Number,
    },
    SettingDescriptor {
        key: "color_border",
        page: SettingsPage::Appearance,
        title: "Grid line color",
        description: "Six-digit RGB hexadecimal color.",
        example: "526582",
        kind: SettingKind::Color,
    },
    SettingDescriptor {
        key: "border_px",
        page: SettingsPage::Appearance,
        title: "Grid line width",
        description: "Width of cell borders in pixels.",
        example: "1",
        kind: SettingKind::Number,
    },
    SettingDescriptor {
        key: "color_highlight",
        page: SettingsPage::Appearance,
        title: "Selection color",
        description: "Color of the selected target.",
        example: "74B9FF",
        kind: SettingKind::Color,
    },
    SettingDescriptor {
        key: "highlight_opacity",
        page: SettingsPage::Appearance,
        title: "Selection opacity",
        description: "Selected target opacity from 0 to 255.",
        example: "180",
        kind: SettingKind::Number,
    },
    SettingDescriptor {
        key: "color_pointer",
        page: SettingsPage::Appearance,
        title: "Pointer marker color",
        description: "Color of the fine-adjustment marker.",
        example: "FFCE54",
        kind: SettingKind::Color,
    },
    SettingDescriptor {
        key: "label_size",
        page: SettingsPage::Appearance,
        title: "Label scale",
        description: "Pixel glyph scale, from 1 to 8.",
        example: "2",
        kind: SettingKind::Number,
    },
];

pub fn settings_for(page: SettingsPage) -> impl Iterator<Item = &'static SettingDescriptor> {
    SETTINGS.iter().filter(move |setting| setting.page == page)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walkthrough_is_capability_gated_and_explains_reversible_recovery() {
        assert!(semantic_quick_start(false, true).is_none());
        assert!(semantic_quick_start(true, false).is_none());
        let steps = semantic_quick_start(true, true).unwrap();
        assert_eq!(steps.len(), 4);
        assert!(steps[0].1.contains("restart"));
        assert!(steps[1].1.contains("move only") && steps[1].1.contains("F7"));
        assert!(steps[2].1.contains("empty search") && steps[2].1.contains("Esc"));
        for detail in [
            "Enter arms left click",
            "F1 arms left click without acting",
            "F4 right click",
            "F5 middle click",
            "F10 arms Focus",
            "region label",
            "fresh labels",
        ] {
            assert!(steps[3].1.contains(detail), "{detail}");
        }
    }

    #[test]
    fn guide_does_not_advertise_unsupported_modes() {
        assert_eq!(semantic_mode_guide(false, true), None);
        assert_eq!(semantic_mode_guide(true, false), None);
        let guide = semantic_mode_guide(true, true).unwrap();
        for key in ["Enter", "F6", "F7", "F10", "Esc"] {
            assert!(guide.contains(key));
        }
        assert!(
            semantic_activation_access(true, true, false, false)
                .1
                .contains("Starts in Move")
        );
    }

    #[test]
    fn semantic_access_requires_standalone_feature_enabled_windows() {
        assert!(!semantic_activation_access(false, true, false, false).0);
        assert!(!semantic_activation_access(true, false, false, false).0);
        assert!(!semantic_activation_access(true, true, true, false).0);
        assert!(!semantic_activation_access(true, true, false, true).0);
        assert!(semantic_activation_access(true, true, false, false).0);
    }

    #[test]
    fn every_descriptor_has_user_help_and_example() {
        assert!(!SETTINGS.is_empty());
        assert!(
            SETTINGS
                .iter()
                .all(|setting| !setting.description.is_empty() && !setting.example.is_empty())
        );
    }

    #[test]
    fn every_page_has_a_descriptor() {
        for page in [
            SettingsPage::General,
            SettingsPage::Movement,
            SettingsPage::Grid,
            SettingsPage::Shortcuts,
            SettingsPage::Appearance,
        ] {
            assert!(settings_for(page).next().is_some(), "page has no settings");
        }
    }
}
