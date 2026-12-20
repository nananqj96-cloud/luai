//! BadgeForge, LocalNitro and Account Larp's settings pages, and the Terms of
//! Service notice that has to be accepted before any of them does anything.
//!
//! The badge grid reads Discord's own badge list — the one the "Your badges"
//! window already uses — so every name, description and picture is Discord's
//! artwork rather than a table written out here. A badge Discord renames,
//! re-tiers or retires shows up here the same way it does there.

use super::badges::BadgeInfo;
use crate::app::RustCord;
use crate::larp::{ForgedBadge, LarpAccount, MAX_LARP};
use crate::style::{icon, icon_font, medium, overlay, Theme};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Frame, Margin, Order, Rect, RichText, Rounding, ScrollArea, Sense, Stroke, TextEdit, Ui};
use std::sync::Arc;

impl RustCord {
    /// Put on the persona's view: no channel and no server stays open, because
    /// whatever was on screen belongs to the account you're really logged in as.
    /// RustCord then shows what it shows for an account with nothing open, which
    /// is Discord's own look for one with no conversations.
    pub(crate) fn put_on_view(&mut self) {
        if self.larp.view.is_none() {
            self.larp.view = Some((self.current_guild, self.current_channel, self.friends_open));
        }
        (self.current_guild, self.current_channel) = (None, None);
        self.friends_open = true;
    }

    /// Keep the profile cards, the account menu and the switcher in step with
    /// what is being worn, and with what LocalNitro stands in for.
    pub(crate) fn larp_sync(&mut self) {
        if !self.larp.ready() {
            return;
        }
        if let Some(me) = self.store.me_id() {
            if let Some(p) = self.profiles.get_mut(&(me, None)).and_then(|r| r.as_mut().ok()) {
                self.larp.sync_profile(Some(p));
            } else {
                self.larp.sync_profile(None);
            }
        }
        self.larp.dress(&mut self.store.me);
    }

    // ---- BadgeForge -----------------------------------------------------------

    /// Every badge Discord's badge API describes, each with a switch. The ones
    /// you haven't earned are what this is for; the ones you have are listed
    /// too, so the page is the whole set and an earned badge isn't worn twice.
    pub(crate) fn badgeforge_tab(&mut self, ui: &mut Ui, t: &Theme) {
        super::settings::heading(ui, t, "BadgeForge");
        super::settings::note(ui, t, "Switch on the badges to wear on your profile in RustCord. Nothing is sent to Discord, so only this PC sees them: your real profile, and what anyone else can open, keeps the badges you actually earned.");
        ui.add_space(16.0);
        if !self.larp_gate(ui, t) {
            return;
        }

        let Some(me) = self.store.me_id() else {
            super::chat_placeholder::text_rows(ui, 2, t.text_normal, 5);
            return;
        };
        // Asking is what starts the fetch; the grid fills in a frame later,
        // from the same reply the "Your badges" window reads.
        let catalog = self.badge_catalog(me).unwrap_or_default();
        let mut forged = self.larp.badges.clone();
        let mut search = self.larp.ui_search.clone();
        let changed = badge_grid(ui, t, &catalog, &mut forged, &mut search);
        let larp = &mut self.larp;
        larp.ui_search = search;
        if changed {
            forged.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
            larp.badges = forged;
            larp.save();
        }

        // Anything the API doesn't list any more (a retired badge, a tier only
        // another account has) can be typed in with Discord's own icon.
        ui.add_space(20.0);
        super::settings::heading(ui, t, "Add one by hand");
        super::settings::note(ui, t, "For badges Discord's own list no longer returns. The icon is its badge hash, or the whole https://cdn.discordapp.com/badge-icons/… link.");
        ui.add_space(8.0);
        let mut id = larp.ui_new_id.clone();
        let mut art = larp.ui_new_icon.clone();
        field(ui, t, "Badge id", &mut id, "e.g. active_developer", 40);
        field(ui, t, "Icon", &mut art, "hash or https://…", 200);
        if super::settings::primary_button(ui, t, "Forge it").clicked() && !id.trim().is_empty() {
            let name = id.trim().to_string();
            if !larp.badges.iter().any(|b| b.id == name) {
                larp.badges.push(ForgedBadge { id: name.clone(), name: name.clone(), description: "Added by hand in BadgeForge.".into(), icon: art.trim().to_string(), tier: None });
            }
            larp.ui_new_id.clear();
            larp.ui_new_icon.clear();
            larp.save();
        }
    }

    // ---- LocalNitro -----------------------------------------------------------

    pub(crate) fn localnitro_tab(&mut self, ui: &mut Ui, t: &Theme) {
        super::settings::heading(ui, t, "LocalNitro");
        super::settings::note(ui, t, "RustCord stops locking what Discord puts behind Nitro. Every switch here changes what this program lets you do — it is not a subscription. Where something has to reach Discord to work at all (a 4000-character message, a big upload, a banner other people could see), the API still answers for the account you really have.");
        ui.add_space(16.0);
        if !self.larp_gate(ui, t) {
            return;
        }

        let mut n = self.larp.nitro.clone();
        let mut master = n.enabled;
        ui.horizontal_top(|ui| {
            let w = (ui.available_width() - 60.0).max(200.0);
            row_text(ui, t, "LocalNitro", "Off, every switch below does nothing.", w, false);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                super::settings::switch(ui, t, &mut master);
            });
        });
        ui.add_space(16.0);
        n.enabled = master;

        let rows: [(&mut bool, &str, &str); 12] = [
            (&mut n.animated, "Animated emoji and decorations", "Animated emoji, stickers, avatar decorations and moving banners play wherever a still one would be allowed."),
            (&mut n.external_emoji, "Emoji from any server", "The picker shows other servers' emoji and RustCord lets you put them in. Discord can still refuse the message."),
            (&mut n.stickers, "Stickers from any pack", "The sticker picker isn't cut down to the free pack."),
            (&mut n.long_messages, "4000-character messages", "The message box stops counting down at 2000. Whether a longer one is accepted is up to your account."),
            (&mut n.banner, "Profile banners and colours", "Settings → Profiles opens its banner and accent colour fields, and RustCord draws what you set."),
            (&mut n.collectibles, "Profile effects and frames", "The animated effect and the frame a shop item gives are worn here, and shown to you."),
            (&mut n.name_styles, "Display name styles", "The font, the effect and the gradient colour a name can wear."),
            (&mut n.animated_avatar, "Animated avatars", "A GIF avatar is taken where a still one would be required."),
            (&mut n.hd_video, "HD Go Live and camera", "The 60 fps and higher resolutions are offered; the voice server decides what it actually sends."),
            (&mut n.soundboard, "Soundboard from any server", "Sounds added in other servers can be played here."),
            (&mut n.client_themes, "Client themes", "The Nitro colour themes in Settings → Appearance, without a subscription."),
            (&mut n.server_profiles, "Per-server profiles", "A server's own tag, name style and profile settings."),
        ];
        for (on, title, desc) in rows {
            if !master {
                row_text(ui, t, title, desc, ui.available_width(), true);
                ui.add_space(16.0);
                continue;
            }
            if let Some(v) = super::settings::toggle_row(ui, t, title, desc, *on) {
                *on = v;
            }
        }

        if master {
            // The collectible pickers list what Discord says you own, which for a
            // free account is nothing at all — so the tiles looked empty rather
            // than unlocked. Here you can name the asset yourself, and RustCord
            // wears it from larp.json.
            super::settings::heading(ui, t, "Bring your own collectible");
            super::settings::note(ui, t, "Discord's picker only lists what your account owns, and a free account owns nothing. Name the asset instead (the part of https://cdn.discordapp.com/avatar-decoration-presets/NAME.png before the .png) and RustCord wears it here. A direct link or a file on this PC works too, for a picture of your own.");
            super::settings::note(ui, t, "These belong to the profile you are wearing — your own account, or the one under \"Switch Accounts\" — and to no other. A profile you make new has none of them until you set it. Any year from 1 to 9999 works for \"Member since\": the card prints the date you wrote instead of one read out of its id, which cannot go back before 2015.");
            ui.add_space(8.0);
            // Read back from the profile being worn, which is where these are written.
            let (mut deco, mut eff, mut since) = {
                let w = self.larp.worn_look();
                (w.decoration.clone().unwrap_or_default(), w.effect.clone().unwrap_or_default(), w.since.clone().unwrap_or_default())
            };
            field(ui, t, "Avatar decoration", &mut deco, "a preset id, a link, or a file path", 300);
            field(ui, t, "Profile effect", &mut eff, "the effect's asset name", 300);
            // Yours, or the larp account being worn: this page edits whichever
            // profile you are wearing, and only that one.
            field(ui, t, "Member since", &mut since, "1998, 8 Apr 1998, 1998-04-08…", 32);
            let clean = |s: &str| s.trim().trim_start_matches("https://").rsplit('/').next().unwrap_or("").trim_end_matches(".png").trim_end_matches(".gif").to_string();
            let same = {
                let w = self.larp.worn_look();
                w.decoration.as_deref().unwrap_or("") == deco.trim()
                    && w.effect.as_deref().unwrap_or("") == eff.trim()
                    && w.since.as_deref().unwrap_or("") == since.trim()
            };
            if !same {
                self.larp.look_mut().since = (!since.trim().is_empty()).then(|| since.trim().to_string());
                self.larp.look_mut().decoration = (!clean(&deco).is_empty()).then(|| clean(&deco));
                self.larp.look_mut().effect = (!clean(&eff).is_empty()).then(|| clean(&eff));
                self.larp.save();
            }
            ui.add_space(20.0);
            row_text(ui, t, "Upload limit", "What RustCord will let you attach. An upload past your account's real limit is stopped by the API.", ui.available_width(), false);
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                for choice in [10u32, 100, 500, 1000] {
                    if ui.selectable_label(n.upload_mb == choice, format!("{choice} MB")).clicked() {
                        n.upload_mb = choice;
                    }
                }
            });
            ui.add_space(16.0);
        }

        if self.larp.nitro != n {
            self.larp.nitro = n;
            self.larp.save();
        }
    }

    // ---- Account Larp ---------------------------------------------------------

    /// Making one, editing it, and wearing it. Wearing one is what hides your
    /// direct messages and puts its name, picture, pronouns, bio and badges
    /// where yours are, until you switch back.
    pub(crate) fn account_larp_tab(&mut self, ui: &mut Ui, t: &Theme) {
        super::settings::heading(ui, t, "Account Larp");
        super::settings::note(ui, t, "An account that isn't real. It joins Discord's \"Switch Accounts\" list beside your saved logins. Switching to it hides your direct messages and shows its name, picture, pronouns, bio and badges in place of yours until you switch back. It is never a login: there is no token for it, and nothing about it goes to Discord.");
        ui.add_space(16.0);
        if !self.larp_gate(ui, t) {
            return;
        }

        let editing = self.larp.ui_edit.clone();
        let worn = self.larp.active.clone();
        let list = self.larp.accounts.clone();
        let index = editing.as_deref().and_then(|k| list.iter().position(|a| a.key == k));

        let Some(index) = index else {
            // The list, and the button that makes another.
            ui.horizontal(|ui| {
                let make = super::settings::primary_button(ui, t, "Make a larp account").clicked();
                if list.len() >= MAX_LARP {
                    ui.label(RichText::new(format!("This list holds {MAX_LARP} at most.")).size(13.0).color(t.text_muted));
                }
                if make {
                    let key = self.larp.create_account();
                    self.larp.ui_edit = Some(key);
                }
            });
            ui.add_space(16.0);
            if list.is_empty() {
                super::settings::note(ui, t, "No larp accounts yet. Make one and it is in \"Switch Accounts\" straight away.");
                return;
            }
            for (i, a) in list.iter().enumerate() {
                self.larp_row(ui, t, i, a, worn.as_deref() == Some(a.key.as_str()));
            }
            return;
        };

        let mut account = list[index].clone();
        let key = account.key.clone();
        let before = account.clone();
        let wearing = worn.as_deref() == Some(key.as_str());

        ui.horizontal(|ui| {
            if super::settings::secondary_button(ui, t, "Back to the list").clicked() {
                self.larp.ui_edit = None;
            }
            let _ = wearing;
            if ui.add(egui::Button::new(RichText::new(crate::i18n::tr("Delete")).size(14.0).color(t.danger)).frame(false)).clicked() {
                self.larp.remove(&key);
                self.larp.ui_edit = None;
            }
        });
        super::settings::note(ui, t, "It's in \"Switch Accounts\" already — pick it there to become it, and pick your own name there to stop.");
        ui.add_space(20.0);

        // The picture, as Discord's own editor shows it: the round picture with
        // its buttons beside it. No picture at all is Discord's default avatar.
        let mut pick = false;
        let mut clear_pic = false;
        let mut banner_pick = false;
        let box_w = 80.0_f32;
        ui.horizontal_top(|ui| {
            let rect = Rect::from_min_size(ui.cursor().min, vec2(box_w, box_w));
            if !paint_avatar(ui, rect, &account) {
                let user = account.user(crate::larp::larp_id(index));
                super::paint_avatar(ui, rect, Some(user.avatar_or_default(128)), user.display_name());
            }
            ui.allocate_rect(rect, Sense::hover());
            ui.add_space(16.0);
            ui.vertical(|ui| {
                ui.set_width((ui.available_width() - 16.0).max(200.0));
                ui.label(RichText::new("Profile icon").font(medium(15.0)).color(t.header_primary));
                let what = if account.avatar_url.trim().is_empty() { "Discord's default" } else { "A picture of your own" };
                ui.label(RichText::new(what).size(13.0).color(t.text_muted));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if super::settings::secondary_button(ui, t, "Choose picture…").clicked() {
                        pick = true;
                    }
                    if super::settings::secondary_button(ui, t, "Use Discord's default").clicked() {
                        clear_pic = true;
                    }
                });
            });
        });
        ui.add_space(20.0);

        field(ui, t, "Display name", &mut account.display, "What people see first", 32);
        field(ui, t, "Username", &mut account.username, "the-name-underneath", 32);
        field(ui, t, "Pronouns", &mut account.pronouns, "she/her", 48);
        row_text(ui, t, "Bio", "Up to 190 characters, as Discord counts them.", ui.available_width(), false);
        ui.add_space(6.0);
        let bio = &mut account.bio;
        ui.add(TextEdit::multiline(bio).hint_text("Say something about this account.").desired_rows(4).desired_width(f32::INFINITY).char_limit(190));
        ui.add_space(16.0);
        field(ui, t, "Banner", &mut account.banner_url, "https://cdn.discordapp.com/banners/…", 300);
        if super::settings::secondary_button(ui, t, "Choose banner…").clicked() {
            banner_pick = true;
        }
        ui.add_space(20.0);
        // What THIS account wears, apart from every other one. A new account has
        // nothing on: an accessory set here, or in Settings → My Profile while this
        // account is the one you switched to, belongs to it alone.
        super::settings::heading(ui, t, "This account's own accessories");
        super::settings::note(ui, t, "Kept apart from your real profile and from every other larp account. A name style, a theme, a banner, an effect or a frame is set from your profile while this account is the one you are wearing — here you set the day it joined.");
        if account.look.is_none() {
            account.look = Some(crate::larp::Look::default());
        }
        let look = account.look.as_mut().expect("filled in just above");
        let mut since = look.since.clone().unwrap_or_default();
        field(ui, t, "Member since", &mut since, "1998, 8 Apr 1998, 1998-04-08…", 32);
        look.since = (!since.trim().is_empty()).then(|| since.trim().to_string());
        ui.add_space(6.0);
        super::settings::note(ui, t, "Any year from 1 to 9999 works, and the profile prints the date you wrote rather than one read out of its id.");
        ui.add_space(20.0);
        row_text(ui, t, "Accent colour", "Discord's own profile colour, as #rrggbb.", ui.available_width(), false);
        ui.add_space(6.0);
        // Half-typed is not a colour yet, so the box keeps its own text rather
        // than reading it back from `accent` every frame.
        if self.larp.ui_hex_key.as_deref() != Some(key.as_str()) {
            self.larp.ui_hex_key = Some(key.clone());
            self.larp.ui_hex = account.accent.map(|c| format!("#{c:06x}")).unwrap_or_default();
        }
        let mut hex = self.larp.ui_hex.clone();
        ui.horizontal(|ui| {
            let w = 120.0;
            Frame::none().fill(Color32::from_black_alpha(31)).stroke(Stroke::new(1.0_f32, overlay(0.2))).rounding(8.0).inner_margin(Margin::symmetric(10.0, 8.0)).show(ui, |ui| {
                ui.set_width(w);
                if ui.add(TextEdit::singleline(&mut hex).hint_text("#5865f2").frame(false).char_limit(7).desired_width(w - 20.0)).changed() {
                    account.accent = parse_hex(&hex);
                    self.larp.ui_hex = hex.clone();
                }
            });
            if let Some(c) = account.accent {
                let swatch = Rect::from_min_size(ui.cursor().min, vec2(20.0, 20.0));
                ui.painter().rect_filled(swatch, Rounding::same(5.0), Color32::from_rgb(((c >> 16) & 0xff) as u8, ((c >> 8) & 0xff) as u8, (c & 0xff) as u8));
                ui.advance_cursor_after_rect(swatch);
            }
        });
        ui.add_space(20.0);
        if let Some(v) = super::settings::toggle_row(ui, t, "Wears Nitro", "Its profile shows the Nitro badge, and everything LocalNitro opens up is open for it.", account.nitro) {
            account.nitro = v;
        }

        if pick || clear_pic || banner_pick {
            if pick {
                if let Some((path, data)) = pick_file("Choose a picture").and_then(|p| read_picture(&p).map(|d| (p, d))) {
                    account.avatar_url = data;
                    account.avatar_file = path;
                }
            }
            if banner_pick {
                if let Some(path) = pick_file("Choose a banner") {
                    if let Some(data) = read_picture(&path) {
                        account.banner_url = data;
                    }
                }
            }
            if clear_pic {
                account.avatar_url.clear();
                account.avatar_file.clear();
            }
        }

        ui.add_space(8.0);
        super::settings::heading(ui, t, "Badges");
        super::settings::note(ui, t, "Only this account wears these: a larp is a different person, so its row replaces your own badges rather than adding to them.");
        let catalog = self.badge_catalog(self.store.me_id().unwrap_or_default()).unwrap_or_default();
        let mut picked = account.badges.clone();
        let mut search = self.larp.ui_search.clone();
        if badge_grid(ui, t, &catalog, &mut picked, &mut search) {
            account.badges = picked;
            self.larp.ui_search = search;
        }

        if account != before {
            self.larp.update(&account);
            // Wearing it: the change shows at once.
            if self.larp.active.as_deref() == Some(key.as_str()) {
                self.larp.refresh(&mut self.store.me);
            }
        }
    }

    /// One account's row in the list: its picture, its names, its badge count,
    /// and whether it's the one being worn. Clicking it opens the editor.
    fn larp_row(&mut self, ui: &mut Ui, t: &Theme, index: usize, a: &LarpAccount, wearing: bool) {
        let h = 56.0;
        let rect = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), h));
        let resp = ui.interact(rect, ui.id().with(("larp-row", a.key.clone())), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.hovered() || wearing {
            ui.painter().rect_filled(rect.shrink2(vec2(2.0, 2.0)), 8.0, if wearing { t.accent.gamma_multiply(0.18) } else { overlay(0.06) });
        }
        let av = Rect::from_min_size(pos2(rect.left() + 12.0, rect.center().y - 20.0), vec2(40.0, 40.0));
        if !paint_avatar(ui, av, a) {
            // No picture of its own: Discord's default, as for an account that
            // never had one.
            let user = a.user(crate::larp::larp_id(index));
            super::paint_avatar(ui, av, Some(user.avatar_or_default(64)), user.display_name());
        }
        ui.painter().text(pos2(av.right() + 12.0, rect.center().y - 8.0), Align2::LEFT_CENTER, a.shown(), medium(15.0), t.header_primary);
        let under = format!("@{} · {} badge{}", a.username, a.badges.len(), if a.badges.len() == 1 { "" } else { "s" });
        ui.painter().text(pos2(av.right() + 12.0, rect.center().y + 9.0), Align2::LEFT_CENTER, under, FontId::proportional(12.0), t.text_muted);
        if wearing {
            ui.painter().text(pos2(rect.right() - 12.0, rect.center().y), Align2::RIGHT_CENTER, "In use", FontId::proportional(12.0), t.accent);
        }
        if resp.clicked() {
            self.larp.ui_edit = Some(a.key.clone());
        }
        ui.advance_cursor_after_rect(rect);
    }

    // ---- The Terms of Service gate -------------------------------------------

    /// The line every one of these pages starts with, and the button that reads
    /// the whole notice. False while it hasn't been agreed to, which is how a
    /// page here keeps itself from doing anything until it has.
    ///
    /// RustCord is not Discord's client. That is against their Terms, and an
    /// account can be stopped for it, so it gets said plainly rather than
    /// buried in a file nobody opens.
    pub(crate) fn larp_gate(&mut self, ui: &mut Ui, t: &Theme) -> bool {
        if self.larp.tos_accepted {
            Frame::none().fill(t.notice_positive.0).rounding(8.0).inner_margin(Margin::symmetric(14.0, 10.0)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Agreed: these are decorations on this PC only, and using a client that isn't Discord's is against their Terms.").size(13.0).color(t.notice_positive.1));
                    if ui.add(egui::Button::new(RichText::new("Re-read").size(13.0).color(t.text_muted)).frame(false)).clicked() {
                        self.larp.notice_open = true;
                    }
                });
            });
            ui.add_space(16.0);
            return true;
        }
        Frame::none().fill(overlay(0.05)).stroke(Stroke::new(1.0_f32, t.border_subtle)).rounding(8.0).inner_margin(Margin::same(16.0)).show(ui, |ui| {
            ui.label(RichText::new("Read this first").font(medium(15.0)).color(t.header_primary));
            ui.add_space(6.0);
            ui.label(RichText::new("RustCord is not Discord's client, and Discord's Terms of Service don't allow ones that aren't theirs. An account can be disabled for using it. These pages are against those Terms too, and they do nothing until you say you understand that.").size(14.0).color(t.text_normal));
            ui.add_space(12.0);
            if super::settings::primary_button(ui, t, "I understand — show me").clicked() {
                self.larp.notice_open = true;
            }
        });
        ui.add_space(16.0);
        false
    }

    /// The notice itself, over the settings window. Agreeing is what switches
    /// these pages on; RustCord goes on working normally without it.
    pub(crate) fn larp_notice(&mut self, ctx: &egui::Context) {
        if !self.larp.notice_open || self.larp.tos_accepted {
            return;
        }
        let t = self.theme.clone();
        let mut accept = false;
        let mut decline = false;
        let mut tick = self.larp.ui_ack;
        egui::Window::new(RichText::new("Before you use these").font(medium(16.0)))
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .resizable(false)
            .collapsible(false)
            .frame(Frame::none().fill(t.bg_primary).stroke(Stroke::new(1.0_f32, t.border_subtle)).rounding(8.0).inner_margin(Margin::same(20.0)))
            .order(Order::Foreground)
            .show(ctx, |ui| {
                ui.set_width(460.0);
                ui.label(RichText::new("BadgeForge, LocalNitro and Account Larp change what RustCord shows you. None of it reaches Discord's servers, and nobody else can see any of it.").size(14.0).color(t.text_normal));
                ui.add_space(12.0);
                ui.label(RichText::new("Using a client that isn't Discord's is against Discord's Terms of Service, and Discord can disable an account for it — RustCord's own README says as much about RustCord. Badges and Nitro you haven't earned stay your own decoration on your own screen. Showing them to people as if they were real is a different thing, and nothing here can do that for you.").size(14.0).color(t.text_muted));
                ui.add_space(12.0);
                ui.label(RichText::new("Your account, your risk.").font(medium(14.0)).color(t.header_primary));
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    super::settings::switch(ui, &t, &mut tick);
                    ui.label(RichText::new("I've read this and I accept it.").size(14.0).color(t.text_normal));
                });
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    if super::settings::primary_button(ui, &t, "I understand").clicked() && tick {
                        accept = true;
                    }
                    if super::settings::secondary_button(ui, &t, "Not for me").clicked() {
                        decline = true;
                    }
                });
            });
        self.larp.ui_ack = tick;
        if accept {
            self.larp.tos_accepted = true;
            self.larp.notice_open = false;
            self.larp.save();
        }
        if decline {
            self.larp.notice_open = false;
        }
    }
}

/// The badge grid: Discord's own list, two cards to a row, each with its
/// artwork, its name, what it says and a switch. True when the selection moved.
fn badge_grid(ui: &mut Ui, t: &Theme, catalog: &[BadgeInfo], worn: &mut Vec<ForgedBadge>, search: &mut String) -> bool {
    let before = worn.clone();
    let w = ui.available_width().min(420.0);
    Frame::none().fill(Color32::from_black_alpha(31)).stroke(Stroke::new(1.0_f32, overlay(0.2))).rounding(8.0).inner_margin(Margin::symmetric(10.0, 8.0)).show(ui, |ui| {
        ui.set_width(w);
        ui.add(TextEdit::singleline(search).hint_text("Search: Nitro, Active Developer, HypeSquad…").frame(false).desired_width(w - 20.0));
    });
    ui.add_space(12.0);
    if catalog.is_empty() {
        super::settings::note(ui, t, "Discord's badge list hasn't arrived yet. It comes with your profile — the same list the \"Your badges\" window reads.");
        return false;
    }
    let needle = search.trim().to_lowercase();
    let mut shown = catalog.iter().filter(|b| needle.is_empty() || b.name.to_lowercase().contains(&needle) || b.description.to_lowercase().contains(&needle) || b.id.to_string().contains(&needle)).collect::<Vec<_>>();
    // The ones you haven't earned first: that's what this page is for.
    shown.sort_by_key(|b| !b.owned);
    ui.label(RichText::new(format!("{} badges · {} worn", shown.len(), worn.len())).size(13.0).color(t.text_muted));
    ui.add_space(8.0);
    let wide = (ui.available_width() - 12.0).max(240.0) / 2.0;
    let mut draw = |ui: &mut Ui| {
        for pair in shown.chunks(2) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                for b in pair {
                    badge_card(ui, t, b, wide, worn);
                }
            });
            ui.add_space(8.0);
        }
    };
    if shown.len() > 12 {
        ScrollArea::vertical().auto_shrink([false, false]).max_height(460.0).show(ui, draw);
    } else {
        draw(ui);
    }
    *worn != before
}

/// One badge: its Discord artwork, its name, what it says, and its switch.
fn badge_card(ui: &mut Ui, t: &Theme, b: &BadgeInfo, wide: f32, worn: &mut Vec<ForgedBadge>) {
    let id = b.id.to_string();
    let on = worn.iter().any(|f| f.id == id);
    let earned = b.owned;
    let title = b.title();
    let desc = truncate(&b.description, 90);
    let art = b.small_icon();
    let card = Frame::none()
        .fill(if on { t.accent.gamma_multiply(0.16) } else { overlay(0.04) })
        .stroke(Stroke::new(1.0_f32, if on { t.accent.gamma_multiply(0.7) } else { t.border_subtle }))
        .rounding(8.0)
        .inner_margin(Margin::same(10.0));
    let resp = card.show(ui, |ui| {
        ui.set_width(wide);
        ui.set_height(64.0);
        ui.horizontal_top(|ui| {
            let box_w = 40.0_f32;
            let rect = Rect::from_min_size(ui.cursor().min, vec2(box_w, box_w));
            match &art {
                // Discord's own artwork. No icon of its own: the badge glyph,
                // rather than a picture invented here.
                Some(src) => {
                    egui::Image::new(src.clone()).paint_at(ui, rect);
                }
                None => {
                    ui.painter().text(rect.center(), Align2::CENTER_CENTER, icon::BADGE, icon_font(28.0), t.text_muted);
                }
            }
            ui.allocate_rect(rect, Sense::hover());
            ui.add_space(10.0);
            ui.vertical(|ui| {
                ui.set_width((wide - box_w - 62.0).max(60.0));
                ui.label(RichText::new(title).font(medium(14.0)).color(t.header_primary));
                ui.label(RichText::new(desc).size(12.0).color(t.text_muted));
                if earned {
                    ui.label(RichText::new("Earned already").size(11.0).color(t.notice_positive.1));
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                let mut v = on;
                // An earned badge needs no switch: it's on your profile anyway.
                if earned {
                    ui.label(RichText::new(icon::BADGE).font(icon_font(18.0)).color(t.text_muted));
                } else {
                    super::settings::switch(ui, t, &mut v);
                    if v != on {
                        worn.retain(|f| f.id != id);
                        if v {
                            worn.push(ForgedBadge { id: id.clone(), name: b.name.clone(), description: b.description.clone(), icon: art.clone().or_else(|| b.big_icon.clone()).unwrap_or_default(), tier: b.current_tier.clone() });
                        }
                    }
                }
            });
        });
    })
    .response
    .on_hover_text(if earned { "You've earned this one; RustCord already shows it." } else if on { "Take it off your profile (only you ever saw it)" } else { "Wear it on your profile in RustCord (nobody else can see this)" });
    let _ = resp;
}

/// A larp account's own picture, if it set one: an https:// link, or the bytes
/// of a file on this PC. False when there isn't one, which is Discord's own
/// default avatar (what the switcher and the profile draw for an account with
/// no picture), so a larp with no picture picked looks like a plain new account.
pub(crate) fn paint_avatar(ui: &mut Ui, rect: Rect, a: &LarpAccount) -> bool {
    let r = rect.width() / 2.0;
    match a.avatar_url.as_str() {
        // No picture of its own: Discord's blurple default (index 0), not the
        // colour a name happens to hash to.
        "" => {
            super::paint_avatar(ui, rect, Some(a.user(crate::larp::larp_id(0)).avatar_or_default(128)), a.shown());
            true
        }
        url if url.starts_with("http://") || url.starts_with("https://") => {
            egui::Image::new(url.to_string()).rounding(r).paint_at(ui, rect);
            true
        }
        data => {
            use base64::Engine;
            match base64::engine::general_purpose::STANDARD.decode(data) {
                Ok(bytes) => {
                    let uri = format!("bytes://larp-avatar-{}", bytes.len());
                    egui::Image::from_bytes(uri, egui::load::Bytes::Shared(Arc::from(bytes))).rounding(r).paint_at(ui, rect);
                    true
                }
                Err(_) => false,
            }
        }
    }
}

/// A row's text: its title with the description under it. `dim` is for a
/// switch that's out of reach while the master one is off.
fn row_text(ui: &mut Ui, t: &Theme, title: &str, desc: &str, width: f32, dim: bool) {
    let fade = |c: Color32| if dim { c.gamma_multiply(0.5) } else { c };
    ui.vertical(|ui| {
        ui.set_width(width);
        ui.add(egui::Label::new(RichText::new(crate::i18n::tr(title)).font(medium(16.0)).color(fade(t.header_primary))).wrap());
        if !desc.is_empty() {
            ui.add_space(2.0);
            ui.add(egui::Label::new(RichText::new(crate::i18n::tr(desc)).size(14.0).color(fade(t.text_muted))).wrap());
        }
    });
}

/// A labelled one-line box, in Discord's settings style.
fn field(ui: &mut Ui, t: &Theme, label: &str, text: &mut String, hint: &str, limit: usize) {
    ui.label(RichText::new(crate::i18n::tr(label)).font(medium(14.0)).color(t.header_primary));
    ui.add_space(6.0);
    let w = (ui.available_width() * 0.6).clamp(180.0, 460.0);
    Frame::none().fill(Color32::from_black_alpha(31)).stroke(Stroke::new(1.0_f32, overlay(0.2))).rounding(8.0).inner_margin(Margin::symmetric(10.0, 8.0)).show(ui, |ui| {
        ui.set_width(w);
        ui.add(TextEdit::singleline(text).hint_text(hint).frame(false).char_limit(limit).desired_width(w - 20.0));
    });
    ui.add_space(16.0);
}

/// The file picker, as the rest of RustCord uses it.
fn pick_file(title: &str) -> Option<String> {
    let path = crate::filepick::FileDialog::new().set_title(crate::i18n::tr(title)).add_filter(crate::i18n::tr("Images"), &["png", "jpg", "jpeg", "gif", "webp"]).pick_file()?;
    Some(path.display().to_string())
}

/// A picture as base64, kept only when it's small enough to sit in larp.json.
/// The bytes go through `pictures.rs`, which is also what turns them back into
/// something egui can draw — so the same value works as an avatar, a banner, and
/// an animated GIF banner, in every painter in the app.
fn read_picture(path: &str) -> Option<String> {
    crate::pictures::keep(std::path::Path::new(path))
}

/// Cut at `max` characters, with an ellipsis (never inside one).
fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let cut: String = s.chars().take(max).collect();
    format!("{cut}…")
}

/// `#rrggbb` or `rrggbb`; nothing else.
fn parse_hex(s: &str) -> Option<u32> {
    let s = s.trim().trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    u32::from_str_radix(s, 16).ok()
}
