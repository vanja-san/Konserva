use chrono::{DateTime, NaiveDateTime, Utc};
use gpui::Context;

use super::App;
use crate::events::BgMsg;

fn parse_check_time(text: &Option<String>) -> Option<DateTime<Utc>> {
    let text = text.as_deref()?.trim();
    if text.is_empty() {
        return None;
    }
    if let Ok(dt) = DateTime::parse_from_rfc3339(text) {
        return Some(dt.with_timezone(&Utc));
    }
    if let Ok(naive) = NaiveDateTime::parse_from_str(text, "%Y-%m-%dT%H:%M:%S%.f") {
        return Some(naive.and_utc());
    }
    None
}

const LAUNCH_THROTTLE_MINUTES: i64 = 15;

impl App {
    /// Starts an update check on launch and then on the configured schedule.
    pub(super) fn maybe_check_updates(&mut self, cx: &mut Context<Self>) {
        if self.update_checking || self.update_applying.is_some() {
            return;
        }
        if !self.config.check_updates {
            return;
        }
        let now = Utc::now();
        if !self.update_checked_once {
            self.update_checked_once = true;
            let last = parse_check_time(&self.config.last_update_check);
            match last {
                Some(t) if now.signed_duration_since(t).num_minutes() < LAUNCH_THROTTLE_MINUTES => {
                    self.last_check_attempt = Some(t);
                }
                _ => self.start_update_check(cx, false),
            }
            return;
        }
        // Interval zero means "on launch only"; scheduled checks stay disabled.
        if self.config.update_check_interval_hours == 0 {
            return;
        }
        let interval_hours = self.config.update_check_interval_hours.clamp(1, 168) as i64;
        let due = match self.last_check_attempt {
            Some(t) => now.signed_duration_since(t).num_hours() >= interval_hours,
            None => true,
        };
        if due {
            self.start_update_check(cx, false);
        }
    }

    pub(crate) fn start_update_check(&mut self, cx: &mut Context<Self>, manual: bool) {
        if self.update_checking || self.update_applying.is_some() {
            return;
        }
        self.update_checking = true;
        self.update_check_manual = manual;
        self.last_check_attempt = Some(Utc::now());
        if manual {
            self.settings_ui.update_status = None;
        }
        let tx = self.bg_tx.clone();
        let client = self.http.clone();
        self.runtime.spawn(async move {
            let res = crate::update::check(&client).await;
            let _ = tx.send(BgMsg::UpdateCheckDone(res));
        });
        cx.notify();
    }

    pub(crate) fn start_update_apply(&mut self, cx: &mut Context<Self>) {
        let Some(update) = self.update_available.clone() else {
            return;
        };
        if self.update_applying.is_some() {
            return;
        }
        self.update_applying = Some((
            0.0,
            crate::i18n::t(self.lang, "update_preparing").to_string(),
        ));
        let tx = self.bg_tx.clone();
        let client = self.http.clone();
        self.runtime.spawn(async move {
            let progress_tx = tx.clone();
            let res = crate::update::apply(&client, &update, |percent, message| {
                let _ = progress_tx.send(BgMsg::UpdateProgress { percent, message });
            })
            .await;
            let _ = tx.send(BgMsg::UpdateApplyDone(res));
        });
        cx.notify();
    }
}
