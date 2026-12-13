//! Fake conversations (Settings → Larp → FakeConvos), the RustyAI popup (the
//! button under Shop) and the Fun page.
//!
//! None of it sends anything to Discord. A fake conversation is installed into the
//! store as an ordinary channel, user and set of messages, which is what makes it
//! look real; the guards on fetch, send, ack, typing and profile in `app.rs` are
//! what keep it out of the network.

use crate::app::RustCord;
use crate::fake::{AiChat, FakeDm, Provider, fake_id, MAX_FAKE};
use crate::style::{self, Theme};
use discord::model::Id;
use eframe::egui::{self, Align, Align2, Color32, FontId, Frame, Layout, Margin, Pos2, Rect, RichText, Rounding, ScrollArea, Sense, Stroke, TextEdit, Ui, pos2, vec2};

// ---- Settings → Larp → FakeConvos -------------------------------------------

impl RustCord {
    pub(crate) fn fakeconvos_tab(&mut self, ui: &mut Ui, t: &Theme) {
        super::settings::heading(ui, t, "FakeConvos");
        super::settings::note(ui, t, "A direct message with someone who isn't there. Make one, write what they say, and it sits in your DM list like any other conversation: their name, their picture, their bio, their badges, the date they joined. Nothing about it goes to Discord, and nobody but you, on this PC, can see it.");
        ui.add_space(16.0);
        if !self.larp_gate(ui, t) {
            return;
        }

        let editing = self.fake.ui_edit;
        let list = self.fake.list.clone();
        let Some(slot) = editing else {
            self.fake_new_list(ui, t, list);
            return;
        };
        let Some(mut dm) = list.iter().find(|d| d.slot == slot).cloned() else {
            self.fake.ui_edit = None;
            return;
        };
        let before = dm.clone();

        let mut gone = false;
        ui.horizontal(|ui| {
            if super::settings::secondary_button(ui, t, "Back to the list").clicked() {
                self.fake.ui_edit = None;
            }
            if super::settings::secondary_button(ui, t, "Open it").clicked() {
                self.open_fake(slot);
            }
            if ui.add(egui::Button::new(RichText::new(crate::i18n::tr("Delete")).size(14.0).color(t.danger)).frame(false)).clicked() {
                gone = true;
            }
        });
        if gone {
            // Its slot may be handed to somebody else afterwards, so nothing below
            // this point may write the edited copy back.
            self.remove_fake(slot);
            return;
        }
        ui.add_space(16.0);

        let rect = Rect::from_min_size(ui.cursor().min, vec2(64.0, 64.0));
        super::paint_avatar(ui, rect, dm.user(dm.person_id()).avatar_url(128), &dm.name);
        ui.advance_cursor_after_rect(rect);
        ui.add_space(10.0);

        line(ui, t, "Display name", &mut dm.name, "What the DM list calls them", 64);
        line(ui, t, "Username", &mut dm.username, "the handle underneath it", 32);
        line(ui, t, "Picture", &mut dm.avatar, "https://cdn.discordapp.com/avatars/…", 400);
        line(ui, t, "Banner", &mut dm.banner, "https://cdn.discordapp.com/banners/…", 400);
        line(ui, t, "Member since", &mut dm.since, "2021-04-08, or 8 Apr 2021", 32);
        ui.label(RichText::new("Discord reads the joining date out of someone's id, so this is what their id is built from. Any date works.").size(12.0).color(t.text_muted));
        ui.add_space(12.0);

        line(ui, t, "Pronouns", &mut dm.pronouns, "she/her", 48);
        ui.label(RichText::new("Bio").font(style::medium(14.0)).color(t.header_primary));
        ui.add(TextEdit::multiline(&mut dm.bio).desired_rows(3).desired_width(ui.available_width()).char_limit(190));
        ui.add_space(12.0);

        // Badges, under the bio, as the card draws them.
        ui.label(RichText::new("Badges").font(style::medium(14.0)).color(t.header_primary));
        ui.label(RichText::new("Their id, a badge hash, or a whole https://cdn.discordapp.com/badge-icons/… link.").size(12.0).color(t.text_muted));
        ui.add_space(6.0);
        let mut drop_badge: Option<usize> = None;
        if !dm.badges.is_empty() {
            ui.horizontal_wrapped(|ui| {
                for (i, b) in dm.badges.iter().enumerate() {
                    let r = Rect::from_min_size(ui.cursor().min, vec2(26.0, 26.0));
                    let url = if b.starts_with("http") { b.clone() } else { format!("https://cdn.discordapp.com/badge-icons/{b}.png") };
                    let img = Rect::from_center_size(r.center(), vec2(22.0, 22.0));
                    egui::Image::new(url.as_str()).max_size(vec2(22.0, 22.0)).rounding(4.0).paint_at(ui, img);
                    let hit = ui.interact(r, ui.id().with(("fake-badge", i)), Sense::click()).on_hover_text("Remove this badge");
                    if hit.clicked() {
                        drop_badge = Some(i);
                    }
                    ui.advance_cursor_after_rect(r);
                }
            });
            ui.add_space(6.0);
        }
        if let Some(i) = drop_badge {
            dm.badges.remove(i);
        }
        let mut badge = self.fake.ui_badge.clone();
        ui.horizontal(|ui| {
            let w = (ui.available_width() - 96.0).max(120.0);
            ui.add(TextEdit::singleline(&mut badge).hint_text("e.g. staff, or a badge link").desired_width(w).char_limit(200));
            if super::settings::secondary_button(ui, t, "Add badge").clicked() && !badge.trim().is_empty() {
                dm.badges.push(badge.trim().to_string());
                badge.clear();
            }
        });
        self.fake.ui_badge = badge;
        ui.add_space(12.0);

        if let Some(v) = super::settings::toggle_row(ui, t, "Shows as online", "The green dot; off is grey, as if they were invisible.", dm.online) {
            dm.online = v;
        }

        ui.add_space(10.0);
        super::settings::heading(ui, t, "How they answer");
        if let Some(v) = super::settings::toggle_row(ui, t, "Answered by the AI", "Makes this conversation RustyAI: what you write goes to your model, and its answer comes back as a message from them, in this conversation's own words.", dm.ai) {
            dm.ai = v;
        }
        let mut lines = dm.replies.join("\n");
        ui.label(RichText::new("Otherwise, one line per reply, used in order and then cycled. Leave it empty and they never answer.").size(13.0).color(t.text_muted));
        ui.add(TextEdit::multiline(&mut lines).desired_rows(4).desired_width(ui.available_width()).hint_text("hey\nyeah that's wild\ntell me more"));
        dm.replies = lines.lines().map(str::to_string).filter(|s| !s.trim().is_empty()).collect();
        if dm.ai {
            ui.add_space(6.0);
            ui.label(RichText::new(format!("Model: {}", if self.fake.model.trim().is_empty() { "none picked — open RustyAI and set it" } else { &self.fake.model })).size(13.0).color(t.text_muted));
        }

        ui.add_space(10.0);
        super::settings::heading(ui, t, "The transcript");
        if dm.log.is_empty() {
            super::settings::note(ui, t, "Nothing written yet. Open the conversation and type in it, or write lines here.");
        }
        let mut drop: Option<usize> = None;
        for (i, m) in dm.log.iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                let who = if m.them { dm.name.as_str() } else { "You" };
                ui.label(RichText::new(format!("{}:", who)).font(style::medium(13.0)).color(if m.them { t.header_primary } else { t.accent }));
                ui.label(RichText::new(&m.text).size(13.0).color(t.text_normal));
                if ui.add(egui::Button::new(RichText::new("×").size(14.0).color(t.text_muted)).frame(false)).clicked() {
                    drop = Some(i);
                }
            });
        }
        if let Some(i) = drop {
            dm.log.remove(i);
            for (n, m) in dm.log.iter_mut().enumerate() {
                m.turn = n as u64;
            }
        }
        ui.add_space(8.0);
        let mut text = self.fake.ui_line.clone();
        let them = self.fake.ui_them;
        ui.horizontal(|ui| {
            let w = (ui.available_width() - 190.0).max(120.0);
            ui.add(TextEdit::singleline(&mut text).hint_text("Write a line…").desired_width(w));
            if ui.selectable_label(them, dm.name.clone()).clicked() {
                self.fake.ui_them = true;
            }
            if ui.selectable_label(!them, "You").clicked() {
                self.fake.ui_them = false;
            }
            if super::settings::primary_button(ui, t, "Add").clicked() && !text.trim().is_empty() {
                let turn = dm.log.len() as u64;
                dm.log.push(crate::fake::FakeMsg { turn, them: self.fake.ui_them, text: text.trim().to_string(), at: chrono::Utc::now().to_rfc3339() });
                text.clear();
            }
        });
        self.fake.ui_line = text;

        // Look like a real user: Discord's own answer about a public profile.
        ui.add_space(14.0);
        super::settings::heading(ui, t, "Look like a real user");
        super::settings::note(ui, t, "Paste their user ID — right-click their avatar, Copy User ID. Their name, picture, banner, bio, pronouns and badges come over from Discord, and every one of them stays editable afterwards.");
        let mut query = self.fake.ui_query.clone();
        ui.horizontal(|ui| {
            let w = (ui.available_width() - 96.0).max(120.0);
            ui.add(TextEdit::singleline(&mut query).hint_text("80353590343516160").desired_width(w).char_limit(32));
            if super::settings::primary_button(ui, t, "Fetch").clicked() {
                if let Some(id) = parse_id(&query) {
                    self.want_profile(id, None);
                    self.fake.pending_fetch = Some((slot, id));
                    query.clear();
                }
            }
        });
        self.fake.ui_query = query;

        if dm != before {
            if let Some(cur) = self.fake.get_mut(slot) {
                *cur = dm;
            }
            self.fake.save();
            self.install_fakes();
        }
    }

    /// The list of fake people, and the field that makes another.
    fn fake_new_list(&mut self, ui: &mut Ui, t: &Theme, list: Vec<FakeDm>) {
        let mut name = self.fake.ui_new_name.clone();
        ui.horizontal(|ui| {
            let w = (ui.available_width() - 130.0).max(120.0);
            ui.add(TextEdit::singleline(&mut name).hint_text("Who are they?").desired_width(w).char_limit(64));
            if super::settings::primary_button(ui, t, "Add").clicked() && !name.trim().is_empty() {
                let mut dm = FakeDm::default();
                dm.name = name.trim().to_string();
                dm.username = name.trim().to_lowercase().replace(' ', "").chars().take(32).collect();
                let made = self.fake.add(dm).is_some();
                if made {
                    name.clear();
                    self.install_fakes();
                }
            }
        });
        self.fake.ui_new_name = name;
        ui.add_space(12.0);
        if list.is_empty() {
            super::settings::note(ui, t, "No fake conversations yet. Add one, then open it from your DM list and write in it.");
            return;
        }
        ui.label(RichText::new(format!("{} of {} used", list.len(), MAX_FAKE)).size(13.0).color(t.text_muted));
        ui.add_space(6.0);
        for dm in &list {
            let rect = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), 48.0));
            let resp = ui.interact(rect, ui.id().with(("fake-row", dm.slot)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            if resp.hovered() {
                ui.painter().rect_filled(rect.shrink2(vec2(2.0, 2.0)), 8.0, t.bg_hover);
            }
            let av = Rect::from_min_size(Pos2::new(rect.left() + 10.0, rect.center().y - 16.0), vec2(32.0, 32.0));
            super::paint_avatar(ui, av, Some(dm.user(dm.person_id()).avatar_or_default(64)), &dm.name);
            let x = av.right() + 12.0;
            ui.painter().text(Pos2::new(x, rect.center().y - 8.0), Align2::LEFT_CENTER, dm.name.as_str(), style::medium(15.0), t.header_primary);
            let under = format!("@{} · {} {}", dm.username, dm.log.len(), if dm.log.len() == 1 { "message" } else { "messages" });
            ui.painter().text(Pos2::new(x, rect.center().y + 9.0), Align2::LEFT_CENTER, &under, FontId::proportional(12.0), t.text_muted);
            if dm.ai {
                ui.painter().text(rect.right_center() - vec2(12.0, 0.0), Align2::RIGHT_CENTER, "AI", FontId::proportional(12.0), t.accent);
            }
            if resp.clicked() {
                self.fake.ui_edit = Some(dm.slot);
            }
            ui.advance_cursor_after_rect(rect);
        }
    }

    /// A profile reply that was asked for by the Fetch button: copy the real
    /// person's look onto the fake.
    pub(crate) fn collect_fake_fetch(&mut self) {
        let Some((slot, id)) = self.fake.pending_fetch else { return };
        let Some(Ok(p)) = self.profiles.get(&(id, None)).cloned() else { return };
        self.fake.pending_fetch = None;
        if let Some(f) = self.fake.get_mut(slot) {
            f.name = p.user.global_name.clone().unwrap_or_else(|| p.user.username.clone());
            f.username = p.user.username.clone();
            f.bio = p.bio().unwrap_or_default().to_string();
            f.pronouns = p.pronouns().unwrap_or_default().to_string();
            if let Some(url) = p.user.avatar_url(128) {
                f.avatar = url;
            }
            if let Some(url) = p.banner_url() {
                f.banner = url;
            }
            f.accent = p.accent_color();
            f.badges = p.badges.iter().map(|b| b.icon.clone()).collect();
        }
        self.fake.save();
        self.install_fakes();
    }

    pub(crate) fn remove_fake(&mut self, slot: usize) {
        let id = fake_id(slot);
        let person = self.fake.get(slot).map(|f| f.person_id()).unwrap_or(id);
        self.store.channels.remove(&id);
        self.store.messages.remove(&id);
        self.store.users.remove(&id);
        self.store.users.remove(&person);
        self.profiles.remove(&(person, None));
        self.profiles.remove(&(id, None));
        if self.current_channel == Some(id) {
            self.current_channel = None;
            self.friends_open = true;
        }
        self.fake.remove(slot);
    }

    /// Open a fake conversation. From Settings this closes Settings first, since
    /// that is what "open it" means.
    pub(crate) fn open_fake(&mut self, slot: usize) {
        let id = fake_id(slot);
        self.install_fakes();
        self.current_guild = None;
        self.current_channel = Some(id);
        self.friends_open = false;
        self.requests_open = false;
        self.store_page = None;
        self.settings_open = false;
    }

    /// The AI answers, the catalog and the profile copies all land here, because a
    /// provider's reply arrives as an ordinary API result and nothing else asks.
    pub(crate) fn fake_tick(&mut self) {
        self.collect_models();
        self.collect_usage();
        self.collect_ai_chats();
        self.collect_ai();
        self.collect_fake_fetch();
    }
}

// ---- RustyAI: the popup (the button under Shop) -----------------------------

impl RustCord {
    /// The page opens as a card over the app rather than a column beside the DM
    /// list: a header, the chats down the left, the conversation in the middle and
    /// the composer under it, all one rounded surface with a shadow under it.
    pub(crate) fn rustyai_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let t = self.theme.clone();
        let screen = ctx.screen_rect();

        // The app behind is dimmed, and the dimming swallows clicks, so nothing
        // under the card can be pressed. A click on it closes the page.
        let scrim = egui::Area::new(egui::Id::new("ra_scrim"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .show(&ctx, |ui| {
                ui.painter().rect_filled(screen, 0.0, Color32::from_rgba_unmultiplied(6, 7, 10, 172));
                ui.allocate_rect(screen, Sense::click())
            })
            .inner;

        let w = (screen.width() * 0.74).clamp(560.0, 940.0).min(screen.width() - 32.0);
        let h = (screen.height() * 0.8).clamp(380.0, 720.0).min(screen.height() - 32.0);
        let card = Rect::from_center_size(screen.center(), vec2(w, h));
        let mut close = false;

        egui::Area::new(egui::Id::new("rustyai_card")).order(egui::Order::Foreground).fixed_pos(card.min).show(&ctx, |ui| {
            // A shadow, then the surface, then a hairline.
            for i in 1..6u8 {
                ui.painter().rect_filled(card.translate(vec2(0.0, i as f32 * 1.8)), Rounding::same(18.0), Color32::from_black_alpha((44 - i * 7).max(4)));
            }
            ui.painter().rect_filled(card, Rounding::same(18.0), t.bg_primary);
            ui.painter().rect_stroke(card, Rounding::same(18.0), Stroke::new(1.0_f32, t.border_subtle));

            // The card's regions, worked out by hand: panels inside a floating
            // area fight with the panels of the app, and this is exact.
            let head = Rect::from_min_max(card.left_top(), pos2(card.right(), card.top() + 64.0));
            let foot = Rect::from_min_max(pos2(card.left(), card.bottom() - 92.0), card.right_bottom());
            let body = Rect::from_min_max(head.left_bottom(), foot.left_top());
            let dock_w = if self.fake.dock { 216.0 } else { 0.0 };
            let set_w = if self.fake.ui_models { 288.0 } else { 0.0 };
            let dock = Rect::from_min_max(body.left_top(), pos2(body.left() + dock_w, body.bottom()));
            let settings = Rect::from_min_max(pos2(body.right() - set_w, body.top()), body.right_bottom());
            let middle = Rect::from_min_max(pos2(dock.right(), body.top()), settings.left_bottom());
            ui.painter().line_segment([head.left_bottom(), head.right_bottom()], Stroke::new(1.0_f32, t.border_subtle));
            if dock_w > 0.0 {
                ui.painter().line_segment([dock.right_top(), dock.right_bottom()], Stroke::new(1.0_f32, t.border_subtle));
            }
            if set_w > 0.0 {
                ui.painter().line_segment([settings.left_top(), settings.left_bottom()], Stroke::new(1.0_f32, t.border_subtle));
            }

            if ui
                .allocate_ui_at_rect(head, |ui| {
                    Frame::none().inner_margin(Margin { top: 15.0, bottom: 0.0, left: 18.0, right: 16.0 }).show(ui, |ui| self.ai_head(ui, &t)).inner
                })
                .inner
            {
                close = true;
            }
            if dock_w > 0.0 {
                ui.allocate_ui_at_rect(dock, |ui| {
                    Frame::none().fill(t.bg_secondary).inner_margin(Margin { top: 12.0, bottom: 12.0, left: 12.0, right: 12.0 }).show(ui, |ui| self.ai_dock(ui, &t));
                });
            }
            if set_w > 0.0 {
                ui.allocate_ui_at_rect(settings, |ui| {
                    Frame::none().fill(t.bg_secondary).inner_margin(Margin { top: 12.0, bottom: 12.0, left: 14.0, right: 14.0 }).show(ui, |ui| self.ai_settings(ui, &t));
                });
            }
            ui.allocate_ui_at_rect(middle, |ui| {
                Frame::none().inner_margin(Margin { top: 14.0, bottom: 4.0, left: 18.0, right: 18.0 }).show(ui, |ui| self.ai_bubbles(ui, &t));
            });
            ui.allocate_ui_at_rect(foot, |ui| {
                Frame::none().inner_margin(Margin { top: 6.0, bottom: 14.0, left: 18.0, right: 18.0 }).show(ui, |ui| self.ai_compose(ui, &t));
            });
            // A reply arrives on the event pump, not on an interaction: ask for the
            // next frame while one is outstanding.
            if self.fake.busy {
                ctx.request_repaint();
            }
        });

        let outside = ctx.input(|i| i.pointer.button_clicked(egui::PointerButton::Primary) && !card.contains(i.pointer.interact_pos().unwrap_or(Pos2::new(-1.0, -1.0))));
        if close || (scrim.clicked() && outside) {
            self.store_page = None;
            self.friends_open = true;
            self.requests_open = false;
        }
    }

    /// The header: the name, what it is, the buttons. True when it should close.
    fn ai_head(&mut self, ui: &mut Ui, t: &Theme) -> bool {
        ui.horizontal(|ui| {
            let mark = Rect::from_min_size(ui.cursor().min, vec2(34.0, 34.0));
            // A small gradient tile, so the card has a face of its own.
            for (i, c) in [0x5865f2u32, 0x7b5cf0, 0xa15cf0, 0xdb4ecf].iter().enumerate() {
                let x = mark.left() + i as f32 * (mark.width() / 4.0);
                ui.painter().rect_filled(Rect::from_min_size(Pos2::new(x, mark.top()), vec2(mark.width() / 4.0 + 1.0, mark.height())), if i == 0 { Rounding { nw: 10.0, ne: 0.0, sw: 0.0, se: 0.0 } } else if i == 3 { Rounding { nw: 0.0, ne: 10.0, se: 0.0, sw: 0.0 } } else { Rounding::same(0.0) }, rgba(*c));
            }
            ui.painter().text(mark.center(), Align2::CENTER_CENTER, "✦", FontId::proportional(17.0), Color32::WHITE);
            ui.advance_cursor_after_rect(mark);
            ui.add_space(6.0);
            ui.vertical(|ui| {
                ui.label(RichText::new("RustyAI").font(style::medium(17.0)).color(t.header_primary));
                let model = self.fake.model.clone();
                let sub = if model.trim().is_empty() { "no model picked yet".to_string() } else { format!("{} · {}", self.fake.provider.label(), model) };
                ui.label(RichText::new(sub).size(12.0).color(t.text_muted));
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if pill(ui, t, "✕").clicked() {
                    return true;
                }
                let open = self.fake.ui_models;
                if pill(ui, t, "Settings").clicked() {
                    self.fake.ui_models = !open;
                }
                if pill(ui, t, "OntoDMS").clicked() {
                    self.onto_dms();
                }
                let dock = self.fake.dock;
                if pill(ui, t, if dock { "Hide chats" } else { "Chats" }).clicked() {
                    self.fake.dock = !dock;
                    self.fake.save();
                }
                false
            })
            .inner
        })
        .inner
    }

    /// The chat dock: every conversation as a card.
    fn ai_dock(&mut self, ui: &mut Ui, t: &Theme) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Chats").font(style::medium(14.0)).color(t.header_primary));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if pill(ui, t, "New").clicked() {
                    self.fake.new_chat();
                }
            });
        });
        ui.add_space(8.0);
        let active = self.fake.active_chat;
        let chats = self.fake.chats.clone();
        let mut pick: Option<u32> = None;
        let mut del: Option<u32> = None;
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            for c in chats {
                let rect = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), 52.0));
                let sel = Some(c.id) == active;
                let resp = ui.interact(rect, ui.id().with(("ai-chat", c.id)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                ui.painter().rect_filled(rect.shrink2(vec2(1.0, 1.0)), 12.0, if sel { t.bg_selected } else if resp.hovered() { t.bg_hover } else { Color32::TRANSPARENT });
                ui.painter().text(rect.min + vec2(12.0, 10.0), Align2::LEFT_TOP, clip(&c.title, 22), FontId::proportional(14.0), t.text_normal);
                ui.painter().text(rect.min + vec2(12.0, 30.0), Align2::LEFT_TOP, format!("{} · {} messages", c.model.rsplit('/').next().unwrap_or(&c.model), c.log.len()), FontId::proportional(11.0), t.text_muted);
                let x = Rect::from_min_size(rect.right_center() - vec2(20.0, 8.0), vec2(16.0, 16.0));
                let xb = ui.interact(x, ui.id().with(("ai-chat-del", c.id)), Sense::click()).on_hover_text("Delete this chat");
                if resp.hovered() || xb.hovered() {
                    ui.painter().text(x.center(), Align2::CENTER_CENTER, "✕", FontId::proportional(11.0), if xb.hovered() { t.danger } else { t.text_muted });
                }
                if xb.clicked() {
                    del = Some(c.id);
                } else if resp.clicked() {
                    pick = Some(c.id);
                }
                ui.advance_cursor_after_rect(rect);
            }
        });
        if let Some(id) = pick {
            self.fake.active_chat = Some(id);
            self.fake.save();
        }
        if let Some(id) = del {
            self.fake.chats.retain(|c| c.id != id);
            if self.fake.active_chat == Some(id) {
                self.fake.active_chat = self.fake.chats.first().map(|c| c.id);
            }
            self.fake.save();
        }
    }

    /// The conversation, as bubbles: theirs on the left, yours on the right, with a
    /// face beside each run like Discord's does.
    fn ai_bubbles(&mut self, ui: &mut Ui, t: &Theme) {
        let chat = self.fake.chat_mut().map(|c| c.clone()).unwrap_or_default();
        if chat.log.is_empty() {
            ui.add_space(28.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("RustyAI").font(style::medium(22.0)).color(t.header_primary));
                ui.add_space(4.0);
                ui.label(RichText::new("Your key, your model, on this PC. Nothing here is sent to Discord, and your Discord token is never sent to a provider.").size(13.0).color(t.text_muted).weak());
            });
            return;
        }
        ScrollArea::vertical().auto_shrink([false, false]).stick_to_bottom(true).show(ui, |ui| {
            let widest = ((ui.available_width() - 44.0) * 0.74).max(180.0);
            let face = self.fake.list.iter().find(|f| f.name == "RustyAI").and_then(|f| (!f.avatar.trim().is_empty()).then(|| f.avatar.clone()));
            for m in &chat.log {
                if m.text.trim().is_empty() {
                    if !m.them || !self.fake.busy {
                        continue;
                    }
                }
                let mut job = egui::text::LayoutJob::simple_singleline(m.text.clone(), FontId::proportional(15.0), if m.them { t.text_normal } else { t.header_primary });
                job.wrap.max_width = (widest - 26.0).max(60.0);
                let galley = ui.fonts(|f| f.layout_job(job));
                let pad = vec2(15.0, 11.0);
                let bw = (galley.size().x + pad.x * 2.0).min(widest);
                let bh = galley.size().y + pad.y * 2.0;
                let row = ui.available_width();
                let (r, _) = ui.allocate_exact_size(vec2(row, bh + 10.0), Sense::hover());
                // Theirs starts after their face; yours runs to the right edge.
                let bubble = if m.them {
                    Rect::from_min_size(r.min + vec2(34.0, 0.0), vec2(bw.min(widest - 34.0), bh))
                } else {
                    Rect::from_min_size(Pos2::new(r.right() - bw, r.top()), vec2(bw, bh))
                };
                let fill = if m.them { t.bg_secondary } else { mix(t.accent, t.bg_secondary, 0.72) };
                let round = if m.them {
                    Rounding { nw: 14.0, ne: 14.0, sw: 4.0, se: 14.0 }
                } else {
                    Rounding { nw: 14.0, ne: 14.0, sw: 14.0, se: 4.0 }
                };
                ui.painter().rect_filled(bubble, round, fill);
                ui.painter().galley(bubble.min + pad, galley, if m.them { t.text_normal } else { t.header_primary });
                if m.them {
                    // Their face at the head of the bubble, as Discord puts one
                    // beside a run of messages.
                    let av = Rect::from_min_size(Pos2::new(r.left(), bubble.top() + 2.0), vec2(26.0, 26.0));
                    super::paint_avatar(ui, av, face.clone(), "RustyAI");
                }
            }
            if self.fake.busy {
                ui.label(RichText::new("RustyAI is typing…").size(12.0).color(t.text_muted).italics());
            }
        });
    }

    /// The composer: a rounded field with the send button in it. Typing works
    /// because the draft lives on the app between frames, and the field is measured
    /// inside its own frame rather than from outside it.
    fn ai_compose(&mut self, ui: &mut Ui, t: &Theme) {
        let mut draft = std::mem::take(&mut self.fake.ui_draft);
        let mut send = false;
        Frame::none()
            .fill(t.bg_secondary)
            .rounding(14.0)
            .stroke(Stroke::new(1.0_f32, t.border_subtle))
            .inner_margin(Margin { top: 10.0, bottom: 10.0, left: 14.0, right: 10.0 })
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_top(|ui| {
                    let bw = 74.0;
                    let w = (ui.available_width() - bw - 8.0).max(80.0);
                    let resp = ui.add(
                        TextEdit::multiline(&mut draft)
                            .font(FontId::proportional(15.0))
                            .hint_text("Message RustyAI…")
                            .desired_width(w)
                            .desired_rows(2)
                            .frame(false)
                            .char_limit(4000),
                    );
                    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter) && !i.modifiers.shift);
                    if (resp.lost_focus() && enter) || (resp.has_focus() && enter && !draft.trim().is_empty()) {
                        send = true;
                    }
                    if pill(ui, t, "Send ↵").clicked() {
                        send = true;
                    }
                });
            });
        if send && !draft.trim().is_empty() {
            let text = draft.trim().to_string();
            draft.clear();
            self.fake.ui_draft = draft;
            self.ai_send(text);
        } else {
            self.fake.ui_draft = draft;
        }
        if !self.fake.notice.is_empty() {
            ui.add_space(2.0);
            let n = self.fake.notice.clone();
            ui.label(RichText::new(n).size(12.0).color(t.text_muted));
        }
    }

    /// The settings column: provider, key, models and personality.
    fn ai_settings(&mut self, ui: &mut Ui, t: &Theme) {
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.label(RichText::new("Provider").font(style::medium(14.0)).color(t.header_primary));
            let cur = self.fake.provider;
            let mut pick = None;
            ui.horizontal_wrapped(|ui| {
                for p in Provider::ALL {
                    if ui.selectable_label(cur == p, p.label()).clicked() {
                        pick = Some(p);
                    }
                }
            });
            if let Some(p) = pick {
                self.fake.provider = p;
                self.fake.catalog.clear();
                self.fake.save();
            }
            ui.add_space(10.0);
            let p = self.fake.provider;
            let hint = p.key_hint();
            let mut key = self.fake.key(p).to_string();
            field(ui, t, "API key", &mut key, hint, 200);
            if key.trim() != self.fake.key(p) {
                self.fake.set_key(p, key.trim());
            }
            if p == Provider::Custom {
                let mut base = self.fake.base.clone();
                field(ui, t, "Base URL", &mut base, "https://your-server/v1", 300);
                if base != self.fake.base {
                    self.fake.base = base;
                    self.fake.save();
                }
            }
            if let Some(v) = super::settings::toggle_row(ui, t, "Paid plan", "The provider's catalog is one list for everyone; its tier marks on each model say what your account may call. Left off, only the free models are offered.", self.fake.paid) {
                self.fake.paid = v;
                self.fake.save();
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if super::settings::secondary_button(ui, t, "Load models").clicked() {
                    self.load_models();
                }
                if self.fake.busy {
                    ui.label(RichText::new("…").size(13.0).color(t.text_muted));
                }
            });
            ui.add_space(6.0);
            ui.label(RichText::new("Model").font(style::medium(14.0)).color(t.header_primary));
            let cat = self.fake.catalog.clone();
            if cat.is_empty() {
                ui.label(RichText::new("Load them to pick one. Only the tiers your plan covers are listed.").size(12.0).color(t.text_muted));
            } else {
                let mut chosen: Option<String> = None;
                for (id, name, tier) in cat {
                    if ui.selectable_label(self.fake.model == id, format!("{}  ·  {}", name, tier)).clicked() {
                        chosen = Some(id);
                    }
                }
                if let Some(id) = chosen {
                    self.fake.model = id;
                    self.fake.save();
                }
            }
            ui.add_space(10.0);
            ui.label(RichText::new("Personality").font(style::medium(14.0)).color(t.header_primary));
            let mut per = self.fake.personality.clone();
            ui.add(TextEdit::multiline(&mut per).desired_rows(4).desired_width(ui.available_width()).hint_text("Talk like a shipmate: short answers, no lectures."));
            if per != self.fake.personality {
                self.fake.personality = per;
                self.fake.save();
            }
        });
    }

    fn load_models(&mut self) {
        let p = self.fake.provider;
        let base = self.fake.base.clone();
        let Some(url) = p.models_url(&base) else { return };
        let key = self.fake.key(p).to_string();
        let (name, prefix) = p.auth_header();
        let mut headers = vec![("Content-Type".to_string(), "application/json".to_string())];
        if !key.is_empty() {
            headers.push((name.to_string(), format!("{prefix}{key}")));
        }
        self.fake.busy = true;
        self.fake.notice = String::new();
        let tag = "ai:models".to_string();
        self.api_results.remove(&tag);
        self.api_pending.insert(tag.clone());
        self.backend.send(crate::backend::Command::External { tag, method: reqwest::Method::GET, url, headers: headers.clone(), body: None });
        if let Some(u) = p.usage_url(&base) {
            let tag = "ai:usage".to_string();
            self.api_results.remove(&tag);
            self.api_pending.insert(tag.clone());
            self.backend.send(crate::backend::Command::External { tag, method: reqwest::Method::GET, url: u, headers, body: None });
        }
    }

    pub(crate) fn collect_models(&mut self) {
        let Some(res) = self.api_take("ai:models") else { return };
        self.fake.busy = false;
        self.api_pending.remove("ai:models");
        let p = self.fake.provider;
        let paid = self.fake.paid;
        if let Ok(v) = res {
            let body = v.get("body").cloned().unwrap_or(serde_json::Value::Null);
            self.fake.catalog = crate::fake::Fake::parse_models(p, &body, paid, paid);
        }
    }

    /// Whether the key's plan covers the paid tiers, from the provider's own
    /// answer, so the model list never offers one it would refuse.
    pub(crate) fn collect_usage(&mut self) {
        let Some(res) = self.api_take("ai:usage") else { return };
        self.api_pending.remove("ai:usage");
        let Ok(v) = res else { return };
        let body = v.get("body").cloned().unwrap_or(serde_json::Value::Null);
        let paid = looks_paid(&body);
        if paid != self.fake.paid {
            self.fake.paid = paid;
            self.fake.save();
        }
    }

    fn ai_send(&mut self, text: String) {
        if self.fake.chats.is_empty() {
            let id = self.fake.new_chat();
            self.fake.active_chat = Some(id);
        }
        let Some(id) = self.fake.active_chat.or_else(|| self.fake.chats.first().map(|c| c.id)) else { return };
        let Some(chat) = self.fake.chats.iter().find(|c| c.id == id).cloned() else { return };
        let now = chrono::Utc::now().to_rfc3339();
        let turn = chat.log.len() as u64;
        let mut ready = chat;
        ready.log.push(crate::fake::FakeMsg { turn, them: false, text, at: now.clone() });
        ready.log.push(crate::fake::FakeMsg { turn: turn + 1, them: true, text: String::new(), at: now });
        if ready.model.trim().is_empty() {
            ready.model = self.fake.model.clone();
        }
        if ready.title.starts_with("Chat ") {
            ready.title = ready.log.first().map(|m| m.text.chars().take(24).collect::<String>()).unwrap_or(ready.title.clone());
        }
        let Some((url, headers, body)) = self.fake.request(&ready) else {
            if let Some(c) = self.fake.chats.iter_mut().find(|c| c.id == id) {
                *c = ready;
            }
            self.fake.save();
            return;
        };
        if let Some(c) = self.fake.chats.iter_mut().find(|c| c.id == id) {
            *c = ready;
        }
        let tag = format!("ai:chat:{id}");
        self.api_results.remove(&tag);
        self.api_pending.insert(tag.clone());
        self.fake.busy = true;
        self.fake.notice = String::new();
        self.backend.send(crate::backend::Command::External { tag, method: reqwest::Method::POST, url, headers, body: Some(body) });
        self.fake.save();
    }

    pub(crate) fn collect_ai_chats(&mut self) {
        let ids: Vec<u32> = self.fake.chats.iter().map(|c| c.id).collect();
        for id in ids {
            let tag = format!("ai:chat:{id}");
            let Some(res) = self.api_take(&tag) else { continue };
            self.api_pending.remove(&tag);
            self.fake.busy = false;
            let text = self.answer_text(res);
            let mounted = self.fake.chats.iter().find(|c| c.id == id).and_then(|c| c.mounted);
            if let Some(c) = self.fake.chats.iter_mut().find(|c| c.id == id) {
                if let Some(last) = c.log.last_mut() {
                    last.text = text.clone();
                }
            }
            if let Some(slot) = mounted {
                if let Some(f) = self.fake.get_mut(slot) {
                    let turn = f.log.len() as u64;
                    f.log.push(crate::fake::FakeMsg { turn, them: true, text, at: chrono::Utc::now().to_rfc3339() });
                }
            }
            self.fake.save();
            self.install_fakes();
        }
    }

    /// Whatever a provider came back with, or the reason it didn't. Shown as the
    /// message itself, so a refusal is visible rather than a silent chat.
    fn answer_text(&self, res: Result<serde_json::Value, String>) -> String {
        let p = self.fake.provider;
        match res {
            Ok(v) => {
                let status = v["status"].as_u64().unwrap_or(0);
                let body = v.get("body").cloned().unwrap_or(serde_json::Value::Null);
                crate::fake::Fake::parse_reply(p, &body).unwrap_or_else(|| match status {
                    401 | 403 => "That key wasn't accepted, or the model isn't on your plan.".to_string(),
                    s if s >= 400 => format!("The provider answered {s}."),
                    _ => "No answer came back.".to_string(),
                })
            }
            Err(e) => format!("Couldn't reach the provider: {e}"),
        }
    }

    /// OntoDMS: the chat in the DM list as a person called RustyAI.
    fn onto_dms(&mut self) {
        let Some(id) = self.fake.active_chat.or_else(|| self.fake.chats.first().map(|c| c.id)) else { return };
        let chat = self.fake.chats.iter().find(|c| c.id == id).cloned().unwrap_or_default();
        if let Some(slot) = chat.mounted {
            self.open_fake(slot);
            return;
        }
        let mut dm = FakeDm::default();
        dm.name = "RustyAI".into();
        dm.username = "rustyai".into();
        dm.bio = "A bot that lives on this PC. Your key, your model, your rules.".into();
        dm.pronouns = "it/its".into();
        dm.online = true;
        dm.ai = true;
        dm.avatar = "bytes://rustyai.png".into();
        dm.banner = "bytes://rustyai.png".into();
        dm.log = chat.log.clone();
        for (n, m) in dm.log.iter_mut().enumerate() {
            m.turn = n as u64;
        }
        let Some(slot) = self.fake.add(dm) else { return };
        if let Some(c) = self.fake.chats.iter_mut().find(|c| c.id == id) {
            c.mounted = Some(slot);
        }
        self.fake.save();
        self.install_fakes();
        self.open_fake(slot);
        self.toast(crate::i18n::tr("RustyAI is in your DM list now."), false);
    }
}

// ---- Settings → Fun ---------------------------------------------------------

impl RustCord {
    pub(crate) fn fun_tab(&mut self, ui: &mut Ui, t: &Theme) {
        super::settings::heading(ui, t, "Fun");
        super::settings::note(ui, t, "Ten effects, drawn on this PC and sent nowhere. All of them are off until you switch one on, and each paints over the app rather than rebuilding it, so turning one off leaves nothing behind.");
        ui.add_space(16.0);
        for f in crate::fun::FEATURES {
            let on = self.fun.on(f.key);
            let row = super::settings::toggle_row(ui, t, f.title, &format!("{} {}", f.desc, f.where_to), on);
            if let Some(v) = row {
                self.fun.set(f.key, v);
                self.ctx.request_repaint();
            }
        }
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if super::settings::secondary_button(ui, t, "Turn everything off").clicked() {
                self.fun.all_off();
                self.ctx.request_repaint();
            }
            if super::settings::secondary_button(ui, t, "Throw confetti").clicked() {
                self.fun.boom();
                self.ctx.request_repaint();
            }
        });
    }
}

// ---- shared bits ------------------------------------------------------------

/// A labelled single-line field, drawn as one rounded well like the rest of
/// RustCord's settings.
fn line(ui: &mut Ui, t: &Theme, label: &str, text: &mut String, hint: &str, limit: usize) {
    ui.label(RichText::new(label).font(style::medium(14.0)).color(t.header_primary));
    field(ui, t, "", text, hint, limit);
}

fn field(ui: &mut Ui, t: &Theme, label: &str, text: &mut String, hint: &str, limit: usize) {
    if !label.is_empty() {
        ui.label(RichText::new(label).font(style::medium(14.0)).color(t.header_primary));
    }
    let w = ui.available_width();
    Frame::none()
        .fill(Color32::from_black_alpha(31))
        .stroke(Stroke::new(1.0_f32, t.border_subtle))
        .rounding(8.0)
        .inner_margin(Margin::symmetric(10.0, 8.0))
        .show(ui, |ui| {
            ui.set_width(w);
            ui.add(TextEdit::singleline(text).hint_text(hint).frame(false).char_limit(limit).desired_width((w - 20.0).max(40.0)));
        });
    ui.add_space(10.0);
}

/// A rounded button that suits a card rather than a form.
fn pill(ui: &mut Ui, t: &Theme, label: &str) -> egui::Response {
    let resp = ui.add(
        egui::Button::new(RichText::new(label).size(13.0).color(t.text_normal))
            .fill(t.bg_hover)
            .rounding(11.0)
            .stroke(Stroke::new(1.0_f32, t.border_subtle))
            .min_size(vec2(0.0, 30.0)),
    );
    if resp.hovered() {
        ui.painter().rect_stroke(resp.rect, 11.0, Stroke::new(1.0_f32, t.accent));
    }
    resp
}

/// Digits out of a pasted ID, an `@mention`, or a profile link.
fn parse_id(raw: &str) -> Option<Id> {
    let digits: String = raw.trim().chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() < 15 || digits.len() > 21 {
        return None;
    }
    let n = digits.parse::<u64>().ok()?;
    Some(Id(n))
}

/// Whether a plan answer says the account pays. Anything naming a paid tier counts,
/// and so does a wallet with money in it; "free", or no answer, leaves it off.
fn looks_paid(v: &serde_json::Value) -> bool {
    const TIERS: [&str; 8] = ["premium", "pro", "paid", "plus", "ultra", "max", "enterprise", "unlimited"];
    fn walk(key: &str, v: &serde_json::Value) -> bool {
        let k = key.to_lowercase();
        match v {
            serde_json::Value::String(s) => {
                let s = s.to_lowercase();
                (k.contains("plan") || k.contains("tier") || k.contains("type") || k.contains("name") || k.contains("subscription")) && TIERS.iter().any(|t| s.contains(t))
            }
            serde_json::Value::Number(n) => (k.contains("balance") || k.contains("credit") || k.contains("wallet") || k.contains("deposit")) && n.as_f64().unwrap_or(0.0) > 0.0,
            serde_json::Value::Array(a) => a.iter().any(|x| walk(key, x)),
            serde_json::Value::Object(m) => m.iter().any(|(k, x)| walk(k, x)),
            _ => false,
        }
    }
    walk("", v)
}

/// A colour from the 0xRRGGBB Discord uses in its JSON.
fn rgba(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// `a` toward `b`, by `k` of 0..1.
fn mix(a: Color32, b: Color32, k: f32) -> Color32 {
    let k = k.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (x as f32 * (1.0 - k) + y as f32 * k) as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

fn clip(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        return s.to_string();
    }
    let mut out: String = s.chars().take(n).collect();
    out.push('…');
    out
}
