//! The address of the page, which says what is on show. Only a block that is a page of its own touches it.

use crate::{
    route::{Id, Kind},
    state::{Atlas, Load},
};
use atlas::link;
use leptos::{ev, prelude::*};

/// What a link needs before a packed route.
const DRAWN: &str = "draw=";

/// The page of a mountain, or the first page if `id` is empty. `home` is where the block's own files are, and the
/// pages are beside that folder.
pub fn page(home: &str, id: &str) -> String {
    let root = home.trim_end_matches('/').rsplit_once('/').map_or("", |(root, _)| root);
    if id.is_empty() { format!("{root}/") } else { format!("{root}/{id}/") }
}

/// A link that carries a drawn route.
pub fn with_route(page: &str, name: &str, line: &[[f64; 2]]) -> String {
    format!("{page}#{DRAWN}{}", link::pack(name, line))
}

/// What comes after the `#`.
pub enum Fragment {
    Nothing,
    Route(Id),
    Drawn(String, Vec<[f64; 2]>),
}

fn parse(hash: &str) -> Fragment {
    match hash.trim_start_matches('#') {
        "" => Fragment::Nothing,
        text => match text.strip_prefix(DRAWN) {
            Some(packed) => link::unpack(packed).map_or(Fragment::Nothing, |(name, line)| Fragment::Drawn(name, line)),
            None => Fragment::Route(text.into()),
        },
    }
}

pub fn fragment() -> Fragment {
    parse(&window().location().hash().unwrap_or_default())
}

/// The mountain in a path such as `/route-atlas/k2/`.
fn mountain(atlas: Atlas, path: &str) -> Option<String> {
    let last = path.trim_end_matches('/').rsplit('/').next()?;
    atlas.entry(last).map(|entry| entry.id)
}

/// Keeps the address and the block in step.
pub fn follow(atlas: Atlas) {
    Effect::new(move |last: Option<Option<Id>>| {
        let (id, chosen, load) = (atlas.id.get(), atlas.chosen_route(), atlas.load.get());
        let last = last.flatten();
        if load != Load::Ready {
            return last;
        }
        let location = window().location();
        let path = location.pathname().unwrap_or_default();
        // The first page also shows the first mountain. Leave it alone until the visitor goes somewhere.
        let at_first = mountain(atlas, &path).is_none() && atlas.setup.with_value(|s| *s.mountains[0].id == *id);
        let route = chosen.filter(|route| matches!(route.kind, Kind::Known(_)));
        let mut address = if at_first && route.is_none() { path } else { atlas.page(&id) };
        if let Some(route) = route {
            address += &format!("#{}", route.id);
        }
        let Ok(address) = web_sys::Url::new_with_base(&address, &location.href().unwrap_or_default()) else {
            return Some(id);
        };
        if location.href().is_ok_and(|now| now != address.href())
            && let Ok(history) = window().history()
        {
            // Another mountain is a step that the back button undoes. Another route isn't.
            let moved = last.is_some_and(|last| last != id);
            let (state, href) = (wasm_bindgen::JsValue::NULL, address.href());
            let _ = if moved {
                history.push_state_with_url(&state, "", Some(&href))
            } else {
                history.replace_state_with_url(&state, "", Some(&href))
            };
        }
        if let Some(entry) = atlas.entry(&id) {
            document().set_title(&atlas::title(&entry.name));
        }
        Some(id)
    });

    let changed = move || {
        let path = window().location().pathname().unwrap_or_default();
        let first = atlas.setup.with_value(|s| s.mountains[0].id.clone());
        let id = mountain(atlas, &path).unwrap_or(first);
        let route = match fragment() {
            Fragment::Route(route) => Some(route),
            Fragment::Nothing => None,
            Fragment::Drawn(name, line) => {
                atlas.receive(&id, name, line);
                atlas.shared.with_value(|s| s.as_ref().map(|s| Id::from(s.id.as_str())))
            }
        };
        if *id != *atlas.id.get_untracked() {
            atlas.go(&id, route);
        } else if atlas.open.with_untracked(Option::is_some) && route != atlas.chosen.get_untracked() {
            atlas.gather();
            let route = route.filter(|id| untrack(|| atlas.route(id)).is_some());
            atlas.choose(route, crate::state::SHOW);
        }
    };
    let back = window_event_listener(ev::popstate, move |_| changed());
    on_cleanup(move || back.remove());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_are_beside_the_block() {
        assert_eq!(page("https://a.dev/route-atlas/block/", "k2"), "https://a.dev/route-atlas/k2/");
        assert_eq!(page("https://a.dev/block/", ""), "https://a.dev/");
    }

    #[test]
    fn links_carry_routes() {
        let link = with_route("https://a.dev/k2/", "Mine", &[[35.8, 76.5], [35.9, 76.6]]);
        let hash = &link[link.find('#').unwrap()..];
        assert!(matches!(parse(hash), Fragment::Drawn(name, line) if name == "Mine" && line.len() == 2));
        assert!(matches!(parse("#abruzzi"), Fragment::Route(id) if &*id == "abruzzi"));
        assert!(matches!(parse("#draw=nonsense"), Fragment::Nothing));
        assert!(matches!(parse(""), Fragment::Nothing));
    }
}
