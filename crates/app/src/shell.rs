//! The main window: Material navigation drawer, top app bar, page area and snackbar.
//! Pages are rebuilt when their data changes (see [`Page::live`]), keeping the scroll position.

use crate::ctx::{CharTab, Ctx, CtxInner, Page, Route};
use crate::widgets::{self as w, Btn};
use crate::{char_tree, login, pages, services};
use gtk::{gdk, glib, prelude::*};
use podstack_core::features::char_folders;
use podstack_core::{config, Core, Event};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

struct Shell {
    ctx: Ctx,
    drawer: gtk::Revealer,
    drawer_box: gtk::Box,
    title: gtk::Label,
    back: gtk::Button,
    actions: gtk::Box,
    content: gtk::Box,
    /// The scrolled window around scrolling pages. A live rebuild puts the new content in this same one, so the
    /// position and a scroll still under way (wheel animation, touchpad momentum) carry on.
    scroller: gtk::ScrolledWindow,
    /// When the user last scrolled, clicked, typed or resized the window, and whether a mouse button is held down
    /// (dragging a scrollbar or the window frame). Live rebuilds wait until they've stopped for a moment.
    last_input: Rc<Cell<std::time::Instant>>,
    button_down: Rc<Cell<bool>>,
    history: RefCell<Vec<Route>>,
    live: Cell<bool>,
    rebuild_pending: Cell<bool>,
    drawer_pending: Cell<bool>,
    /// A character or folder is being dragged in the drawer.
    dragging: Rc<Cell<bool>>,
    /// A drawer rebuild was held off by a drag.
    drawer_held: Cell<bool>,
    snackbar: gtk::Revealer,
    snack_label: gtk::Label,
    snack_timer: RefCell<Option<glib::SourceId>>,
}

pub fn build(app: &gtk::Application, core: Arc<Core>) -> gtk::ApplicationWindow {
    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title(config::APP_NAME)
        .default_width(1440)
        .default_height(920)
        .icon_name(config::APP_ID)
        .build();
    window.set_size_request(760, 520);
    window.connect_realize(|win| crate::theme::style_frame(win.upcast_ref(), &crate::theme::current()));
    if let Ok(t) = std::env::var("PODSTACK_DEBUG_WIDTHS") {
        debug_widths(&window, t.parse().unwrap_or(600));
    }

    let ctx = Ctx(Rc::new(CtxInner {
        core: core.clone(),
        window: window.clone(),
        navigate: RefCell::new(None),
        rebuild: RefCell::new(None),
        toast: RefCell::new(None),
        route: RefCell::new(Route::Overview),
        memory: RefCell::new(Default::default()),
    }));

    // drawer
    let drawer_box = w::vbox(0);
    drawer_box.add_css_class("nav-drawer");
    let drawer_scroll = w::scrolled(&drawer_box);
    drawer_scroll.set_size_request(280, -1);
    let drawer = gtk::Revealer::new();
    drawer.set_transition_type(gtk::RevealerTransitionType::SlideRight);
    // Tranquility status sits under the scrolling list, outside the part that's rebuilt when data changes, so it
    // polls ESI once a minute instead of on every rebuild.
    drawer_scroll.set_vexpand(true);
    let status = pages::about::server_status_widget(&ctx);
    status.add_css_class("nav-status");
    let drawer_col = w::vbox(0);
    drawer_col.append(&drawer_scroll);
    drawer_col.append(&status);
    drawer.set_child(Some(&drawer_col));
    drawer.set_reveal_child(true);
    // Keep the drawer at its own width: an expanding widget inside it would otherwise make it share the window's
    // extra width with the page.
    drawer.set_hexpand(false);
    drawer_scroll.set_hexpand(false);

    // top app bar
    let bar = w::hbox(8);
    bar.add_css_class("top-app-bar");
    let menu = w::icon_button("menu", "Show or hide navigation");
    let back = w::icon_button("arrow_back", "Back");
    let title = w::line("", &["title"]);
    title.set_hexpand(true);
    let actions = w::hbox(8);
    let clock = w::line("", &["label-large", "dim", "numeric"]);
    clock.set_tooltip_text(Some("EVE time (UTC)"));
    bar.append(&menu);
    bar.append(&back);
    bar.append(&title);
    bar.append(&actions);
    bar.append(&refresh_status(&ctx, &core));
    bar.append(&update_button(&ctx, &core));
    bar.append(&clock);
    let tick = move || clock.set_text(&format!("EVE {}", chrono::Utc::now().format("%H:%M")));
    tick();
    glib::timeout_add_seconds_local(20, move || {
        tick();
        glib::ControlFlow::Continue
    });

    let content = w::vbox(0);
    content.set_vexpand(true);
    content.set_hexpand(true);

    let main = w::vbox(0);
    main.set_hexpand(true);
    main.append(&bar);
    main.append(&content);

    let root = w::hbox(0);
    root.append(&drawer);
    root.append(&main);

    // snackbar
    let snack_label = w::text("", &["body-medium"]);
    snack_label.set_hexpand(true);
    let snack_box = w::hbox(8);
    snack_box.add_css_class("snackbar");
    snack_box.append(&snack_label);
    let dismiss = w::button("Dismiss", Btn::Text);
    snack_box.append(&dismiss);
    let snackbar = gtk::Revealer::new();
    snackbar.set_transition_type(gtk::RevealerTransitionType::SlideUp);
    snackbar.set_child(Some(&snack_box));
    snackbar.set_halign(gtk::Align::Center);
    snackbar.set_valign(gtk::Align::End);
    snackbar.set_margin_bottom(24);
    snack_box.set_size_request(344, -1);
    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(&root));
    overlay.add_overlay(&snackbar);
    window.set_child(Some(&overlay));

    let shell = Rc::new(Shell {
        ctx: ctx.clone(),
        drawer: drawer.clone(),
        drawer_box,
        title,
        back: back.clone(),
        actions,
        content,
        scroller: w::scrolled(&gtk::Box::new(gtk::Orientation::Vertical, 0)),
        last_input: Rc::new(Cell::new(std::time::Instant::now())),
        button_down: Rc::new(Cell::new(false)),
        history: RefCell::new(vec![]),
        live: Cell::new(true),
        rebuild_pending: Cell::new(false),
        drawer_pending: Cell::new(false),
        dragging: Rc::new(Cell::new(false)),
        drawer_held: Cell::new(false),
        snackbar: snackbar.clone(),
        snack_label,
        snack_timer: RefCell::new(None),
    });

    {
        let weak = Rc::downgrade(&shell);
        *ctx.0.navigate.borrow_mut() = Some(Box::new(move |r| {
            if let Some(s) = weak.upgrade() {
                s.navigate(r, true);
            }
        }));
        let weak = Rc::downgrade(&shell);
        *ctx.0.rebuild.borrow_mut() = Some(Box::new(move || {
            if let Some(s) = weak.upgrade() {
                s.show(true);
            }
        }));
        let weak = Rc::downgrade(&shell);
        *ctx.0.toast.borrow_mut() = Some(Box::new(move |m| {
            if let Some(s) = weak.upgrade() {
                s.toast(m);
            }
        }));
    }

    menu.connect_clicked(glib::clone!(#[weak] drawer, move |_| drawer.set_reveal_child(!drawer.reveals_child())));
    {
        let weak = Rc::downgrade(&shell);
        back.connect_clicked(move |_| {
            if let Some(s) = weak.upgrade() {
                s.go_back();
            }
        });
    }
    {
        let s = snackbar.clone();
        dismiss.connect_clicked(move |_| s.set_reveal_child(false));
    }

    // keyboard shortcuts
    let keys = gtk::EventControllerKey::new();
    {
        let weak = Rc::downgrade(&shell);
        keys.connect_key_pressed(move |_, key, _, mods| {
            let Some(s) = weak.upgrade() else { return glib::Propagation::Proceed };
            let ctrl = mods.contains(gdk::ModifierType::CONTROL_MASK);
            let alt = mods.contains(gdk::ModifierType::ALT_MASK);
            match key {
                gdk::Key::comma if ctrl => s.navigate(Route::Settings, true),
                gdk::Key::Left if alt => s.go_back(),
                gdk::Key::BackSpace if alt => s.go_back(),
                gdk::Key::b if ctrl => s.drawer.set_reveal_child(!s.drawer.reveals_child()),
                gdk::Key::r if ctrl => {
                    if let Route::Character(id, _) = s.ctx.route() {
                        match s.ctx.core().refresh_now(id) {
                            Ok(()) => s.toast("Refreshing from ESI…"),
                            Err(wait) => s.toast(&format!("You can refresh again in {}", podstack_core::fmt::duration(wait, 2))),
                        }
                    }
                }
                _ => return glib::Propagation::Proceed,
            }
            glib::Propagation::Stop
        });
    }
    window.add_controller(keys);

    // hide to tray instead of quitting, when enabled
    {
        let core = core.clone();
        window.connect_close_request(move |win| {
            core.flush();
            if services::tray::close_to_tray(&core) {
                services::alerts::hide_app(win);
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
    }

    // what the user is doing, so live rebuilds can wait for a quiet moment
    {
        let input = gtk::EventControllerLegacy::new();
        input.set_propagation_phase(gtk::PropagationPhase::Capture);
        let (last, down) = (shell.last_input.clone(), shell.button_down.clone());
        input.connect_event(move |_, ev| {
            use gtk::gdk::EventType as E;
            match ev.event_type() {
                E::ButtonPress | E::TouchBegin => down.set(true),
                E::ButtonRelease | E::TouchEnd | E::TouchCancel => down.set(false),
                E::Scroll | E::KeyPress | E::TouchpadSwipe | E::TouchpadPinch => {}
                _ => return glib::Propagation::Proceed,
            }
            last.set(std::time::Instant::now());
            glib::Propagation::Proceed
        });
        window.add_controller(input);
        // the window's size is remembered as its default size, so this changes while it's being resized
        for prop in ["default-width", "default-height", "maximized"] {
            let last = shell.last_input.clone();
            window.connect_notify_local(Some(prop), move |_, _| last.set(std::time::Instant::now()));
        }
    }

    // live updates
    {
        let weak = Rc::downgrade(&shell);
        let mut rx = core.subscribe();
        glib::spawn_future_local(async move {
            loop {
                let ev = match rx.recv().await {
                    Ok(e) => e,
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(_) => break,
                };
                let Some(s) = weak.upgrade() else { break };
                s.on_event(&ev);
            }
        });
    }

    shell.rebuild_drawer();
    let start = std::env::var("PODSTACK_START_ROUTE").ok().and_then(|r| Route::parse(&r)).unwrap_or(Route::Overview);
    shell.navigate(start, false);
    if core.characters().is_empty() {
        let ctx = ctx.clone();
        glib::idle_add_local_once(move || login::show(&ctx));
    }

    // Notifications and the tray menu open a character through this action.
    {
        let action = gtk::gio::SimpleAction::new("open-character", Some(glib::VariantTy::INT64));
        let weak = Rc::downgrade(&shell);
        let win = window.clone();
        action.connect_activate(move |_, param| {
            win.set_visible(true);
            win.present();
            if let (Some(s), Some(id)) = (weak.upgrade(), param.and_then(|p| p.get::<i64>())) {
                s.navigate(Route::Character(id, CharTab::Summary), true);
            }
        });
        app.add_action(&action);
    }

    services::alerts::start(core.clone());
    services::tray::start(app, &window, core);
    // keep the shell alive as long as the window
    unsafe { window.set_data("podstack-shell", shell) };
    window
}

impl Shell {
    fn navigate(self: &Rc<Self>, r: Route, push: bool) {
        let prev = self.ctx.route();
        if push && prev != r {
            let mut h = self.history.borrow_mut();
            h.push(prev);
            if h.len() > 50 {
                h.remove(0);
            }
        }
        let same_page = prev == r;
        *self.ctx.0.route.borrow_mut() = r;
        self.show(same_page);
        if !prev.same_destination(&r) {
            self.rebuild_drawer();
        }
    }

    fn go_back(self: &Rc<Self>) {
        let prev = self.history.borrow_mut().pop();
        if let Some(r) = prev {
            self.navigate(r, false);
        }
    }

    /// Builds the current route's page and shows it (keeping the scroll position when `keep_scroll`).
    fn show(self: &Rc<Self>, keep_scroll: bool) {
        let route = self.ctx.route();
        let started = std::time::Instant::now();
        let page: Page = pages::build(&self.ctx, route);
        let built = started.elapsed();
        // how long a page takes to build and then to show, for finding slow pages (PODSTACK_LOG=debug)
        if tracing::enabled!(tracing::Level::DEBUG) {
            let title = page.title.clone();
            self.content.add_tick_callback(move |_, _| {
                tracing::debug!("page {title}: built in {built:?}, shown after {:?}", started.elapsed());
                glib::ControlFlow::Break
            });
        }
        self.title.set_text(&page.title);
        self.ctx.window().set_title(Some(&format!("{} — {}", page.title, config::APP_NAME)));
        self.back.set_visible(!self.history.borrow().is_empty());
        self.live.set(page.live);

        while let Some(c) = self.actions.first_child() {
            self.actions.remove(&c);
        }
        for a in &page.actions {
            // Centered, so a button keeps its own height instead of stretching to the bar's.
            a.set_valign(gtk::Align::Center);
            self.actions.append(a);
        }
        // A scrolling page stays in the same scrolled window: taking that out and back in would stop a scroll in
        // progress.
        let mut c = self.content.first_child();
        while let Some(w) = c {
            c = w.next_sibling();
            if !(page.scroll && w == *self.scroller.upcast_ref::<gtk::Widget>()) {
                self.content.remove(&w);
            }
        }
        if page.scroll {
            let sw = &self.scroller;
            let adj = sw.vadjustment();
            let keep = if keep_scroll { adj.value() } else { 0.0 };
            sw.set_child(Some(&page.content));
            adj.set_value(keep);
            // The new content may not be measured yet, which clamps the position: put it back once there's room,
            // unless the user has scrolled since.
            if keep > 0.0 && adj.value() < keep {
                let clamped = adj.value();
                let frames = Cell::new(0);
                sw.add_tick_callback(move |_, _| {
                    frames.set(frames.get() + 1);
                    if adj.value() != clamped {
                        return glib::ControlFlow::Break;
                    }
                    if adj.upper() - adj.page_size() >= keep {
                        adj.set_value(keep);
                        return glib::ControlFlow::Break;
                    }
                    if frames.get() < 30 {
                        glib::ControlFlow::Continue
                    } else {
                        glib::ControlFlow::Break
                    }
                });
            }
            if sw.parent().is_none() {
                self.content.append(sw);
            }
        } else {
            page.content.set_vexpand(true);
            self.content.append(&page.content);
        }
    }

    /// Whether the user is busy with the window right now (scrolling, dragging, resizing, typing): rebuilding the page
    /// then would undo a scroll or stall a resize.
    fn user_busy(&self) -> bool {
        self.button_down.get() || self.last_input.get().elapsed() < std::time::Duration::from_millis(1500)
    }

    /// Rebuilds the live page soon, once the user isn't busy with the window.
    fn schedule_rebuild(self: &Rc<Self>, delay_ms: u64) {
        let weak = Rc::downgrade(self);
        glib::timeout_add_local_once(std::time::Duration::from_millis(delay_ms), move || {
            let Some(s) = weak.upgrade() else { return };
            if s.user_busy() {
                s.schedule_rebuild(500);
                return;
            }
            s.rebuild_pending.set(false);
            if s.live.get() {
                s.show(true);
            }
        });
    }

    fn on_event(self: &Rc<Self>, ev: &Event) {
        let route = self.ctx.route();
        let relevant = match ev {
            Event::CharacterUpdated(id) => route.shows_character(*id),
            Event::CharactersChanged => true,
            // The drawer's own layout changes only the drawer.
            Event::Doc(d) if d == char_folders::DOC => false,
            Event::SettingsChanged | Event::Doc(_) => !matches!(route, Route::Settings),
            Event::Toast(m) => {
                self.toast(m);
                false
            }
            Event::RefreshProgress { .. } => false,
        };
        if matches!(ev, Event::CharactersChanged | Event::CharacterUpdated(_) | Event::Doc(_)) {
            self.schedule_drawer();
        }
        if matches!(ev, Event::CharactersChanged) {
            if let Route::Character(id, _) = route {
                if self.ctx.core().character(id).is_none() {
                    self.history.borrow_mut().clear();
                    self.navigate(Route::Overview, false);
                    return;
                }
            }
        }
        if relevant && self.live.get() && !self.rebuild_pending.get() {
            self.rebuild_pending.set(true);
            self.schedule_rebuild(800);
        }
    }

    fn schedule_drawer(self: &Rc<Self>) {
        if self.drawer_pending.replace(true) {
            return;
        }
        let weak = Rc::downgrade(self);
        glib::timeout_add_local_once(std::time::Duration::from_millis(1500), move || {
            if let Some(s) = weak.upgrade() {
                s.drawer_pending.set(false);
                s.rebuild_drawer();
            }
        });
    }

    fn toast(self: &Rc<Self>, msg: &str) {
        self.snack_label.set_text(msg);
        self.snackbar.set_reveal_child(true);
        if let Some(id) = self.snack_timer.borrow_mut().take() {
            id.remove();
        }
        let weak = Rc::downgrade(self);
        let id = glib::timeout_add_local_once(std::time::Duration::from_secs(4), move || {
            if let Some(s) = weak.upgrade() {
                s.snack_timer.borrow_mut().take();
                s.snackbar.set_reveal_child(false);
            }
        });
        *self.snack_timer.borrow_mut() = Some(id);
    }

    fn rebuild_drawer(self: &Rc<Self>) {
        // Rebuilding would drop the row being dragged and end the drag: wait for it to finish.
        if self.dragging.get() {
            self.drawer_held.set(true);
            return;
        }
        let b = &self.drawer_box;
        // Keep the list where it was scrolled to: the new rows have no height until they're laid out.
        if let Some(adj) = b.ancestor(gtk::ScrolledWindow::static_type()).and_downcast::<gtk::ScrolledWindow>().map(|s| s.vadjustment()) {
            let v = adj.value();
            glib::idle_add_local_once(move || adj.set_value(v));
        }
        while let Some(c) = b.first_child() {
            b.remove(&c);
        }
        let core = self.ctx.core().clone();
        let current = self.ctx.route();

        let head = w::hbox(12);
        head.add_css_class("app-title");
        head.append(&w::app_logo(32));
        head.append(&w::line(config::APP_NAME, &["title-large"]));
        b.append(&head);

        for (route, label, icon) in Route::DESTINATIONS {
            let badge = pages::nav_badge(&core, route);
            b.append(&self.nav_item(icon, label, badge, current.same_destination(&route), route));
        }

        let div = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        div.add_css_class("nav-divider");
        b.append(&div);
        let hooks = {
            let (nav, rebuild, ended) = (Rc::downgrade(self), Rc::downgrade(self), Rc::downgrade(self));
            Rc::new(char_tree::Hooks {
                navigate: Box::new(move |r| {
                    if let Some(s) = nav.upgrade() {
                        s.navigate(r, true);
                    }
                }),
                rebuild: Box::new(move || {
                    if let Some(s) = rebuild.upgrade() {
                        s.rebuild_drawer();
                    }
                }),
                dragging: self.dragging.clone(),
                drag_ended: Box::new(move || {
                    if let Some(s) = ended.upgrade() {
                        if s.drawer_held.replace(false) {
                            // after the drop's own change, which runs once the drag is over
                            glib::idle_add_local_once(move || s.rebuild_drawer());
                        }
                    }
                }),
            })
        };
        b.append(&char_tree::build(&self.ctx, current, hooks));
        let add = w::button_icon("person_add", "Add character", Btn::Text);
        add.set_halign(gtk::Align::Start);
        add.set_margin_start(4);
        add.set_margin_top(4);
        {
            let ctx = self.ctx.clone();
            add.connect_clicked(move |_| login::show(&ctx));
        }
        b.append(&add);

        let spacer = gtk::Box::new(gtk::Orientation::Vertical, 0);
        spacer.set_vexpand(true);
        b.append(&spacer);
        let div = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        div.add_css_class("nav-divider");
        b.append(&div);
        b.append(&self.nav_item("settings", "Settings", None, current == Route::Settings, Route::Settings));
        b.append(&self.nav_item("info", "About", None, current == Route::About, Route::About));
    }

    fn nav_item(self: &Rc<Self>, icon: &str, label: &str, badge: Option<u32>, active: bool, route: Route) -> gtk::Button {
        let btn = gtk::Button::new();
        btn.add_css_class("nav-item");
        let row = w::hbox(12);
        row.append(&w::icon(icon));
        let l = w::line(label, &["label-large"]);
        l.set_hexpand(true);
        row.append(&l);
        if let Some(n) = badge {
            row.append(&w::badge(n));
        }
        btn.set_child(Some(&row));
        if active {
            btn.add_css_class("active");
        }
        let weak = Rc::downgrade(self);
        btn.connect_clicked(move |_| {
            if let Some(s) = weak.upgrade() {
                s.navigate(route, true);
            }
        });
        btn
    }
}

/// For UI testing (`PODSTACK_DEBUG_WIDTHS=<px>`): a few seconds in, logs every widget whose minimum width is at
/// least that many pixels, indented by depth, to find what keeps a page from fitting a narrow window.
fn debug_widths(window: &gtk::ApplicationWindow, threshold: i32) {
    fn walk(w: &gtk::Widget, depth: usize, threshold: i32) {
        let (min, _, _, _) = w.measure(gtk::Orientation::Horizontal, -1);
        if min < threshold {
            return;
        }
        let classes = w.css_classes().iter().map(|c| c.to_string()).collect::<Vec<_>>().join(".");
        let text = w.downcast_ref::<gtk::Label>().map(|l| format!(" {:?}", l.text().chars().take(40).collect::<String>())).unwrap_or_default();
        eprintln!("WIDTH {}{} {} .{}{}", "  ".repeat(depth), min, w.type_().name(), classes, text);
        let mut c = w.first_child();
        while let Some(ch) = c {
            walk(&ch, depth + 1, threshold);
            c = ch.next_sibling();
        }
    }
    let window = window.clone();
    glib::timeout_add_seconds_local_once(6, move || {
        if let Some(c) = window.child() {
            walk(&c, 0, threshold);
        }
    });
}

/// A button in the top bar that appears when GitHub has a newer PodStack release (Settings → General can turn the
/// check off). Where this copy can update itself (installed on Windows), it offers to update and restart, or with
/// "Install updates automatically" downloads the update at once and installs it when PodStack quits; elsewhere it
/// links the release page.
/// "Updating 7 of 200" in the top bar while ESI data is being fetched: the pages already show what's saved, and this
/// says how much is still coming. Opens the ESI data settings.
fn refresh_status(ctx: &Ctx, core: &Arc<Core>) -> gtk::Button {
    let b = gtk::Button::new();
    b.add_css_class("flat");
    b.set_valign(gtk::Align::Center);
    b.set_tooltip_text(Some("Fetching character data from ESI: pages show the saved data until it arrives. Settings → Data."));
    let row = w::hbox(8);
    row.append(&w::icon("sync"));
    let col = w::vbox(2);
    col.set_valign(gtk::Align::Center);
    let label = w::line("", &["label-medium", "dim", "numeric"]);
    let bar = gtk::ProgressBar::new();
    bar.set_size_request(96, -1);
    col.append(&label);
    col.append(&bar);
    row.append(&col);
    b.set_child(Some(&row));
    b.set_visible(false);
    {
        let ctx = ctx.clone();
        b.connect_clicked(move |_| {
            ctx.remember("settings.tab", "Data");
            ctx.navigate(Route::Settings);
        });
    }
    // polled: progress comes in many small steps, and reading two numbers twice a second costs nothing
    let (core, weak) = (core.clone(), b.downgrade());
    glib::timeout_add_local(std::time::Duration::from_millis(500), move || {
        let Some(b) = weak.upgrade() else { return glib::ControlFlow::Break };
        let (done, total) = core.refresh_wave();
        b.set_visible(total > 0);
        if total > 0 {
            label.set_text(&format!("Updating {} of {total}", (done + 1).min(total)));
            bar.set_fraction(done as f64 / total as f64);
        }
        glib::ControlFlow::Continue
    });
    b
}

fn update_button(ctx: &Ctx, core: &Arc<Core>) -> gtk::Box {
    use podstack_core::features::updates;
    let slot = w::hbox(0);
    let settings = core.setting::<updates::UpdateSettings>(updates::SETTINGS_KEY);
    if !settings.check {
        return slot;
    }
    let (s, ctx) = (slot.clone(), ctx.clone());
    crate::rt::run(updates::check(), move |result| match result {
        Ok(Some(release)) => {
            tracing::info!("PodStack {} is available", release.version);
            let button = w::button_icon("system_update", &format!("PodStack {}", release.version), Btn::Tonal);
            s.append(&button);
            match release.installer.clone().filter(|_| updates::can_self_update()) {
                None => {
                    button.set_tooltip_text(Some("A new version is out: open its release page"));
                    button.connect_clicked(move |_| w::open_url(&ctx, &release.url));
                }
                Some(installer) => {
                    let up = Rc::new(Updater { ctx: ctx.clone(), release, installer, button: button.clone(), state: RefCell::new(UpdateState::Idle) });
                    button.set_tooltip_text(Some("A new version is out: update and restart, or read what's new"));
                    let u = up.clone();
                    button.connect_clicked(move |_| u.clicked());
                    if settings.auto_install {
                        up.download(false);
                    }
                }
            }
        }
        Ok(None) => {}
        Err(e) => tracing::info!("couldn't check for a new version: {e}"),
    });
    slot
}

enum UpdateState {
    Idle,
    /// Downloading; restart when it's done.
    Downloading { restart: bool },
    /// Downloaded and checked: installs when PodStack quits.
    Ready,
}

/// Updating an installed Windows copy from the top bar's button.
struct Updater {
    ctx: Ctx,
    release: podstack_core::features::updates::Release,
    installer: podstack_core::features::updates::Installer,
    button: gtk::Button,
    state: RefCell<UpdateState>,
}

impl Updater {
    fn set_label(&self, text: &str) {
        if let Some(label) = self.button.child().and_then(|c| c.last_child()).and_downcast::<gtk::Label>() {
            label.set_text(text);
        }
    }

    fn clicked(self: &Rc<Self>) {
        let state = std::mem::replace(&mut *self.state.borrow_mut(), UpdateState::Idle);
        match state {
            UpdateState::Ready => self.restart(),
            UpdateState::Downloading { .. } => {
                // already on its way: restart once it's in
                *self.state.borrow_mut() = UpdateState::Downloading { restart: true };
                self.ctx.toast("PodStack restarts to update once the download finishes");
            }
            UpdateState::Idle => self.ask(),
        }
    }

    fn ask(self: &Rc<Self>) {
        let v = &self.release.version;
        let (win, content, actions) = w::dialog(&self.ctx, &format!("Update to PodStack {v}"), 460);
        content.append(&w::text(
            &format!(
                "PodStack downloads the installer ({:.0} MB), checks it, closes, installs the update and opens again. Your \
                 characters and settings stay as they are.",
                self.installer.size as f64 / 1_048_576.0
            ),
            &["body-medium", "dim"],
        ));
        let notes = w::button("What's new", Btn::Text);
        let (ctx, url) = (self.ctx.clone(), self.release.url.clone());
        notes.connect_clicked(move |_| w::open_url(&ctx, &url));
        let spacer = w::hbox(0);
        spacer.set_hexpand(true);
        let cancel = w::button("Not now", Btn::Text);
        let wc = win.clone();
        cancel.connect_clicked(move |_| wc.close());
        let go = w::button("Update and restart", Btn::Filled);
        let (wc, me) = (win.clone(), self.clone());
        go.connect_clicked(move |_| {
            wc.close();
            me.download(true);
        });
        actions.set_halign(gtk::Align::Fill);
        actions.append(&notes);
        actions.append(&spacer);
        actions.append(&cancel);
        actions.append(&go);
        win.present();
    }

    /// Downloads the installer; then restarts into it, or (`restart` false) keeps it for when PodStack quits.
    fn download(self: &Rc<Self>, restart: bool) {
        use podstack_core::features::updates;
        use std::sync::atomic::{AtomicU64, Ordering};
        *self.state.borrow_mut() = UpdateState::Downloading { restart };
        self.set_label("Downloading update…");
        let done = Arc::new((AtomicU64::new(0), AtomicU64::new(0)));
        // the download reports from the network thread; the label follows it from here
        let (weak, d) = (Rc::downgrade(self), done.clone());
        glib::timeout_add_local(std::time::Duration::from_millis(300), move || {
            let Some(me) = weak.upgrade() else { return glib::ControlFlow::Break };
            if !matches!(*me.state.borrow(), UpdateState::Downloading { .. }) {
                return glib::ControlFlow::Break;
            }
            let (got, total) = (d.0.load(Ordering::Relaxed), d.1.load(Ordering::Relaxed));
            if let Some(pct) = (got * 100).checked_div(total) {
                me.set_label(&format!("Downloading update… {pct}%"));
            }
            glib::ControlFlow::Continue
        });
        let installer = self.installer.clone();
        let me = self.clone();
        crate::rt::run(
            async move {
                updates::download(&installer, |got, total| {
                    done.0.store(got, Ordering::Relaxed);
                    done.1.store(total, Ordering::Relaxed);
                })
                .await
            },
            move |result| match result {
                Ok(path) => {
                    let restart = matches!(*me.state.borrow(), UpdateState::Downloading { restart: true });
                    updates::set_pending(Some(updates::PendingInstall { path, relaunch: false }));
                    *me.state.borrow_mut() = UpdateState::Ready;
                    if restart {
                        me.restart();
                    } else {
                        me.set_label(&format!("Restart to update to {}", me.release.version));
                        me.button.set_tooltip_text(Some("The update is downloaded: restart now, or it installs when you quit PodStack"));
                    }
                }
                Err(e) => {
                    tracing::warn!("couldn't download the update: {e}");
                    *me.state.borrow_mut() = UpdateState::Idle;
                    me.set_label(&format!("PodStack {}", me.release.version));
                    me.ctx.toast(&format!("Couldn't download the update: {e}"));
                }
            },
        );
    }

    /// Quits so the installer can replace PodStack's files, and asks it to start PodStack again afterwards.
    fn restart(&self) {
        use podstack_core::features::updates;
        if let Some(mut p) = updates::pending() {
            p.relaunch = true;
            updates::set_pending(Some(p));
        }
        if let Some(app) = self.ctx.window().application() {
            app.quit();
        }
    }
}
