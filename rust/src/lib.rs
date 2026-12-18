//! Micro Break: a lightweight break reminder for OpenIDEA.
//!
//! The plugin is background-only: it schedules a host timer, shows a native
//! notification when a care item is due, and keeps a small status bar item.
//! There is no web view and no network capability.

use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

use openidea_plugin::host;
use openidea_plugin::{
    register_plugin, Context, Error, Event, EventKind, Invocation, LogLevel, NotificationAction,
    NotificationLevel, Plugin, Project, StatusItem, StatusMenuEntry,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

const STORAGE_KEY: &str = "microbreak.state.v1";
const TIMER_TICK: &str = "tick";
const TIMER_BREAK_END: &str = "break-end";
const STATUS_ID: &str = "microbreak";

// ---------------------------------------------------------------------------
// care items and settings
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Care {
    Eyes,
    Neck,
    Back,
    Long,
    Wrist,
}

impl Care {
    fn key(self) -> &'static str {
        match self {
            Self::Eyes => "eyes",
            Self::Neck => "neck",
            Self::Back => "back",
            Self::Long => "long",
            Self::Wrist => "wrist",
        }
    }

    fn instruction(self, zh: bool) -> &'static str {
        match (self, zh) {
            (Self::Eyes, true) => "眼睛：看向 6 米外 20 秒（20-20-20 法则），顺便多眨几下眼。",
            (Self::Eyes, false) => "Eyes: look 20 feet away for 20 seconds (20-20-20), and blink a few times.",
            (Self::Neck, true) => "颈肩：缓慢转头、侧屈，各保持 15–30 秒，不要用力过猛。",
            (Self::Neck, false) => {
                "Neck & shoulders: slowly turn and tilt your head, 15–30 seconds each; never force it."
            }
            (Self::Back, true) => "腰背：站起来走 2 分钟，做几次腰背伸展。",
            (Self::Back, false) => "Lower back: stand up and walk for 2 minutes; add a couple of back extensions.",
            (Self::Long, true) => "长时间休息：离开屏幕 10 分钟，走动一下。",
            (Self::Long, false) => "Long break: leave the screen for 10 minutes and move around.",
            (Self::Wrist, true) => "手腕：伸展前臂和手腕 20 秒。",
            (Self::Wrist, false) => "Wrists: stretch your forearms and wrists for 20 seconds.",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Item {
    care: Care,
    enabled: bool,
    /// Seconds between reminders.
    interval_sec: u64,
    /// Seconds the break should take.
    duration_sec: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Settings {
    items: Vec<Item>,
    snooze_min: u64,
    /// `true` when "reset" is chosen; otherwise the smart resume/reset policy.
    reset_on_start: bool,
}

impl Settings {
    fn from_get(get: impl Fn(&str) -> Option<Value>) -> Self {
        let boolean = |key: &str, fallback: bool| get(key).and_then(|v| v.as_bool()).unwrap_or(fallback);
        let number = |key: &str, fallback: u64| get(key).and_then(|v| v.as_u64()).unwrap_or(fallback);

        let items = vec![
            Item {
                care: Care::Eyes,
                enabled: boolean("eyesEnabled", true),
                interval_sec: clamp(number("eyesInterval", 20), 1, 240) * 60,
                duration_sec: clamp(number("eyesDuration", 20), 5, 300),
            },
            Item {
                care: Care::Neck,
                enabled: boolean("neckEnabled", true),
                interval_sec: clamp(number("neckInterval", 30), 1, 240) * 60,
                duration_sec: clamp(number("neckDuration", 30), 5, 300),
            },
            Item {
                care: Care::Back,
                enabled: boolean("backEnabled", true),
                interval_sec: clamp(number("backInterval", 30), 1, 240) * 60,
                duration_sec: clamp(number("backDuration", 120), 30, 600),
            },
            Item {
                care: Care::Long,
                enabled: boolean("longEnabled", false),
                interval_sec: clamp(number("longInterval", 120), 30, 480) * 60,
                duration_sec: clamp(number("longDuration", 600), 60, 1200),
            },
            Item {
                care: Care::Wrist,
                enabled: boolean("wristEnabled", false),
                interval_sec: clamp(number("wristInterval", 45), 10, 240) * 60,
                duration_sec: clamp(number("wristDuration", 20), 5, 120),
            },
        ];
        let reset_on_start = get("restartPolicy").and_then(|v| v.as_str().map(str::to_owned)).as_deref() == Some("reset");
        Self { items, snooze_min: clamp(number("snoozeMinutes", 5), 1, 60), reset_on_start }
    }

    fn load() -> Self {
        Self::from_get(|key| host::setting(key).and_then(|raw| serde_json::from_str::<Value>(&raw).ok()))
    }

    fn item(&self, care: Care) -> Option<&Item> {
        self.items.iter().find(|item| item.care == care)
    }

    fn enabled(&self) -> impl Iterator<Item = &Item> {
        self.items.iter().filter(|item| item.enabled)
    }

    fn next_due(&self, state: &Persisted) -> Option<(Care, u64)> {
        self.enabled()
            .filter_map(|item| state.next_due.get(item.care.key()).map(|due| (item.care, *due)))
            .min_by_key(|(_, due)| *due)
    }
}

fn clamp(value: u64, min: u64, max: u64) -> u64 {
    value.max(min).min(max)
}

// ---------------------------------------------------------------------------
// persisted state
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Persisted {
    /// Care item key -> Unix milliseconds of the next reminder.
    #[serde(default)]
    next_due: BTreeMap<String, u64>,
    /// Set by "not today": pause until this Unix millisecond time.
    #[serde(default)]
    disabled_until: Option<u64>,
    /// Set by the status bar click.
    #[serde(default)]
    paused: bool,
    /// Care items of the last notification, persisted so a click that wakes a
    /// reclaimed instance still snoozes those items from the click time.
    #[serde(default)]
    pending: Vec<String>,
    /// Unix milliseconds when the last reminder was shown and has not been
    /// answered yet. While set, new reminders are suppressed so notification
    /// balloons never pile up.
    #[serde(default)]
    unacked_since: Option<u64>,
}

// ---------------------------------------------------------------------------
// plugin
// ---------------------------------------------------------------------------

#[derive(Default)]
pub struct MicroBreak {
    /// Duration of the break started from the notification.
    pending_break_sec: u64,
    /// Project of the most recently focused window. Reminders are routed there so a
    /// multi-window setup does not pop them in an unrelated project.
    last_project: Option<Project>,
}

impl MicroBreak {
    fn state(&self) -> Persisted {
        host::storage::get(STORAGE_KEY)
            .ok()
            .flatten()
            .and_then(|raw| serde_json::from_str::<Persisted>(&raw).ok())
            .unwrap_or_default()
    }

    fn save(&self, state: &Persisted) {
        if let Ok(raw) = serde_json::to_string(state) {
            if let Err(error) = host::storage::set(STORAGE_KEY, &raw) {
                log(&format!("save state: {error}"));
            }
        }
    }

    fn schedule_next(&self, state: &Persisted, settings: &Settings) {
        let now = now_ms();
        if let Some(until) = state.disabled_until.filter(|until| *until > now) {
            let delay = (until - now).min(24 * 60 * 60 * 1000).max(250) as u32;
            let _ = host::schedule(TIMER_TICK, delay);
            let mins = (until - now + 59_999) / 60_000;
            let tip = if mins >= 24 * 60 {
                t("今天不再提醒，明天自动恢复", "Not today; resumes tomorrow").to_string()
            } else if is_zh() {
                format!("{mins} 分钟后自动恢复")
            } else {
                format!("Resumes in {mins} min")
            };
            self.set_status(t("已暂停", "Paused"), &tip);
            return;
        }
        if state.paused {
            let _ = host::cancel_schedule(TIMER_TICK);
            self.set_status(t("已暂停", "Paused"), t("点击继续", "Click to resume"));
            return;
        }
        match settings.next_due(state) {
            None => {
                let _ = host::cancel_schedule(TIMER_TICK);
                self.set_status(t("已暂停", "Paused"), t("没有启用的提醒", "No reminders enabled"));
            }
            Some((_, due)) => {
                let delay = due.saturating_sub(now);
                if delay <= 1_000 {
                    let _ = host::schedule(TIMER_TICK, 250);
                    self.set_status(t("该休息了", "Break now"), t("该休息一下了", "Time for a micro break"));
                } else {
                    let wake = delay.min(60_000).max(250) as u32;
                    let _ = host::schedule(TIMER_TICK, wake);
                    let mins = (delay + 59_999) / 60_000;
                    let (text, tip) = if is_zh() {
                        (format!("休息 {mins}分"), format!("下次休息：{mins} 分钟后"))
                    } else {
                        (format!("Break {mins}m"), format!("Next break in {mins} min"))
                    };
                    self.set_status(&text, &tip);
                }
            }
        }
    }

    fn set_status(&self, text: &str, tooltip: &str) {
        let item = StatusItem {
            text: text.to_string(),
            tooltip: Some(tooltip.to_string()),
            command: None,
        };
        if let Err(error) = host::set_status_item_menu(STATUS_ID, &item, &self.status_menu()) {
            log(&format!("status menu: {error}"));
            host::set_status_item(STATUS_ID, &item);
        }
    }

    /// Shows a notification in the project window the user last worked in. Falls back to the
    /// global notification only when no window has been seen yet or that project has closed.
    fn notify_user(&mut self, title: &str, body: &str, actions: &[NotificationAction]) {
        if let Some(project) = self.last_project.take() {
            match project.notify(NotificationLevel::Info, title, body, actions) {
                Ok(()) => {
                    self.last_project = Some(project);
                    return;
                }
                Err(error) => log(&format!("notify project: {error}")),
            }
        }
        if let Err(error) = host::notify_with_actions(NotificationLevel::Info, title, body, actions) {
            log(&format!("notify: {error}"));
        }
    }

    /// Drops the pending items and treats the outstanding reminder as seen.
    fn clear_pending(state: &mut Persisted) {
        state.pending.clear();
        state.unacked_since = None;
    }

    /// Returning to the editor (focus, open, save, or a plugin command) counts
    /// as seeing the outstanding reminder, so later reminders can show again.
    /// `pending` stays for a late "snooze" click on the still-visible balloon.
    fn note_activity(&mut self) {
        let mut state = self.state();
        if state.unacked_since.take().is_some() {
            self.save(&state);
        }
    }

    fn reset_missing(&self, state: &mut Persisted, settings: &Settings, now: u64) {
        for item in settings.enabled() {
            let due = state.next_due.get(item.care.key()).copied();
            let reset = due.is_none() || settings.reset_on_start || due.is_some_and(|due| due <= now);
            if reset {
                state.next_due.insert(item.care.key().to_string(), now + item.interval_sec * 1000);
            }
        }
    }

    /// Keeps every enabled item within one interval of `now`, so shortening an interval in
    /// the settings page takes effect immediately instead of waiting out the old deadline.
    fn clamp_due(&self, state: &mut Persisted, settings: &Settings, now: u64) {
        for item in settings.enabled() {
            let max = now + item.interval_sec * 1000;
            match state.next_due.get_mut(item.care.key()) {
                Some(due) if *due > max => *due = max,
                Some(_) => {}
                None => {
                    state.next_due.insert(item.care.key().to_string(), max);
                }
            }
        }
    }

    fn on_tick(&mut self) {
        let settings = Settings::load();
        let mut state = self.state();
        let now = now_ms();

        self.clamp_due(&mut state, &settings, now);

        if state.paused || state.disabled_until.is_some_and(|until| until > now) {
            self.schedule_next(&state, &settings);
            return;
        }

        let due: Vec<Care> = settings
            .enabled()
            .filter(|item| {
                state
                    .next_due
                    .get(item.care.key())
                    .is_some_and(|due| *due <= now + 1_000)
            })
            .map(|item| item.care)
            .collect();

        if due.is_empty() {
            self.schedule_next(&state, &settings);
            return;
        }

        if state.unacked_since.is_some() {
            // The previous reminder is still unanswered: advance the schedule
            // but do not stack another balloon on top of it.
            for care in &due {
                if let Some(item) = settings.item(*care) {
                    state.next_due.insert(care.key().to_string(), now + item.interval_sec * 1000);
                }
            }
            self.save(&state);
            self.schedule_next(&state, &settings);
            return;
        }

        state.pending = due.iter().map(|care| care.key().to_string()).collect();
        state.unacked_since = Some(now);
        self.pending_break_sec = due
            .iter()
            .filter_map(|care| settings.item(*care))
            .map(|item| item.duration_sec)
            .max()
            .unwrap_or(20);

        let zh = is_zh();
        let mut lines = Vec::with_capacity(due.len());
        for care in &due {
            lines.push(format!("• {}", care.instruction(zh)));
        }
        let body = lines.join("\n");
        let snooze = settings.snooze_min;
        let actions = vec![
            NotificationAction::new(t("开始休息", "Start break"), "take-break"),
            NotificationAction::new(
                &if zh {
                    format!("延后 {snooze} 分钟")
                } else {
                    format!("Snooze {snooze} min")
                },
                "snooze",
            )
            .argument("notification"),
            // A harmless third choice: the host puts its "don't show again" link
            // after the buttons, so this keeps a stray click away from it.
            NotificationAction::new(t("知道了", "Got it"), "ack"),
        ];
        self.notify_user(t("该休息一下了", "Time for a micro break"), &body, &actions);

        for care in &due {
            if let Some(item) = settings.item(*care) {
                state
                    .next_due
                    .insert(care.key().to_string(), now + item.interval_sec * 1000);
            }
        }
        self.save(&state);
        self.schedule_next(&state, &settings);
    }

    fn start_break(&mut self) {
        let mut state = self.state();
        Self::clear_pending(&mut state);
        self.save(&state);
        let settings = Settings::load();
        let seconds = if self.pending_break_sec > 0 {
            self.pending_break_sec
        } else {
            settings.enabled().map(|item| item.duration_sec).max().unwrap_or(20)
        };
        let _ = host::schedule(TIMER_BREAK_END, (seconds * 1000).clamp(250, 86_400_000) as u32);
        let body = if is_zh() {
            format!("休息 {seconds} 秒：看向远处，或起身活动一下。")
        } else {
            format!("Rest for {seconds} seconds: look away, or stand up and move.")
        };
        self.set_status(t("休息中", "On break"), &body);
    }

    fn on_break_end(&mut self) {
        self.pending_break_sec = 0;
        self.notify_user(
            t("休息结束", "Break over"),
            t("继续工作吧，下一次提醒会照常进行。", "Back to work; the next reminder is still scheduled."),
            &[],
        );
        let settings = Settings::load();
        let mut state = self.state();
        Self::clear_pending(&mut state);
        self.save(&state);
        self.schedule_next(&state, &settings);
    }

    fn snooze(&mut self, from_notification: bool) {
        let settings = Settings::load();
        let mut state = self.state();
        let now = now_ms();
        let delay = settings.snooze_min * 60 * 1000;
        if from_notification && !state.pending.is_empty() {
            // Notification action: these items were just due and their regular
            // deadline was already advanced by on_tick — snooze from now.
            for key in std::mem::take(&mut state.pending) {
                state.next_due.insert(key, now + delay);
            }
        } else {
            // Menu action: delay each enabled item from its own deadline,
            // leaving the relative schedule intact.
            for item in settings.enabled() {
                let due = state
                    .next_due
                    .get(item.care.key())
                    .copied()
                    .unwrap_or(now + item.interval_sec * 1000);
                state.next_due.insert(item.care.key().to_string(), due.max(now) + delay);
            }
        }
        Self::clear_pending(&mut state);
        self.save(&state);
        self.schedule_next(&state, &settings);
    }

    fn ack(&mut self) {
        let mut state = self.state();
        if !state.pending.is_empty() || state.unacked_since.is_some() {
            Self::clear_pending(&mut state);
            self.save(&state);
        }
    }

    fn pause_hour(&mut self) {
        let mut state = self.state();
        state.disabled_until = Some(now_ms() + 60 * 60 * 1000);
        state.paused = false;
        Self::clear_pending(&mut state);
        self.save(&state);
        let _ = host::cancel_schedule(TIMER_BREAK_END);
        // schedule_next keeps a tick armed for the expiry, so reminders resume
        // even if the user never focuses an editor or opens a file again.
        let settings = Settings::load();
        self.schedule_next(&state, &settings);
    }

    fn disable_today(&mut self) {
        let mut state = self.state();
        state.disabled_until = Some(now_ms() + 24 * 60 * 60 * 1000);
        state.paused = false;
        Self::clear_pending(&mut state);
        self.save(&state);
        let _ = host::cancel_schedule(TIMER_BREAK_END);
        let settings = Settings::load();
        self.schedule_next(&state, &settings);
    }

    fn resume(&mut self) {
        let mut state = self.state();
        let now = now_ms();
        state.paused = false;
        state.disabled_until = None;
        Self::clear_pending(&mut state);
        let settings = Settings::load();
        self.reset_missing(&mut state, &settings, now);
        self.save(&state);
        self.schedule_next(&state, &settings);
    }

    fn refresh_status(&self) {
        let settings = Settings::load();
        let state = self.state();
        self.schedule_next(&state, &settings);
    }

    fn on_settings_changed(&mut self) {
        let settings = Settings::load();
        let mut state = self.state();
        let now = now_ms();
        state.unacked_since = None;
        self.reset_missing(&mut state, &settings, now);
        self.clamp_due(&mut state, &settings, now);
        self.save(&state);
        self.schedule_next(&state, &settings);
    }
}

impl Plugin for MicroBreak {
    fn activate(&mut self, _ctx: &Context) -> Result<(), Error> {
        log("activated");
        // Track which project window the user is working in, so reminders go there.
        for kind in [
            EventKind::SettingsChanged,
            EventKind::EditorFocused,
            EventKind::FileOpened,
            EventKind::FileSaved,
            EventKind::ProjectClosed,
        ] {
            if let Err(error) = host::subscribe(kind) {
                log(&format!("subscribe {}: {error}", kind.name()));
            }
        }
        let settings = Settings::load();
        let mut state = self.state();
        let now = now_ms();
        self.reset_missing(&mut state, &settings, now);
        self.clamp_due(&mut state, &settings, now);
        self.save(&state);
        self.schedule_next(&state, &settings);
        Ok(())
    }

    fn deactivate(&mut self) {
        host::remove_status_item(STATUS_ID);
    }

    fn run_command(&mut self, id: &str, ctx: &Invocation, arg: Option<&str>) -> Result<Option<String>, Error> {
        if let Some(project) = ctx.project() {
            self.last_project = Some(project);
        }
        self.note_activity();
        match id {
            "take-break" => self.start_break(),
            "snooze" => self.snooze(arg == Some("notification")),
            "disable-today" => self.disable_today(),
            "pause-hour" => self.pause_hour(),
            "resume" => self.resume(),
            "ack" => self.ack(),
            "open-settings" => {
                let _ = host::open_settings(Some("general"));
            }
            _ => {}
        }
        Ok(None)
    }

    fn handle_events(&mut self, events: &[Event], ctx: &Invocation) {
        for event in events {
            match event {
                Event::EditorFocused(_) | Event::FileOpened(_) => {
                    if let Some(project) = ctx.project() {
                        self.last_project = Some(project);
                    }
                    self.note_activity();
                    // Refresh the status text/menu so a language change shows up as
                    // soon as the user is back in an editor, not only on the next tick.
                    self.refresh_status();
                }
                Event::FileSaved(_) => self.note_activity(),
                Event::ProjectClosed(_) => self.last_project = None,
                Event::Timer(id) if id == TIMER_TICK => self.on_tick(),
                Event::Timer(id) if id == TIMER_BREAK_END => self.on_break_end(),
                Event::Other { kind, .. } if kind == "settings-changed" => self.on_settings_changed(),
                _ => {}
            }
        }
    }
}

register_plugin!(MicroBreak);

// ---------------------------------------------------------------------------
// helpers
// ---------------------------------------------------------------------------

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

fn is_zh() -> bool {
    host::locale().to_ascii_lowercase().starts_with("zh")
}

fn t(zh: &'static str, en: &'static str) -> &'static str {
    if is_zh() { zh } else { en }
}

impl MicroBreak {
    /// The status bar menu: explicit actions instead of a click that silently pauses.
    fn status_menu(&self) -> Vec<StatusMenuEntry> {
        let snooze = Settings::load().snooze_min;
        let snooze_label = if is_zh() {
            format!("延后 {snooze} 分钟")
        } else {
            format!("Snooze {snooze} min")
        };
        let state = self.state();
        let paused = state.paused || state.disabled_until.is_some_and(|until| until > now_ms());
        let mut menu = vec![
            StatusMenuEntry::action(t("开始休息", "Start break"), "take-break"),
            StatusMenuEntry::action(snooze_label, "snooze"),
            StatusMenuEntry::Separator,
        ];
        if paused {
            menu.push(StatusMenuEntry::action(t("恢复提醒", "Resume reminders"), "resume"));
        } else {
            menu.push(StatusMenuEntry::action(t("暂停 1 小时", "Pause for 1 hour"), "pause-hour"));
            menu.push(StatusMenuEntry::action(t("今天不再提醒", "Not today"), "disable-today"));
        }
        menu.push(StatusMenuEntry::Separator);
        menu.push(StatusMenuEntry::action(t("设置", "Settings"), "open-settings"));
        menu
    }
}

fn log(message: &str) {
    host::log(LogLevel::Info, &format!("microbreak: {message}"));
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn settings(values: &[(&str, Value)]) -> Settings {
        Settings::from_get(|key| values.iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone()))
    }

    #[test]
    fn defaults_match_the_researched_schedule() {
        let s = settings(&[]);
        let eyes = s.item(Care::Eyes).unwrap();
        assert!(eyes.enabled);
        assert_eq!(eyes.interval_sec, 20 * 60);
        assert_eq!(eyes.duration_sec, 20);
        let neck = s.item(Care::Neck).unwrap();
        assert_eq!(neck.interval_sec, 30 * 60);
        assert_eq!(neck.duration_sec, 30);
        let back = s.item(Care::Back).unwrap();
        assert_eq!(back.interval_sec, 30 * 60);
        assert_eq!(back.duration_sec, 120);
        assert!(!s.item(Care::Long).unwrap().enabled);
        assert!(!s.item(Care::Wrist).unwrap().enabled);
        assert_eq!(s.snooze_min, 5);
        assert!(!s.reset_on_start);
    }

    #[test]
    fn invalid_settings_are_clamped() {
        let s = settings(&[
            ("eyesInterval", json!(0)),
            ("eyesDuration", json!(0)),
            ("neckInterval", json!(9999)),
            ("snoozeMinutes", json!(0)),
        ]);
        assert_eq!(s.item(Care::Eyes).unwrap().interval_sec, 60);
        assert_eq!(s.item(Care::Eyes).unwrap().duration_sec, 5);
        assert_eq!(s.item(Care::Neck).unwrap().interval_sec, 240 * 60);
        assert_eq!(s.snooze_min, 1);
    }

    #[test]
    fn next_due_picks_the_earliest_enabled_item() {
        let s = settings(&[]);
        let mut state = Persisted::default();
        state.next_due.insert("eyes".into(), 2_000);
        state.next_due.insert("neck".into(), 1_000);
        state.next_due.insert("long".into(), 500); // disabled
        assert_eq!(s.next_due(&state), Some((Care::Neck, 1_000)));
    }

    #[test]
    fn reset_missing_keeps_future_deadlines_and_resets_past_ones() {
        let s = settings(&[]);
        let mut state = Persisted::default();
        state.next_due.insert("eyes".into(), 500);
        state.next_due.insert("neck".into(), 10_000);
        let now = 1_000;
        let plugin = MicroBreak::default();
        plugin.reset_missing(&mut state, &s, now);
        assert_eq!(state.next_due["eyes"], now + 20 * 60 * 1000);
        assert_eq!(state.next_due["neck"], 10_000);
        assert!(state.next_due.contains_key("back"));
        assert!(!state.next_due.contains_key("long"));
    }

    #[test]
    fn timed_pauses_arm_an_expiry_timer() {
        let host = openidea_plugin::mock::MockHost::install();
        let mut plugin = MicroBreak::default();
        let now = now_ms();
        let mut state = Persisted::default();
        state.next_due.insert("eyes".into(), now + 20 * 60 * 1000);
        plugin.save(&state);
        plugin.pause_hour();
        let delay = *host.timers().get(TIMER_TICK).expect("pause-hour must schedule a wakeup");
        assert!((59 * 60 * 1000..=60 * 60 * 1000).contains(&delay), "delay {delay}");

        // Simulate the expiry timer firing: reminders must resume without any
        // editor-focus/file-open/settings event.
        let mut state = plugin.state();
        state.disabled_until = Some(now_ms().saturating_sub(1_000));
        plugin.save(&state);
        plugin.on_tick();
        let resumed = *host.timers().get(TIMER_TICK).expect("reminders must resume after expiry");
        assert!(resumed <= 60_000, "resumed delay {resumed}");

        let host = openidea_plugin::mock::MockHost::install();
        let mut plugin = MicroBreak::default();
        plugin.disable_today();
        let delay = *host.timers().get(TIMER_TICK).expect("not-today must schedule a wakeup");
        assert!(delay >= 23 * 60 * 60 * 1000, "delay {delay}");
    }

    #[test]
    fn snooze_uses_the_notification_items_and_leaves_others_alone() {
        let _host = openidea_plugin::mock::MockHost::install();
        let mut plugin = MicroBreak::default();
        let now = now_ms();
        let mut state = Persisted::default();
        state.next_due.insert("eyes".into(), now.saturating_sub(1_000));
        let neck_due = now + 10 * 60 * 1000;
        state.next_due.insert("neck".into(), neck_due);
        plugin.save(&state);

        plugin.on_tick();
        assert_eq!(plugin.state().pending, vec!["eyes".to_string()]);

        plugin.snooze(true);
        let state = plugin.state();
        let eyes = state.next_due["eyes"];
        assert!(eyes >= now + 5 * 60 * 1000 && eyes <= now + 5 * 60 * 1000 + 5_000, "eyes at {eyes}");
        assert_eq!(state.next_due["neck"], neck_due);
        assert!(state.pending.is_empty());
        assert!(state.unacked_since.is_none());
    }

    #[test]
    fn menu_snooze_ignores_stale_pending_items() {
        let _host = openidea_plugin::mock::MockHost::install();
        let mut plugin = MicroBreak::default();
        let now = now_ms();
        let mut state = Persisted::default();
        state.pending = vec!["eyes".into()];
        state.next_due.insert("eyes".into(), now + 10 * 60 * 1000);
        state.next_due.insert("neck".into(), now + 20 * 60 * 1000);
        plugin.save(&state);

        plugin.snooze(false);
        let state = plugin.state();
        let eyes = state.next_due["eyes"];
        let neck = state.next_due["neck"];
        assert!(eyes >= now + 15 * 60 * 1000 && eyes <= now + 15 * 60 * 1000 + 5_000, "eyes at {eyes}");
        assert!(neck >= now + 25 * 60 * 1000 && neck <= now + 25 * 60 * 1000 + 5_000, "neck at {neck}");
        assert!(state.pending.is_empty());
    }

    #[test]
    fn unacked_reminder_suppresses_new_balloons_until_acknowledged() {
        let host = openidea_plugin::mock::MockHost::install();
        let mut plugin = MicroBreak::default();
        let now = now_ms();
        let mut state = Persisted::default();
        state.next_due.insert("eyes".into(), now.saturating_sub(1_000));
        state.next_due.insert("neck".into(), now + 10 * 60 * 1000);
        plugin.save(&state);

        plugin.on_tick();
        assert_eq!(host.notifications_with_actions().len(), 1);
        assert!(plugin.state().unacked_since.is_some());

        // Another item comes due while the first balloon is still unanswered:
        // the schedule advances, but no second balloon is stacked.
        let mut state = plugin.state();
        state.next_due.insert("neck".into(), now.saturating_sub(1_000));
        plugin.save(&state);
        plugin.on_tick();
        assert_eq!(host.notifications_with_actions().len(), 1, "suppressed while unacked");
        assert!(plugin.state().next_due["neck"] > now, "suppressed item was rescheduled");

        plugin.ack();
        assert!(plugin.state().unacked_since.is_none());

        let mut state = plugin.state();
        state.next_due.insert("eyes".into(), now.saturating_sub(1_000));
        plugin.save(&state);
        plugin.on_tick();
        assert_eq!(host.notifications_with_actions().len(), 2, "resumes after acknowledgement");
    }

    #[test]
    fn editor_activity_acknowledges_an_outstanding_reminder() {
        let _host = openidea_plugin::mock::MockHost::install();
        let mut plugin = MicroBreak::default();
        let now = now_ms();
        let mut state = Persisted::default();
        state.next_due.insert("eyes".into(), now.saturating_sub(1_000));
        plugin.save(&state);

        plugin.on_tick();
        assert!(plugin.state().unacked_since.is_some());

        plugin.note_activity();
        let state = plugin.state();
        assert!(state.unacked_since.is_none());
        assert_eq!(state.pending, vec!["eyes".to_string()], "kept for a late snooze click");
    }

    #[test]
    fn clamp_due_applies_a_shorter_interval_immediately() {
        let s = settings(&[
            ("eyesInterval", json!(2)),
            ("neckInterval", json!(2)),
            ("backInterval", json!(2)),
        ]);
        let now = 1_000_000;
        let mut state = Persisted::default();
        state.next_due.insert("eyes".to_string(), now + 20 * 60 * 1000);
        let plugin = MicroBreak::default();
        plugin.clamp_due(&mut state, &s, now);
        assert_eq!(state.next_due["eyes"], now + 2 * 60 * 1000);
        assert_eq!(state.next_due["neck"], now + 2 * 60 * 1000);
    }

    #[test]
    fn reset_policy_resets_future_deadlines_too() {
        let s = settings(&[("restartPolicy", json!("reset"))]);
        let mut state = Persisted::default();
        state.next_due.insert("eyes".into(), 999_999);
        let mut plugin = MicroBreak::default();
        let now = 1_000;
        plugin.reset_missing(&mut state, &s, now);
        assert_eq!(state.next_due["eyes"], now + 20 * 60 * 1000);
    }

    #[test]
    fn instructions_cover_all_five_items_in_both_languages() {
        for care in [Care::Eyes, Care::Neck, Care::Back, Care::Long, Care::Wrist] {
            assert!(!care.instruction(true).is_empty());
            assert!(!care.instruction(false).is_empty());
            assert_ne!(care.instruction(true), care.instruction(false));
        }
    }
}
