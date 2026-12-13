//! Fake conversations (Settings → Larp → FakeConvos), the RustyAI page (the
//! button under Shop) and the Fun page.
//!
//! All three are client-side and none of them sends anything to Discord. A fake
//! conversation is installed into the store as an ordinary channel, user and
//! messages, which is what makes it look real; the fetch and send guards in
//! `app.rs` are what keep it from ever being sent.

use crate::app::RustCord;
use crate::fake::{AiChat, FakeDm, Provider, fake_id, MAX_FAKE};
use crate::style::{self, Theme};
use eframe::egui::{self, Align2, Color32, FontId, Frame, Margin, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, TextEdit, Ui, vec2};

impl RustCord {
    // ---- Settings → Larp → FakeConvos ---------------------------------------

    pub(crate) fn fakeconvos_tab(&mut self, ui: &mut Ui, t: &Theme) {
        super::settings::heading(ui, t, "FakeConvos");
        super::settings::note(ui, t, "A direct message with someone who isn't there. Make one, write what they say, and it sits in your DM list like any other conversation: their name, their picture, their bio, their badges. Nothing about it goes to Discord, and nobody but you, on this PC, can see it.");
        ui.add_space(16.0);
        if !self.larp_gate(ui, t) {
            return;
        }

        let editing = self.fake.ui_edit;
        let list = self.fake.list.clone();
        let Some(slot) = editing else {
            let mut name = self.fake.ui_new_name.clone();
            ui.horizontal(|ui| {
                let w = (ui.available_width() - 130.0).max(120.0);
                ui.add(TextEdit::singleline(&mut name).hint_text("Who are they?").desired_width(w).char_limit(64));
                if super::settings::primary_button(ui, t, "Add").clicked() && !name.trim().is_empty() {
                    let mut dm = FakeDm::default();
                    dm.name = name.trim().to_string();
                    dm.username = name.trim().to_lowercase().replace(' ', "").chars().take(32).collect();
                    if self.fake.add(dm).is_some() {
                        name.clear();
                        self.install_fakes();
                        self.toast(crate::i18n::tr("Added — it's in your DM list."), false);
                    }
                }
            });
            self.fake.ui_new_name = name;
            ui.add_space(12.0);
            if list.is_empty() {
                super::settings::note(ui, t, "No fake conversations yet. Add one, then open it from the DM list and write in it.");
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
                super::paint_avatar(ui, av, Some(dm.user(dm.id()).avatar_or_default(64)), &dm.name);
                let x = av.right() + 12.0;
                ui.painter().text(Pos2::new(x, rect.center().y - 8.0), Align2::LEFT_CENTER, RichText::new(&dm.name).font(style::medium(15.0)).color(t.header_primary), style::medium(15.0), t.header_primary);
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
            return;
        };

        let Some(mut dm) = list.iter().find(|d| d.slot == slot).cloned() else {
            self.fake.ui_edit = None;
            return;
        };
        let before = dm.clone();

        ui.horizontal(|ui| {
            if super::settings::secondary_button(ui, t, "Back to the list").clicked() {
                self.fake.ui_edit = None;
            }
            if super::settings::secondary_button(ui, t, "Open it").clicked() {
                self.open_fake(slot);
            }
            if ui.add(egui::Button::new(RichText::new(crate::i18n::tr("Delete")).size(14.0).color(t.danger)).frame(false)).clicked() {
                self.remove_fake(slot);
                return;
            }
        });
        ui.add_space(16.0);

        let rect = Rect::from_min_size(ui.cursor().min, vec2(64.0, 64.0));
        super::paint_avatar(ui, rect, Some(dm.user(dm.id()).avatar_or_default(128)), &dm.name);
        ui.advance_cursor_after_rect(rect);
        ui.add_space(10.0);

        line(ui, t, "Display name", &mut dm.name, "What the DM list calls them", 64);
        line(ui, t, "Username", &mut dm.username, "the handle underneath it", 32);
        line(ui, t, "Picture", &mut dm.avatar, "https://cdn.discordapp.com/avatars/…", 400);
        line(ui, t, "Banner", &mut dm.banner, "https://cdn.discordapp.com/banners/…", 400);
        ui.add_space(8.0);

        // Copying a real person's look. Their *id* is asked for rather than their
        // name: Discord has no username→user lookup for a client (the friend-add
        // box posts the name and lets the server resolve it), but an id works with
        // the profile read RustCord already does, so everything copied here is
        // Discord's own answer about a public profile.
        super::settings::heading(ui, t, "Look like a real user");
        super::settings::note(ui, t, "Paste their user ID (right-click their avatar → Copy User ID, or the digits in a profile link). Their name, picture, banner and badges are then filled in as Discord describes them — and you can still change any of it.");
        let mut query = String::new();
        ui.horizontal(|ui| {
            let w = (ui.available_width() - 130.0).max(120.0);
            ui.add(TextEdit::singleline(&mut query).hint_text("e.g. 80353590343516160").desired_width(w).char_limit(32));
            if super::settings::primary_button(ui, t, "Fetch").clicked() {
                if let Some(id) = parse_id(&query) {
                    self.want_profile(id, None);
                    self.fake.pending_fetch = Some((slot, id));
                    self.toast(crate::i18n::tr("Looking them up…"), false);
                } else {
                    self.fake.notice = "That isn't a user ID.".into();
                }
            }
        });
        if !self.fake.notice.is_empty() {
            ui.label(RichText::new(self.fake.notice.clone()).size(13.0).color(t.danger));
            ui.add_space(4.0);
        }
        ui.add_space(8.0);

        line(ui, t, "Pronouns", &mut dm.pronouns, "she/her", 48);
        ui.label(RichText::new("Bio").font(style::medium(14.0)).color(t.header_primary));
        ui.add(TextEdit::multiline(&mut dm.bio).desired_rows(3).desired_width(f32::INFINITY).char_limit(190));
        ui.add_space(12.0);
        if let Some(v) = super::settings::toggle_row(ui, t, "Shows as online", "The green dot; off is grey, as if they were invisible.", dm.online) {
            dm.online = v;
        }

        ui.add_space(10.0);
        super::settings::heading(ui, t, "How they answer");
        if let Some(v) = super::settings::toggle_row(ui, t, "Answered by the AI", "Makes this conversation RustyAI: what you write goes to your model, and its answer comes back as a message from them.", dm.ai) {
            dm.ai = v;
        }
        let mut lines = dm.replies.join("\n");
        ui.label(RichText::new("Otherwise, one line per reply, used in order and then cycled. Leave it empty and they never answer.").size(13.0).color(t.text_muted));
        ui.add(TextEdit::multiline(&mut lines).desired_rows(4).desired_width(f32::INFINITY).hint_text("hey\nyeah that's wild\ntell me more"));
        dm.replies = lines.lines().map(str::to_string).filter(|s| !s.trim().is_empty()).collect();

        ui.add_space(10.0);
        super::settings::heading(ui, t, "The transcript");
        if dm.log.is_empty() {
            super::settings::note(ui, t, "Nothing written yet. Open the conversation and type, or add lines below.");
        }
        let mut drop: Option<usize> = None;
        for (i, m) in dm.log.iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                let who = if m.them { dm.name.as_str() } else { "You" };
                ui.label(RichText::new(format!("{who}:")).font(style::medium(13.0)).color(if m.them { t.header_primary } else { t.accent }));
                ui.label(RichText::new(&m.text).size(13.0).color(t.text_normal));
                if ui.add(egui::Button::new(RichText::new("×").size(13.0).color(t.text_muted)).frame(false)).clicked() {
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
        let mut text = String::new();
        let mut from_them = true;
        ui.horizontal(|ui| {
            let w = (ui.available_width() - 210.0).max(100.0);
            ui.add(TextEdit::singleline(&mut text).hint_text("Add a line…").desired_width(w));
            if ui.selectable_label(from_them, dm.name.clone()).clicked() {
                from_them = true;
            }
            if ui.selectable_label(!from_them, "You").clicked() {
                from_them = false;
            }
            if super::settings::primary_button(ui, t, "Add").clicked() && !text.trim().is_empty() {
                let turn = dm.log.len() as u64;
                dm.log.push(crate::fake::FakeMsg { turn, them: from_them, text: text.trim().to_string(), at: chrono::Utc::now().to_rfc3339() });
            }
        });

        if dm != before {
            if let Some(cur) = self.fake.get_mut(slot) {
                *cur = dm;
            }
            self.fake.save();
            self.install_fakes();
        }
    }

    /// A profile reply that was asked for by the fetch button: copy the real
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
            f.badges = p.badges.iter().map(|b| b.icon_url()).collect();
        }
        self.fake.save();
        self.install_fakes();
        self.toast(crate::i18n::tr("Copied their look. Change anything you like."), false);
    }

    pub(crate) fn remove_fake(&mut self, slot: usize) {
        let id = fake_id(slot);
        self.store.channels.remove(&id);
        self.store.messages.remove(&id);
        self.store.users.remove(&id);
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

    // ---- RustyAI (the button under Shop) ------------------------------------

    /// The AI page: a togglable dock of chats, the transcript, and a settings
    /// block with the provider, the key, the model and the personality.
    pub(crate) fn rustyai_ui(&mut self, ui: &mut Ui) {
        let t = self.theme.clone();
        if self.fake.dock {
            // The dock is a panel inside the page, not a window: it slides away
            // with the button and never covers the server rail.
            egui::SidePanel::left("rustyai_dock").resizable(false).exact_width(230.0).show_inside(ui, |ui| {
                ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| self.ai_dock(ui, &t));
            });
        }
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let t = &t;
            ui.add_space(12.0);
            ui.label(RichText::new("RustyAI").font(style::medium(22.0)).color(t.header_primary));
            ui.label(RichText::new("Your key, your model, on this PC. Nothing here is sent to Discord, and your Discord token is never sent to a provider.").size(13.0).color(t.text_muted));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                let docked = self.fake.dock;
                if super::settings::secondary_button(ui, t, if docked { "Hide chats" } else { "Show chats" }).clicked() {
                    self.fake.dock = !docked;
                    self.fake.save();
                }
                if super::settings::secondary_button(ui, t, "New chat").clicked() {
                    self.fake.new_chat();
                }
                let open = self.fake.ui_models;
                if super::settings::secondary_button(ui, t, "Settings").clicked() {
                    self.fake.ui_models = !open;
                }
                if super::settings::primary_button(ui, t, "OntoDMS").clicked() {
                    self.onto_dms();
                }
            });
            ui.add_space(12.0);
            if self.fake.ui_models {
                self.ai_settings(ui, t);
                ui.add_space(12.0);
            }
            if self.fake.chats.is_empty() {
                super::settings::note(ui, t, "No chats yet. New chat makes one: add a key in Settings, load the models, pick one, and talk. OntoDMS puts that chat in your DM list as RustyAI.");
                return;
            }
            let chat = self.fake.chat_mut().map(|c| c.clone()).unwrap_or_default();
            for m in &chat.log {
                let who = if m.them { "RustyAI" } else { "You" };
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(format!("{who}:")).font(style::medium(14.0)).color(if m.them { t.accent } else { t.header_primary }));
                    ui.label(RichText::new(&m.text).size(14.0).color(t.text_normal));
                });
            }
            if chat.log.is_empty() {
                ui.label(RichText::new("Say something.").size(14.0).color(t.text_muted));
            }
            ui.add_space(12.0);
            let mut draft = self.fake.ui_draft.clone();
            let w = ui.available_width();
            Frame::none().fill(Color32::from_black_alpha(40)).stroke(Stroke::new(1.0_f32, t.border_subtle)).rounding(8.0).inner_margin(Margin::same(10.0)).show(ui, |ui| {
                ui.set_width(w);
                ui.add(TextEdit::multiline(&mut draft).desired_rows(3).desired_width(f32::INFINITY).hint_text("Ask RustyAI…"));
            });
            self.fake.ui_draft = draft.clone();
            ui.horizontal(|ui| {
                if super::settings::primary_button(ui, t, "Send").clicked() && !draft.trim().is_empty() {
                    let text = draft.trim().to_string();
                    self.ai_send(text);
                }
                if self.fake.busy {
                    ui.label(RichText::new("thinking…").size(13.0).color(t.text_muted));
                }
            });
            if !self.fake.notice.is_empty() {
                ui.add_space(6.0);
                ui.label(RichText::new(self.fake.notice.clone()).size(13.0).color(t.danger));
            }
        });
    }

    fn ai_dock(&mut self, ui: &mut Ui, t: &Theme) {
        ui.label(RichText::new("Chats").font(style::medium(15.0)).color(t.header_primary));
        ui.add_space(6.0);
        let active = self.fake.active_chat;
        let chats = self.fake.chats.clone();
        let mut pick: Option<u32> = None;
        for c in chats {
            let rect = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), 34.0));
            let resp = ui.interact(rect, ui.id().with(("ai-chat", c.id)), Sense::click());
            if Some(c.id) == active || resp.hovered() {
                ui.painter().rect_filled(rect.shrink2(vec2(1.0, 1.0)), 6.0, if Some(c.id) == active { t.bg_selected } else { t.bg_hover });
            }
            ui.painter().text(rect.min + vec2(8.0, 6.0), Align2::LEFT_TOP, &c.title, FontId::proportional(14.0), t.text_normal);
            ui.painter().text(rect.min + vec2(8.0, 21.0), Align2::LEFT_TOP, format!("{} messages", c.log.len()), FontId::proportional(11.0), t.text_muted);
            if resp.clicked() {
                pick = Some(c.id);
            }
            ui.advance_cursor_after_rect(rect);
        }
        if let Some(id) = pick {
            self.fake.active_chat = Some(id);
            self.fake.save();
        }
    }

    fn ai_settings(&mut self, ui: &mut Ui, t: &Theme) {
        Frame::none().fill(Color32::from_black_alpha(31)).stroke(Stroke::new(1.0_f32, t.border_subtle)).rounding(8.0).inner_margin(Margin::same(12.0)).show(ui, |ui| {
            ui.set_width(ui.available_width());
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
            ui.add_space(8.0);
            let p = self.fake.provider;
            let hint = p.key_hint();
            let mut key = self.fake.key(p).to_string();
            line(ui, t, "API key", &mut key, hint, 200);
            if key.trim() != self.fake.key(p) {
                self.fake.set_key(p, key.trim());
            }
            if p == Provider::Custom {
                let mut base = self.fake.base.clone();
                line(ui, t, "Base URL", &mut base, "https://your-server/v1", 300);
                if base != self.fake.base {
                    self.fake.base = base;
                    self.fake.save();
                }
            }
            if let Some(v) = super::settings::toggle_row(ui, t, "My plan is paid", "xKiro's catalog is the same list for everyone; only its access_tier says what your account may call. Left off, the picker offers the free tier only, so a free plan can't pick a model it will be refused.", self.fake.paid) {
                self.fake.paid = v;
                self.fake.save();
            }
            ui.add_space(8.0);
            let model = if self.fake.model.is_empty() { "none picked".to_string() } else { self.fake.model.clone() };
            ui.label(RichText::new(format!("Model: {model}")).font(style::medium(14.0)).color(t.header_primary));
            ui.horizontal(|ui| {
                if super::settings::secondary_button(ui, t, "Load models").clicked() {
                    self.load_models();
                }
                if self.fake.busy {
                    ui.label(RichText::new("loading…").size(13.0).color(t.text_muted));
                }
            });
            let cat = self.fake.catalog.clone();
            if cat.is_empty() {
                ui.label(RichText::new("Nothing loaded yet.").size(12.0).color(t.text_muted));
            } else {
                let mut chosen: Option<String> = None;
                ScrollArea::vertical().max_height(180.0).auto_shrink([false, false]).show(ui, |ui| {
                    for (id, name, tier) in cat {
                        if ui.selectable_label(self.fake.model == id, format!("{name}  ({tier})")).clicked() {
                            chosen = Some(id);
                        }
                    }
                });
                if let Some(id) = chosen {
                    self.fake.model = id;
                    self.fake.save();
                }
            }
            ui.add_space(8.0);
            ui.label(RichText::new("Personality").font(style::medium(14.0)).color(t.header_primary));
            let mut per = self.fake.personality.clone();
            ui.add(TextEdit::multiline(&mut per).desired_rows(3).desired_width(f32::INFINITY).hint_text("Talk like a shipmate: short answers, no lectures."));
            if per != self.fake.personality {
                self.fake.personality = per;
                self.fake.save();
            }
        });
    }

    fn load_models(&mut self) {
        let p = self.fake.provider;
        let base = self.fake.base.clone();
        let Some(url) = p.models_url(&base) else {
            self.fake.notice = "A custom server needs its https:// base URL first.".into();
            return;
        };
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
        // The plan's answer goes with it, so the model list can be filtered to what
        // this key may actually call without asking twice.
        if let Some(u) = p.usage_url(&base) {
            let tag = "ai:usage".to_string();
            self.api_results.remove(&tag);
            self.api_pending.insert(tag.clone());
            self.backend.send(crate::backend::Command::External { tag, method: reqwest::Method::GET, url: u, headers, body: None });
        }
    }

    /// What the plan covers. Read generously on purpose: a name that says the
    /// account pays is enough, and nothing at all leaves it on the free models.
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

    pub(crate) fn collect_models(&mut self) {
        let Some(res) = self.api_take("ai:models") else { return };
        self.fake.busy = false;
        self.api_pending.remove("ai:models");
        let p = self.fake.provider;
        let paid = self.fake.paid;
        match res {
            Ok(v) => {
                let body = v.get("body").cloned().unwrap_or(serde_json::Value::Null);
                self.fake.catalog = crate::fake::Fake::parse_models(p, &body, paid, paid);
                if self.fake.catalog.is_empty() {
                    self.fake.notice = "That catalog had no models this plan may call.".into();
                }
            }
            Err(e) => self.fake.notice = format!("Couldn't reach the provider: {e}"),
        }
    }

    fn ai_send(&mut self, text: String) {
        let Some(id) = self.fake.active_chat.or_else(|| self.fake.chats.first().map(|c| c.id)) else { return };
        let Some(chat) = self.fake.chats.iter().find(|c| c.id == id).cloned() else { return };
        let turn = chat.log.len() as u64;
        let now = chrono::Utc::now().to_rfc3339();
        let mut ready = chat;
        ready.log.push(crate::fake::FakeMsg { turn, them: false, text, at: now.clone() });
        ready.log.push(crate::fake::FakeMsg { turn: turn + 1, them: true, text: String::new(), at: now });
        if ready.model.trim().is_empty() {
            ready.model = self.fake.model.clone();
        }
        if ready.title.starts_with("Chat ") {
            ready.title = ready.log.first().map(|m| m.text.chars().take(24).collect::<String>()).unwrap_or(ready.title.clone());
        }
        self.fake.ui_draft.clear();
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
            let p = self.fake.provider;
            let text = match res {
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
            };
            let mounted = self.fake.chats.iter().find(|c| c.id == id).and_then(|c| c.mounted);
            if let Some(c) = self.fake.chats.iter_mut().find(|c| c.id == id) {
                if let Some(last) = c.log.last_mut() {
                    last.text = text.clone();
                }
            }
            // A chat mounted as a DM keeps its transcript there too, so the DM
            // shows the same exchange rather than half of it.
            if let Some(slot) = mounted {
                if let Some(f) = self.fake.get_mut(slot) {
                    let turn = f.log.len() as u64;
                    f.log.push(crate::fake::FakeMsg { turn: turn + 1, them: true, text, at: chrono::Utc::now().to_rfc3339() });
                }
            }
            self.fake.save();
        }
    }

    fn onto_dms(&mut self) {
        let Some(id) = self.fake.active_chat.or_else(|| self.fake.chats.first().map(|c| c.id)) else {
            self.fake.notice = "Make a chat first.".into();
            return;
        };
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

    /// The AI page and the fake conversations need their answers picked up even
    /// when nothing else asks for them.
    pub(crate) fn fake_tick(&mut self) {
        self.collect_models();
        self.collect_usage();
        self.collect_ai_chats();
        self.collect_ai();
        self.collect_fake_fetch();
    }
}

// One labelled field with a hint, in the shape the other larp pages use.
fn line(ui: &mut Ui, t: &Theme, label: &str, text: &mut String, hint: &str, limit: usize) {
    ui.label(RichText::new(label).font(style::medium(14.0)).color(t.header_primary));
    let w = ui.available_width();
    Frame::none().fill(Color32::from_black_alpha(31)).stroke(Stroke::new(1.0_f32, t.border_subtle)).rounding(8.0).inner_margin(Margin::symmetric(10.0, 8.0)).show(ui, |ui| {
        ui.set_width(w);
        ui.add(TextEdit::singleline(text).hint_text(hint).frame(false).char_limit(limit).desired_width(w - 20.0));
    });
    ui.add_space(10.0);
}

/// Whether a plan answer says the account pays. Any string under a plan-ish key
/// that names a paid tier counts, and so does a wallet with money in it; an answer
/// that says "free", or one that doesn't say, leaves it false.
fn looks_paid(v: &serde_json::Value) -> bool {
    const TIERS: [&str; 8] = ["premium", "pro", "paid", "plus", "ultra", "max", "enterprise", "unlimited"];
    fn walk(key: &str, v: &serde_json::Value) -> bool {
        let k = key.to_lowercase();
        match v {
            serde_json::Value::String(s) => {
                let s = s.to_lowercase();
                (k.contains("plan") || k.contains("tier") || k.contains("type") || k.contains("name") || k.contains("subscription"))
                    && TIERS.iter().any(|t| s.contains(t))
            }
            serde_json::Value::Number(n) => {
                (k.contains("balance") || k.contains("credit") || k.contains("wallet") || k.contains("deposit") || k.contains("credits")) && n.as_f64().unwrap_or(0.0) > 0.0
            }
            serde_json::Value::Array(a) => a.iter().any(|x| walk(key, x)),
            serde_json::Value::Object(m) => m.iter().any(|(k, x)| walk(k, x)),
            _ => false,
        }
    }
    walk("", v)
}

/// Digits out of a pasted ID, an `@mention`, or a profile link.
fn parse_id(raw: &str) -> Option<discord::model::Id> {
    let digits: String = raw.trim().chars().filter(|c| c.is_ascii_digit()).collect();
    (digits.len() >= 15 && digits.len() <= 21).then(|| discord::model::Id(digits.parse().ok()?))
}

// ---- Settings → Fun ---------------------------------------------------------

impl RustCord {
    pub(crate) fn fun_tab(&mut self, ui: &mut Ui, t: &Theme) {
        super::settings::heading(ui, t, "Fun");
        super::settings::note(ui, t, "Ten effects, drawn on this PC and sent nowhere. All of them are off until you switch one on, and each paints over the app instead of rebuilding it, so turning one off leaves nothing behind.");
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
            if super::settings::secondary_button(ui, t, "Test confetti").clicked() {
                self.fun.boom();
                self.ctx.request_repaint();
            }
        });
    }
}
