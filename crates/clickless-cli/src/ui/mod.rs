//! Settings presentation only. Backends own runtime Apply and input capture.
mod dashboard;
mod theme;

use clickless_core::config::editor::{SettingsEditor, fields_from_config};
use clickless_core::config::editor_controls::{
    DraftValue, apply_preset, choice_options, draft_value, fields_with_draft,
};
use clickless_core::config::settings_model::SETTINGS;
use clickless_core::config::{Config, SettingDescriptor, SettingKind, SettingsPage, parse_hex_rgb};
use gpui_kit::component::{
    ActiveTheme, Disableable, Root, Selectable,
    button::{Button, ButtonVariants},
    input::{Input, InputEvent, InputState, Textarea, TextareaState},
    scroll::ScrollableElement,
    switch::Switch,
};
use gpui_kit::*;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const SHORTCUT_ACTIONS: [(&str, &str); 11] = [
    ("Left click", "click_left"),
    ("Right click", "click_right"),
    ("Move left", "move_left"),
    ("Move down", "move_down"),
    ("Move up", "move_up"),
    ("Move right", "move_right"),
    ("Scroll up", "scroll_up"),
    ("Scroll down", "scroll_down"),
    ("Speed up", "speed_up"),
    ("Speed down", "speed_down"),
    ("Enter grid", "enter_grid"),
];

const SETTINGS_ASSETS: gpui_kit::assets::AllAssets = gpui_kit::assets::AllAssets;

pub type ApplyCallback = Box<dyn FnMut(&Config) -> Result<(), String> + Send>;

pub struct RuntimeConnection {
    pub updates: Arc<Mutex<Option<Config>>>,
    pub alive: Arc<std::sync::atomic::AtomicBool>,
    pub show: Arc<std::sync::atomic::AtomicU8>,
}

pub struct Defaults {
    pub config: Config,
    pub activation_keys: Vec<clickless_core::LogicalKey>,
    pub capslock_pressed: Option<fn() -> bool>,
}
impl Default for Defaults {
    fn default() -> Self {
        Self {
            config: Config::default(),
            activation_keys: clickless_core::practice::ACTIVATION_KEYS.to_vec(),
            capslock_pressed: None,
        }
    }
}

/// Runs a single Settings window. None means standalone editing and atomic Save.
pub fn run(seed: Config, path: PathBuf, apply: Option<ApplyCallback>) -> Result<(), String> {
    run_connected(seed, path, apply, None, Defaults::default())
}

pub fn run_connected(
    seed: Config,
    path: PathBuf,
    apply: Option<ApplyCallback>,
    connection: Option<RuntimeConnection>,
    defaults: Defaults,
) -> Result<(), String> {
    let failure = Arc::new(Mutex::new(None));
    let startup_failure = failure.clone();
    gpui_kit::application()
        .with_assets(SETTINGS_ASSETS)
        .run(move |cx| {
            gpui_kit::init(cx);
            theme::apply(false, None, cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(960.), px(760.)),
                    cx,
                ))),
                window_min_size: Some(size(px(640.), px(480.))),
                ..Default::default()
            };
            if let Err(error) = cx.open_window(options, move |window, cx| {
                window.set_window_title("Clickless");
                let view = cx.new(|cx| Settings::new(seed, defaults, path, apply, window, cx));
                view.update(cx, |_, cx| {
                    cx.spawn_in(window, async move |this, cx| {
                        loop {
                            cx.background_executor().timer(std::time::Duration::from_millis(16)).await;
                            if this.update_in(cx, |this, window, cx| {
                                if this.screen == dashboard::Screen::Practice && this.capture_focus.is_focused(window) {
                                    let elapsed = this.practice_started.elapsed().as_millis() as u64;
                                    let previous = this.practice.step();
                                    if let Some(pressed) = this.defaults.capslock_pressed {
                                        this.practice.sample_activation_key(
                                            clickless_core::LogicalKey::CapsLock,
                                            window.is_window_active() && pressed(),
                                            elapsed,
                                        );
                                    }
                                    if this.practice.step() != previous
                                        || this.practice.hold_progress_pct(elapsed).is_some()
                                    {
                                        cx.notify();
                                    }
                                }
                            }).is_err() { break; }
                        }
                    }).detach();
                });
                let close_view = view.downgrade();
                window.on_window_should_close(cx, move |_, cx| {
                    close_view.update(cx, |this, cx| this.allow_close(cx)).unwrap_or(true)
                });
                if let Some(connection) = connection {
                    view.update(cx, |_, cx| {
                        cx.spawn_in(window, async move |this, cx| {
                            loop {
                                cx.background_executor().timer(std::time::Duration::from_millis(100)).await;
                                if !connection.alive.load(std::sync::atomic::Ordering::SeqCst) {
                                    let _ = cx.update(|_, cx| cx.quit());
                                    break;
                                }
                                let destination = connection.show.swap(0, std::sync::atomic::Ordering::SeqCst);
                                if destination != 0 {
                                    let _ = this.update_in(cx, |this, window, cx| {
                                        this.screen = if destination == 2 { dashboard::Screen::Home } else { dashboard::Screen::Settings };
                                        this.scroll.set_offset(point(px(0.), px(0.)));
                                        window.activate_window();
                                        cx.notify();
                                    });
                                }
                                if this.update(cx, |this, _| this.pending).unwrap_or(true) { continue; }
                                if let Some(config) = connection.updates.lock().ok().and_then(|mut state| state.take())
                                    && this.update_in(cx, |this, window, cx| {
                                        let dirty = this.dirty();
                                        this.baseline = values(&config);
                                        this.editor = SettingsEditor::new(config);
                                        if dirty {
                                            this.validate();
                                            this.message = "Runtime changed. Draft retained; review before Apply.".into();
                                            cx.notify();
                                        } else { this.restore(false, window, cx); }
                                    }).is_err() { break; }
                            }
                        }).detach();
                    });
                }
                cx.new(|cx| Root::new(view, window, cx))
            }) {
                *startup_failure.lock().expect("startup state poisoned") = Some(error.to_string());
                cx.quit();
            }
            cx.activate(true);
        });
    failure
        .lock()
        .map_err(|e| e.to_string())?
        .take()
        .map_or(Ok(()), Err)
}

struct Settings {
    defaults: Defaults,
    scroll: ScrollHandle,
    screen: dashboard::Screen,
    practice_tab: dashboard::PracticeTab,
    shortcut_action: usize,
    practice: clickless_core::practice::Practice,
    practice_started: std::time::Instant,
    practice_modifier_held: bool,
    editor: SettingsEditor,
    values: BTreeMap<&'static str, DraftValue>,
    baseline: BTreeMap<&'static str, DraftValue>,
    inputs: BTreeMap<&'static str, Entity<InputState>>,
    bindings: Entity<TextareaState>,
    search: Entity<InputState>,
    page: SettingsPage,
    path: PathBuf,
    apply: Option<Arc<Mutex<ApplyCallback>>>,
    pending: bool,
    unsaved: bool,
    error: Option<String>,
    invalid: bool,
    message: String,
    theme_override: Option<bool>,
    capture: Option<&'static str>,
    capture_focus: FocusHandle,
    subscriptions: Vec<Subscription>,
}

fn values(config: &Config) -> BTreeMap<&'static str, DraftValue> {
    let fields = fields_from_config(config);
    SETTINGS
        .iter()
        .filter(|d| d.page != SettingsPage::About)
        .map(|d| {
            let raw = draft_value(&fields, d.key);
            let value = match d.kind {
                SettingKind::Toggle => DraftValue::Flag(raw == "On"),
                SettingKind::Choice => DraftValue::Choice(
                    choice_options(d.key)
                        .iter()
                        .position(|(_, token)| *token == raw)
                        .unwrap_or(0),
                ),
                _ => DraftValue::Text(raw),
            };
            (d.key, value)
        })
        .collect()
}

impl Settings {
    fn new(
        seed: Config,
        defaults: Defaults,
        path: PathBuf,
        apply: Option<ApplyCallback>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let values = values(&seed);
        let mut inputs = BTreeMap::new();
        let mut subscriptions = Vec::new();
        for (&key, value) in &values {
            if key == "mouse_bindings" {
                continue;
            }
            if let DraftValue::Text(text) = value {
                let input = cx.new(|cx| InputState::new(window, cx).default_value(text.clone()));
                subscriptions.push(cx.subscribe_in(
                    &input,
                    window,
                    move |this, input, event, _, cx| {
                        if matches!(event, InputEvent::Change) {
                            this.change(
                                key,
                                DraftValue::Text(input.read(cx).value().to_string()),
                                cx,
                            );
                        }
                    },
                ));
                inputs.insert(key, input);
            }
        }
        let raw = draft_value(&fields_from_config(&seed), "mouse_bindings");
        let bindings = cx.new(|cx| TextareaState::new(window, cx).default_value(raw));
        subscriptions.push(
            cx.subscribe_in(&bindings, window, |this, input, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.change(
                        "mouse_bindings",
                        DraftValue::Text(input.read(cx).value().to_string()),
                        cx,
                    );
                }
            }),
        );
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search settings"));
        subscriptions.push(cx.subscribe_in(
            &search,
            window,
            |this, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.screen = dashboard::Screen::Settings;
                }
                cx.notify();
            },
        ));
        subscriptions.push(cx.observe_window_appearance(window, |this, window, cx| {
            if this.theme_override.is_none() {
                theme::apply(
                    gpui_kit::component::ThemeMode::from(window.appearance()).is_dark(),
                    Some(window),
                    cx,
                );
                cx.notify();
            }
        }));
        subscriptions.push(cx.observe_window_activation(window, |this, window, cx| {
            if !window.is_window_active() {
                this.capture = None;
                if this.screen == dashboard::Screen::Practice {
                    this.practice.cancel();
                }
                cx.notify();
            }
            if std::env::args().any(|arg| arg == "--runtime-unix") {
                use std::io::Write;
                let mut output = std::io::stdout().lock();
                let _ = writeln!(output, "focus {}", u8::from(window.is_window_active()));
                let _ = output.flush();
            }
        }));
        window.defer(cx, |_, _| {
            #[cfg(windows)]
            clickless_platform::windows::window_style::set_current_process_dark_mode(false);
        });
        Self {
            defaults,
            scroll: ScrollHandle::new(),
            screen: if std::env::args().any(|arg| arg == "--home") {
                dashboard::Screen::Home
            } else {
                dashboard::Screen::Settings
            },
            practice_tab: dashboard::PracticeTab::Grid,
            shortcut_action: 0,
            practice: clickless_core::practice::Practice::with_setup(
                seed.settings.leader,
                seed.grid.dense,
            ),
            practice_started: std::time::Instant::now(),
            practice_modifier_held: false,
            editor: SettingsEditor::new(seed),
            baseline: values.clone(),
            values,
            inputs,
            bindings,
            search,
            page: SettingsPage::General,
            path,
            apply: apply.map(|a| Arc::new(Mutex::new(a))),
            pending: false,
            unsaved: false,
            error: None,
            invalid: false,
            message: "No changes".into(),
            theme_override: Some(false),
            capture: None,
            capture_focus: cx.focus_handle(),
            subscriptions,
        }
    }

    fn change(&mut self, key: &'static str, value: DraftValue, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        self.values.insert(key, value);
        self.validate();
        self.message = if self.dirty() {
            "Unsaved changes"
        } else if self.unsaved {
            "Applied. Not saved."
        } else {
            "No changes"
        }
        .into();
        cx.notify();
    }

    fn dirty(&self) -> bool {
        self.values != self.baseline
    }

    fn record_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending || !self.capture_focus.is_focused(window) {
            return;
        }
        let Some(target) = self.capture else {
            return;
        };
        cx.stop_propagation();
        let key = event.keystroke.key.as_str();
        if key == "escape" || key == "esc" {
            self.capture = None;
            if target == "leader" {
                window.focus(&self.inputs["leader"].read(cx).focus_handle(cx), cx);
            } else {
                window.focus(&self.bindings.read(cx).focus_handle(cx), cx);
            }
            self.message = "Key recording cancelled".into();
            cx.notify();
            return;
        }
        if event.keystroke.modifiers.control
            || event.keystroke.modifiers.alt
            || event.keystroke.modifiers.shift
            || event.keystroke.modifiers.platform
        {
            self.message =
                "Record one key. Type modifier names such as controlleft directly.".into();
            cx.notify();
            return;
        }
        match clickless_core::config::parse_logical_key(key) {
            Ok(logical) => {
                let name = clickless_core::config::logical_key_name(logical);
                let raw = if target == "leader" {
                    name.to_string()
                } else {
                    let action_verb = SHORTCUT_ACTIONS
                        .get(self.shortcut_action)
                        .map(|&(_, verb)| verb)
                        .unwrap_or("click_left");
                    let current = self.bindings.read(cx).value();
                    let mut lines: Vec<String> = current
                        .lines()
                        .map(str::trim)
                        .filter(|line| {
                            !line.is_empty()
                                && line
                                    .split_once('=')
                                    .is_none_or(|(k, _)| !k.trim().eq_ignore_ascii_case(name))
                        })
                        .map(str::to_string)
                        .collect();
                    lines.push(format!("{name} = {action_verb}"));
                    lines.join("\n")
                };
                self.capture = None;
                if target == "leader" {
                    let input = &self.inputs["leader"];
                    input.update(cx, |input, cx| input.set_value(raw.clone(), window, cx));
                    window.focus(&input.read(cx).focus_handle(cx), cx);
                } else {
                    self.bindings
                        .update(cx, |input, cx| input.set_value(raw.clone(), window, cx));
                    window.focus(&self.bindings.read(cx).focus_handle(cx), cx);
                }
                self.change(target, DraftValue::Text(raw), cx);
            }
            Err(_) => {
                self.message = "Key unsupported. Try another key, or press Esc to cancel.".into();
                cx.notify();
            }
        }
    }

    fn allow_close(&mut self, cx: &mut Context<Self>) -> bool {
        if self.pending || self.dirty() || self.unsaved {
            self.screen = dashboard::Screen::Settings;
            self.message = "Save or Discard changes before closing. Discard leaves applied changes active for this session.".into();
            cx.notify();
            false
        } else {
            true
        }
    }

    fn validate(&mut self) {
        self.error = fields_with_draft(&fields_from_config(self.editor.applied()), &self.values)
            .and_then(|fields| self.editor.edit(&fields))
            .err();
        self.invalid = self.error.is_some();
    }

    fn restore(&mut self, reset: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        self.capture = None;
        let config = if reset {
            let mut config = self.defaults.config.clone();
            config.semantic_hotkey = self.editor.applied().semantic_hotkey;
            config
        } else {
            self.editor.applied().clone()
        };
        self.values = if reset {
            values(&config)
        } else {
            self.baseline.clone()
        };
        for (&key, input) in &self.inputs {
            if let Some(DraftValue::Text(raw)) = self.values.get(key) {
                input.update(cx, |input, cx| input.set_value(raw.clone(), window, cx));
            }
        }
        if let Some(DraftValue::Text(raw)) = self.values.get("mouse_bindings") {
            self.bindings
                .update(cx, |input, cx| input.set_value(raw.clone(), window, cx));
        }
        self.validate();
        self.message = if reset {
            "Defaults restored to draft. Apply or Save to keep them."
        } else {
            "Changes discarded"
        }
        .into();
        cx.notify();
    }

    fn submit(&mut self, save: bool, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        self.capture = None;
        self.validate();
        if self.error.is_some() {
            cx.notify();
            return;
        }
        if !save && self.apply.is_none() {
            return;
        }
        let config = self.editor.draft().clone();
        #[cfg(windows)]
        let expected = self.editor.applied().clone();
        let path = self.path.clone();
        let callback = self.apply.clone();
        let standalone = callback.is_none();
        let restart = config.semantic_hotkey != self.editor.applied().semantic_hotkey;
        if restart && !self.semantic_access().0 {
            self.error = Some(self.semantic_access().1.into());
            cx.notify();
            return;
        }
        self.pending = true;
        self.message = if save { "Saving…" } else { "Applying…" }.into();
        cx.notify();
        let job = cx.background_executor().spawn(async move {
            let apply_result = match callback {
                Some(callback) => callback
                    .lock()
                    .map_err(|e| e.to_string())
                    .and_then(|mut apply| apply(&config)),
                None => Ok(()),
            };
            let save_result = if apply_result.is_ok() && save {
                #[cfg(windows)]
                let result = if standalone {
                    clickless_platform::windows::lifecycle::save_standalone_config(
                        &config, &expected, &path,
                    )
                } else {
                    config.save_to_file(path).map_err(|e| e.to_string())
                };
                #[cfg(not(windows))]
                let result = config.save_to_file(path).map_err(|e| e.to_string());
                result
            } else {
                Ok(())
            };
            (apply_result, save_result)
        });
        cx.spawn(async move |this, cx| {
            let (applied, saved) = job.await;
            let _ = this.update(cx, |this, cx| {
                this.pending = false;
                if let Err(error) = applied {
                    this.error = Some(error);
                    this.message =
                        "Apply was not confirmed. Draft retained; retry or reopen Settings.".into();
                } else if standalone && saved.is_err() {
                    this.error = saved.err();
                    this.message =
                        "Save failed. Draft retained; correct file access and retry.".into();
                } else {
                    match this.editor.apply() {
                        Ok(_) => {
                            this.baseline = this.values.clone();
                            this.unsaved = !save || saved.is_err();
                        }
                        Err(error) => {
                            this.error = Some(error);
                            cx.notify();
                            return;
                        }
                    }
                    this.error = saved.err();
                    this.message = if this.error.is_some() {
                        "Applied, but Save failed. Correct the file access and retry."
                    } else if save && restart {
                        "Saved for next launch. Restart Clickless."
                    } else if save {
                        "Saved"
                    } else {
                        "Applied. Not saved."
                    }
                    .into();
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn apply_shortcut_preset(&mut self, preset: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        let Ok(mut fields) =
            fields_with_draft(&fields_from_config(self.editor.applied()), &self.values)
        else {
            return;
        };
        if let Err(err) = apply_preset(&mut fields, preset) {
            self.error = Some(err);
            cx.notify();
            return;
        }
        let raw_bindings = draft_value(&fields, "mouse_bindings");
        self.bindings.update(cx, |input, cx| {
            input.set_value(raw_bindings.clone(), window, cx)
        });
        self.values
            .insert("mouse_bindings", DraftValue::Text(raw_bindings));
        self.values.insert(
            "layout",
            DraftValue::Choice(usize::from(fields.layout == "simple")),
        );
        self.validate();
        self.message = if self.dirty() {
            format!("Applied {preset} preset to draft")
        } else {
            "No changes".into()
        };
        cx.notify();
    }

    fn semantic_access(&self) -> (bool, &'static str) {
        clickless_core::config::settings_model::semantic_activation_access(
            cfg!(windows),
            cfg!(feature = "semantic-hints"),
            self.apply.is_some(),
            std::env::var_os("CLICKLESS_SEMANTIC_HOTKEY").is_some(),
        )
    }

    fn control(&self, d: &SettingDescriptor, cx: &mut Context<Self>) -> AnyElement {
        let key = d.key;
        match self.values.get(key) {
            Some(DraftValue::Flag(checked)) => Switch::new(key)
                .checked(*checked)
                .accessibility_label(d.title)
                .disabled(self.pending)
                .on_click(cx.listener(move |this, checked, _, cx| {
                    this.change(key, DraftValue::Flag(*checked), cx);
                }))
                .into_any_element(),
            Some(DraftValue::Choice(selected)) => div()
                .flex()
                .flex_wrap()
                .gap_2()
                .children(
                    choice_options(key)
                        .iter()
                        .enumerate()
                        .map(|(index, &(label, _))| {
                            let accessible = if key == "semantic_hotkey" {
                                match (index, *selected == index) {
                                    (0, true) => "Semantic navigation: Off (selected)",
                                    (1, true) => "Semantic navigation: F8 (selected)",
                                    (2, true) => "Semantic navigation: F9 (selected)",
                                    (3, true) => {
                                        "Semantic navigation: F8 Hints / F9 Search (selected)"
                                    }
                                    (4, true) => "Semantic navigation: F8 Search first (selected)",
                                    (0, false) => "Semantic navigation: Off",
                                    (1, false) => "Semantic navigation: F8",
                                    (2, false) => "Semantic navigation: F9",
                                    (3, false) => "Semantic navigation: F8 Hints / F9 Search",
                                    (4, false) => "Semantic navigation: F8 Search first",
                                    _ => label,
                                }
                            } else {
                                label
                            };
                            Button::new((key, index))
                                .label(label)
                                .accessibility_label(accessible)
                                .selected(*selected == index)
                                .disabled(
                                    self.pending
                                        || (key == "semantic_hotkey" && !self.semantic_access().0),
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.change(key, DraftValue::Choice(index), cx)
                                }))
                        }),
                )
                .into_any_element(),
            _ if key == "mouse_bindings" => Textarea::new(&self.bindings)
                .aria_label(d.title)
                .h(px(240.))
                .w_full()
                .disabled(self.pending)
                .into_any_element(),
            _ => {
                let input = Input::new(self.inputs.get(key).expect("descriptor has stable input"))
                    .id(key)
                    .aria_label(d.title)
                    .w_full()
                    .disabled(self.pending);
                if d.kind == SettingKind::Color {
                    let swatch = match self.values.get(key) {
                        Some(DraftValue::Text(hex)) => parse_hex_rgb(key, hex.trim()).ok(),
                        _ => None,
                    };
                    let color_u32 = swatch
                        .map(|(r, g, b)| ((r as u32) << 16) | ((g as u32) << 8) | (b as u32))
                        .unwrap_or(0x888888);
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .w_full()
                        .child(
                            div()
                                .w(px(24.))
                                .h(px(24.))
                                .flex_shrink_0()
                                .rounded_sm()
                                .border_1()
                                .border_color(cx.theme().border)
                                .bg(rgb(color_u32)),
                        )
                        .child(div().flex_1().min_w_0().child(input))
                        .into_any_element()
                } else if let Some(unit) = setting_unit(key) {
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .w_full()
                        .child(div().flex_1().min_w_0().child(input))
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(cx.theme().muted_foreground)
                                .flex_shrink_0()
                                .child(unit),
                        )
                        .into_any_element()
                } else {
                    input.into_any_element()
                }
            }
        }
    }

    fn row(
        &self,
        d: &'static SettingDescriptor,
        narrow: bool,
        palette: theme::Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut text = div()
            .flex()
            .flex_col()
            .gap_1()
            .flex_1()
            .min_w_0()
            .child(div().font_weight(FontWeight::MEDIUM).child(d.title))
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(palette.secondary)
                    .child(if d.key == "semantic_hotkey" {
                        self.semantic_access().1
                    } else {
                        d.description
                    }),
            );
        if d.key == "semantic_hotkey"
            && let Some(guide) = clickless_core::config::settings_model::semantic_mode_guide(
                cfg!(windows),
                cfg!(feature = "semantic-hints"),
            )
        {
            text = text.child(
                div()
                    .text_size(px(13.))
                    .text_color(palette.secondary)
                    .child(guide),
            );
        }
        let mut row = div()
            .flex()
            .gap_4()
            .py_4()
            .border_b_1()
            .border_color(palette.border);
        if narrow || d.key == "mouse_bindings" || d.key == "semantic_hotkey" {
            row = row.flex_col();
        } else {
            row = row.items_center();
        }
        let mut control = self.control(d, cx);
        if d.key == "leader" {
            let key = d.key;
            control = div()
                .flex()
                .flex_col()
                .gap_2()
                .child(control)
                .child(
                    Button::new((key, 1usize))
                        .label("Record key")
                        .disabled(self.pending)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.capture = Some(key);
                            this.message = "Press one key. Esc cancels. Type left/right modifier names directly.".into();
                            window.focus(&this.capture_focus, cx);
                            cx.notify();
                        })),
                )
                .into_any_element();
        } else if d.key == "mouse_bindings" {
            let selected_label = SHORTCUT_ACTIONS
                .get(self.shortcut_action)
                .map(|&(label, _)| label)
                .unwrap_or("Left click");
            control = div()
                .flex()
                .flex_col()
                .gap_3()
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(palette.secondary)
                                .child("Presets:"),
                        )
                        .child(
                            Button::new("preset-vim")
                                .label("Vim HJKL")
                                .disabled(self.pending)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.apply_shortcut_preset("vim", window, cx);
                                })),
                        )
                        .child(
                            Button::new("preset-wasd")
                                .label("WASD")
                                .disabled(self.pending)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.apply_shortcut_preset("wasd", window, cx);
                                })),
                        ),
                )
                .child(control)
                .child(
                    div().flex().flex_wrap().gap_2().children(
                        SHORTCUT_ACTIONS
                            .iter()
                            .enumerate()
                            .map(|(idx, &(label, _))| {
                                Button::new(("rec-act", idx))
                                    .label(label)
                                    .selected(self.shortcut_action == idx)
                                    .disabled(self.pending)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.shortcut_action = idx;
                                        cx.notify();
                                    }))
                            }),
                    ),
                )
                .child(
                    div().flex().child(
                        Button::new(("mouse_bindings", 1usize))
                            .label(format!("Record key for {selected_label}"))
                            .disabled(self.pending)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.capture = Some("mouse_bindings");
                                this.message =
                                    format!("Press one key for {selected_label}. Esc cancels.");
                                window.focus(&this.capture_focus, cx);
                                cx.notify();
                            })),
                    ),
                )
                .into_any_element();
        }
        let control = if narrow || d.key == "mouse_bindings" {
            div().w_full().child(control)
        } else {
            div().w(px(220.)).flex_shrink_0().child(control)
        };
        let mut row = row.child(text).child(control);
        if d.key == "semantic_hotkey"
            && let Some(steps) = clickless_core::config::settings_model::semantic_quick_start(
                cfg!(windows),
                cfg!(feature = "semantic-hints"),
            )
        {
            row = row.child(
                div()
                    .flex()
                    .flex_col()
                    .mt_2()
                    .p_3()
                    .gap_2()
                    .border_1()
                    .border_color(palette.border)
                    .rounded_md()
                    .child(
                        div()
                            .font_weight(FontWeight::MEDIUM)
                            .child("Keyboard walkthrough"),
                    )
                    .children(steps.iter().map(|&(title, help)| {
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(title),
                            )
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .text_color(palette.secondary)
                                    .child(help),
                            )
                    })),
            );
        }
        row.into_any_element()
    }
}

fn setting_unit(key: &str) -> Option<&'static str> {
    match key {
        "hold_ms" | "ramp_ms" => Some("ms"),
        "start_speed" | "max_speed" => Some("px/s"),
        "nudge_step" | "border_px" => Some("px"),
        "panel_opacity" | "highlight_opacity" => Some("0-255"),
        "label_size" => Some("1-8"),
        _ => None,
    }
}

fn color_u32(values: &BTreeMap<&'static str, DraftValue>, key: &str, fallback: u32) -> u32 {
    match values.get(key) {
        Some(DraftValue::Text(hex)) => parse_hex_rgb(key, hex.trim())
            .map(|(r, g, b)| ((r as u32) << 16) | ((g as u32) << 8) | (b as u32))
            .unwrap_or(fallback),
        _ => fallback,
    }
}

fn navigation_label(title: &'static str, icon: gpui_kit::assets::IconName) -> Div {
    div()
        .w_full()
        .flex()
        .items_center()
        .gap_2()
        .child(div().w(px(18.)).flex_shrink_0().child(icon))
        .child(title)
}

impl Render for Settings {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _ = &self.subscriptions;
        let dark = cx.theme().is_dark();
        let p = theme::Palette::new(dark);
        let narrow = window.bounds().size.width < px(840.);
        let query = self.search.read(cx).value().to_lowercase();
        let simple_layout = self.values.get("layout") == Some(&DraftValue::Choice(1));
        let matches: Vec<_> = SETTINGS
            .iter()
            .filter(|d| {
                d.page != SettingsPage::About
                    && if query.trim().is_empty() {
                        d.page == self.page
                            && !(simple_layout && (d.key == "column_keys" || d.key == "row_keys"))
                    } else {
                        format!("{} {} {} {}", d.title, d.description, d.key, d.page.title())
                            .to_lowercase()
                            .contains(query.trim())
                    }
            })
            .collect();
        let header = if query.trim().is_empty() {
            self.page.title().to_string()
        } else {
            "Search results".into()
        };
        let subtitle = match self.page {
            SettingsPage::General => "Make pointer control work with your keyboard.",
            SettingsPage::Movement => "Tune movement speed, acceleration, and scrolling.",
            SettingsPage::Grid => "Choose targets, then make precise adjustments.",
            SettingsPage::Shortcuts => "Choose the keys used while pointer mode is active.",
            SettingsPage::Appearance => "Keep grid labels readable on your displays.",
            SettingsPage::About => "Keyboard-driven pointer control, built with Rust.",
        };
        let rail = div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .w(px(if narrow { 168. } else { 208. }))
            .bg(p.rail)
            .p_4()
            .gap_2()
            .child(
                div()
                    .text_size(px(18.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .px_2()
                    .py_3()
                    .child("Clickless"),
            )
            .child(
                Button::new("home")
                    .ghost()
                    .accessibility_label("Home")
                    .child(navigation_label("Home", gpui_kit::assets::IconName::House))
                    .w_full()
                    .h(px(36.))
                    .justify_start()
                    .selected(self.screen == dashboard::Screen::Home)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.screen = dashboard::Screen::Home;
                        this.practice.cancel();
                        cx.notify();
                    })),
            )
            .child(
                Button::new("practice")
                    .ghost()
                    .accessibility_label("Practice")
                    .child(navigation_label(
                        "Practice",
                        gpui_kit::assets::IconName::BookOpen,
                    ))
                    .w_full()
                    .h(px(36.))
                    .justify_start()
                    .selected(self.screen == dashboard::Screen::Practice)
                    .disabled(self.pending || self.dirty())
                    .on_click(cx.listener(|this, _, window, cx| this.start_practice(window, cx))),
            )
            .children(
                SettingsPage::ALL
                    .into_iter()
                    .enumerate()
                    .map(|(index, page)| {
                        Button::new(("page", index))
                            .ghost()
                            .child(navigation_label(
                                page.title(),
                                [
                                    gpui_kit::assets::IconName::Settings,
                                    gpui_kit::assets::IconName::MousePointer,
                                    gpui_kit::assets::IconName::Grid2x2,
                                    gpui_kit::assets::IconName::Keyboard,
                                    gpui_kit::assets::IconName::Palette,
                                    gpui_kit::assets::IconName::Info,
                                ][index],
                            ))
                            .accessibility_label(page.title())
                            .selected(
                                self.screen == dashboard::Screen::Settings
                                    && self.page == page
                                    && query.is_empty(),
                            )
                            .w_full()
                            .h(px(36.))
                            .justify_start()
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.page = page;
                                this.screen = dashboard::Screen::Settings;
                                this.practice.cancel();
                                this.search
                                    .update(cx, |input, cx| input.set_value("", window, cx));
                                cx.notify();
                            }))
                    }),
            )
            .child(div().flex_1());
        let mut body = div()
            .id("settings-scroll")
            .track_scroll(&self.scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .vertical_scrollbar(&self.scroll)
            .px_6()
            .py_5()
            .pb_10()
            .child(
                div()
                    .max_w(px(680.))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_size(px(26.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(header),
                    )
                    .child(
                        div()
                            .text_color(p.secondary)
                            .text_size(px(13.))
                            .child(subtitle),
                    ),
            )
            .children(self.error.as_ref().map(|error| {
                div()
                    .id("error-summary")
                    .mt_4()
                    .p_3()
                    .border_1()
                    .rounded_md()
                    .border_color(p.error)
                    .text_color(p.error)
                    .role(Role::Alert)
                    .aria_label(error.clone())
                    .child(format!("Cannot finish: {error}"))
            }));
        if self.page == SettingsPage::About && query.is_empty() {
            body = body.child(
                div()
                    .mt_6()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(format!("Clickless {}", env!("CARGO_PKG_VERSION")))
                    .child(
                        "Hold your activation key to control the pointer. Release it to return to typing.",
                    )
                    .child(
                        div().flex().child(
                            Button::new("support").label("Help and source").on_click(
                                |_, _, cx| {
                                    cx.open_url("https://github.com/smresponsibilities/clickless")
                                },
                            ),
                        ),
                    )
                    .child("License: MIT OR Apache-2.0")
                    .child(
                        div().flex().child(
                            Button::new("licenses")
                                .label("Copy license notices")
                                .on_click(|_, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        concat!(
                                            include_str!("../../LICENSE-MIT"),
                                            "\n",
                                            include_str!("../../LICENSE-APACHE"),
                                            "\nGPUI uses Lucide icons:\n",
                                            include_str!("../../LICENSE-LUCIDE")
                                        )
                                        .to_string(),
                                    ))
                                }),
                        ),
                    )
                    .child(format!("Configuration: {}", self.path.display()))
                    .child(if self.apply.is_some() {
                        "Connected to running Clickless"
                    } else {
                        "Standalone editor. Save takes effect at the next launch."
                    }),
            );
        } else if matches.is_empty() {
            body = body.child(
                div()
                    .mt_6()
                    .child("No settings match. Try speed, opacity, or activation."),
            );
        } else {
            if self.page == SettingsPage::Appearance && query.is_empty() {
                let panel_col = color_u32(&self.values, "color_panel", 0x181C26);
                let border_col = color_u32(&self.values, "color_border", 0x647A96);
                let highlight_col = color_u32(&self.values, "color_highlight", 0xFFC440);
                let label_col = color_u32(&self.values, "color_label", 0xF0F6FF);
                let pointer_col = color_u32(&self.values, "color_pointer", 0xFF6060);
                let panel_alpha = match self.values.get("panel_opacity") {
                    Some(DraftValue::Text(v)) => {
                        v.trim().parse::<u8>().unwrap_or(70) as f32 / 255.0
                    }
                    _ => 70.0 / 255.0,
                };
                let hl_alpha = match self.values.get("highlight_opacity") {
                    Some(DraftValue::Text(v)) => {
                        v.trim().parse::<u8>().unwrap_or(110) as f32 / 255.0
                    }
                    _ => 110.0 / 255.0,
                };
                body =
                    body.child(
                        div()
                            .mt_4()
                            .max_w(px(680.))
                            .p_3()
                            .rounded_md()
                            .border_1()
                            .border_color(p.border)
                            .bg(p.surface)
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(p.secondary)
                                    .child("Live grid preview"),
                            )
                            .child(div().flex().gap_1().children(
                                ["u", "i", "o"].into_iter().enumerate().map(|(idx, lbl)| {
                                    let is_hl = idx == 1;
                                    div()
                                        .relative()
                                        .flex_1()
                                        .h(px(44.))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .border_1()
                                        .border_color(rgb(if is_hl {
                                            highlight_col
                                        } else {
                                            border_col
                                        }))
                                        .bg(Hsla::from(rgb(if is_hl {
                                            highlight_col
                                        } else {
                                            panel_col
                                        }))
                                        .alpha(if is_hl { hl_alpha } else { panel_alpha }))
                                        .text_color(rgb(label_col))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(lbl)
                                        .children(is_hl.then(|| {
                                            div()
                                                .absolute()
                                                .right(px(10.))
                                                .bottom(px(8.))
                                                .w(px(8.))
                                                .h(px(8.))
                                                .rounded_full()
                                                .bg(rgb(pointer_col))
                                        }))
                                }),
                            )),
                    );
            }
            body = body.child(
                div()
                    .max_w(px(680.))
                    .mt_4()
                    .children(matches.into_iter().map(|d| self.row(d, narrow, p, cx))),
            );
        }
        let body = if self.screen == dashboard::Screen::Settings {
            body.into_any_element()
        } else {
            self.dashboard(p, window, cx)
        };
        let show_footer =
            self.screen == dashboard::Screen::Settings || self.dirty() || self.unsaved;
        let footer = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .px_6()
            .py_4()
            .border_t_1()
            .border_color(p.border)
            .bg(p.page)
            .child(
                div()
                    .flex_1()
                    .min_w(px(150.))
                    .text_size(px(13.))
                    .text_color(p.secondary)
                    .child(self.message.clone()),
            )
            .child(
                Button::new("cancel")
                    .label("Discard")
                    .disabled(self.pending || !(self.dirty() || self.unsaved))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.unsaved = false;
                        this.restore(false, window, cx);
                    })),
            )
            .children(self.apply.is_some().then(|| {
                Button::new("apply")
                    .label("Apply")
                    .disabled(self.pending || self.invalid || !self.dirty())
                    .on_click(cx.listener(|this, _, _, cx| this.submit(false, cx)))
            }))
            .child(
                Button::new("save")
                    .primary()
                    .label("Save")
                    .accessibility_label("Save")
                    .disabled(self.pending || self.invalid || !(self.dirty() || self.unsaved))
                    .on_click(cx.listener(|this, _, _, cx| this.submit(true, cx))),
            );
        div()
            .id("settings-root")
            .track_focus(&self.capture_focus)
            .on_modifiers_changed(
                cx.listener(|this, event: &ModifiersChangedEvent, window, cx| {
                    if this.screen != dashboard::Screen::Practice {
                        return;
                    }
                    if this.practice.step() == clickless_core::practice::Step::SelectActivationKey {
                        let name = if event.modifiers.control {
                            "controlleft"
                        } else if event.modifiers.shift {
                            "shiftleft"
                        } else {
                            return;
                        };
                        this.practice_modifier_held = true;
                        this.practice_key(name, clickless_core::Phase::Press, window, cx);
                        return;
                    }
                    let (name, held) = match this.practice.opening_key() {
                        clickless_core::LogicalKey::ControlLeft => {
                            ("controlleft", event.modifiers.control)
                        }
                        clickless_core::LogicalKey::ShiftLeft => {
                            ("shiftleft", event.modifiers.shift)
                        }
                        _ => return,
                    };
                    if held != this.practice_modifier_held {
                        this.practice_modifier_held = held;
                        this.practice_key(
                            name,
                            if held {
                                clickless_core::Phase::Press
                            } else {
                                clickless_core::Phase::Release
                            },
                            window,
                            cx,
                        );
                    }
                }),
            )
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if this.screen == dashboard::Screen::Practice {
                    this.practice_key(
                        &event.keystroke.key,
                        clickless_core::Phase::Press,
                        window,
                        cx,
                    );
                } else {
                    this.record_key(event, window, cx);
                }
            }))
            .on_key_up(cx.listener(|this, event: &KeyUpEvent, window, cx| {
                if this.screen == dashboard::Screen::Practice {
                    this.practice_key(
                        &event.keystroke.key,
                        clickless_core::Phase::Release,
                        window,
                        cx,
                    );
                }
            }))
            .size_full()
            .flex()
            .bg(p.page)
            .text_color(p.text)
            .font_family(cx.theme().font_family.clone())
            .text_size(px(14.))
            .child(rail)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_3()
                            .px_6()
                            .py_4()
                            .border_b_1()
                            .border_color(p.border)
                            .children((self.screen == dashboard::Screen::Settings).then(|| {
                                Input::new(&self.search)
                                    .id("search")
                                    .aria_label("Search settings")
                                    .w(px(if narrow { 200. } else { 280. }))
                            }))
                            .child(div().flex_1())
                            .children(
                                [
                                    ("System", None),
                                    ("Light", Some(false)),
                                    ("Dark", Some(true)),
                                ]
                                .into_iter()
                                .map(|(label, mode)| {
                                    Button::new(label)
                                        .ghost()
                                        .label(label)
                                        .selected(self.theme_override == mode)
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.theme_override = mode;
                                            let dark = mode.unwrap_or_else(|| {
                                                gpui_kit::component::ThemeMode::from(
                                                    window.appearance(),
                                                )
                                                .is_dark()
                                            });
                                            theme::apply(dark, Some(window), cx);
                                            cx.notify();
                                        }))
                                }),
                            )
                            .children((self.screen == dashboard::Screen::Settings).then(|| {
                                Button::new("reset")
                                    .ghost()
                                    .label("Reset")
                                    .disabled(self.pending)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.restore(true, window, cx)
                                    }))
                            })),
                    )
                    .child(body)
                    .children(show_footer.then_some(footer)),
            )
    }
}

#[cfg(test)]
mod asset_tests {
    use super::SETTINGS_ASSETS;
    use gpui_kit::AssetSource;
    #[test]
    fn navigation_icons_exist_in_registered_asset_source() {
        use gpui_kit::assets::IconName;
        // rust-embed 8.12 falls back to filesystem reads in debug builds, and
        // that fallback cannot resolve any path on Windows even though the
        // catalog lists correctly. Enumerate the registered source instead of
        // calling load, so the gate stays meaningful in both profiles.
        let registered = SETTINGS_ASSETS
            .list("icons/")
            .expect("registered asset source must list the icon catalog");
        for icon in [
            IconName::House,
            IconName::BookOpen,
            IconName::Settings,
            IconName::MousePointer,
            IconName::Grid2x2,
            IconName::Keyboard,
            IconName::Palette,
            IconName::Info,
        ] {
            let path = icon.path();
            assert!(
                registered.contains(&path),
                "missing navigation asset: {path}"
            );
        }
    }
}
