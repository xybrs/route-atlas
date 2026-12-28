use crate::state::Atlas;
use leptos::{ev::Event, html::Details, prelude::*};

/// How exact everything is, and where it comes from.
#[component]
pub fn About() -> impl IntoView {
    let atlas = Atlas::use_here();
    let node = NodeRef::<Details>::new();
    // The credits on the picture lead here.
    Effect::new(move |_| {
        if atlas.about.get()
            && let Some(node) = node.get()
        {
            node.set_open(true);
            request_animation_frame(move || atlas.bring(".about"));
        }
    });
    let toggle = move |_: Event| {
        if let Some(node) = node.get_untracked() {
            atlas.about.set(node.open());
        }
    };
    let photographed = move || atlas.open.get().map(|open| open.mountain.photographed.clone());
    view! {
        <details class="about" node_ref=node on:toggle=toggle>
            <summary>"How exact is this?"</summary>
            <p>"Good enough to understand a climb, not to follow one. Never use this to find your way on a mountain."</p>
            <ul>
                <li>
                    "Each route says where its line comes from. Lines from OpenStreetMap were mostly recorded on the \
                     ground. The others were traced from expedition photos and route maps, then fitted to the terrain."
                </li>
                <li>
                    "Camps and landmarks are placed to match their published heights. 19 in 20 agree within 90 m. The \
                     worst, on Kilimanjaro, is 180 m off. Real camps also move a little every season."
                </li>
                <li>
                    "The ground is measured every 11 m on the Matterhorn, 24 to 31 m on the other big peaks and 55 m on \
                     Kilimanjaro. That smooths out cliffs, so short walls look gentler than they are."
                </li>
                <li>
                    "Satellite heights put Rakaposhi's summit dome about 130 m too low, so it was raised to the \
                     published 7,788 m."
                </li>
                <li>
                    "\"Steepest\" is the steepest 150 m of a line, or the steepest five ground cells where those are \
                     longer. Air pressure is for a standard atmosphere."
                </li>
            </ul>
            <h3>"Sources"</h3>
            <p>
                "Terrain: Copernicus DEM, © DLR e.V. 2010–2014 and © Airbus Defence and Space GmbH 2014–2018, provided \
                 under Copernicus by the European Union and ESA. ALOS World 3D, © JAXA. swissALTI3D, © swisstopo."
            </p>
            <p>
                "Photos: contain modified Copernicus Sentinel data, "{photographed}". The Matterhorn also uses \
                 SWISSIMAGE, © swisstopo."
            </p>
            <p>
                "Trails, peaks and camps: © "
                <a href="https://www.openstreetmap.org/copyright">"OpenStreetMap contributors"</a>
                ", under the Open Database License."
            </p>
            <p>
                "Routes, camps and first ascents: Günter Seyfferth's "
                <a href="https://www.himalaya-info.org/">"himalaya-info.org"</a>", the "
                <a href="https://publications.americanalpineclub.org/">"American Alpine Journal"</a>", "
                <a href="https://explorersweb.com/">"ExplorersWeb"</a>", "
                <a href="https://www.summitpost.org/">"SummitPost"</a>" and Wikipedia."
            </p>
        </details>
    }
}
