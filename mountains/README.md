# The mountains

Each folder is a mountain. Its name is also the address of its page. `order.toml` lists the folders in the order that
they appear.

| File | What it is |
| --- | --- |
| `mountain.toml` | Everything in words and numbers: names, camera, light, peaks, and the routes. |
| `lines/ROUTE.gpx` | The line of a route, from its start to the summit. Heights come from the terrain. |
| `terrain.png` | The mountain in detail: a square of heights, as 16 bits of grey. |
| `terrain-far.png` | The country around it, with less detail. |
| `photo.jpg`, `photo-far.jpg` | Satellite pictures of exactly the same two squares. |
| `model.webp` | The little model in the band at the top. |

Positions are latitude and longitude, the way maps give them.

## Add a route

1. Draw the line, or export a track, and save it as `lines/some-name.gpx`. Any app that writes GPX will do. The atlas
   itself is one: plot a route, then choose Download GPX.
2. Add it to `mountain.toml`, at the place in the list where it should appear:

   ```toml
   [[route]]
   id = "some-name"
   name = "Some Name"
   side = "South face, Pakistan"
   color = "green"
   first = { when = "July 1986", by = "Two People" }
   source = "traced"
   about = "What the climb is like, in two or three sentences."
   camps = [
     { name = "Base camp", height = 5000 },
     { name = "Camp 1", height = 6100 },
   ]
   ```

3. Run `cargo site serve`. If something doesn't fit, it says what and where.

The first camp is where the line starts. Each of the others goes where the line first climbs to its height, looking on
from the camp before it. If that's the wrong place, say where it is: `at = [35.8441, 76.5235]`.

`color` is one of crimson, blue, orange, violet, green, pink, sky or ochre. `source` is `traced` or `OpenStreetMap`.
`also`, `first`, `takes` and `grade` can be left out.

## Add a mountain

1. Make a folder with a `mountain.toml`. The simplest way is to copy another one and change it. `centre` and `km` say
   which square of the earth to show, and `summit` has to be the highest point near there.
2. Make the pictures, with the script in [`survey`](../survey/README.md).
3. Add routes, then add the folder's name to `order.toml`.

A mountain is about 2.5 MB. That's what a visitor downloads when they open it.
