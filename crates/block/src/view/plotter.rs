use super::{panel::Facts, read};
use crate::{dom, draft::Draft, state::Atlas};
use ground::Way;
use leptos::{ev::SubmitEvent, html::Input, prelude::*};

/// Takes the place of the lists while a route is being drawn.
#[component]
pub fn Plotter() -> impl IntoView {
    let atlas = Atlas::use_here();
    let file = NodeRef::<Input>::new();
    let count = Memo::new(move |_| atlas.draft.with(|d| d.as_ref().map_or(0, |d| d.points.len())));
    let editing = atlas.draft.with_untracked(|d| d.as_ref().is_some_and(|d| d.editing.is_some()));
    let name = move || atlas.draft.with(|d| d.as_ref().map_or(String::new(), |d| d.name.clone()));
    let way = Memo::new(move |_| atlas.draft.with(|d| d.as_ref().map_or(Way::Easy, |d| d.way)));
    let change = move |change: &dyn Fn(&mut Draft)| atlas.redraw(|draft, _| change(draft));

    let tap = if dom::touch() { "tap" } else { "click" };
    let hint = move || {
        let said = atlas.said.get();
        match count.get() {
            _ if !said.is_empty() => said,
            0 if tap == "tap" => "Tap the mountain where your route starts.".into(),
            0 => "Click the mountain where your route starts.".into(),
            1 => format!("Now {tap} further along. Each {tap} adds a leg."),
            _ => "Keep going, or drag any point to move it. Save when it looks right.".into(),
        }
    };
    let picked = move || {
        atlas.draft.with(|d| {
            let draft = d.as_ref()?;
            draft.picked.filter(|&i| draft.points.len() > 1 && !draft.fixed(i))
        })
    };
    let remove = move |_| {
        if let Some(i) = untrack(picked) {
            atlas.redraw(|draft, ground| draft.remove(ground, i));
        }
    };
    let ways = [("Easiest", Way::Easy), ("Along ridge", Way::Ridge), ("Straight", Way::Straight)]
        .map(|(name, this)| {
            view! {
                <button class="btn" type="button" role="radio" aria-checked=move || (way.get() == this).to_string()
                    on:click=move |_| change(&|draft| draft.way = this)>
                    {name}
                </button>
            }
        })
        .collect_view();
    let explain = move || match way.get() {
        Way::Easy => "The next leg winds around steep slopes.",
        Way::Ridge => "The next leg keeps to the crest where there is one.",
        Way::Straight => "The next leg goes point to point, whatever is in between.",
    };
    let save = move |e: SubmitEvent| {
        e.prevent_default();
        atlas.save_draft();
    };
    let pick_file = move |_| {
        if let Some(input) = file.get_untracked() {
            if let Some(file) = input.files().and_then(|files| files.get(0)) {
                read(atlas, file);
            }
            // So that the same file can be picked again.
            input.set_value("");
        }
    };
    let undo = move |_| {
        change(&Draft::undo);
        atlas.said.set(String::new());
    };
    view! {
        <form class="plotter" autocomplete="off" on:submit=save>
            <h2>
                {if editing { "Edit your route" } else { "Plot a route" }}
                <span>
                    <button type="button" disabled=move || count.get() == 0 on:click=undo>"Undo"</button>
                    <button type="button" on:click=move |_| atlas.cancel_draft()>"Cancel"</button>
                </span>
            </h2>
            <div class="hint">
                <p role="status">{hint}</p>
                <Show when=move || picked().is_some()>
                    <button type="button" class="link" on:click=remove>"Remove this point"</button>
                </Show>
            </div>
            <div class="seg" role="radiogroup" aria-label="Draw the next leg as">{ways}</div>
            <p class="small">{explain}</p>
            <Facts line=atlas.draft_line/>
            <div class="line">
                <input maxlength="60" placeholder="Name your route" aria-label="Name your route" prop:value=name
                    on:input=move |e| { let name = event_target_value(&e); change(&|draft| draft.name = name.clone()) }/>
                <button class="btn go" disabled=move || { count.get() < 2 }>"Save route"</button>
            </div>
            <p class="small gpx">
                "Already have a track? "
                <button type="button" class="link" on:click=move |_| if let Some(input) = file.get_untracked() { input.click() }>
                    "Open a GPX file"
                </button>
            </p>
            <input type="file" node_ref=file accept=".gpx,.xml,application/gpx+xml,text/xml" hidden on:change=pick_file/>
        </form>
    }
}
