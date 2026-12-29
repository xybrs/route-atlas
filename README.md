# Mountain route atlas

![K2 with its routes](assets/cover.jpg)

Climbing routes on seven mountains, drawn on real terrain. Turn the mountain, follow a climb camp by camp, compare
routes on a cross-section that is true to scale, or plot one of your own.

It's written in Rust and runs in the browser as WebAssembly, with [Leptos](https://leptos.dev) for the interface and
WebGL 2 for the picture. There is no server: the result is a folder of files.

## Run it

You need [Rust](https://rustup.rs). Then, in this folder:

    cargo site serve

That builds everything and opens it in your browser. The first build takes a few minutes. After you change something,
stop it with Ctrl+C and run it again.

`cargo site` does the same without opening it. The site is then in `dist`. Any static host can serve that folder, and it
works from a subfolder too. Run the tests with `cargo test --workspace`.

## Put it on another page

The atlas is one element, `<route-atlas>`. Any page on any site can hold it:

```html
<script type="module" src="https://YOUR-SITE/route-atlas/block/route-atlas.js"></script>
<route-atlas mountain="rakaposhi" route="north-spur"></route-atlas>
```

| Attribute | What it does |
| --- | --- |
| `mountain` | The one to start with: the name of a folder in `mountains`. |
| `route` | A route to start with: an `id` from that folder's `mountain.toml`. |
| `theme` | `light` or `dark`. Without it, the block follows the page around it. |
| `whole-page` | The block is the page: it follows the address, and the wheel always zooms. Its own pages use this. |

It fills the width it gets, and turns into the phone layout when that is narrow. Set `height` in the page's styles.
Styles don't leak in or out. The page `/embed/` shows it at work.

## Its address

GitHub tests this repository and publishes it at `xybrs.github.io/route-atlas/` whenever `main` changes.

It can also be one part of a bigger site. The repository named `xybrs.github.io` is then the front page, and every other
one with Pages switched on appears under it at `/its-name/`. The front page only needs a link. The link back is at the
top of `crates/site/src/page.rs`.

To use a domain of your own, type it in under Settings > Pages > Custom domain: in the front page's repository if there
is one, and otherwise in this one. Nothing in the code has to change. Then run the Deploy workflow once, so that link
previews show the new address.

## Change a mountain, or add one

Everything about the mountains is in `mountains`, as text, GPX files and pictures. The guide is in
[`mountains/README.md`](mountains/README.md). Adding a route takes one GPX file and a few lines of text.

## Where things are

| Folder | What it holds |
| --- | --- |
| `mountains` | The data: a folder for each mountain. |
| `crates/ground` | Heights, slopes, shadows, and finding a way across the terrain. |
| `crates/atlas` | What the atlas knows: mountains, routes, GPX files, links that carry a route, metres and feet. |
| `crates/viewer` | The camera and the 3D picture. The shaders are in `src/shaders`. |
| `crates/block` | The `<route-atlas>` element: everything that people see and touch. |
| `crates/site` | Reads `mountains`, builds the block, and writes the pages around it. |

The first two know nothing about browsers. Each crate has its own tests, and the data is tested too: every line has to
end on the summit, and camps have to be near their published height.

## Whose data this is

The lines, camps and texts are for understanding a climb and not for following one.

- Terrain: Copernicus DEM, © DLR e.V. 2010–2014 and © Airbus Defence and Space GmbH 2014–2018, provided under Copernicus
  by the European Union and ESA. ALOS World 3D, © JAXA. swissALTI3D, © swisstopo.
- Photos: contain modified Copernicus Sentinel data. The Matterhorn also uses SWISSIMAGE, © swisstopo.
- Trails, peaks and camps: © [OpenStreetMap contributors](https://www.openstreetmap.org/copyright), under the
  [Open Database License](https://opendatacommons.org/licenses/odbl/). That covers every line whose `source` is
  `OpenStreetMap`: if you change and share those, share them under the same licence.
- Routes, camps and first ascents were checked against [himalaya-info.org](https://www.himalaya-info.org/), the
  [American Alpine Journal](https://publications.americanalpineclub.org/), [ExplorersWeb](https://explorersweb.com/),
  [SummitPost](https://www.summitpost.org/) and Wikipedia.
- The typefaces are Alegreya and Alegreya Sans, under the licence in `assets/fonts`.
