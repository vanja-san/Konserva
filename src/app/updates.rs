use gpui::Context;

use super::App;
use crate::events::BgMsg;

impl App {
    /// Starts a single update check on launch when enabled.
    pub(super) fn maybe_check_updates(&mut self, cx: &mut Context<Self>) {
        if self.update_checked_once || self.update_checking || self.update_applying.is_some() {
            return;
        }
        if !self.config.check_updates {
            return;
        }
        self.update_checked_once = true;
        self.start_update_check(cx, false);
    }

    pub(crate) fn start_update_check(&mut self, cx: &mut Context<Self>, manual: bool) {
        if self.update_checking || self.update_applying.is_some() {
            return;
        }
        self.update_checking = true;
        self.update_check_manual = manual;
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
