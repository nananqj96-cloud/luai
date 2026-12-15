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
use eframe::egui::{self, Align, Align2, Color32, FontId, Frame, Layout, Margin, Pos2, Rect, RichText, Rounding, ScrollArea, Sense, Stroke, TextEdit, Ui, Vec2, pos2, vec2};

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
        picture_row(ui, t, "Picture", &mut dm.avatar, false, &dm.name);
        picture_row(ui, t, "Banner", &mut dm.banner, true, &dm.name);
        line(ui, t, "Member since", &mut dm.since, "2021-04-08, or 8 Apr 2021", 32);
        ui.label(RichText::new("Discord reads the joining date out of someone's id, so this is what their id is built from. Any date works.").size(12.0).color(t.text_muted));
        ui.add_space(12.0);

        line(ui, t, "Pronouns", &mut dm.pronouns, "she/her", 48);
        ui.label(RichText::new("Bio").font(style::medium(14.0)).color(t.header_primary));
        ui.add(TextEdit::multiline(&mut dm.bio).desired_rows(3).desired_width(ui.available_width()).char_limit(190));
        ui.add_space(12.0);

        // Badges: the same switch-a-badge grid as your own profile, so it is a
        // click rather than typing a hash. Discord's own list when it has been
        // read, and the badges Discord has always served by name otherwise.
        super::settings::heading(ui, t, "Badges");
        super::settings::note(ui, t, "Switch on what they wear. It shows on their profile card here, and nowhere else — Discord is never told.");
        ui.add_space(8.0);
        let mut picked = dm.badges.clone();
        let mut search = self.fake.ui_badge.clone();
        if badge_switches(ui, t, &self.badge_catalog(self.store.me_id().unwrap_or_default()).unwrap_or_default(), &mut picked, &mut search) {
            dm.badges = picked;
            self.fake.ui_badge = search;
        } else {
            self.fake.ui_badge = search;
        }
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
            ui.label(RichText::new(format!("Model: {}", if self.fake.model.trim().is_empty() { "none picked — open RustyAI and set it".to_string() } else { self.fake.model.clone() })).size(13.0).color(t.text_muted));
            // How this one talks, ahead of the global personality: two fake people,
            // two voices.
            ui.label(RichText::new("Personality").font(style::medium(14.0)).color(t.header_primary));
            let mut per = dm.personality.clone();
            ui.add(TextEdit::multiline(&mut per).desired_rows(2).desired_width(ui.available_width()).hint_text("how they talk: dry, one line, types in lowercase…").char_limit(800));
            if per != dm.personality {
                dm.personality = per;
            }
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

        // The app behind is dimmed — painted, never a click-catcher. A screen-wide
        // layer that takes the mouse is what made the app unusable whenever the card
        // above it failed to draw for any reason: nothing could be pressed and
        // nothing could close it. So the dim is decoration, and the click that
        // should close the card is read from the raw pointer further down instead.
        egui::Area::new(egui::Id::new("ra_scrim"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .interactable(false)
            .show(&ctx, |ui| {
                let (r, _) = ui.allocate_exact_size(screen.size(), Sense::hover());
                ui.painter().rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(6, 7, 10, 172));
            });

        // Never bigger than the window, never so big that a shrunk or restored
        // window would leave the card with nothing to hold.
        let cw = screen.width().max(360.0);
        let ch = screen.height().max(360.0);
        let w = (cw * 0.74).clamp(560.0, 940.0).min(cw - 24.0).min(cw);
        let h = (ch * 0.8).clamp(380.0, 720.0).min(ch - 24.0).min(ch);
        let card_at = Rect::from_center_size(screen.center(), vec2(w, h));
        let (head_h, foot_h) = (64.0, 92.0);
        // The frame this card was first drawn in: the click that opened it is the
        // same click, and it must not also be the click that closes it.
        let shown_before = ctx.data(|d| d.get_temp::<u64>(egui::Id::new("ra_seen"))).is_some();
        let mut close = false;

        // The card is drawn behind a panic guard. Its layout is hand-computed (the
        // bands are placed at exact rects rather than laid out by egui), and a failure
        // inside it used to take the whole window down: a panic in the frame callback
        // ends the process. Here it ends the card instead — the panic hook already
        // wrote the backtrace to rustcord.log — and the app stays open.
        let drew = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            egui::Area::new(egui::Id::new("rustyai_card"))
                .order(egui::Order::Foreground)
                .fixed_pos(card_at.min)
                .constrain(true)
                .show(&ctx, |ui| self.ai_card(ui, &t, w, h, head_h, foot_h, &mut close));
        }));
        if drew.is_err() {
            log::error!("rustyai: the card failed to draw, so it was closed rather than ending the app");
            close = true;
        }

        // Close: the ✕, the Escape key, or a click anywhere outside the card. All of
        // them read the pointer directly, so the card can be got rid of whatever
        // else is on screen — which is the whole point after a stuck dim.
        let hit = ctx.input(|i| i.pointer.button_clicked(egui::PointerButton::Primary));
        let inside = ctx.input(|i| i.pointer.hover_pos().is_some_and(|p| card_at.expand(6.0).contains(p)));
        let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        if close || escape || (shown_before && hit && !inside) {
            self.store_page = None;
            self.friends_open = true;
            self.requests_open = false;
            ctx.data_mut(|d| d.remove::<u64>(egui::Id::new("ra_seen")));
        } else {
            ctx.data_mut(|d| d.insert_temp(egui::Id::new("ra_seen"), ctx.cumulative_pass_nr() as u64));
        }
    }

    /// What is inside the RustyAI card: three bands, and the middle row's columns.
    ///
    /// Split out of `rustyai_ui` so the whole of it can be run under a panic guard
    /// (see there). Sizes coming in are clamped and every band's is checked, because a
    /// band handed a negative or not-a-number width lays out into an invalid rect,
    /// which is what a narrow window used to turn into a dead process.
    #[allow(clippy::too_many_arguments)]
    fn ai_card(&mut self, ui: &mut Ui, t: &Theme, w: f32, h: f32, head_h: f32, foot_h: f32, close: &mut bool) {
        let ctx = ui.ctx().clone();
        let w = whole(w, 320.0);
        let h = whole(h, 240.0);
        // An area sizes itself to what is put in it, so it has to be told
        // the card's size before anything is laid out inside it.
        ui.set_width(w);
        ui.set_height(h);
        let card = Rect::from_min_size(ui.cursor().min, vec2(w, h));
        for i in 1..6u8 {
            ui.painter().rect_filled(card.translate(vec2(0.0, i as f32 * 1.8)), Rounding::same(18.0), Color32::from_black_alpha((44 - i * 7).max(4)));
        }
        Frame::none()
            .fill(t.bg_primary)
            .rounding(18.0)
            .stroke(Stroke::new(1.0_f32, t.border_subtle))
            .show(ui, |ui| {
                ui.set_width(w);
                ui.set_height(h);
                let top = ui.cursor().min;
                // The card's three bands, then the middle row's columns. Each
                // gets a child ui at an exact rect — and its own id, because
                // two children of one ui without an id salt share an id, and
                // that is what put the bubbles and the settings column over
                // the DM list instead of inside the card.
                if band(ui, vec2(w, head_h), "head", |ui| self.ai_head(ui, &t)).0 {
                    *close = true;
                }
                let row_y = top.y + head_h;
                ui.painter().line_segment([pos2(top.x, row_y), pos2(top.x + w, row_y)], Stroke::new(1.0_f32, t.border_subtle));
                let row_h = (h - head_h - foot_h).max(120.0);
                // Both columns take at most a third of the card each, and the conversation
                // keeps the rest: a narrow window can never leave a band with nothing
                // valid to draw in.
                let dock_w: f32 = if self.fake.dock { 216.0_f32.min(w * 0.33) } else { 0.0 };
                let set_w: f32 = if self.fake.ui_models { 288.0_f32.min(w * 0.33) } else { 0.0 };
                ui.horizontal_top(|ui| {
                    if dock_w > 0.0 {
                        let (_, r) = band(ui, vec2(dock_w, row_h), "dock", |ui| {
                            Frame::none().fill(t.bg_secondary).inner_margin(Margin::same(12.0)).show(ui, |ui| self.ai_dock(ui, &t));
                        });
                        ui.painter().line_segment([r.right_top(), r.right_bottom()], Stroke::new(1.0_f32, t.border_subtle));
                    }
                    band(ui, vec2((w - dock_w - set_w).max(w * 0.34), row_h), "bubbles", |ui| {
                        Frame::none().inner_margin(Margin { top: 14.0, bottom: 6.0, left: 18.0, right: 18.0 }).show(ui, |ui| self.ai_bubbles(ui, &t));
                    });
                    if set_w > 0.0 {
                        let (_, r) = band(ui, vec2(set_w, row_h), "settings", |ui| {
                            Frame::none().fill(t.bg_secondary).inner_margin(Margin::same(14.0)).show(ui, |ui| self.ai_settings(ui, &t));
                        });
                        ui.painter().line_segment([r.left_top(), r.left_bottom()], Stroke::new(1.0_f32, t.border_subtle));
                    }
                });
                band(ui, vec2(w, foot_h), "compose", |ui| self.ai_compose(ui, &t));
                let _ = top;
            });
        // A reply lands on the event pump rather than on a click: ask for
        // the next frame while one is outstanding.
        if self.fake.busy {
            ctx.request_repaint();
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
        // There is always something to mount: with no chats yet, make one, which is
        // what the button means when pressed straight after opening the page.
        if self.fake.chats.is_empty() {
            let id = self.fake.new_chat();
            self.fake.active_chat = Some(id);
        }
        let Some(id) = self.fake.active_chat.or_else(|| self.fake.chats.first().map(|c| c.id)) else { return };
        let chat = self.fake.chats.iter().find(|c| c.id == id).cloned();
        let Some(chat) = chat else { return };

        // Already mounted, and still there: just go to it. It has to be checked in
        // the store rather than in the saved list — the conversation being written in
        // fake.json says nothing about its channel still being on screen (Discord's
        // READY replaces the channel map), and this used to answer "it's already in
        // your DM list" about a DM list that had no such entry.
        if let Some(slot) = chat.mounted {
            let present = self.fake.get(slot).is_some_and(|f| self.store.channels.contains_key(&f.id()));
            if present {
                self.open_fake(slot);
                self.toast(crate::i18n::tr("That chat is already in your DM list."), false);
                return;
            }
            // On paper it exists and on screen it doesn't: put it back, then fall
            // through and mount it properly.
            self.fake_fp = 0;
            self.install_fakes();
        }
        let log = chat.log.clone();

        // Re-use a RustyAI conversation rather than piling up duplicates.
        let existing = self.fake.list.iter().position(|f| f.ai && f.name == "RustyAI");
        let slot = match existing {
            Some(_) => {
                let n = self.fake.list.iter().position(|f| f.ai && f.name == "RustyAI").unwrap_or(0);
                let slot = self.fake.list[n].slot;
                let mut dm = self.fake.list[n].clone();
                for m in &log {
                    if m.text.trim().is_empty() || dm.log.iter().any(|x| x.text == m.text && x.them == m.them) {
                        continue;
                    }
                    dm.log.push(crate::fake::FakeMsg { turn: dm.log.len() as u64, them: m.them, text: m.text.clone(), at: m.at.clone() });
                }
                dm.online = true;
                if let Some(cur) = self.fake.get_mut(slot) {
                    *cur = dm;
                }
                slot
            }
            None => {
                let mut dm = FakeDm::default();
                dm.name = "RustyAI".into();
                dm.username = "rustyai".into();
                dm.bio = "A bot that lives on this PC. Your key, your model, your rules.".into();
                dm.pronouns = "it/its".into();
                dm.online = true;
                dm.ai = true;
                dm.avatar = "bytes://rustyai.png".into();
                dm.log = log.clone();
                for (n, m) in dm.log.iter_mut().enumerate() {
                    m.turn = n as u64;
                }
                match self.fake.add(dm) {
                    Some(slot) => slot,
                    None => {
                        self.toast(crate::i18n::tr("The fake conversation list is full (40)."), true);
                        return;
                    }
                }
            }
        };
        if let Some(c) = self.fake.chats.iter_mut().find(|c| c.id == id) {
            c.mounted = Some(slot);
        }
        self.fake.save();
        self.install_fakes();
        self.open_fake(slot);
        self.toast(crate::i18n::tr("RustyAI is in your DM list now — open it and keep talking."), false);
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

// ---- Settings → ClientFlood -------------------------------------------------

impl RustCord {
    pub(crate) fn clientflood_tab(&mut self, ui: &mut Ui, t: &Theme) {
        super::settings::heading(ui, t, "ClientFlood");
        super::settings::note(ui, t, "Fills the chat you are looking with a message of yours, over and over, as fast as you like. Every one of those messages is made on this PC: nothing is sent to Discord, nobody else sees them, and closing the window or pressing Clear takes them away. It is a joke between you and your own screen.");
        ui.add_space(16.0);
        if let Some(v) = super::settings::toggle_row(ui, t, "Turn on ClientFlood", "Adds a Flood button beside the message box, in any channel. Off, and there is no button and no trace of it.", self.flood.on) {
            self.flood.on = v;
            if !v {
                self.flood.stop();
            }
            self.flood.save();
        }
        ui.add_space(12.0);
        super::settings::heading(ui, t, "How hard");
        let cur = self.flood.speed;
        ui.horizontal(|ui| {
            for sp in crate::flood::Speed::ALL {
                if ui.selectable_label(cur == sp, sp.label()).clicked() {
                    self.flood.speed = sp;
                    self.flood.save();
                }
            }
        });
        ui.add_space(4.0);
        super::settings::note(ui, t, cur.desc());
        ui.add_space(20.0);
        super::settings::heading(ui, t, "This window");
        let running = self.flood.running;
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{} on screen now", self.flood.ids.len())).font(style::medium(15.0)).color(t.header_primary));
            ui.label(RichText::new(format!("· {} this run · {} since you opened the app", if running { self.flood.sent } else { 0 }, self.flood.total)).size(13.0).color(t.text_muted));
        });
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if running {
                if super::settings::primary_button(ui, t, "Stop").clicked() {
                    self.flood_stop();
                }
            } else if self.flood.ids.is_empty() {
                ui.label(RichText::new("Nothing running, and nothing to clear.").size(13.0).color(t.text_muted));
            }
            if !self.flood.ids.is_empty() {
                if super::settings::secondary_button(ui, t, "Clear them all").clicked() {
                    self.flood_clear();
                }
                ui.label(RichText::new("Clearing only removes what ClientFlood made.").size(12.0).color(t.text_muted));
            }
        });
        ui.add_space(20.0);
        super::settings::note(ui, t, "How to use it: switch it on, open any channel, press Flood beside the message box, type the line, and pick Start. The counter sits at the top right of the chat while it runs, and Stop is inside it.");
    }
}

/// A picture with two ways in: a link, or a file from this PC. A chosen file is read
/// and kept as base64 in fake.json, and `pictures.rs` hands those bytes to egui once,
/// so a picked PNG or a moving GIF is worn as their avatar and as their banner in the
/// card, the member list, the DM rail and the profile — the same route a larp account
/// uses, and nothing about it ever leaves this machine.
fn picture_row(ui: &mut Ui, t: &Theme, label: &str, stored: &mut String, wide: bool, name: &str) {
    ui.label(RichText::new(label).font(style::medium(14.0)).color(t.header_primary));
    let size = if wide { vec2(128.0, 52.0) } else { vec2(52.0, 52.0) };
    ui.horizontal(|ui| {
        let rect = Rect::from_min_size(ui.cursor().min, size);
        ui.allocate_ui(size, |ui| {
            ui.interact(rect, ui.id().with(("fake-pic", label)), Sense::hover());
            match crate::pictures::uri_of(stored) {
                Some(uri) => {
                    egui::Image::new(uri.as_str()).rounding(6.0).max_size(size).paint_at(ui, rect);
                }
                None => super::paint_avatar(ui, rect, None, name),
            }
        });
        ui.add_space(10.0);
        ui.vertical(|ui| {
            let w = (ui.available_width() - 12.0).max(140.0);
            let mut text = stored.clone();
            ui.add(TextEdit::singleline(&mut text).hint_text("a link, or Choose file below").desired_width(w).char_limit(700));
            *stored = text;
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if super::settings::secondary_button(ui, t, "Choose file…").clicked() {
                    if let Some(kept) = pick_picture() {
                        *stored = kept;
                    }
                }
                if !stored.is_empty() && super::settings::secondary_button(ui, t, "Clear it").clicked() {
                    stored.clear();
                }
            });
        });
    });
    ui.add_space(12.0);
}

/// The operating system's own file box, images only. The file is read here and
/// copied into fake.json; nothing is uploaded.
fn pick_picture() -> Option<String> {
    let path = crate::filepick::FileDialog::new()
        .set_title(crate::i18n::tr("Choose a picture"))
        .add_filter(crate::i18n::tr("Images"), &["png", "jpg", "jpeg", "gif", "webp", "apng", "bmp"])
        .pick_file()?;
    crate::pictures::keep(&path)
}

// ---- the early-access notice ------------------------------------------------

impl RustCord {
    /// Shown the first time Discord is entered in a run: this build isn't finished,
    /// and pretending otherwise would leave someone blaming their account for a bug
    /// that belongs to us.
    pub(crate) fn beta_notice_ui(&mut self, ctx: &egui::Context, t: &Theme) {
        let screen = ctx.screen_rect();
        let (w, h) = (440.0f32, 258.0f32);
        let pos = pos2((screen.center().x - w / 2.0).max(16.0), (screen.center().y - h / 2.0).max(16.0));
        let mut ok = false;
        egui::Area::new(egui::Id::new("beta_notice"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                Frame::none().fill(t.bg_primary).rounding(16.0).stroke(Stroke::new(1.0_f32, t.border_subtle)).inner_margin(Margin::same(22.0)).show(ui, |ui| {
                    ui.set_width(w - 44.0);
                    ui.set_min_height(h - 44.0);
                    ui.horizontal(|ui| {
                        let (dot, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
                        let r = Rect::from_center_size(dot.center(), vec2(26.0, 26.0));
                        ui.painter().circle_filled(r.center(), 13.0, t.danger.gamma_multiply(0.18));
                        ui.painter().text(r.center(), Align2::CENTER_CENTER, "!", FontId::proportional(15.0), t.danger);
                        ui.add_space(8.0);
                        ui.label(RichText::new("ATTENTION!").font(FontId::proportional(18.0)).color(t.header_primary));
                    });
                    ui.add_space(14.0);
                    ui.label(RichText::new("You're using an early access version of Discord Rohie by Foxxy. This version is really expected to have bugs.").size(14.5).color(t.text_normal));
                    ui.add_space(14.0);
                    ui.label(RichText::new("Bugs found? Report it in").size(14.0).color(t.text_muted));
                    let mail = Rect::from_min_size(ui.cursor().min, vec2(240.0, 22.0));
                    let link = ui.interact(mail, egui::Id::new("beta_mail"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                    ui.painter().text(mail.left_center(), Align2::LEFT_CENTER, "bambuss499@gmail.com", FontId::proportional(14.5), t.accent);
                    if link.clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab("mailto:bambuss499@gmail.com"));
                    }
                    ui.advance_cursor_after_rect(mail);
                    ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if super::settings::primary_button(ui, t, "I understand").clicked() {
                                ok = true;
                            }
                        });
                    });
                });
            });
        if ok {
            self.beta_notice = false;
        }
    }
}

// ---- Settings → Reply For Me (really beta) ----------------------------------

impl RustCord {
    pub(crate) fn rfm_tab(&mut self, ui: &mut Ui, t: &Theme) {
        super::settings::heading(ui, t, "Reply For Me");
        ui.horizontal(|ui| {
            let chip = Rect::from_min_size(ui.cursor().min, vec2(84.0, 20.0));
            ui.painter().rect_filled(chip, 6.0, t.danger.gamma_multiply(0.18));
            ui.painter().text(chip.center(), Align2::CENTER_CENTER, "REALLY BETA", FontId::proportional(11.0), t.danger);
            ui.advance_cursor_after_rect(chip);
            ui.label(RichText::new("It writes as you, from your account, to real people.").size(12.5).color(t.text_muted));
        });
        ui.add_space(12.0);
        super::settings::note(ui, t, "Your AI key answers the newest direct message you haven't replied to. It reads what they wrote, and it answers in your name — so read it before you let it, and keep the switch off until you trust what comes back. The key goes to the provider you set in Settings → Larp → FakeConvos, and to nobody else.");
        ui.add_space(14.0);
        if let Some(v) = super::settings::toggle_row(ui, t, "Let it answer", "While on, each new direct message gets one reply, and never the same message twice.", self.fake.rfm_on) {
            self.fake.rfm_on = v;
            self.fake.save();
        }
        ui.add_space(16.0);
        super::settings::heading(ui, t, "How it talks");
        super::settings::note(ui, t, "Anything you want, in any words — dry, short sentences, never more than two lines. It reads this before every answer.");
        let mut per = self.fake.rfm_personality.clone();
        ui.add(TextEdit::multiline(&mut per).desired_rows(3).desired_width(f32::INFINITY).hint_text("personality, tone, how long to keep it").char_limit(1200));
        super::settings::heading(ui, t, "What it should get across");
        let mut say = self.fake.rfm_say.clone();
        ui.add(TextEdit::multiline(&mut say).desired_rows(3).desired_width(f32::INFINITY).hint_text("hey! I'm out right now, you can talk to this and I'll see it later").char_limit(1200));
        if per != self.fake.rfm_personality || say != self.fake.rfm_say {
            self.fake.rfm_personality = per;
            self.fake.rfm_say = say;
            self.fake.save();
        }
        ui.add_space(14.0);
        // The line that is never left out, whoever is on the other end.
        Frame::none().fill(t.bg_secondary).rounding(8.0).stroke(Stroke::new(1.0_f32, t.border_subtle)).inner_margin(Margin::same(10.0)).show(ui, |ui| {
            ui.label(RichText::new("Added to the end of every reply, always:").size(12.0).color(t.text_muted));
            ui.label(RichText::new(crate::fake::ROHIE_TAG).size(13.5).color(t.header_primary));
        });
        ui.add_space(16.0);
        let answered = self.fake.rfm_answered.len();
        ui.horizontal(|ui| {
            if super::settings::primary_button(ui, t, "Answer the newest one now").clicked() {
                if !self.fake.rfm_on {
                    self.fake.rfm_on = true;
                    self.fake.save();
                }
                self.rfm_tick();
            }
            ui.label(RichText::new(format!("{answered} answered so far")).size(12.5).color(t.text_muted));
            if !self.fake.rfm_answered.is_empty() && super::settings::secondary_button(ui, t, "Forget which it answered").clicked() {
                self.fake.rfm_answered.clear();
                self.fake.save();
            }
        });
        ui.add_space(10.0);
        let waiting = self.api_pending.iter().any(|k| k.starts_with("rfm:"));
        let next = if waiting { None } else { self.rfm_target().map(|(_, m)| m.content.chars().take(60).collect::<String>()) };
        let line = if waiting {
            "Waiting on the provider…".to_string()
        } else {
            match next {
                Some(text) => format!("Next up: \"{}\"", text),
                None => "Nothing waiting for an answer.".to_string(),
            }
        };
        ui.label(RichText::new(line).size(13.0).color(t.text_muted));
        if !self.fake.notice.trim().is_empty() {
            ui.add_space(10.0);
            ui.label(RichText::new(self.fake.notice.clone()).size(13.0).color(t.danger));
        }
    }
}

// ---- ClientFlood's own bits of screen ---------------------------------------

impl RustCord {
    /// The count, top right of the chat, with Stop inside it — and the box that
    /// asks what to send. Both are floating areas: they belong over the app rather
    /// than inside a layout that was designed without them.
    pub(crate) fn flood_overlays(&mut self, ctx: &egui::Context, t: &Theme) {
        let screen = ctx.screen_rect();
        let mut stop = false;
        if self.flood.running {
            let w = 128.0;
            let pos = pos2(screen.right() - w - 18.0, screen.top() + 56.0);
            egui::Area::new(egui::Id::new("flood_counter"))
                .order(egui::Order::Foreground)
                .fixed_pos(pos)
                .show(ctx, |ui| {
                    Frame::none().fill(t.bg_floating).rounding(12.0).stroke(Stroke::new(1.0_f32, t.border_subtle)).inner_margin(Margin::same(10.0)).show(ui, |ui| {
                        ui.set_width(w - 20.0);
                        ui.horizontal(|ui| {
                            let n = self.flood.ids.len();
                            ui.label(RichText::new(format!("{n}")).font(style::medium(14.0)).color(t.header_primary));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let (sq, sb) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
                                if sb.hovered() {
                                    ui.painter().rect_filled(Rect::from_center_size(sq.center(), vec2(22.0, 22.0)), 6.0, t.bg_hover);
                                }
                                ui.painter().rect_filled(Rect::from_center_size(sq.center(), vec2(9.0, 9.0)), 2.0, if sb.hovered() { t.header_primary } else { t.text_muted });
                                if sb.on_hover_text("Stop").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                    stop = true;
                                }
                            });
                        });
                    });
                });
        }
        if self.flood.ask {
            let w = 420.0;
            let h = 168.0;
            let pos = pos2((screen.center().x - w / 2.0).clamp(16.0, (screen.right() - w - 16.0).max(16.0)), screen.bottom() - h - 120.0);
            let mut start = false;
            let mut cancel = false;
            egui::Area::new(egui::Id::new("flood_ask")).order(egui::Order::Foreground).fixed_pos(pos).show(ctx, |ui| {
                Frame::none().fill(t.bg_primary).rounding(14.0).stroke(Stroke::new(1.0_f32, t.border_subtle)).inner_margin(Margin::same(16.0)).show(ui, |ui| {
                    ui.set_width(w - 32.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let (dot, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
                        let r = Rect::from_center_size(dot.center(), vec2(20.0, 20.0));
                        ui.painter().circle_filled(r.center(), 10.0, t.accent.gamma_multiply(0.2));
                        ui.painter().text(r.center(), Align2::CENTER_CENTER, crate::style::icon::BOLT, crate::style::icon_font(12.0), t.accent);
                        ui.label(RichText::new("Flood").font(style::medium(15.0)).color(t.header_primary));
                    });
                    ui.add_space(10.0);
                    let mut text = self.flood.draft.clone();
                    let mut want_focus = self.flood.ask_focus;
                    Frame::none().fill(Color32::from_black_alpha(31)).rounding(8.0).stroke(Stroke::new(1.0_f32, t.border_subtle)).inner_margin(Margin::symmetric(10.0, 8.0)).show(ui, |ui| {
                        ui.set_width(w - 52.0);
                        let edit = ui.add(TextEdit::multiline(&mut text).font(FontId::proportional(15.0)).desired_rows(2).desired_width(w - 72.0).hint_text("Enter message").char_limit(600));
                        // The box was just opened: put the keyboard in it, or the
                        // first keystrokes go to the message field underneath.
                        if want_focus {
                            edit.request_focus();
                            want_focus = false;
                        }
                    });
                    self.flood.ask_focus = want_focus;
                    self.flood.draft = text;
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        for sp in crate::flood::Speed::ALL {
                            if ui.selectable_label(self.flood.speed == sp, sp.label()).clicked() {
                                self.flood.speed = sp;
                                self.flood.save();
                            }
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if super::settings::secondary_button(ui, t, "Cancel").clicked() {
                                cancel = true;
                            }
                            if super::settings::primary_button(ui, t, "Start").clicked() {
                                start = true;
                            }
                        });
                    });
                });
            });
            if cancel {
                self.flood.ask = false;
            }
            if start {
                let Some(ch) = self.flood.channel else {
                    self.flood.ask = false;
                    return;
                };
                let text = self.flood.draft.clone();
                self.flood.ask = false;
                self.flood_start(ch, text);
            }
        }
        if stop {
            self.flood_stop();
        }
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

/// One rectangle of the card. Lays a child ui at an exact box taken from the
/// parent's cursor (panels cannot be nested inside a floating area), clips it to
/// that box so nothing can spill over the app behind, and moves the cursor on.
/// The `salt` is what keeps two children of the same ui from sharing an id.
/// A size that can be laid out: finite, and at least `min`.
fn whole(v: f32, min: f32) -> f32 {
    if v.is_finite() && v >= min { v } else { min }
}

fn band<R>(ui: &mut Ui, size: Vec2, salt: &str, add: impl FnOnce(&mut Ui) -> R) -> (R, Rect) {
    let size = vec2(whole(size.x, 1.0), whole(size.y, 1.0));
    let rect = Rect::from_min_size(ui.cursor().min, size);
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt(salt).max_rect(rect).layout(Layout::top_down(Align::Min)));
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    let inner = add(&mut child);
    let used = child.min_rect();
    drop(child);
    ui.advance_cursor_after_rect(rect.union(used));
    (inner, rect)
}

/// The badge switcher: one tile per badge, lit when worn. `worn` holds either a
/// Discord icon link or a badge-name slug, which is what `ProfileBadge::icon_url`
/// turns into a picture. True when anything was switched.
fn badge_switches(ui: &mut Ui, t: &Theme, catalog: &[super::badges::BadgeInfo], worn: &mut Vec<String>, search: &mut String) -> bool {
    let tile = 34.0;
    let gap = 6.0;
    let mut changed = false;
    let w = ui.available_width();
    let mut known: Vec<(String, String, String)> = Vec::new();
    for b in catalog {
        let Some(icon) = b.icon.clone().filter(|i| !i.trim().is_empty()) else { continue };
        known.push((b.name.clone(), icon, b.description.clone()));
    }
    if known.is_empty() {
        for (name, slug) in BADGE_FALLBACK {
            known.push((name.to_string(), format!("https://cdn.discordapp.com/badge-icons/{slug}.png"), String::new()));
        }
    }
    // Whatever was added by hand stays on the row, so nothing is lost.
    for extra in worn.clone() {
        if !known.iter().any(|(_, icon, _)| *icon == extra) && !BADGE_FALLBACK.iter().any(|(_, slug)| extra == *slug) {
            known.push((extra.clone(), extra.clone(), String::new()));
        }
    }
    let q = search.trim().to_lowercase();
    let shown: Vec<(String, String, String)> = if q.is_empty() { known.clone() } else { known.iter().filter(|(n, _, d)| n.to_lowercase().contains(&q) || d.to_lowercase().contains(&q)).cloned().collect() };
    if shown.is_empty() {
        super::settings::note(ui, t, "Nothing by that name. Clear the search to see them all.");
    }
    let cols = ((w + gap) / (tile + gap)).floor().max(1.0) as usize;
    let rows = shown.len().div_ceil(cols);
    let rect = Rect::from_min_size(ui.cursor().min, vec2(w, rows as f32 * (tile + gap)));
    let resp = ui.interact(rect, ui.id().with(("badge-sw", shown.len())), Sense::hover());
    // The grid is painted rather than laid out, so it has to hand its space back
    // before anything else is added: without this the filter box below was placed
    // on top of the first rows of tiles, and those tiles could not be clicked.
    ui.advance_cursor_after_rect(rect);
    let mut x = rect.left();
    let mut y = rect.top();
    for (name, icon, desc) in shown {
        let slug = icon.rsplit('/').next().unwrap_or(&icon).trim_end_matches(".png").to_string();
        let on = worn.iter().any(|b| b == &icon || b == &slug || b == &name);
        let r = Rect::from_min_size(Pos2::new(x, y), vec2(tile, tile));
        let tip = if desc.trim().is_empty() { name.clone() } else { format!("{name} — {desc}") };
        let hit = ui.interact(r, ui.id().with(("badge-tile", name.clone(), slug.clone())), Sense::click()).on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand);
        let bg = if on { mix(t.accent, t.bg_secondary, 0.72) } else if hit.hovered() { t.bg_hover } else { Color32::from_black_alpha(40) };
        ui.painter().rect_filled(r, 9.0, bg);
        if on {
            ui.painter().rect_stroke(r, 9.0, Stroke::new(1.5_f32, t.accent));
        }
        // Discord's art when the badge has a link to load, RustCord's own disc when
        // it only has a name — otherwise an unknown badge is a broken-image box,
        // which is the red triangle that made the grid look like it had failed.
        super::badges::tile(ui, r, &slug, &name, &icon, 22.0);
        if hit.clicked() {
            changed = true;
            if on {
                worn.retain(|b| b != &icon && b != &slug && b != &name);
            } else {
                worn.push(if desc.is_empty() { slug } else { icon });
            }
        }
        x += tile + gap;
        if x + tile > rect.right() {
            x = rect.left();
            y += tile + gap;
        }
    }
    // The search sits under the grid, where it reads as a filter rather than a field to fill.
    ui.add_space(4.0);
    ui.add(egui::TextEdit::singleline(search).hint_text("Filter badges…").desired_width((w - 8.0).max(80.0)).char_limit(40));
    resp.changed() || changed
}

/// Badges Discord has always served under a fixed name, so the switcher works
/// before Discord's own list has been read.
const BADGE_FALLBACK: [(&str, &str); 16] = [
    ("Discord Staff", "staff"),
    ("Partner", "partner"),
    ("Bug Hunter", "bug_hunter"),
    ("Bug Hunter (Level 2)", "bug_hunter_level_2"),
    ("HypeSquad Bravery", "hypesquad_bravery"),
    ("HypeSquad Brilliance", "hypesquad_brilliance"),
    ("HypeSquad Balance", "hypesquad_balance"),
    ("Early Supporter", "early_supporter"),
    ("Nitro", "premium"),
    ("Server Booster", "booster"),
    ("Active Developer", "active_developer"),
    ("Verified Bot", "verified_bot"),
    ("Verified Bot Developer", "verified_bot_developer"),
    ("Discord Certifications", "moderator_program"),
    ("Read Sender", "notifications"),
    ("Achievement Maker", "quest_completed"),
];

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
