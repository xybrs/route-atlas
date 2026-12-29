//! The pages: one for each mountain, a first page, and one that shows how to put the block on another site.
//!
//! Each page holds a `<route-atlas>` with plain text and pictures inside. That is what people see until the block is
//! ready, what search engines read, and what's left if the block can't run. The block then takes its place.

use crate::{Result, block::Built, write};
use atlas::{Mountain, NAME, Route, Units, title};
use leptos::prelude::*;
use std::path::Path;

const AUTHOR: &str = "Abdullah Waris";
/// Where the name leads. Once the author's own site is at the root of the same domain, this can be `/`.
const AUTHOR_HOME: &str = "https://github.com/xybrs";
const SOURCE: &str = "https://github.com/xybrs/route-atlas";

const SUMMARY: &str = "Climbing routes on K2, Everest, Nanga Parbat and more, drawn on real terrain. Turn the mountain, \
                       follow a climb camp by camp, or plot a route of your own.";

/// A mountain with a route up it.
const ICON: &str = "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 32 32'%3E%3Crect \
     width='32' height='32' rx='6' fill='%231f6097'/%3E%3Cpath d='M3 27 14 7l5 7 3-4 7 17z' fill='%23fff'/%3E%3Cpath \
     d='M9 27c5-3 0-7 4-10s1-5 1-10' fill='none' stroke='%23c2445b' stroke-width='2.6'/%3E%3C/svg%3E";

/// Where the whole site will live, for the few links that have to be complete. The deploy workflow sets this.
fn address() -> Option<String> {
    let address = std::env::var("SITE_ADDRESS").ok().filter(|address| !address.is_empty())?;
    Some(address.trim_end_matches('/').to_string())
}

pub fn write_all(out: &Path, built: &Built) -> Result<()> {
    let first = &built.mountains[0];
    write(&out.join("index.html"), &atlas_page(built, first, ".", ""))?;
    for m in &built.mountains {
        write(&out.join(&m.id).join("index.html"), &atlas_page(built, m, "..", &m.id))?;
    }
    write(&out.join("embed").join("index.html"), &embed_page(built))?;
    write(&out.join("style.css"), include_str!("style.css"))
}

/// The first page has an empty `path`. `root` leads back to it.
fn atlas_page(built: &Built, m: &Mountain, root: &'static str, path: &str) -> String {
    let first = path.is_empty();
    let (page_title, summary) =
        if first { (NAME.to_string(), SUMMARY.to_string()) } else { (title(&m.name), about(m)) };
    let entry = built.index.mountains.iter().find(|e| e.id == m.id).expect("an entry for every mountain");
    // Fetches what the block will ask for, before the block itself is there to ask.
    let (code, files) = (&built.version, format!("{root}/block/mountains/{}", m.id));
    let early = ["routes.json", "terrain.png", "terrain-far.png", "photo.jpg", "photo-far.jpg"]
        .map(|name| format!("{files}/{name}?v={}", entry.version))
        .into_iter()
        .chain([format!("{root}/block/block.packed?v={code}"), format!("{root}/block/index.json?v={code}")])
        .map(|href| leptos::html::link().rel("preload").attr("as", "fetch").attr("crossorigin", "anonymous").href(href))
        .collect_view();
    let head = view! {
        <link rel="modulepreload" href=format!("{root}/block/block.js?v={code}")/>
        {early}
    };
    let body = view! {
        <route-atlas mountain=m.id.clone() whole-page="">
            <a slot="author" href=AUTHOR_HOME>"By "{AUTHOR}</a>
            <Plain built=built.index.clone() m=m.clone() root/>
        </route-atlas>
        <script type="module" src=format!("{root}/block/route-atlas.js")></script>
    };
    let page = Page { root, path, title: page_title, summary, class: "atlas" };
    page.html(built, head.into_any(), body.into_any())
}

/// One sentence for search engines and link previews.
fn about(m: &Mountain) -> String {
    let names: Vec<_> = m.routes.iter().take(3).map(|r| r.name.as_str()).collect();
    let (count, height) = (m.routes.len(), Units::default().height(m.height));
    match &names[..] {
        [a, b, c] if count > 3 => {
            format!(
                "{count} routes up {} ({height}) in 3D, with camps and cross-sections: {a}, {b}, {c} and more.",
                m.name
            )
        }
        _ => format!(
            "{count} routes up {} ({height}) in 3D, with camps and cross-sections: {}.",
            m.name,
            names.join(" and ")
        ),
    }
}

/// The mountain without the block: text, a picture, and links to the others.
#[component]
fn Plain(built: atlas::Index, m: Mountain, root: &'static str) -> impl IntoView {
    let version = |id: &str| built.mountains.iter().find(|e| e.id == id).map(|e| e.version.clone()).unwrap_or_default();
    let model = |id: &str| format!("{root}/block/mountains/{id}/model.webp?v={}", version(id));
    let units = Units::default();
    let peaks = built
        .mountains
        .iter()
        .map(|e| {
            view! {
                <a href=format!("{root}/{}/", e.id) aria-current=(e.id == m.id).then_some("true")>
                    <img src=model(&e.id) alt="" width="394" height="272"/>
                    <b>{e.name.clone()}</b>
                    <span>{units.height(e.height)}</span>
                </a>
            }
        })
        .collect_view();
    let routes = m.routes.iter().map(|r| view! { <PlainRoute r=r.clone()/> }).collect_view();
    view! {
        <header class="band">
            <p class="title">{NAME}</p>
            <nav class="peaks" aria-label="Mountains">{peaks}</nav>
        </header>
        <main>
            <article>
                <h1>{m.name.clone()}</h1>
                <p class="height">{units.height(m.height)}</p>
                <p class="place">{m.place.clone()}</p>
                <h2>"Known routes"</h2>
                <ol>{routes}</ol>
                <p class="note">
                    "Good enough to understand a climb, not to follow one. © "
                    <a href="https://www.openstreetmap.org/copyright">"OpenStreetMap contributors"</a>", "
                    {m.data.join(", ")}". "<a href=SOURCE>"Source code"</a>
                </p>
            </article>
            <div class="picture"><img src=model(&m.id) alt=format!("A model of {}", m.name) width="394" height="272"/></div>
        </main>
    }
}

#[component]
fn PlainRoute(r: Route) -> impl IntoView {
    let units = Units::default();
    let first = r.first.as_ref().map(|first| format!("First climbed in {} by {}. ", first.when, first.by));
    let camps: Vec<_> = r.camps.iter().map(|c| format!("{} {}", c.name, units.height(c.height))).collect();
    view! {
        <li id=r.id.clone()>
            <h3>{r.name.clone()}</h3>
            <p><b>{r.side.clone()}". "</b>{first}{r.about.clone()}</p>
            <p class="note">{camps.join(", ")}</p>
        </li>
    }
}

/// Shows the block on an ordinary page, and what to write to get it there.
fn embed_page(built: &Built) -> String {
    let home = address().unwrap_or_else(|| "https://example.com/route-atlas".into());
    let code = format!(
        "<script type=\"module\" src=\"{home}/block/route-atlas.js\"></script>\n\
         <route-atlas mountain=\"rakaposhi\" route=\"north-spur\"></route-atlas>"
    );
    let ids = built.index.mountains.iter().map(|m| view! { <code>{m.id.clone()}</code>" " }).collect_view();
    let body = view! {
        <main class="embed">
            <h1>"Put a mountain on your page"</h1>
            <p>
                "The atlas is one element. These two lines are all it takes, on any site. The rest of your page stays \
                 as it is, and your styles stay out of the block."
            </p>
            <pre><code>{code}</code></pre>
            <route-atlas mountain="rakaposhi" route="north-spur"></route-atlas>
            <p>
                "It fills the width it gets and is about 46rem tall. Set "<code>"height"</code>" in your own styles to \
                 change that. On a narrow page it turns into the phone layout."
            </p>
            <dl>
                <dt><code>"mountain"</code></dt>
                <dd>"The one to start with: "{ids}</dd>
                <dt><code>"route"</code></dt>
                <dd>"A route to start with. Its id is at the end of the address when you choose it in the atlas."</dd>
                <dt><code>"theme"</code></dt>
                <dd><code>"light"</code>" or "<code>"dark"</code>". Without it, the block follows your page."</dd>
            </dl>
            <p><a href="../">"Back to the atlas"</a></p>
        </main>
        <script type="module" src="../block/route-atlas.js"></script>
    };
    let page = Page {
        root: "..",
        path: "embed",
        title: format!("Put a mountain on your page | {NAME}"),
        summary: "Two lines of HTML put the 3D route atlas on any web page.".into(),
        class: "text",
    };
    page.html(built, ().into_any(), body.into_any())
}

/// What a link to the page shows when it's shared.
fn og(property: &'static str, content: String) -> impl IntoView {
    leptos::html::meta().attr("property", property).content(content)
}

struct Page<'a> {
    /// Leads back to the first page.
    root: &'static str,
    /// Empty for the first page.
    path: &'a str,
    title: String,
    summary: String,
    class: &'static str,
}

impl Page<'_> {
    fn html(self, built: &Built, head: AnyView, body: AnyView) -> String {
        let Self { root, path, title, summary, class } = self;
        let full = address().map(|home| if path.is_empty() { format!("{home}/") } else { format!("{home}/{path}/") });
        let picture = address().map(|home| format!("{home}/cover.jpg"));
        // The block links the same file for pages that aren't built here.
        let fonts = format!("{root}/block/fonts.css?v={}", built.version);
        let html = Owner::new().with(|| {
            view! {
                <html lang="en">
                    <head>
                        <meta charset="utf-8"/>
                        <title>{title.clone()}</title>
                        <meta name="viewport" content="width=device-width, initial-scale=1"/>
                        <meta name="description" content=summary.clone()/>
                        {og("og:type", "website".into())}
                        {og("og:site_name", NAME.into())}
                        {og("og:title", title)}
                        {og("og:description", summary)}
                        {picture.map(|picture| view! { {og("og:image", picture)}<meta name="twitter:card" content="summary_large_image"/> })}
                        {full.map(|full| view! { {og("og:url", full.clone())}<link rel="canonical" href=full/> })}
                        <meta name="theme-color" content="#1f6097"/>
                        <link rel="icon" href=ICON/>
                        <link rel="stylesheet" href=fonts/>
                        <link rel="stylesheet" href=format!("{root}/style.css")/>
                        {head}
                    </head>
                    <body class=class>{body}</body>
                </html>
            }
            .to_html()
        });
        format!("<!DOCTYPE html>\n{html}\n")
    }
}
