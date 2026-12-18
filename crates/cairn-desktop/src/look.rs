//! The look of a window: its theme, the dragged card, and the sizes given by hand.

use crate::ui::{App, Manage, Pages, Theme, ThemeRow, Words};
use crate::{Held, Node, dress, role, swatches};
use cairn_core::engine::Request;
use cairn_text::{Lang, Style, refusal, speak};
use cairn_view::sizes::Sizes;
use cairn_view::theme::{SHIPPED, Scheme, chosen};
use serde_json::Value as J;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

/// A scheme file, `~/` read from the home folder.
fn file(path: &str) -> Option<String> {
    let path = match path.strip_prefix("~/") {
        Some(rest) => std::path::Path::new(&std::env::var_os("HOME")?).join(rest),
        None => path.into(),
    };
    std::fs::read_to_string(path).ok()
}

/// The value in force for a key, in what `config.show` gives.
pub(crate) fn setting<'a>(shown: &'a J, key: &str) -> &'a str {
    shown["settings"]
        .as_array()
        .and_then(|all| all.iter().find(|s| s["key"] == key))
        .and_then(|s| s["value"].as_str())
        .unwrap_or_default()
}

fn draw(ui: &App, s: &Sizes) {
    ui.set_widths(ModelRc::new(VecModel::from(s.widths.to_vec())));
    ui.set_band_height(s.band);
}

/// Wears the settings `config.show` gives: the language, the theme when it changed, the dragged card, the kept sizes.
pub fn wear(ui: &App, h: &mut Held, shown: &J) -> Result<(), String> {
    let lang = Lang::chosen(setting(shown, "language"), &Lang::locale());
    speak(lang);
    ui.global::<Words>().set_lang(format!("{lang:?}").into());
    let pages: Vec<SharedString> = cairn_view::pages::shown(|k| setting(shown, k))
        .into_iter()
        .map(SharedString::from)
        .collect();
    if !pages.iter().any(|p| *p == ui.get_page()) {
        ui.set_page(pages.first().cloned().unwrap_or_default());
    }
    ui.set_pages(ModelRc::new(VecModel::from(pages)));
    let theme = setting(shown, "window.theme").to_string();
    if h.theme.as_deref() != Some(theme.as_str()) {
        h.theme = Some(theme.clone());
        h.colours = chosen(&theme, file)?.colours();
        dress(&ui.global::<Theme>(), &h.colours);
        swatches(ui, &h.colours);
    }
    h.intro = setting(shown, "window.intro").to_string();
    ui.global::<Pages>()
        .set_look(setting(shown, "window.time").into());
    let ghost: f32 = setting(shown, "window.ghost").parse().unwrap_or(60.0);
    ui.global::<Theme>().set_ghost(ghost / 100.0);
    h.kept_draft = setting(shown, "window.draft").to_string();
    h.keep = setting(shown, "window.keep_sizes") == "true";
    if h.keep {
        h.sizes = Sizes::read(setting(shown, "window.sizes"));
    }
    draw(ui, &h.sizes);
    h.agents.notify = setting(shown, "agents.notify") == "true";
    h.agents.count = setting(shown, "agents.count") == "true";
    h.agents.permissions = setting(shown, "agents.permissions") == "true";
    Ok(())
}

/// Fills the theme sheet: every shipped scheme, the one in force marked.
pub fn themes(ui: &App, h: &Held) {
    let rows: Vec<ThemeRow> = SHIPPED
        .iter()
        .filter_map(|(slug, _)| Scheme::shipped(slug).map(|s| (slug, s)))
        .map(|(slug, s)| {
            let c = s.colours();
            let roles = [
                "surface.back",
                "surface.card",
                "ink.text",
                "accent.base",
                "state.wrong",
                "state.done",
            ];
            ThemeRow {
                name: (*slug).into(),
                kind: cairn_text::message(
                    if s.light() {
                        "desktop-theme-light"
                    } else {
                        "desktop-theme-dark"
                    },
                    &[],
                )
                .unwrap_or_default()
                .into(),
                on: h.theme.as_deref().unwrap_or("default") == *slug,
                swatches: ModelRc::new(VecModel::from(
                    roles.iter().map(|r| role(&c, r)).collect::<Vec<_>>(),
                )),
            }
        })
        .collect();
    let m = ui.global::<Manage>();
    m.set_theme_at(rows.iter().position(|r| r.on).unwrap_or_default() as i32);
    m.set_themes(ModelRc::new(VecModel::from(rows)));
}

/// Wires the gutters, the band's edge and the theme sheet.
pub fn wire(
    ui: &App,
    node: Rc<RefCell<Node>>,
    held: Rc<RefCell<Held>>,
    refresh: impl Fn() + Clone + 'static,
) {
    let resize = {
        let (ui, held) = (ui.as_weak(), held.clone());
        move |f: &dyn Fn(&mut Sizes)| {
            let Some(ui) = ui.upgrade() else { return };
            let s = &mut held.borrow_mut().sizes;
            f(s);
            draw(&ui, s);
        }
    };
    let keep = {
        let (ui, node, held) = (ui.as_weak(), node.clone(), held.clone());
        move || {
            let (keep, kept) = {
                let h = held.borrow();
                (h.keep, h.sizes.write())
            };
            let Some(ui) = ui.upgrade().filter(|_| keep) else {
                return;
            };
            let r = Request::new("config.set")
                .text("key", "window.sizes")
                .text("value", &kept)
                .text("level", "device");
            if let Err(no) = node.borrow_mut().ask(&r) {
                ui.set_refused(refusal(&no, &Style::default()).trim_end().into());
            }
        }
    };
    ui.on_resized({
        let resize = resize.clone();
        move |at, dx, row| resize(&|s| s.drag(at as usize, row, dx))
    });
    ui.on_lifted({
        let resize = resize.clone();
        move |dy| resize(&|s| s.lift(dy))
    });
    ui.on_evened({
        let (keep, resize) = (keep.clone(), resize.clone());
        move |at| {
            resize(&|s| s.even(at as usize));
            keep();
        }
    });
    ui.on_levelled({
        let (keep, resize) = (keep.clone(), resize.clone());
        move || {
            resize(&|s| s.level());
            keep();
        }
    });
    ui.on_reset_sizes({
        let keep = keep.clone();
        move || {
            resize(&|s| s.reset());
            keep();
        }
    });
    ui.on_sized(keep);
    let m = ui.global::<Manage>();
    m.on_theme_walked({
        let ui = ui.as_weak();
        move |by| {
            let Some(ui) = ui.upgrade() else { return };
            let m = ui.global::<Manage>();
            let last = SHIPPED.len().saturating_sub(1) as i32;
            let at = (m.get_theme_at() + by).clamp(0, last);
            m.set_theme_at(at);
            if let Some(s) = SHIPPED
                .get(at as usize)
                .and_then(|(slug, _)| Scheme::shipped(slug))
            {
                dress(&ui.global::<Theme>(), &s.colours());
            }
        }
    });
    m.on_theme_left({
        let (ui, held) = (ui.as_weak(), held.clone());
        move || {
            let Some(ui) = ui.upgrade() else { return };
            dress(&ui.global::<Theme>(), &held.borrow().colours);
            ui.global::<Manage>().invoke_opened("settings".into());
        }
    });
    m.on_theme({
        let ui = ui.as_weak();
        move |name| {
            let Some(ui) = ui.upgrade() else { return };
            let m = ui.global::<Manage>();
            if let Err(why) = chosen(&name, file) {
                return m.set_said(why.into());
            }
            let r = Request::new("config.set")
                .text("key", "window.theme")
                .text("value", name.trim())
                .text("level", "device");
            match node.borrow_mut().ask(&r) {
                Ok(_) => m.set_said(SharedString::new()),
                Err(no) => return m.set_said(refusal(&no, &Style::default()).trim_end().into()),
            }
            refresh();
            themes(&ui, &held.borrow());
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_window_reads_the_time_zone_of_the_system() {
        assert!(cairn_core::input::day::Zone::try_system().is_ok());
    }
}
