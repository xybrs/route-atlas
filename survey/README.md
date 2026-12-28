# Making the pictures

`prepare.py` makes every picture that a mountain needs, from open satellite data. It takes a minute or two.

    pip install -r survey/requirements.txt
    python survey/prepare.py ama-dablam

It reads `centre`, `summit`, `height`, `near`, `far` and `view` from `mountains/ama-dablam/mountain.toml`, so fill those
in first. It writes the five pictures, and puts how the heights are stored and the date of the photo into the same file.

For the photo it picks the day of the last four years with the fewest clouds, and prints the next best ones. If you
don't like the snow or the light on that day, choose another with `--date`. `--only` makes just one part again.

## What the first seven got on top of that

Copernicus smooths out steep rock, so on K2, Nanga Parbat, Rakaposhi, Everest and around the Matterhorn, steep ground
comes from ALOS World 3D, except in places where clouds had spoiled it. The Matterhorn itself is from swisstopo's
survey, and so is its photo. Surveyed heights were put back on sharp neighbouring summits. Kilimanjaro's photo is made
of nine days, because one without clouds doesn't exist. That was done by hand, mountain by mountain, so running the
script on one of them would replace it with something plainer.
