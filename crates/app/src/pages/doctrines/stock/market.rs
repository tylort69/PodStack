//! Where Doctrines › Stock prices the ships to buy: Jita 4-4, or a player structure's market that one of the
//! characters can see (an alliance staging keepstar, where ships are actually bought).

use crate::ctx::Ctx;
use crate::rt;
use crate::widgets::{self as w, Btn};
use gtk::prelude::*;
use podstack_core::features::place_search as ps;
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const KEY: &str = "doctrines.stock.market";
const JITA: &str = "Jita 4-4";

/// The market prices come from: a structure, or Jita when `id` is 0.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PriceAt {
    pub id: i64,
    pub name: String,
}

pub fn current(ctx: &Ctx) -> PriceAt {
    let at: PriceAt = ctx.core().setting(KEY);
    if at.id == 0 {
        PriceAt { id: 0, name: JITA.into() }
    } else {
        at
    }
}

fn set(ctx: &Ctx, at: PriceAt) {
    ctx.core().set_setting(KEY, &at);
    ctx.rebuild();
}

/// "Price at <market>": opens the picker.
pub fn button(ctx: &Ctx) -> gtk::Widget {
    let at = current(ctx);
    let b = w::button_icon("storefront", &format!("Price at {}", short(&at.name)), Btn::Text);
    b.set_tooltip_text(Some(&format!("Prices come from sell orders at {}. Pick Jita 4-4 or a player structure your characters can see.", at.name)));
    let c = ctx.clone();
    b.connect_clicked(move |_| open(&c));
    b.upcast()
}

/// A structure's name up to its system: "C-N4OD - Keepstar" → "C-N4OD".
fn short(name: &str) -> &str {
    name.split(" - ").next().unwrap_or(name)
}

fn open(ctx: &Ctx) {
    let (win, content, actions) = w::dialog(ctx, "Where to price ships", 520);
    content.append(&w::text(
        "Prices are the lowest sell order there. A player structure's market only shows to characters that can dock there \
         and whose login allows Read Structure Markets (log in again with \"Add character\" to allow it).",
        &["body-small", "dim"],
    ));
    let now = current(ctx);
    let picked: Rc<RefCell<PriceAt>> = Rc::new(RefCell::new(now.clone()));

    let jita = gtk::CheckButton::with_label(JITA);
    jita.set_active(now.id == 0);
    content.append(&jita);
    let chosen = gtk::CheckButton::with_label(if now.id != 0 { &now.name } else { "A player structure (search below)" });
    chosen.set_group(Some(&jita));
    chosen.set_active(now.id != 0);
    chosen.set_sensitive(now.id != 0);
    content.append(&chosen);
    {
        let picked = picked.clone();
        jita.connect_toggled(move |b| {
            if b.is_active() {
                *picked.borrow_mut() = PriceAt { id: 0, name: JITA.into() };
            }
        });
    }
    // the structure the radio stands for (the saved one, or the last one picked in the search)
    let structure: Rc<RefCell<Option<PriceAt>>> = Rc::new(RefCell::new((now.id != 0).then(|| now.clone())));
    {
        let (picked, structure) = (picked.clone(), structure.clone());
        chosen.connect_toggled(move |b| {
            if b.is_active() {
                if let Some(s) = structure.borrow().clone() {
                    *picked.borrow_mut() = s;
                }
            }
        });
    }

    let entry = w::search_entry("Search structures by name, like C-N4OD or 1DQ1-A");
    let results = gtk::ListBox::new();
    results.set_selection_mode(gtk::SelectionMode::None);
    let matches = gtk::ScrolledWindow::new();
    matches.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    // a fixed height: the dialog is sized when it opens, and a compositor needn't let it grow
    matches.set_min_content_height(240);
    matches.set_max_content_height(240);
    matches.set_child(Some(&results));
    let hint = w::text("Type at least 3 letters of a structure's name.", &["body-medium", "dim"]);
    hint.set_margin_top(12);
    hint.set_margin_bottom(12);
    results.set_placeholder(Some(&hint));
    content.append(&entry);
    content.append(&matches);

    let hits: Rc<RefCell<Vec<ps::Found>>> = Rc::default();
    let show = {
        let (results, hits) = (results.clone(), hits.clone());
        Rc::new(move |found: Vec<ps::Found>, note: Option<String>| {
            while let Some(c) = results.first_child() {
                results.remove(&c);
            }
            for f in &found {
                let row = w::vbox(0);
                row.set_margin_start(8);
                row.set_margin_end(8);
                row.set_margin_top(4);
                row.set_margin_bottom(4);
                row.append(&w::text(&f.name, &["body-medium"]));
                row.append(&w::text(&format!("{} · {}", f.system_name, f.why.label()), &["body-small", "dim"]));
                results.append(&row);
            }
            if let Some(n) = note {
                let t = w::text(&n, &["body-small", "dim"]);
                t.set_margin_start(8);
                t.set_margin_end(8);
                t.set_margin_top(6);
                t.set_margin_bottom(6);
                t.set_wrap(true);
                t.set_max_width_chars(56);
                let row = gtk::ListBoxRow::new();
                row.set_activatable(false);
                row.set_child(Some(&t));
                results.append(&row);
            }
            *hits.borrow_mut() = found;
        })
    };
    {
        // structures the characters already use show at once; their ESI searches run once typing pauses
        let (ctx, show) = (ctx.clone(), show.clone());
        let generation = Rc::new(Cell::new(0u64));
        entry.connect_search_changed(move |e| {
            let query = e.text().to_string();
            let known: Vec<ps::Found> = ps::known(&ctx.core().characters(), &query).into_iter().filter(|f| f.structure).take(10).collect();
            let gen = generation.get() + 1;
            generation.set(gen);
            let remote = query.trim().chars().count() >= ps::MIN_SEARCH_LEN;
            show(known, remote.then(|| "Searching structures…".to_string()));
            if !remote {
                return;
            }
            let (ctx, show, generation) = (ctx.clone(), show.clone(), generation.clone());
            gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(450), move || {
                if generation.get() != gen {
                    return;
                }
                let (core, chars, q) = (ctx.core().clone(), ctx.core().characters(), query.clone());
                rt::run(async move { ps::remote(&core, &chars, &q).await }, move |r| {
                    if generation.get() != gen {
                        return;
                    }
                    let mut all: Vec<ps::Found> = ps::known(&ctx.core().characters(), &query).into_iter().filter(|f| f.structure).take(10).collect();
                    for f in r.found.into_iter().filter(|f| f.structure) {
                        if !all.iter().any(|a| a.id == f.id) {
                            all.push(f);
                        }
                    }
                    let note = if all.is_empty() {
                        Some(if r.searched == 0 && r.without_scope > 0 {
                            "No structures found. To find ones you have no assets in, log your characters in again and allow Search Structures.".to_string()
                        } else {
                            "No structures found by that name.".to_string()
                        })
                    } else {
                        None
                    };
                    show(all, note);
                });
            });
        });
    }
    {
        let (hits, chosen, structure, picked) = (hits.clone(), chosen.clone(), structure.clone(), picked.clone());
        results.connect_row_activated(move |_, row| {
            let Some(f) = hits.borrow().get(row.index() as usize).cloned() else { return };
            let at = PriceAt { id: f.id, name: f.name };
            chosen.set_label(Some(&at.name));
            chosen.set_sensitive(true);
            *structure.borrow_mut() = Some(at.clone());
            *picked.borrow_mut() = at;
            chosen.set_active(true);
        });
    }

    let cancel = w::button("Cancel", Btn::Text);
    let w2 = win.clone();
    cancel.connect_clicked(move |_| w2.close());
    actions.append(&cancel);
    let ok = w::button("Use this market", Btn::Filled);
    let (w2, c) = (win.clone(), ctx.clone());
    ok.connect_clicked(move |_| {
        let at = picked.borrow().clone();
        if at != current(&c) {
            set(&c, at);
        }
        w2.close();
    });
    actions.append(&ok);
    win.present();
}
