use super::*;
use clickless_core::{
    KeyEvent, LogicalKey, Phase,
    practice::{PRACTICE_VERSION, Practice, Step},
};
use gpui_kit::component::scroll::ScrollableElement;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Screen {
    Home,
    Settings,
    Practice,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PracticeTab {
    Grid,
    FreeMove,
}

impl Settings {
    pub(super) fn start_practice(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending || self.dirty() {
            return;
        }
        let config = self.editor.draft();
        self.practice = Practice::with_grid(config.settings.leader, config.grid.clone());
        if config.practice_completed_version < PRACTICE_VERSION {
            self.practice
                .choose_activation_key(&self.defaults.activation_keys);
        }
        self.practice_started = std::time::Instant::now();
        self.practice_modifier_held = false;
        self.screen = Screen::Practice;
        self.capture = None;
        window.focus(&self.capture_focus, cx);
        cx.notify();
    }

    pub(super) fn practice_key(
        &mut self,
        key: &str,
        phase: Phase,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.capture_focus.is_focused(window) || self.pending {
            return;
        }
        let name = match key {
            "escape" => "esc",
            "control" => "controlleft",
            "shift" => "shiftleft",
            other => other,
        };
        if let Ok(key) = clickless_core::config::parse_logical_key(name) {
            cx.stop_propagation();
            if self.practice_tab == PracticeTab::FreeMove {
                if phase == Phase::Press {
                    self.practice.free_key(key);
                    cx.notify();
                }
                return;
            }
            self.practice.key(
                KeyEvent::new(key, phase),
                self.practice_started.elapsed().as_millis() as u64,
            );
            cx.notify();
        }
    }

    pub(super) fn dashboard(
        &mut self,
        p: theme::Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let config = self.editor.draft().clone();
        let home = clickless_core::home::HomeView::build(
            config.enabled,
            config.settings.leader,
            config.practice_completed_version >= PRACTICE_VERSION,
        );
        let practice = self.screen == Screen::Practice;
        let practice_focused = self.capture_focus.is_focused(window);
        let mut content = div()
            .id("dashboard-scroll")
            .track_scroll(&self.scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .vertical_scrollbar(&self.scroll)
            .p_6()
            .pb_10()
            .child(
                div()
                    .text_size(px(26.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(if practice {
                        "Practice"
                    } else {
                        "Pointer control"
                    }),
            )
            .child(div().mt_2().text_color(p.secondary).child(if practice {
                "Local keyboard sandbox. Your real pointer stays still.".to_string()
            } else {
                home.status
            }));
        if let Some(error) = self.error.as_ref() {
            content = content.child(
                div()
                    .id("dashboard-error")
                    .mt_4()
                    .p_3()
                    .border_1()
                    .rounded_md()
                    .border_color(p.error)
                    .role(Role::Alert)
                    .aria_label(error.clone())
                    .text_color(p.error)
                    .child(error.clone()),
            );
        }
        if practice {
            content = content.child(
                div()
                    .mt_4()
                    .flex()
                    .gap_2()
                    .child(
                        Button::new("tab-grid")
                            .label("1. Grid & Click")
                            .selected(self.practice_tab == PracticeTab::Grid)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.practice_tab = PracticeTab::Grid;
                                window.focus(&this.capture_focus, cx);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("tab-free")
                            .label("2. Free Move (HJKL)")
                            .selected(self.practice_tab == PracticeTab::FreeMove)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.practice_tab = PracticeTab::FreeMove;
                                window.focus(&this.capture_focus, cx);
                                cx.notify();
                            })),
                    ),
            );
            if !practice_focused {
                content = content.child(
                    div()
                        .mt_4()
                        .flex()
                        .items_center()
                        .gap_3()
                        .p_3()
                        .rounded_md()
                        .border_1()
                        .border_color(p.accent)
                        .bg(p.surface)
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(13.))
                                .child("Keyboard focus moved away. Practice keys are paused."),
                        )
                        .child(
                            Button::new("refocus-practice")
                                .primary()
                                .label("Resume keyboard focus")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    window.focus(&this.capture_focus, cx);
                                    cx.notify();
                                })),
                        ),
                );
            }
            if self.practice_tab == PracticeTab::FreeMove {
                let (cx_pos, cy_pos) = self.practice.free_cursor();
                let (tx_pos, ty_pos) = self.practice.free_target();
                let free_hint = self.practice.free_hint().map(str::to_string);
                content = content
                    .child(
                        div()
                            .mt_4()
                            .max_w(px(680.))
                            .text_size(px(15.))
                            .child("Glide the dot onto the ring using H (left), J (down), K (up), L (right) or Arrow keys, then press F to click. W/S scrolls, D right-clicks."),
                    )
                    .child(
                        div()
                            .mt_4()
                            .relative()
                            .w(px(280.))
                            .h(px(160.))
                            .rounded_md()
                            .border_1()
                            .border_color(p.border)
                            .bg(p.surface)
                            .child(
                                div()
                                    .absolute()
                                    .left(px((tx_pos - 12) as f32))
                                    .top(px((ty_pos - 12) as f32))
                                    .w(px(24.))
                                    .h(px(24.))
                                    .rounded_full()
                                    .border_2()
                                    .border_color(p.accent),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .left(px((cx_pos - 6) as f32))
                                    .top(px((cy_pos - 6) as f32))
                                    .w(px(12.))
                                    .h(px(12.))
                                    .rounded_full()
                                    .bg(p.accent),
                            ),
                    )
                    .child(
                        div()
                            .mt_3()
                            .text_size(px(13.))
                            .text_color(p.secondary)
                            .child(format!(
                                "Hits: {}   Clicks: {}   Scroll offset: {}",
                                self.practice.free_hits(),
                                self.practice.free_clicks(),
                                self.practice.free_scrolls(),
                            )),
                    )
                    .children(free_hint.map(|hint| {
                        div()
                            .mt_2()
                            .p_2()
                            .rounded_md()
                            .border_1()
                            .border_color(p.border)
                            .bg(p.surface)
                            .text_size(px(13.))
                            .child(hint)
                    }))
                    .child(
                        div()
                            .mt_5()
                            .flex()
                            .flex_wrap()
                            .gap_3()
                            .child(
                                Button::new("reset-free-drill")
                                    .label("Reset arena")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.practice.reset_free_drill();
                                        window.focus(&this.capture_focus, cx);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                Button::new("leave-free-practice")
                                    .label("Back to Home")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.practice.cancel();
                                        this.screen = Screen::Home;
                                        cx.notify();
                                    })),
                            ),
                    );
                return content.into_any_element();
            }

            content = content.child(
                div()
                    .mt_4()
                    .max_w(px(680.))
                    .text_size(px(16.))
                    .child(self.practice.instruction()),
            );
            if self.practice.step() == Step::SelectActivationKey {
                let chosen = self.practice.chosen_leader();
                content = content.child(
                    div().mt_4().flex().flex_wrap().gap_2().children(
                        self.defaults
                            .activation_keys
                            .clone()
                            .into_iter()
                            .enumerate()
                            .map(|(idx, key)| {
                                Button::new(("pick-leader", idx))
                                    .label(Practice::key_name(key))
                                    .selected(key == chosen)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.practice.select_activation_key(key);
                                        window.focus(&this.capture_focus, cx);
                                        cx.notify();
                                    }))
                            }),
                    ),
                );
            }
            if self.practice.step() == Step::HoldLeader {
                let pct = self
                    .practice
                    .hold_progress_pct(self.practice_started.elapsed().as_millis() as u64)
                    .unwrap_or(0);
                content = content.child(
                    div()
                        .mt_4()
                        .max_w(px(320.))
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(p.secondary)
                                .child(format!("Hold progress: {pct}% (200 ms required)")),
                        )
                        .child(
                            div()
                                .w_full()
                                .h(px(8.))
                                .rounded_sm()
                                .bg(p.rail)
                                .border_1()
                                .border_color(p.border)
                                .child(
                                    div()
                                        .h_full()
                                        .w(px(3.2 * pct as f32))
                                        .rounded_sm()
                                        .bg(p.accent),
                                ),
                        ),
                );
            }
            if let Some(hint) = self.practice.hint() {
                content = content.child(
                    div()
                        .mt_3()
                        .max_w(px(520.))
                        .p_2()
                        .rounded_md()
                        .border_1()
                        .border_color(p.accent)
                        .bg(p.surface)
                        .text_size(px(13.))
                        .child(hint.to_string()),
                );
            }
            content = content.child(
                div()
                    .id("practice-status")
                    .mt_4()
                    .role(Role::Status)
                    .aria_label(self.practice.status())
                    .text_color(p.secondary)
                    .child(self.practice.status()),
            );
            if let Some(frame) = self.practice.grid_overlay() {
                let total_cells = frame.cells.len();
                let columns = if config.grid.dense {
                    if total_cells > 30 {
                        config.grid.column_keys.len().max(1)
                    } else {
                        config.grid.cols.max(1) as usize
                    }
                } else {
                    config.grid.cols.max(1) as usize
                };
                let shown: Vec<_> = if total_cells > 30 {
                    // Show the top 3 rows across all columns so Dense mode fits cleanly.
                    frame
                        .cells
                        .chunks(config.grid.row_keys.len().max(1))
                        .filter_map(|col| col.first())
                        .cloned()
                        .collect()
                } else {
                    frame.cells.clone()
                };
                content = content
                    .child(
                        div().mt_5().flex().flex_col().gap_2().children(
                            shown.chunks(columns).enumerate().map(|(row, cells)| {
                                div()
                                    .id(("lesson-row", row))
                                    .flex()
                                    .gap_2()
                                    .children(cells.iter().map(|cell| {
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .py_2()
                                            .text_center()
                                            .text_size(px(13.))
                                            .rounded_sm()
                                            .border_1()
                                            .border_color(p.border)
                                            .bg(p.surface)
                                            .child(cell.label.clone())
                                    }))
                            }),
                        ),
                    )
                    .children((total_cells > 30).then(|| {
                        div()
                            .mt_2()
                            .text_size(px(12.))
                            .text_color(p.secondary)
                            .child(format!(
                                "Showing top row across {} columns ({total_cells} cells total). Type any column letter to narrow.",
                                columns
                            ))
                    }));
            }
            let done = self.practice.step() == Step::Done;
            content = content.child(
                div()
                    .mt_6()
                    .flex()
                    .flex_wrap()
                    .gap_3()
                    .child(
                        Button::new("restart-practice")
                            .label("Restart")
                            .disabled(self.pending)
                            .on_click(
                                cx.listener(|this, _, window, cx| this.start_practice(window, cx)),
                            ),
                    )
                    .child(
                        Button::new("leave-practice")
                            .label("Back to Home")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.practice.cancel();
                                this.screen = Screen::Home;
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("finish-practice")
                            .primary()
                            .label("Finish and save")
                            .disabled(!done || self.pending)
                            .on_click(cx.listener(|this, _, window, cx| {
                                let mut config = this.editor.draft().clone();
                                config.settings.leader = this.practice.chosen_leader();
                                config.practice_completed_version = PRACTICE_VERSION;
                                this.values = values(&config);
                                if let Some(input) = this.inputs.get("leader") {
                                    input.update(cx, |input, cx| {
                                        input.set_value(
                                            clickless_core::config::logical_key_name(
                                                config.settings.leader,
                                            ),
                                            window,
                                            cx,
                                        )
                                    });
                                }
                                this.editor = SettingsEditor::new(config);
                                this.unsaved = true;
                                this.submit(true, cx);
                            })),
                    ),
            );
        } else {
            let leader_name = Practice::key_name(config.settings.leader);
            content = content
                .child(
                    div()
                        .mt_5()
                        .max_w(px(680.))
                        .p_4()
                        .rounded_md()
                        .border_1()
                        .border_color(p.border)
                        .bg(p.surface)
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .font_weight(FontWeight::MEDIUM)
                                .child("Quick controls"),
                        )
                        .child(div().text_size(px(13.)).text_color(p.secondary).child(
                            format!("• Hold {leader_name} ({} ms) -> Open target grid", config.settings.hold_ms),
                        ))
                        .child(
                            div()
                                .text_size(px(13.))
                                .text_color(p.secondary)
                                .child("• Tap Left Ctrl -> Toggle Free Move (H/J/K/L move, F/D click, W/S scroll)"),
                        )
                        .child(
                            div()
                                .text_size(px(13.))
                                .text_color(p.secondary)
                                .child("• Press Esc -> Cancel grid or release drag immediately"),
                        ),
                )
                .child(
                    div()
                        .mt_5()
                        .flex()
                        .flex_wrap()
                        .gap_3()
                        .children(self.apply.is_some().then(|| {
                            Button::new("use-pointer-control")
                                .primary()
                                .label("Use pointer control")
                                .disabled(self.pending || self.dirty() || !config.enabled)
                                .on_click(cx.listener(|_, _, window, _| window.minimize_window()))
                        }))
                        .child(
                            Button::new("start-practice")
                                .primary()
                                .label("Start practice")
                                .disabled(self.pending || self.dirty())
                                .on_click(
                                    cx.listener(|this, _, window, cx| this.start_practice(window, cx)),
                                ),
                        )
                        .child(
                            Button::new("open-settings")
                                .label("Open Settings")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.screen = Screen::Settings;
                                    cx.notify();
                                })),
                        )
                        .children(self.apply.is_some().then(|| {
                            Button::new("toggle-enabled")
                                .label(if config.enabled {
                                    "Pause pointer control"
                                } else {
                                    "Resume pointer control"
                                })
                                .disabled(self.pending || self.dirty())
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let enabled = !this.editor.draft().enabled;
                                    this.change("enabled", DraftValue::Flag(enabled), cx);
                                    this.submit(false, cx);
                                }))
                        })),
                )
                .child(div().mt_5().text_color(p.secondary).text_size(px(13.)).child(
                    if self.apply.is_none() {
                        "Standalone window. Open from running Clickless for live pointer controls."
                    } else {
                        "Keyboard capture pauses while Clickless is focused. Click Use pointer control to minimize and start."
                    },
                ))
                .child(
                    div().mt_4().flex().child(
                        Button::new("quit-clickless")
                            .ghost()
                            .label(if self.apply.is_some() {
                                "Quit Clickless"
                            } else {
                                "Close window"
                            })
                            .disabled(self.pending)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if !this.allow_close(cx) {
                                    return;
                                }
                                if std::env::args()
                                    .any(|arg| arg == "--runtime" || arg == "--runtime-unix")
                                {
                                    use std::io::Write;
                                    let mut output = std::io::stdout().lock();
                                    if writeln!(output, "quit")
                                        .and_then(|_| output.flush())
                                        .is_err()
                                    {
                                        return;
                                    }
                                }
                                cx.quit();
                            })),
                    ),
                );
            if self.dirty() {
                content = content.child(
                    div()
                        .mt_3()
                        .text_color(p.error)
                        .child("Save or discard Settings changes before starting practice."),
                );
            }
        }
        let _ = LogicalKey::CapsLock;
        content.into_any_element()
    }
}
