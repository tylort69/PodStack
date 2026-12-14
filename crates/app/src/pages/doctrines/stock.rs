//! Doctrines › Stock: every pilot's stock of the doctrine fits it can fly. For each character (by
//! account) and doctrine: how many ships of each fit it should keep (its stock target), how many it has and where,
//! and a shopping list for the rest priced at Jita 4-4 or a player structure's market (`market`), for each character and for all of them together, to copy into
//! the game's Multibuy or save as a file. Targets are set in the dialog in `targets`; the calculations are in
//! `features::doctrine_inventory`.

mod market;
mod targets;

use market::PriceAt;

use crate::ctx::{Ctx, Page, Route};
use super::{tab_bar, Tab};
use crate::pages::industry::{char_cell, icon_url, place_cell, scope_failed, type_cell};
use crate::pages::skill_browser::shared as browser;
use crate::widgets::{self as w, Btn, Status, Table};
use gtk::gio;
use gtk::prelude::*;
use podstack_core::domains::assets::SCOPE;
use podstack_core::features::accounts;
use podstack_core::features::contracts::csv;
use podstack_core::features::doctrine_inventory::{self as inv, Basis, CharacterInventory, Cost, Holding, Options, OwnedShip, Purchase, Source, StockPlace, Targets};
use podstack_core::features::doctrines::{self as dc, Readiness};
use podstack_core::features::structure_market::{self as sm, Problem};
use podstack_core::{config, fmt};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::collections::{HashMap, HashSet};

const GROUP_KEY: &str = "doctrines.stock.group";
const HULL_ONLY_KEY: &str = "doctrines.stock.hull_only";
/// Characters left out of the combined shopping list, as comma-separated ids. Leaving out rather than picking
/// means a new character, or one that newly needs ships, shows up in the list by itself.
const LIST_OFF_KEY: &str = "doctrines.stock.list_off";

const CSS: &str = "
.dsi-account-head { margin-top: 8px; }
.dsi-char-head { padding-bottom: 4px; }
.dsi-pick-account label { font-weight: 600; }
";

thread_local! {
    /// Prices at the chosen market fetched this session, by type (only types someone sells there).
    static PRICES: RefCell<HashMap<i64, f64>> = RefCell::new(HashMap::new());
    /// Types asked for (priced or not), so a rebuild doesn't ask again for types nobody sells.
    static ASKED: RefCell<HashSet<i64>> = RefCell::new(HashSet::new());
    /// Types being fetched right now.
    static PENDING: RefCell<HashSet<i64>> = RefCell::new(HashSet::new());
    /// Types the market answered for with no sell orders: only these are "not sold", not types still unasked or
    /// whose price failed to load.
    static NO_SELLERS: RefCell<HashSet<i64>> = RefCell::new(HashSet::new());
    /// The market (structure id, 0 for Jita) the prices above are for: picking another one starts over.
    static MARKET: Cell<i64> = const { Cell::new(0) };
    /// Why the last fetch couldn't price anything (no access to a structure's market, say).
    static PROBLEM: RefCell<Option<String>> = const { RefCell::new(None) };
    /// Whether the user asked for prices this session. Pricing a big stock list takes an order-book request per
    /// item type, so it waits for the user to ask.
    static PRICING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Whether PODSTACK_STOCK_TARGETS has opened the dialog already.
    static TARGETS_OPENED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn pricing() -> bool {
    PRICING.with(|p| p.get())
}

/// A cost for showing: "—" before the user asked for prices, "…" while they load.
fn isk(cost: f64, loading: bool) -> String {
    if !pricing() {
        "—".into()
    } else if loading {
        "…".into()
    } else {
        format!("{} ISK", fmt::isk_short(cost))
    }
}

pub fn build(ctx: &Ctx) -> Page {
    crate::theme::add_css(CSS);
    let body = w::page_body();
    let doc = dc::load();
    let group = ctx.recall(GROUP_KEY).filter(|g| doc.group(g).is_some());
    let hull_only = ctx.recall(HULL_ONLY_KEY).as_deref() == Some("1");
    body.append(&toolbar(ctx, &doc, group.as_deref(), hull_only));

    if doc.fit_count() == 0 {
        let empty = w::empty_state(
            "military_tech",
            "No doctrines yet",
            "Add your groups' doctrines and their fits, and this shows each pilot's stock of the doctrine ships it can fly, and what to buy to fill it.",
        );
        let go = w::button_icon("add", "Go to Doctrines", Btn::Filled);
        go.set_halign(gtk::Align::Center);
        go.set_margin_top(8);
        let c = ctx.clone();
        go.connect_clicked(move |_| super::open(&c, Tab::Doctrines));
        empty.append(&go);
        body.append(&empty);
        return Page::new("Doctrines", body);
    }
    let chars = ctx.core().characters();
    if chars.is_empty() {
        body.append(&w::empty_state("group_add", "No characters", "Add a character to see its stock of doctrine ships."));
        return Page::new("Doctrines", body);
    }

    // PODSTACK_STOCK_TARGETS=everyone or =<character id> opens the targets dialog once (for UI testing)
    if let Ok(v) = std::env::var("PODSTACK_STOCK_TARGETS") {
        if !TARGETS_OPENED.with(|o| o.replace(true)) {
            let (c, g) = (ctx.clone(), group.clone());
            gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(500), move || targets::open(&c, v.parse().ok(), g.as_deref()));
        }
    }

    let at = market::current(ctx);
    if MARKET.with(|m| m.replace(at.id)) != at.id {
        PRICES.with(|p| p.borrow_mut().clear());
        ASKED.with(|p| p.borrow_mut().clear());
        PENDING.with(|p| p.borrow_mut().clear());
        NO_SELLERS.with(|p| p.borrow_mut().clear());
        PROBLEM.with(|p| p.borrow_mut().take());
    }

    let doctrines = dc::doctrines_in(&doc, group.as_deref());
    let opts = Options { hull_only };
    let accounts = accounts::export_all();
    let targets = inv::load_targets();
    let prices = PRICES.with(|p| p.borrow().clone());
    let groups = inv::inventory(&chars, &accounts, &doctrines, &targets, &prices, opts);

    // prices for what's to buy that this session hasn't asked for yet
    let wanted = inv::types_to_price(groups.iter().flat_map(|g| &g.characters).flat_map(|c| &c.to_buy).map(|p| p.fit));
    let ask: Vec<i64> = if pricing() { ASKED.with(|a| wanted.iter().copied().filter(|t| !a.borrow().contains(t)).collect()) } else { vec![] };
    let loading = pricing() && (!ask.is_empty() || PENDING.with(|p| wanted.iter().any(|t| p.borrow().contains(t))));
    if !ask.is_empty() {
        fetch_prices(ctx, &body, ask, false);
    }

    let t = inv::totals(&groups);
    let mut priced_as = Vec::new();
    if t.fit_priced > 0 {
        priced_as.push(format!("{} as full fits", t.fit_priced));
    }
    if t.hull_priced > 0 {
        priced_as.push(format!("{} as hulls", t.hull_priced));
    }
    let cost_tile = w::stat_tile(
        "Cost to fill",
        &isk(t.cost, loading),
        Some(&if !pricing() {
            format!("{} sell · not fetched yet", at.name)
        } else if priced_as.is_empty() {
            format!("{} sell", at.name)
        } else {
            format!("{} sell · {}", at.name, priced_as.join(", "))
        }),
    );
    cost_tile.add_css_class("accent");
    body.append(&w::tile_row(vec![
        w::stat_tile("Stock target", &fmt::int(t.target as i64), Some(&format!("{} flyable fits · {} characters", t.flyable, t.characters))),
        w::stat_tile("In stock", &fmt::int(t.stock as i64), Some(&format!("{} fitted as the doctrine", t.fitted))),
        w::stat_tile("Short", &fmt::int(t.short as i64), Some(&format!("{} ships to buy", t.to_buy))),
        cost_tile,
    ]));

    let problem = PROBLEM.with(|p| p.borrow().clone());
    if loading {
        body.append(&w::banner("hourglass_empty", &format!("Loading prices at {} for the ships to buy…", at.name), w::BannerKind::Info));
    } else if let Some(problem) = problem {
        body.append(&w::banner("error", &problem, w::BannerKind::Error));
    } else if pricing() {
        let costs: Vec<&Cost> = groups.iter().flat_map(|g| &g.characters).flat_map(|c| &c.to_buy).map(|p| &p.cost).collect();
        // Only items the market answered for with no sell orders: one line however many, the names in the tooltip
        // (listing them all here filled the screen with many doctrines).
        let mut unsold: Vec<&str> = costs.iter().flat_map(|c| not_sold(c)).collect();
        unsold.sort();
        unsold.dedup();
        if !unsold.is_empty() {
            let fits = costs.iter().filter(|c| !not_sold(c).is_empty()).count();
            let n = unsold.len();
            let banner = w::banner(
                "info",
                &format!(
                    "{fits} fit{} to buy include {n} item{} nobody sells at {}, left out of the cost. Hover to see which.",
                    if fits == 1 { "" } else { "s" },
                    if n == 1 { "" } else { "s" },
                    at.name,
                ),
                w::BannerKind::Notice,
            );
            banner.set_tooltip_text(Some(&name_list(&unsold)));
            body.append(&banner);
        }
        let failed = costs.iter().flat_map(|c| &c.unpriced).filter(|(t, _)| !NO_SELLERS.with(|n| n.borrow().contains(t))).map(|(t, _)| *t).collect::<HashSet<_>>().len();
        if failed > 0 {
            body.append(&w::banner(
                "sync_problem",
                &format!("{failed} price{} couldn't be loaded. Reload prices tries again.", if failed == 1 { "" } else { "s" }),
                w::BannerKind::Info,
            ));
        }
    }
    let unloaded = chars.iter().filter(|c| c.skills.is_none()).count();
    if unloaded > 0 {
        body.append(&w::banner(
            "hourglass_empty",
            &format!("{unloaded} character(s) have no skills loaded yet and are left out until they have."),
            w::BannerKind::Info,
        ));
    }
    if doctrines.is_empty() {
        body.append(&w::empty_state("military_tech", "No doctrines in this group", "Pick another group, or all groups."));
        return Page::new("Doctrines", body);
    }

    body.append(&w::text(
        "Each pilot keeps a stock of every doctrine fit it can fly: one of each unless Stock targets says otherwise, \
         anywhere unless the doctrine names places (then that many at each place, and only ships there count). Inside \
         a doctrine each ship counts for one fit, but a ship counts for every doctrine it's in, so a hull several \
         doctrines are short of is bought once, as many as the doctrine short of the most. Fits that list modules are \
         bought as the whole fit (hull, modules, charges and drones), the rest as the hull.",
        &["body-small", "dim"],
    ));

    // the combined list comes before the characters: with many of them it would be far down the page
    if groups.iter().flat_map(|g| &g.characters).any(|c| !c.to_buy.is_empty()) {
        body.append(&all_list_card(ctx, &groups));
    }

    let many = groups.iter().map(|g| g.characters.len()).sum::<usize>() > MANY;
    // without any accounts set, everyone is in one "No account" group: no heading for that
    let headings = groups.iter().any(|g| g.account.is_some());
    for g in &groups {
        if !headings {
            for c in &g.characters {
                body.append(&character_card(ctx, c, &targets, group.as_deref(), loading, many));
            }
            continue;
        }
        let head = w::hbox(12);
        head.add_css_class("dsi-account-head");
        head.append(&w::icon(if g.account.is_some() { "group" } else { "person_off" }));
        head.append(&w::line(&g.name, &["title-large"]));
        let n = g.characters.len();
        head.append(&w::line(
            &format!("{n} character{} · {} to fill", if n == 1 { "" } else { "s" }, isk(g.cost(), false)),
            &["body-medium", "dim"],
        ));
        body.append(&head);
        for c in &g.characters {
            body.append(&character_card(ctx, c, &targets, group.as_deref(), loading, many));
        }
    }

    Page::new("Doctrines", body)
}

fn list_off(ctx: &Ctx) -> HashSet<i64> {
    ctx.recall(LIST_OFF_KEY).unwrap_or_default().split(',').filter_map(|v| v.parse().ok()).collect()
}

fn save_list_off(ctx: &Ctx, off: &HashSet<i64>) {
    let mut ids: Vec<i64> = off.iter().copied().collect();
    ids.sort();
    ctx.remember(LIST_OFF_KEY, ids.iter().map(i64::to_string).collect::<Vec<_>>().join(","));
}

/// The shopping list for the characters picked in the Characters menu (all of them unless some are left out).
fn all_list_card(ctx: &Ctx, groups: &[inv::AccountInventory]) -> gtk::Widget {
    let off = list_off(ctx);
    let buyers: Vec<&CharacterInventory> = groups.iter().flat_map(|g| &g.characters).filter(|c| !c.to_buy.is_empty()).collect();
    let picked: Vec<&CharacterInventory> = buyers.iter().copied().filter(|c| !off.contains(&c.character_id)).collect();

    let content = w::vbox(12);
    let list: Vec<(&CharacterInventory, &Purchase)> = picked.iter().flat_map(|c| c.to_buy.iter().map(move |p| (*c, p))).collect();
    let (title, subtitle, mut actions) = if list.is_empty() {
        content.append(&w::empty_state("person_search", "No characters picked", "Pick characters in the Characters menu to see what they need to buy."));
        ("Shopping list".to_string(), format!("None of the {} characters with ships to buy", buyers.len()), Vec::new())
    } else {
        let ships: u32 = picked.iter().map(|c| c.ships_to_buy()).sum();
        let cost: f64 = picked.iter().map(|c| c.cost()).sum();
        let (title, who) = if picked.len() == buyers.len() {
            ("Shopping list: all characters".to_string(), "all characters".to_string())
        } else if picked.len() == 1 {
            (format!("Shopping list: {}", picked[0].name), picked[0].name.clone())
        } else {
            (format!("Shopping list: {} of {} characters", picked.len(), buyers.len()), format!("{} characters", picked.len()))
        };
        let rows: Vec<BuyRow> = list.iter().map(|(c, p)| BuyRow::new(c, p)).collect();
        content.append(&buy_table(rows, true));
        let actions = list_actions(ctx, &list, &who);
        (title, format!("{ships} ships for {} at {}: what these characters need to reach their stock targets", isk(cost, false), market::current(ctx).name), actions)
    };
    actions.insert(0, character_picker(ctx, groups, &off, picked.len(), buyers.len()).upcast());
    w::card_with(&title, Some(&subtitle), &actions, &content).upcast()
}

/// A menu of the characters with ships to buy, by account, with a search: built to stay usable with a hundred of
/// them. Ticks are applied when the menu closes, so the page rebuilds once rather than on every click.
fn character_picker(ctx: &Ctx, groups: &[inv::AccountInventory], off: &HashSet<i64>, picked: usize, total: usize) -> gtk::MenuButton {
    let label = if picked == total { format!("All {total} characters") } else { format!("{picked} of {total} characters") };
    let mb = gtk::MenuButton::new();
    let inner = w::hbox(8);
    inner.append(&w::icon("group"));
    inner.append(&gtk::Label::new(Some(&label)));
    inner.append(&w::icon("arrow_drop_down"));
    mb.set_child(Some(&inner));
    mb.set_valign(gtk::Align::Center);
    mb.set_tooltip_text(Some("Which characters' ships this list covers"));

    let state = Rc::new(RefCell::new(off.clone()));
    let changed = Rc::new(Cell::new(false));
    // set while code (not the user) changes ticks, so the handlers don't act on their own changes
    let syncing = Rc::new(Cell::new(false));

    let pop = gtk::Popover::new();
    let bx = w::vbox(8);
    bx.set_width_request(420);
    bx.set_margin_start(8);
    bx.set_margin_end(8);
    bx.set_margin_top(8);
    bx.set_margin_bottom(8);
    let search = w::search_entry("Search characters or accounts");
    bx.append(&search);
    let bulk = w::hbox(4);
    let all = w::button("Tick shown", Btn::Text);
    all.set_tooltip_text(Some("Tick every character shown (all of them, or the ones the search finds)"));
    let none = w::button("Untick shown", Btn::Text);
    none.set_tooltip_text(Some("Untick every character shown"));
    bulk.append(&all);
    bulk.append(&none);
    bx.append(&bulk);

    // per account: its check, and its characters' checks with their ids and names (with no accounts set, one
    // group without a heading)
    let headings = groups.iter().any(|g| g.account.is_some());
    type Row = (i64, String, gtk::CheckButton, gtk::Box);
    type Section = (String, gtk::CheckButton, gtk::Box, Vec<Row>);
    let sections: Rc<Vec<Section>> = Rc::new(
        groups
            .iter()
            .filter(|g| g.characters.iter().any(|c| !c.to_buy.is_empty()))
            .map(|g| {
                let section = w::vbox(0);
                let head = gtk::CheckButton::with_label(&g.name);
                head.add_css_class("dsi-pick-account");
                section.append(&head);
                head.set_visible(headings);
                let rows: Vec<Row> = g
                    .characters
                    .iter()
                    .filter(|c| !c.to_buy.is_empty())
                    .map(|c| {
                        let row = w::hbox(8);
                        row.set_margin_start(if headings { 24 } else { 0 });
                        // room for the overlay scrollbar
                        row.set_margin_end(12);
                        let cb = gtk::CheckButton::with_label(&c.name);
                        cb.set_hexpand(true);
                        cb.set_active(!off.contains(&c.character_id));
                        row.append(&cb);
                        let n = c.ships_to_buy();
                        row.append(&w::line(&format!("{n} ship{} · {}", if n == 1 { "" } else { "s" }, isk(c.cost(), false)), &["body-small", "dim"]));
                        section.append(&row);
                        (c.character_id, c.name.to_lowercase(), cb, row)
                    })
                    .collect();
                (g.name.to_lowercase(), head, section, rows)
            })
            .collect(),
    );
    let sync_heads = {
        let (sections, syncing) = (sections.clone(), syncing.clone());
        move || {
            syncing.set(true);
            for (_, head, _, rows) in sections.iter() {
                let on = rows.iter().filter(|r| r.2.is_active()).count();
                head.set_active(on == rows.len());
                head.set_inconsistent(on > 0 && on < rows.len());
            }
            syncing.set(false);
        }
    };
    sync_heads();
    let set = {
        let (state, changed) = (state.clone(), changed.clone());
        move |id: i64, on: bool| {
            let mut s = state.borrow_mut();
            let was = s.contains(&id);
            if on {
                s.remove(&id);
            } else {
                s.insert(id);
            }
            if was != s.contains(&id) {
                changed.set(true);
            }
        }
    };
    let list = w::vbox(4);
    for (_, head, section, rows) in sections.iter() {
        list.append(section);
        for (id, _, cb, _) in rows {
            let (set, sync_heads, syncing, id) = (set.clone(), sync_heads.clone(), syncing.clone(), *id);
            cb.connect_toggled(move |cb| {
                if !syncing.get() {
                    set(id, cb.is_active());
                    sync_heads();
                }
            });
        }
        // the account's check ticks or unticks its characters that are shown
        let (rows2, set, sync_heads, syncing) = (rows.iter().map(|r| (r.0, r.2.clone(), r.3.clone())).collect::<Vec<_>>(), set.clone(), sync_heads.clone(), syncing.clone());
        head.connect_toggled(move |h| {
            if syncing.get() {
                return;
            }
            let on = h.is_active() || h.is_inconsistent();
            syncing.set(true);
            for (id, cb, row) in &rows2 {
                if row.is_visible() {
                    cb.set_active(on);
                    set(*id, on);
                }
            }
            syncing.set(false);
            sync_heads();
        });
    }
    let scroll = gtk::ScrolledWindow::new();
    scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroll.set_propagate_natural_height(true);
    scroll.set_max_content_height(360);
    scroll.set_child(Some(&list));
    bx.append(&scroll);

    for (button, on) in [(all, true), (none, false)] {
        let (sections, set, sync_heads, syncing) = (sections.clone(), set.clone(), sync_heads.clone(), syncing.clone());
        button.connect_clicked(move |_| {
            syncing.set(true);
            for (_, _, _, rows) in sections.iter() {
                for (id, _, cb, row) in rows {
                    if row.is_visible() {
                        cb.set_active(on);
                        set(*id, on);
                    }
                }
            }
            syncing.set(false);
            sync_heads();
        });
    }
    {
        let sections = sections.clone();
        search.connect_search_changed(move |e| {
            let q = e.text().to_lowercase();
            for (account, _, section, rows) in sections.iter() {
                // an account whose name matches shows all its characters
                let whole = account.contains(q.as_str());
                let mut any = false;
                for (_, name, _, row) in rows {
                    let show = whole || name.contains(q.as_str());
                    row.set_visible(show);
                    any |= show;
                }
                section.set_visible(any);
            }
        });
    }
    pop.set_child(Some(&bx));
    let c = ctx.clone();
    pop.connect_closed(move |_| {
        if changed.replace(false) {
            save_list_off(&c, &state.borrow());
            c.rebuild();
        }
    });
    mb.set_popover(Some(&pop));
    mb
}

fn toolbar(ctx: &Ctx, doc: &dc::DoctrineDoc, group: Option<&str>, hull_only: bool) -> gtk::Widget {
    let bar = w::hbox(12);
    bar.append(&tab_bar(ctx, Tab::Stock));

    let groups: Vec<(String, String)> = doc.all_groups().iter().map(|(p, g)| (g.id.clone(), p.join(" \u{203a} "))).collect();
    let mut names = vec!["All doctrine groups".to_string()];
    names.extend(groups.iter().map(|(_, n)| n.clone()));
    let index = group.and_then(|id| groups.iter().position(|(g, _)| g == id)).map(|i| i as u32 + 1).unwrap_or(0);
    let dd = browser::dropdown(&names, index);
    dd.set_tooltip_text(Some("Only the doctrines of this group and its subgroups"));
    let c = ctx.clone();
    dd.connect_selected_notify(move |d| {
        let id = (d.selected() as usize).checked_sub(1).and_then(|i| groups.get(i)).map(|(g, _)| g.clone());
        c.remember(GROUP_KEY, id.unwrap_or_default());
        c.rebuild();
    });
    bar.append(&dd);

    let chip = w::chip("Count hull-only fits", hull_only);
    chip.set_tooltip_text(Some("Also count fits where the character can fly the hull but not every module yet"));
    let c = ctx.clone();
    chip.connect_toggled(move |b| {
        c.remember(HULL_ONLY_KEY, if b.is_active() { "1" } else { "0" });
        c.rebuild();
    });
    bar.append(&chip);

    let spacer = w::hbox(0);
    spacer.set_hexpand(true);
    bar.append(&spacer);
    let set = w::button_icon("tune", "Stock targets", Btn::Tonal);
    set.set_tooltip_text(Some("How many ships of each fit to keep: overall, per doctrine and per fit, for everyone or one pilot"));
    let (c, g) = (ctx.clone(), group.map(str::to_string));
    set.connect_clicked(move |_| targets::open(&c, None, g.as_deref()));
    bar.append(&set);
    bar.append(&market::button(ctx));
    if pricing() {
        let refresh = w::icon_button("refresh", "Reload prices");
        let c = ctx.clone();
        let b2 = bar.clone();
        refresh.connect_clicked(move |_| {
            let types: Vec<i64> = ASKED.with(|a| a.borrow().iter().copied().collect());
            if !types.is_empty() {
                fetch_prices(&c, &b2, types, true);
            }
        });
        bar.append(&refresh);
    } else {
        let get = w::button_icon("sell", "Get prices", Btn::Tonal);
        get.set_tooltip_text(Some(
            "Price the ships to buy at the market picked beside this. With many doctrines and characters this asks ESI for many \
             order books, so it waits for you.",
        ));
        let c = ctx.clone();
        get.connect_clicked(move |_| {
            PRICING.with(|p| p.set(true));
            c.rebuild();
        });
        bar.append(&get);
    }
    bar.upcast()
}

/// Fetches prices at the chosen market for `types`, then rebuilds the page if it's still showing.
fn fetch_prices(ctx: &Ctx, anchor: &impl IsA<gtk::Widget>, types: Vec<i64>, force: bool) {
    ASKED.with(|a| a.borrow_mut().extend(types.iter().copied()));
    PENDING.with(|p| p.borrow_mut().extend(types.iter().copied()));
    let at = market::current(ctx);
    let core = ctx.core().clone();
    let ctx = ctx.clone();
    let anchor = anchor.as_ref().downgrade();
    let asked = types.clone();
    let id = at.id;
    crate::rt::run(
        async move {
            if id == 0 {
                Ok(core.market.jita_sell(&core.esi, &asked, force).await)
            } else {
                sm::lowest_sell(&core, id, &asked, force).await
            }
        },
        move |result| {
            // the user picked another market while this loaded: these prices aren't for it
            if MARKET.with(|m| m.get()) != at.id {
                return;
            }
            PENDING.with(|p| p.borrow_mut().retain(|t| !types.contains(t)));
            match result {
                Ok(found) => {
                    PROBLEM.with(|p| p.borrow_mut().take());
                    let got: HashSet<i64> = found.keys().copied().collect();
                    PRICES.with(|p| {
                        NO_SELLERS.with(|n| {
                            let (mut p, mut n) = (p.borrow_mut(), n.borrow_mut());
                            for (t, price) in found {
                                match price {
                                    Some(v) => {
                                        p.insert(t, v);
                                        n.remove(&t);
                                    }
                                    None => {
                                        p.remove(&t);
                                        n.insert(t);
                                    }
                                }
                            }
                        })
                    });
                    // Types that failed to load stay asked for: asking again on every rebuild could keep a slow page
                    // rebuilding. Reload prices tries them again.
                    let failed = types.iter().filter(|t| !got.contains(t)).count();
                    if failed > 0 {
                        tracing::info!("{failed} prices at {} couldn't be loaded", at.name);
                    }
                }
                Err(problem) => {
                    let text = match problem {
                        Problem::NoScope => format!(
                            "None of your characters may read structure markets yet. To price at {}, log a character that can dock \
                             there in again with \"Add character\" and allow Read Structure Markets.",
                            at.name
                        ),
                        Problem::NoAccess => format!(
                            "None of your characters that may read structure markets can see the market at {}. Log in again one \
                             that can dock there, or pick another market.",
                            at.name
                        ),
                        Problem::Failed(e) => format!("Prices at {} couldn't be loaded ({e}). Reload prices tries again.", at.name),
                    };
                    PROBLEM.with(|p| *p.borrow_mut() = Some(text));
                }
            }
            if anchor.upgrade().is_some_and(|w| w.root().is_some()) && ctx.route() == Route::Doctrines {
                ctx.rebuild();
            }
        },
    );
}

/// From how many characters on the page their cards' tables start folded away: showing every table of 90 characters
/// at once makes a very long page that's slow to show.
const MANY: usize = 6;

/// Names of a cost's items the market answered for with no sell orders.
fn not_sold(cost: &Cost) -> Vec<&str> {
    NO_SELLERS.with(|n| {
        let n = n.borrow();
        cost.unpriced.iter().filter(|(t, _)| n.contains(t)).map(|(_, name)| name.as_str()).collect()
    })
}

/// Names one per line for a tooltip, at most 40 of them.
fn name_list(names: &[&str]) -> String {
    const SHOWN: usize = 40;
    let mut tip = names.iter().take(SHOWN).copied().collect::<Vec<_>>().join("\n");
    if names.len() > SHOWN {
        tip.push_str(&format!("\n…and {} more", names.len() - SHOWN));
    }
    tip
}

fn character_card(ctx: &Ctx, c: &CharacterInventory, targets: &Targets, group: Option<&str>, loading: bool, many: bool) -> gtk::Widget {
    let card = w::vbox(12);
    card.add_css_class("card");
    let head = w::hbox(12);
    head.add_css_class("dsi-char-head");
    head.append(&w::avatar(&config::character_portrait(c.character_id, 64), 40));
    let titles = w::vbox(2);
    titles.set_hexpand(true);
    titles.set_valign(gtk::Align::Center);
    titles.append(&w::text(&c.name, &["title-medium"]));
    let summary = if !c.assets_loaded {
        format!("Can fly {} doctrine fits in {} doctrines · stock target {} · assets unknown", c.flyable(), c.doctrines_flyable(), c.target())
    } else {
        format!(
            "Can fly {} doctrine fits in {} doctrines · {} of {} in stock · short {}",
            c.flyable(),
            c.doctrines_flyable(),
            c.stock(),
            c.target(),
            c.short()
        )
    };
    titles.append(&w::text(&summary, &["body-medium", "dim"]));
    head.append(&titles);
    if c.assets_loaded && !c.to_buy.is_empty() {
        let cost = w::vbox(0);
        cost.set_valign(gtk::Align::Center);
        let v = w::line(&isk(c.cost(), loading), &["title-medium", "numeric"]);
        v.set_xalign(1.0);
        cost.append(&v);
        let s = w::line(&format!("{} to buy{}", c.ships_to_buy(), if pricing() && !loading && c.partly_priced() { ", partly priced" } else { "" }), &["body-small", "dim"]);
        s.set_xalign(1.0);
        cost.append(&s);
        head.append(&cost);
    } else if c.assets_loaded && c.target() > 0 {
        head.append(&w::status("Fully stocked", Status::Good));
    }
    let set = w::icon_button("tune", "This pilot's stock targets");
    set.set_valign(gtk::Align::Center);
    let (cx, id, g) = (ctx.clone(), c.character_id, group.map(str::to_string));
    set.connect_clicked(move |_| targets::open(&cx, Some(id), g.as_deref()));
    head.append(&set);
    card.append(&head);

    if !c.assets_loaded {
        let char = ctx.core().character(c.character_id);
        if char.as_ref().is_some_and(|ch| scope_failed(ch, "assets")) {
            card.append(&w::scope_notice(SCOPE));
        } else {
            card.append(&w::banner("hourglass_empty", "Assets not loaded yet: stock shows after the next refresh.", w::BannerKind::Info));
        }
    }

    let rows: Vec<DoctrineRow> = c.doctrines.iter().map(|d| DoctrineRow::new(d, targets.places(&d.doctrine.id))).collect();
    let loaded = c.assets_loaded;
    if many {
        let key = format!("doctrines.stock.doctrines.{}", c.character_id);
        let open = ctx.recall(&key).as_deref() == Some("1");
        card.append(&expander(ctx, &format!("Stock by doctrine ({} doctrines)", rows.len()), key, open, move || doctrine_table(rows, loaded)));
    } else {
        card.append(&doctrine_table(rows, loaded));
    }
    let fits: Vec<FitRow> =
        c.doctrines.iter().flat_map(|d| d.flyable.iter().map(move |l| FitRow::new(d, l, targets.resolve(Some(c.character_id), Some(&d.doctrine.id), Some(&l.fit.id)).1))).collect();
    if !fits.is_empty() {
        let key = format!("doctrines.stock.open.{}", c.character_id);
        // open by default when something's short, so the gaps are in view (unless there are many cards)
        let open = ctx.recall(&key).map(|v| v == "1").unwrap_or(!many && c.assets_loaded && c.short() > 0);
        card.append(&expander(ctx, &format!("Stock by fit ({} fits)", c.flyable()), key, open, move || fit_table(fits, loaded)));
    }
    if c.assets_loaded && !c.to_buy.is_empty() {
        let all: Vec<(&CharacterInventory, &Purchase)> = c.to_buy.iter().map(|p| (c, p)).collect();
        let rows: Vec<BuyRow> = all.iter().map(|(c, p)| BuyRow::new(c, p)).collect();
        let list = w::vbox(8);
        let bar = w::hbox(8);
        for a in list_actions(ctx, &all, &c.name) {
            bar.append(&a);
        }
        list.append(&bar);
        let key = format!("doctrines.stock.list.{}", c.character_id);
        let open = ctx.recall(&key).as_deref() == Some("1");
        let title = format!("Shopping list ({} ships, {})", c.ships_to_buy(), isk(c.cost(), loading));
        card.append(&expander(ctx, &title, key, open, move || {
            list.append(&buy_table(rows, false));
            list.upcast()
        }));
    }
    card.upcast()
}

/// An expander whose open state survives rebuilds. What's inside is built the first time it opens: with many
/// characters, building every card's closed tables made the page slow to show.
fn expander(ctx: &Ctx, title: &str, key: String, open: bool, build: impl FnOnce() -> gtk::Widget + 'static) -> gtk::Expander {
    let exp = gtk::Expander::new(None);
    exp.set_label_widget(Some(&w::line(title, &["label-large"])));
    let build = RefCell::new(Some(build));
    let fill = move |e: &gtk::Expander| {
        if e.is_expanded() {
            if let Some(b) = build.borrow_mut().take() {
                e.set_child(Some(&b()));
            }
        }
    };
    exp.set_expanded(open);
    fill(&exp);
    let c = ctx.clone();
    exp.connect_expanded_notify(move |e| {
        c.remember(&key, if e.is_expanded() { "1" } else { "0" });
        fill(e);
    });
    exp
}

/// Copy for Multibuy and Save as a file, for a shopping list of `who`.
fn list_actions(ctx: &Ctx, list: &[(&CharacterInventory, &Purchase)], who: &str) -> Vec<gtk::Widget> {
    let items = inv::items(list.iter().map(|(_, p)| *p));
    let text = inv::multibuy(&items);
    let copy = w::multibuy_buttons(
        ctx,
        &text,
        "Copy for Multibuy",
        "content_copy",
        Btn::Tonal,
        "Every hull, module, charge and drone to buy, as the game's Multibuy window takes them",
    );
    let csv_text = list_csv(list, &market::current(ctx));
    let save = w::button_icon("download", "Save", Btn::Text);
    save.set_tooltip_text(Some("Save the shopping list as a CSV file: each character's items to buy, with their prices"));
    let c = ctx.clone();
    let name = format!("doctrine-shopping-{}.csv", file_slug(who));
    save.connect_clicked(move |_| save_csv(&c, csv_text.clone(), &name));
    vec![copy, save.upcast()]
}

/// The list per character and item: what each character buys, so a list for several still says who needs what.
fn list_csv(list: &[(&CharacterInventory, &Purchase)], at: &PriceAt) -> String {
    let prices = PRICES.with(|p| p.borrow().clone());
    let mut rows = vec![vec![
        "Character".to_string(),
        "Deliver to".into(),
        "Item".into(),
        "Quantity".into(),
        format!("{} sell each", at.name),
        format!("{} sell total", at.name),
    ]];
    let mut chars: Vec<&CharacterInventory> = Vec::new();
    for (c, _) in list {
        if !chars.iter().any(|x| x.character_id == c.character_id) {
            chars.push(c);
        }
    }
    for c in chars {
        let mut places: Vec<Option<&StockPlace>> = Vec::new();
        for (_, p) in list.iter().filter(|(x, _)| x.character_id == c.character_id) {
            if !places.contains(&p.place.as_ref()) {
                places.push(p.place.as_ref());
            }
        }
        for place in places {
            let mine = list.iter().filter(|(x, p)| x.character_id == c.character_id && p.place.as_ref() == place).map(|(_, p)| *p);
            for i in inv::items(mine) {
                let each = prices.get(&i.type_id).copied();
                rows.push(vec![
                    c.name.clone(),
                    place.map(|p| p.label()).unwrap_or_else(|| "Anywhere".into()),
                    i.name,
                    i.quantity.to_string(),
                    each.map(|v| format!("{v:.2}")).unwrap_or_default(),
                    each.map(|v| format!("{:.2}", v * i.quantity as f64)).unwrap_or_default(),
                ]);
            }
        }
    }
    csv(&rows)
}

fn file_slug(s: &str) -> String {
    let slug: String = s.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    slug.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-")
}

fn save_csv(ctx: &Ctx, text: String, name: &str) {
    let filter = gtk::FileFilter::new();
    filter.set_name(Some("CSV files"));
    filter.add_pattern("*.csv");
    let filters = gio::ListStore::new::<gtk::FileFilter>();
    filters.append(&filter);
    let d = gtk::FileDialog::new();
    d.set_title("Save shopping list");
    d.set_modal(true);
    d.set_initial_name(Some(name));
    d.set_filters(Some(&filters));
    let ctx = ctx.clone();
    d.save(Some(&ctx.window()), gio::Cancellable::NONE, move |r| {
        let Ok(file) = r else { return };
        let Some(path) = file.path() else { return };
        match std::fs::write(&path, text.as_bytes()) {
            Ok(()) => ctx.toast("Shopping list saved"),
            Err(e) => ctx.toast(&format!("Couldn't save the file: {e}")),
        }
    });
}

#[derive(Clone)]
struct DoctrineRow {
    path: String,
    name: String,
    fits: usize,
    flyable: usize,
    target: u32,
    stock: u32,
    short: u32,
    cost: f64,
}

impl DoctrineRow {
    fn new(d: &inv::DoctrineLine, places: &[StockPlace]) -> Self {
        let path = d.path.join(" \u{203a} ");
        DoctrineRow {
            path: match places {
                [] => path,
                [p] => format!("{path} · at {}", p.label()),
                list => format!("{path} · at {} places", list.len()),
            },
            name: d.doctrine.name.clone(),
            fits: d.fits(),
            flyable: d.flyable_fits(),
            target: d.target(),
            stock: d.stock(),
            short: d.short(),
            cost: d.cost(),
        }
    }
}

fn doctrine_table(rows: Vec<DoctrineRow>, assets: bool) -> gtk::Widget {
    let dash = |n: u32| if n == 0 { "—".to_string() } else { fmt::int(n as i64) };
    let t = Table::new(rows)
        .widget_sorted("Doctrine", |r| place_cell(r.name.clone(), Some(r.path.clone())), |a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        .expand()
        .num("Can fly", |r| format!("{} of {}", r.flyable, r.fits), |r| r.flyable as f64)
        .num("Target", move |r| dash(r.target), |r| r.target as f64);
    let t = if assets {
        t.num("In stock", move |r| if r.target == 0 { "—".into() } else { format!("{} of {}", r.stock, r.target) }, |r| r.stock as f64)
            .num("Short", move |r| dash(r.short), |r| r.short as f64)
            .num("Short costs (this doctrine)", |r| if r.short == 0 { "—".into() } else { isk(r.cost, false) }, |r| r.cost)
    } else {
        t
    };
    t.natural_height().build()
}

#[derive(Clone)]
struct FitRow {
    doctrine: String,
    fit: String,
    role: String,
    ship_id: i64,
    ship_name: String,
    readiness: Readiness,
    place: Option<StockPlace>,
    target: u32,
    source: Source,
    fitted: u32,
    hulls: u32,
    short: u32,
    holding: Holding,
    ships: Vec<OwnedShip>,
    cost: Cost,
}

impl FitRow {
    fn new(d: &inv::DoctrineLine, l: &inv::FitLine, source: Source) -> Self {
        FitRow {
            doctrine: d.doctrine.name.clone(),
            fit: l.fit.name.clone(),
            role: l.fit.role.clone(),
            ship_id: l.fit.ship_id,
            ship_name: l.fit.ship_name.clone(),
            readiness: l.readiness,
            place: l.place.clone(),
            target: l.target,
            source,
            fitted: l.fitted,
            hulls: l.hulls,
            short: l.short(),
            holding: l.holding(),
            ships: l.ships.clone(),
            cost: l.cost.clone(),
        }
    }
}

fn holding_pill(r: &FitRow) -> gtk::Widget {
    let label = match r.holding {
        Holding::Short => format!("Short {}", r.short),
        h => h.label().to_string(),
    };
    w::status(&label, match r.holding {
        Holding::Fitted => Status::Good,
        Holding::Hulls => Status::Info,
        Holding::Short => Status::Warn,
        Holding::NotStocked => Status::Neutral,
    })
    .upcast()
}

/// A number over a small line under it.
fn two_lines(top: &str, sub: &str, sub_class: &str) -> gtk::Widget {
    let b = w::vbox(0);
    b.set_valign(gtk::Align::Center);
    b.append(&w::line(top, &["numeric"]));
    b.append(&w::line(sub, &["body-small", sub_class]));
    b.upcast()
}

/// "1.2B ISK" over "3 × full fit" (and what has no price).
fn cost_cell(cost: &Cost, quantity: u32) -> gtk::Widget {
    if !pricing() {
        return two_lines("—", &format!("{quantity} × {}", cost.basis.label().to_lowercase()), "dim");
    }
    let unsold = not_sold(cost);
    let unknown = cost.unpriced.len() - unsold.len();
    let mut sub = format!("{quantity} × {}", cost.basis.label().to_lowercase());
    if !unsold.is_empty() {
        sub = format!("{sub} · {} not sold", unsold.len());
    }
    if unknown > 0 {
        sub = format!("{sub} · {unknown} without a price");
    }
    let cell = two_lines(&format!("{} ISK", fmt::isk_short(cost.isk * quantity as f64)), &sub, if cost.basis == Basis::Hull { "warning-text" } else { "dim" });
    if !unsold.is_empty() {
        cell.set_tooltip_text(Some(&format!("Nobody sells these there, so the cost leaves them out:\n{}", name_list(&unsold))));
    }
    cell
}

/// Where the ships are: the first place, and how many more there are (all of them in the tooltip).
fn ships_cell(ships: &[OwnedShip]) -> gtk::Widget {
    let place = |s: &OwnedShip| match &s.inside {
        Some(p) => format!("{}, in {p}", s.location),
        None => s.location.clone(),
    };
    let Some(first) = ships.first() else { return w::line("—", &["dim"]).upcast() };
    let mut places: Vec<String> = ships.iter().map(place).collect();
    places.dedup();
    let label = if first.count > 1 { format!("{} × {}", first.count, first.label) } else { first.label.clone() };
    let sub = if places.len() > 1 { format!("{} · +{} more places", places[0], places.len() - 1) } else { places[0].clone() };
    let cell = place_cell(if ships.len() > 1 { format!("{label} +{} more", ships.len() - 1) } else { label }, Some(sub));
    let all: Vec<String> = ships.iter().map(|s| format!("{} × {} — {}", s.count, s.label, place(s))).collect();
    cell.set_tooltip_text(Some(&all.join("\n")));
    cell
}

fn fit_table(rows: Vec<FitRow>, assets: bool) -> gtk::Widget {
    let t = Table::new(rows)
        .widget_sorted(
            "Fit",
            |r| {
                let pill = (r.readiness == Readiness::HullOnly).then(|| w::status("Hull skills only", Status::Neutral));
                let mut sub = if r.role.is_empty() { format!("{} · {}", r.ship_name, r.doctrine) } else { format!("{} · {} · {}", r.ship_name, r.role, r.doctrine) };
                if let Some(p) = &r.place {
                    sub = format!("{sub} · at {}", p.label());
                }
                type_cell(&icon_url(r.ship_id, &r.ship_name, false), &r.fit, Some(&sub), pill)
            },
            |a, b| a.doctrine.cmp(&b.doctrine).then(a.fit.cmp(&b.fit)).then(a.place.as_ref().map(|p| &p.name).cmp(&b.place.as_ref().map(|p| &p.name))),
        )
        .expand()
        .widget_sorted("Target", |r| two_lines(&r.target.to_string(), &targets::source_label(r.source), "dim"), |a, b| a.target.cmp(&b.target));
    if !assets {
        return t.natural_height().build();
    }
    t.widget_sorted(
        "In stock",
        |r| {
            let mut parts = Vec::new();
            if r.fitted > 0 {
                parts.push(format!("{} fitted", r.fitted));
            }
            if r.hulls > 0 {
                parts.push(format!("{} hull{}", r.hulls, if r.hulls == 1 { "" } else { "s" }));
            }
            two_lines(&(r.fitted + r.hulls).to_string(), &if parts.is_empty() { "none".into() } else { parts.join(", ") }, "dim")
        },
        |a, b| (a.fitted + a.hulls).cmp(&(b.fitted + b.hulls)),
    )
    .widget_sorted("Status", holding_pill, |a, b| a.holding.cmp(&b.holding))
    .widget_sorted("Ships and where", |r| ships_cell(&r.ships), |a, b| a.ships.first().map(|s| &s.location).cmp(&b.ships.first().map(|s| &s.location)))
    .expand()
    .widget_sorted(
        "Short costs",
        |r| if r.short == 0 { w::line("—", &["dim"]).upcast() } else { cost_cell(&r.cost, r.short) },
        |a, b| (a.cost.isk * a.short as f64).total_cmp(&(b.cost.isk * b.short as f64)),
    )
    .natural_height()
    .build()
}

#[derive(Clone)]
struct BuyRow {
    character_id: i64,
    character: String,
    doctrine: String,
    wanted_by: usize,
    fit: String,
    ship_id: i64,
    ship_name: String,
    place: Option<StockPlace>,
    quantity: u32,
    cost: Cost,
}

impl BuyRow {
    fn new(c: &CharacterInventory, p: &Purchase) -> Self {
        BuyRow {
            character_id: c.character_id,
            character: c.name.clone(),
            doctrine: p.doctrine.name.clone(),
            wanted_by: p.wanted_by,
            fit: p.fit.name.clone(),
            ship_id: p.fit.ship_id,
            ship_name: p.fit.ship_name.clone(),
            place: p.place.clone(),
            quantity: p.quantity,
            cost: p.cost.clone(),
        }
    }
}

fn buy_table(rows: Vec<BuyRow>, with_character: bool) -> gtk::Widget {
    let t = Table::new(rows);
    let t = if with_character {
        t.widget_sorted("Character", |r| char_cell(r.character_id, &r.character), |a, b| a.character.cmp(&b.character))
    } else {
        t
    };
    let cost_col = if with_character { 5 } else { 4 };
    t.widget_sorted(
        "Fit",
        |r| type_cell(&icon_url(r.ship_id, &r.ship_name, false), &r.fit, Some(&r.ship_name), None),
        |a, b| a.fit.cmp(&b.fit),
    )
    .expand()
    .text("Doctrine", |r| if r.wanted_by > 1 { format!("{} (+{} more)", r.doctrine, r.wanted_by - 1) } else { r.doctrine.clone() })
    .text("Deliver to", |r| r.place.as_ref().map(|p| p.label()).unwrap_or_else(|| "Anywhere".into()))
    .num("Quantity", |r| fmt::int(r.quantity as i64), |r| r.quantity as f64)
    .widget_sorted("Cost", |r| cost_cell(&r.cost, r.quantity), |a, b| (a.cost.isk * a.quantity as f64).total_cmp(&(b.cost.isk * b.quantity as f64)))
    .sort_by(cost_col, true)
    .max_height(480)
    .build()
}
