use std::time::Duration;

use cpui::{App, Appearance, Color, IconName, Rect, Sizing, Ui};

use crate::i18n::Strings;
use crate::model::{
    Account, AppearancePref, CountdownStatus, PRESET_DURATIONS, StoreData, combine_dhm,
    format_countdown, format_cycle, format_elapsed, format_reset_clock, ms_until_next_second,
    now_unix_ms, split_dhm,
};
use crate::store;

pub const ACCENT_HEX: u32 = 0x4F46E5;
const COLOR_WHITE: Color = Color::hex(0xFFFFFF);
const COLOR_READY: Color = Color::hex(0x10B981);
const COLOR_SOON: Color = Color::hex(0xF59E0B);
const COLOR_COUNTING_LIGHT: Color = Color::hex(ACCENT_HEX);
const COLOR_COUNTING_DARK: Color = Color::hex(0x818CF8);
const COLOR_DANGER: Color = Color::hex(0xEF4444);

fn counting_color(ui: &Ui<'_>) -> Color {
    if ui.theme().is_dark() {
        COLOR_COUNTING_DARK
    } else {
        COLOR_COUNTING_LIGHT
    }
}

/// Tracks whether the inline form is creating a new account or editing an existing one.
#[derive(Debug, Clone, PartialEq, Eq)]
enum EditorMode {
    Closed,
    Add,
    Edit { id: String },
}

/// Undo record for the most recently deleted account.
struct DeletedEntry {
    account: Account,
    expires_at_ms: i64,
}

/// Short transient status message rendered inline above the account list.
struct Banner {
    text: String,
    is_error: bool,
    expires_at_ms: i64,
}

pub struct ResetTickApp {
    strings: Strings,
    store: StoreData,
    editor: EditorMode,
    form_name: String,
    form_days: u32,
    form_hours: u32,
    form_minutes: u32,
    form_update_time: bool,
    form_error: Option<String>,
    last_ready_mask: Vec<String>,
    deleted: Option<DeletedEntry>,
    banner: Option<Banner>,
    applied_appearance: Option<AppearancePref>,
}

impl ResetTickApp {
    pub fn new() -> Self {
        let store = store::load();
        let now = now_unix_ms();
        let last_ready_mask = store.ready_mask(now);
        Self {
            strings: Strings::detect(),
            store,
            editor: EditorMode::Closed,
            form_name: String::new(),
            form_days: 0,
            form_hours: 5,
            form_minutes: 0,
            form_update_time: true,
            form_error: None,
            last_ready_mask,
            deleted: None,
            banner: None,
            applied_appearance: None,
        }
    }

    fn open_add(&mut self) {
        self.editor = EditorMode::Add;
        self.form_name.clear();
        self.form_days = 0;
        self.form_hours = 5;
        self.form_minutes = 0;
        self.form_update_time = true;
        self.form_error = None;
    }

    fn open_edit(&mut self, account: &Account, now_ms: i64) {
        let rem_secs = (account.remaining_ms(now_ms).max(0) as u64) / 1_000;
        let base_secs = if rem_secs >= 60 {
            rem_secs
        } else {
            account.cycle_secs
        };
        let (d, h, m) = split_dhm(base_secs);
        self.editor = EditorMode::Edit {
            id: account.id.clone(),
        };
        self.form_name = account.name.clone();
        self.form_days = d;
        self.form_hours = h;
        self.form_minutes = m;
        self.form_update_time = false;
        self.form_error = None;
    }

    fn close_editor(&mut self) {
        self.editor = EditorMode::Closed;
        self.form_error = None;
    }

    fn show_banner(&mut self, text: impl Into<String>, is_error: bool, now_ms: i64) {
        self.banner = Some(Banner {
            text: text.into(),
            is_error,
            expires_at_ms: now_ms + 3_500,
        });
    }

    fn persist(&mut self, now_ms: i64) {
        self.last_ready_mask = self.store.ready_mask(now_ms);
        if let Err(err) = store::save(&self.store) {
            self.show_banner(err, true, now_ms);
        }
    }

    fn submit_editor(&mut self, now_ms: i64) {
        let trimmed = self.form_name.trim().to_string();
        if trimmed.is_empty() {
            self.form_error = Some(self.strings.invalid_name.to_string());
            return;
        }
        let duration_secs = combine_dhm(self.form_days, self.form_hours, self.form_minutes);
        let needs_duration = matches!(self.editor, EditorMode::Add) || self.form_update_time;
        if needs_duration && duration_secs < 60 {
            self.form_error = Some(self.strings.invalid_duration.to_string());
            return;
        }

        match self.editor.clone() {
            EditorMode::Closed => return,
            EditorMode::Add => {
                self.store.add_account(trimmed, duration_secs, now_ms);
            }
            EditorMode::Edit { id } => {
                let maybe_secs = self.form_update_time.then_some(duration_secs);
                self.store.update_account(&id, trimmed, maybe_secs, now_ms);
            }
        }
        self.persist(now_ms);
        self.show_banner(self.strings.saved_toast, false, now_ms);
        self.close_editor();
    }

    fn apply_appearance_if_needed(&mut self, ui: &mut Ui<'_>) {
        if self.applied_appearance == Some(self.store.appearance) {
            return;
        }
        let appearance = match self.store.appearance {
            AppearancePref::System => Appearance::System,
            AppearancePref::Light => Appearance::Light,
            AppearancePref::Dark => Appearance::Dark,
        };
        ui.set_appearance(appearance);
        self.applied_appearance = Some(self.store.appearance);
    }

    fn theme_label(&self) -> &'static str {
        match self.store.appearance {
            AppearancePref::System => self.strings.theme_system,
            AppearancePref::Light => self.strings.theme_light,
            AppearancePref::Dark => self.strings.theme_dark,
        }
    }

    fn theme_icon(&self) -> IconName {
        match self.store.appearance {
            AppearancePref::System => IconName::Monitor,
            AppearancePref::Light => IconName::Sun,
            AppearancePref::Dark => IconName::Moon,
        }
    }

    fn render_header(&mut self, ui: &mut Ui<'_>, now_ms: i64) {
        let s = self.strings;
        ui.row().w_fill().items_center().gap(10).children(|ui| {
            // Brand timer glyph drawn cleanly with vector canvas primitives.
            ui.canvas(36, 36).paint(|p| {
                let (w, h) = p.size();
                let cx = w * 0.5;
                let cy = h * 0.5;
                p.rounded(Rect::new(0.0, 0.0, w, h), 10.0, COLOR_COUNTING_LIGHT);
                p.circle((cx, cy), 10.0, 2.2, COLOR_WHITE);
                p.line((cx, cy), (cx, cy - 5.5), 2.2, COLOR_WHITE);
                p.line((cx, cy), (cx + 4.4, cy + 2.5), 2.2, COLOR_WHITE);
            });

            ui.column().gap(1).children(|ui| {
                ui.title("ResetTick");
                ui.text(s.subtitle).text_size(11).muted();
            });

            ui.spacer();

            if ui
                .button(self.theme_label())
                .small()
                .ghost()
                .icon(self.theme_icon())
                .clicked()
            {
                self.store.appearance = self.store.appearance.next();
                self.applied_appearance = None;
                self.store.updated_at_ms = now_ms;
                self.persist(now_ms);
            }

            let is_add_open = matches!(self.editor, EditorMode::Add);
            if ui
                .button(s.add_account)
                .small()
                .primary()
                .icon(IconName::Plus)
                .clicked()
            {
                if is_add_open {
                    self.close_editor();
                } else {
                    self.open_add();
                }
            }
        });
    }

    fn render_summary(&self, ui: &mut Ui<'_>, now_ms: i64) {
        let s = self.strings;
        let total = self.store.accounts.len();
        let ready = self.store.ready_count(now_ms);
        let next_text = self
            .store
            .next_reset_ms(now_ms)
            .map(format_countdown)
            .unwrap_or_else(|| s.none_label.to_string());

        let accent = counting_color(ui);
        ui.row().w_fill().gap(8).children(|ui| {
            summary_pill(ui, s.total_label, format!("{total}"), None);
            summary_pill(
                ui,
                s.ready_label,
                format!("{ready}"),
                (ready > 0).then_some(COLOR_READY),
            );
            summary_pill(ui, s.next_label, next_text, Some(accent));
        });
    }

    fn render_editor(&mut self, ui: &mut Ui<'_>, now_ms: i64) {
        if matches!(self.editor, EditorMode::Closed) {
            return;
        }
        let s = self.strings;
        let is_edit = matches!(self.editor, EditorMode::Edit { .. });
        let heading = if is_edit {
            s.edit_account
        } else {
            s.add_account
        };
        let duration_secs = combine_dhm(self.form_days, self.form_hours, self.form_minutes);

        let accent = counting_color(ui);
        ui.card()
            .w_fill()
            .p(14)
            .gap(12)
            .border(1.5, accent.alpha(0.55))
            .children(|ui| {
                ui.row().w_fill().items_center().children(|ui| {
                    ui.heading(heading);
                    ui.spacer();
                    if ui
                        .button(s.cancel)
                        .small()
                        .ghost()
                        .icon(IconName::Close)
                        .icon_only()
                        .clicked()
                    {
                        self.close_editor();
                        return;
                    }
                });

                // Account name field.
                let mut enter_submit = false;
                ui.column().w_fill().gap(5).children(|ui| {
                    ui.text(s.account_name).text_sm().muted();
                    let resp = ui
                        .text_input(&mut self.form_name)
                        .w_fill()
                        .placeholder(s.account_name_placeholder);
                    if resp.submitted() {
                        enter_submit = true;
                    }
                });

                // When editing, let user choose rename-only vs resetting the remaining countdown.
                if is_edit {
                    ui.checkbox(&mut self.form_update_time, s.update_remaining_time);
                    if !self.form_update_time {
                        ui.text(s.keep_current_time).text_size(11).muted();
                    }
                }

                if !is_edit || self.form_update_time {
                    // Quick duration presets.
                    ui.column().w_fill().gap(6).children(|ui| {
                        ui.text(s.quick_presets).text_sm().muted();
                        ui.flow().w_fill().gap(6).children(|ui| {
                            for &(secs, label) in PRESET_DURATIONS {
                                let active = duration_secs == secs;
                                let btn = ui.button(label).small();
                                let clicked = if active {
                                    btn.primary().clicked()
                                } else {
                                    btn.outline().clicked()
                                };
                                if clicked {
                                    let (d, h, m) = split_dhm(secs);
                                    self.form_days = d;
                                    self.form_hours = h;
                                    self.form_minutes = m;
                                    self.form_error = None;
                                }
                            }
                        });
                    });

                    // Custom D / H / M inputs (stacked rows so steppers stay spacious on narrow phones).
                    ui.column().w_fill().gap(6).children(|ui| {
                        ui.text(s.remaining_time).text_sm().muted();
                        dhm_stepper(ui, s.days, &mut self.form_days, 0, 3650);
                        dhm_stepper(ui, s.hours, &mut self.form_hours, 0, 23);
                        dhm_stepper(ui, s.minutes, &mut self.form_minutes, 0, 59);
                    });

                    if duration_secs >= 60 {
                        let target_ms = now_ms.saturating_add((duration_secs as i64) * 1_000);
                        let target_str = format_reset_clock(target_ms, now_ms, s.zh);
                        ui.text(format_args!(
                            "{}: {} ({})",
                            s.will_reset_at,
                            target_str,
                            format_cycle(duration_secs)
                        ))
                        .text_size(12)
                        .text_color(accent);
                    }
                }

                if let Some(err) = &self.form_error {
                    ui.text(err.as_str()).text_size(12).text_color(COLOR_DANGER);
                }

                ui.row().w_fill().justify_end().gap(8).children(|ui| {
                    if ui.button(s.cancel).small().outline().clicked() {
                        self.close_editor();
                        return;
                    }
                    let label = if is_edit {
                        s.save_changes
                    } else {
                        s.start_countdown
                    };
                    if ui.button(label).small().primary().clicked() || enter_submit {
                        self.submit_editor(now_ms);
                    }
                });
            });
    }

    fn render_accounts(&mut self, ui: &mut Ui<'_>, now_ms: i64) {
        let s = self.strings;
        if self.store.accounts.is_empty() {
            ui.card().w_fill().p(24).gap(12).items_center().children(|ui| {
                ui.empty(s.empty_title)
                    .icon(IconName::Timer)
                    .description(s.empty_desc)
                    .children(|ui| {
                        if matches!(self.editor, EditorMode::Closed)
                            && ui
                                .button(s.add_account)
                                .primary()
                                .icon(IconName::Plus)
                                .clicked()
                        {
                            self.open_add();
                        }
                    });
            });
            return;
        }

        let mut action_restart: Option<String> = None;
        let mut action_edit: Option<Account> = None;
        let mut action_delete: Option<String> = None;

        let counting = counting_color(ui);
        ui.column().w_fill().gap(10).children(|ui| {
            for account in &self.store.accounts {
                ui.key(&account.id, |ui| {
                    let rem_ms = account.remaining_ms(now_ms);
                    let status = account.status(now_ms);
                    let progress = account.bar_progress(now_ms) as f32;
                    let (accent, badge_text) = match status {
                        CountdownStatus::Ready => (COLOR_READY, s.ready_badge),
                        CountdownStatus::Soon => (COLOR_SOON, s.soon_badge),
                        CountdownStatus::Counting => (counting, s.counting_badge),
                    };

                    let is_editing_this = matches!(
                        &self.editor,
                        EditorMode::Edit { id } if id == &account.id
                    );

                    ui.card()
                        .w_fill()
                        .p(14)
                        .gap(10)
                        .when(is_editing_this, |c| c.border(1.5, counting))
                        .children(|ui| {
                            // Title + Cycle + Status badge.
                            ui.row().w_fill().items_center().gap(8).children(|ui| {
                                ui.canvas(8, 8).paint(|p| {
                                    p.rounded(Rect::new(0.0, 0.0, 8.0, 8.0), 4.0, accent);
                                });
                                ui.text(account.name.as_str()).font_semibold().truncate();
                                ui.spacer();
                                ui.text(format_args!(
                                    "{} {}",
                                    s.cycle_prefix,
                                    format_cycle(account.cycle_secs)
                                ))
                                .text_size(11)
                                .muted();
                                let badge = ui.badge(badge_text);
                                match status {
                                    CountdownStatus::Ready => {
                                        badge.success();
                                    }
                                    CountdownStatus::Soon => {
                                        badge.warning();
                                    }
                                    CountdownStatus::Counting => {
                                        badge.primary();
                                    }
                                }
                            });

                            // Countdown value + wall-clock reset time.
                            ui.row().w_fill().items_baseline().gap(8).children(|ui| {
                                let main_text = if status == CountdownStatus::Ready {
                                    s.ready_badge.to_string()
                                } else {
                                    format_countdown(rem_ms)
                                };
                                ui.text(main_text)
                                    .text_size(24)
                                    .font_bold()
                                    .tabular_nums(true)
                                    .text_color(accent);
                                ui.spacer();

                                let clock_note = if status == CountdownStatus::Ready {
                                    format!(
                                        "{} {}",
                                        s.overdue_by,
                                        format_elapsed(-rem_ms, s.zh)
                                    )
                                } else if s.zh {
                                    format!(
                                        "{} {}",
                                        format_reset_clock(account.reset_at_ms, now_ms, true),
                                        s.resets_at
                                    )
                                } else {
                                    format!(
                                        "{} {}",
                                        s.resets_at,
                                        format_reset_clock(account.reset_at_ms, now_ms, false)
                                    )
                                };
                                ui.text(clock_note).text_size(11).muted();
                            });

                            // Crisp rounded progress bar.
                            ui.canvas(Sizing::FILL, 6).paint(|p| {
                                let (w, h) = p.size();
                                let track = if p.theme().is_dark() {
                                    COLOR_WHITE.alpha(0.12)
                                } else {
                                    Color::hex(0x000000).alpha(0.08)
                                };
                                p.rounded(Rect::new(0.0, 0.0, w, h), 3.0, track);
                                let fill_w = (w * progress.clamp(0.0, 1.0)).max(6.0_f32.min(w));
                                p.rounded(Rect::new(0.0, 0.0, fill_w, h), 3.0, accent);
                            });

                            // Action row.
                            ui.row().w_fill().justify_end().gap(6).children(|ui| {
                                let reset_btn = ui
                                    .button(s.reset_cycle)
                                    .small()
                                    .icon(IconName::RotateCcw);
                                let reset_clicked = if status == CountdownStatus::Ready {
                                    reset_btn.primary().clicked()
                                } else {
                                    reset_btn.outline().clicked()
                                };
                                if reset_clicked {
                                    action_restart = Some(account.id.clone());
                                }
                                if ui
                                    .button(s.edit)
                                    .small()
                                    .ghost()
                                    .icon(IconName::Edit)
                                    .clicked()
                                {
                                    action_edit = Some(account.clone());
                                }
                                if ui
                                    .button(s.delete)
                                    .small()
                                    .ghost()
                                    .icon(IconName::Trash)
                                    .clicked()
                                {
                                    action_delete = Some(account.id.clone());
                                }
                            });
                        });
                });
            }
        });

        if let Some(id) = action_restart
            && self.store.restart_account(&id, now_ms)
        {
            self.persist(now_ms);
            self.show_banner(self.strings.restarted_toast, false, now_ms);
        }
        if let Some(account) = action_edit {
            self.open_edit(&account, now_ms);
        }
        if let Some(id) = action_delete {
            if matches!(&self.editor, EditorMode::Edit { id: eid } if eid == &id) {
                self.close_editor();
            }
            if let Some(removed) = self.store.remove_account(&id, now_ms) {
                let name = removed.name.clone();
                self.deleted = Some(DeletedEntry {
                    account: removed,
                    expires_at_ms: now_ms + 8_000,
                });
                self.persist(now_ms);
                self.show_banner(
                    format!("{} {}", self.strings.deleted_prefix, name),
                    false,
                    now_ms,
                );
            }
        }
    }

    fn render_notifications(&mut self, ui: &mut Ui<'_>, now_ms: i64) {
        if let Some(entry) = &self.deleted
            && now_ms >= entry.expires_at_ms
        {
            self.deleted = None;
        }
        if let Some(b) = &self.banner
            && now_ms >= b.expires_at_ms
        {
            self.banner = None;
        }

        let mut undo_clicked = false;
        if let Some(entry) = &self.deleted {
            ui.card().w_fill().px(12).py(8).children(|ui| {
                ui.row().w_fill().items_center().gap(8).children(|ui| {
                    ui.text(format_args!(
                        "{}: {}",
                        self.strings.deleted_prefix, entry.account.name
                    ))
                    .text_sm();
                    ui.spacer();
                    if ui.button(self.strings.undo).small().primary().clicked() {
                        undo_clicked = true;
                    }
                });
            });
        } else if let Some(b) = &self.banner {
            let color = if b.is_error {
                COLOR_DANGER
            } else {
                COLOR_READY
            };
            ui.card().w_fill().px(12).py(8).children(|ui| {
                ui.text(b.text.as_str()).text_sm().text_color(color);
            });
        }

        if undo_clicked && let Some(entry) = self.deleted.take() {
            self.store.restore_account(entry.account, now_ms);
            self.persist(now_ms);
            self.show_banner(self.strings.saved_toast, false, now_ms);
        }
    }
}

impl Default for ResetTickApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for ResetTickApp {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        self.apply_appearance_if_needed(ui);
        let now_ms = now_unix_ms();

        // Notify native widgets once if an account crossed from counting -> ready while open.
        let ready_mask = self.store.ready_mask(now_ms);
        if ready_mask != self.last_ready_mask {
            self.last_ready_mask = ready_mask;
            store::notify_widgets();
        }

        ui.column().fill().p(16).gap(12).children(|ui| {
            self.render_header(ui, now_ms);
            self.render_summary(ui, now_ms);
            self.render_notifications(ui, now_ms);

            ui.scroll().fill().children(|ui| {
                ui.column().w_fill().gap(12).children(|ui| {
                    self.render_editor(ui, now_ms);
                    self.render_accounts(ui, now_ms);
                });
            });

            ui.text(self.strings.footer_hint).text_size(11).muted();
        });

        // Tick once per wall-clock second to keep CPU near zero when idle.
        ui.request_repaint_after(Duration::from_millis(ms_until_next_second(now_ms)));
    }
}

fn summary_pill(ui: &mut Ui<'_>, label: &str, value: String, value_color: Option<Color>) {
    ui.card().w_fill().px(12).py(8).gap(2).children(|ui| {
        ui.text(label).text_size(11).muted();
        let text = ui.text(value).font_bold().tabular_nums(true);
        if let Some(c) = value_color {
            text.text_color(c);
        }
    });
}

fn dhm_stepper(ui: &mut Ui<'_>, label: &str, value: &mut u32, min: u32, max: u32) {
    ui.row().w_fill().items_center().gap(10).children(|ui| {
        ui.text(label).text_sm().muted().w(56);
        ui.number_input(value, min..=max).w_fill().steppers_around();
    });
}
