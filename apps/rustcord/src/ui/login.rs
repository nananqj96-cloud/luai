//! Login screen: Discord's own login page (`login_view`) fills the window
//! under the title bar, with a notice bar above it when there is something to say.
//!
//! Android draws a token box here instead: a webview on a phone belongs to the
//! activity rather than to a window this app draws into, so there is no page to
//! show (see `docs/android.md`).

use crate::app::RustCord;
use eframe::egui::{self, vec2, Align2, Button, CentralPanel, Color32, Frame, Rect, RichText, Sense, Stroke, UiBuilder};

/// Discord's notice bar: 36 px, 14 px medium text, centred.
const NOTICE: f32 = 36.0;

/// Where a phone finds out how to get a token in the first place.
#[cfg(target_os = "android")]
const TOKEN_DOCS: &str = "https://github.com/nananqj96-cloud/luai/blob/main/docs/android.md";

impl RustCord {
    pub fn login_ui(&mut self, ctx: &egui::Context) {
        let t = self.theme.clone();
        CentralPanel::default().frame(Frame::none().fill(t.bg_tertiary)).show(ctx, |ui| {
            let mut area = ui.max_rect();
            // Adding an account: a bar that says so, whose × goes back to the running one.
            let adding = self.adding_account && self.login.notice.is_none();
            let notice = self.login.notice.clone().or_else(|| adding.then(|| crate::i18n::tr("Log in to add an account").to_string()));
            if let Some(text) = notice {
                // (A long notice wraps, and the bar grows to fit it.)
                let galley = ui.painter().layout(text, crate::style::medium(14.0), Color32::WHITE, (area.width() - 2.0 * NOTICE).max(100.0));
                let bar = Rect::from_min_size(area.min, vec2(area.width(), NOTICE.max(galley.size().y + 18.0)));
                area.min.y = bar.bottom();
                ui.painter().rect_filled(bar, 0.0, if adding { t.accent } else { t.danger });
                let text_rect = Align2::CENTER_CENTER.anchor_size(bar.center(), galley.size());
                ui.painter().galley(text_rect.min, galley, Color32::WHITE);
                let close = Rect::from_center_size(egui::pos2(bar.right() - NOTICE / 2.0, bar.center().y), vec2(24.0, 24.0));
                let b = ui.interact(close, egui::Id::new("login_notice_close"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                let c = if b.hovered() { Color32::WHITE } else { crate::style::rgba(255, 255, 255, 200) };
                let (m, h) = (ui.painter().round_pos_to_pixels(close.center()), 4.5);
                ui.painter().line_segment([m + vec2(-h, -h), m + vec2(h, h)], Stroke::new(1.5_f32, c));
                ui.painter().line_segment([m + vec2(-h, h), m + vec2(h, -h)], Stroke::new(1.5_f32, c));
                if b.clicked() {
                    if self.adding_account {
                        self.cancel_add_account();
                    } else {
                        self.login.notice = None;
                    }
                }
            }
            match self.login.open_error.clone() {
                // WebView2 couldn't start: say so, and offer another go.
                Some(err) => {
                    self.login.webview_rect = None;
                    let rect = Rect::from_center_size(area.center(), vec2(area.width().min(440.0), 140.0));
                    ui.allocate_new_ui(UiBuilder::new().max_rect(rect), |ui| {
                        ui.vertical_centered(|ui| {
                            ui.label(crate::style::bold(crate::i18n::tr("Couldn't open the login page")).size(20.0).color(t.header_primary));
                            ui.add_space(8.0);
                            ui.label(RichText::new(err).size(14.0).color(t.header_secondary));
                            ui.add_space(16.0);
                            let retry = Button::new(RichText::new(crate::i18n::tr("Try Again")).font(crate::style::medium(14.0)).color(Color32::WHITE)).fill(t.accent).min_size(vec2(120.0, 38.0));
                            if ui.add(retry).clicked() {
                                self.login.open_error = None;
                            }
                        });
                    });
                }
                #[cfg(target_os = "android")]
                None => self.token_form(ui, area),
                #[cfg(not(target_os = "android"))]
                None => self.login.webview_rect = Some(area),
            }
        });
    }
}

#[cfg(target_os = "android")]
impl RustCord {
    /// The phone's login: a token box. Nothing else on this screen applies to
    /// Android — no page to wait for, no native view to keep in step with the
    /// window — and what comes out of it is the same thing the desktop's login page
    /// ends up handing over, so the rest of the app cannot tell the difference.
    fn token_form(&mut self, ui: &mut egui::Ui, area: egui::Rect) {
        let t = self.theme.clone();
        let rect = Rect::from_center_size(area.center(), vec2(area.width().min(460.0), 268.0));
        ui.painter().rect(rect, 8.0, t.bg_secondary, Stroke::new(1.0_f32, t.border_subtle));
        let mut open_docs = false;
        let mut sign_in = false;
        ui.allocate_new_ui(UiBuilder::new().max_rect(rect.shrink(22.0)), |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(4.0);
                ui.label(crate::style::bold(crate::i18n::tr("Log in")).size(22.0).color(t.header_primary));
                ui.add_space(10.0);
                ui.label(
                    RichText::new(crate::i18n::tr("A phone has no way to show Discord's own login page, so paste your token here instead. It is what the desktop version hands over once you have signed in."))
                        .size(14.0)
                        .color(t.header_secondary),
                );
            });
            ui.add_space(16.0);
            let box_ = egui::TextEdit::multiline(&mut self.login.token_draft)
                .hint_text(RichText::new(crate::i18n::tr("Discord token")).size(15.0).color(t.text_muted))
                .password(true)
                .font(crate::style::medium(15.0))
                .desired_width(f32::INFINITY)
                .min_size(vec2(0.0, 52.0));
            if ui.add(box_).changed() {
                // A phone's clipboard and its keyboard both add whitespace the token
                // does not have, and Discord reads the whole thing as a bad login.
                let cleaned: String = self.login.token_draft.chars().filter(|c| !c.is_whitespace()).collect();
                if cleaned != self.login.token_draft {
                    self.login.token_draft = cleaned;
                }
            }
            ui.add_space(14.0);
            let ready = !self.login.token_draft.is_empty();
            let go = Button::new(RichText::new(crate::i18n::tr("Log In")).font(crate::style::medium(16.0)).color(Color32::WHITE))
                .fill(if ready { t.accent } else { t.interactive_muted })
                .min_size(vec2(180.0, 46.0));
            if ui.add_enabled(ready, go).clicked() {
                sign_in = true;
            }
            ui.add_space(12.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(crate::i18n::tr("The token stays on this phone, in this app's own folder, and goes only to Discord.")).size(12.0).color(t.text_muted));
                if ui.small(RichText::new(crate::i18n::tr("How do I get a token?")).size(13.0).color(t.text_link)).clicked() {
                    open_docs = true;
                }
            });
        });
        if open_docs {
            ui.ctx().open_url(egui::OpenUrl::new_tab(TOKEN_DOCS));
        }
        if sign_in {
            let token = std::mem::take(&mut self.login.token_draft);
            log::info!("login: signing in with a typed token");
            self.login_with_token(token);
        }
    }
}
