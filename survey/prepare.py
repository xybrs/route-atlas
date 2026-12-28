"""Makes the pictures for a mountain from open data.

    python survey/prepare.py ama-dablam                      everything
    python survey/prepare.py ama-dablam --date 2023-10-28    with the satellite picture of a day you like
    python survey/prepare.py ama-dablam --only model         just one of terrain, photo and model

It reads where the mountain is from `mountains/NAME/mountain.toml`, and writes back how the heights are stored and when
the photo was taken. Nothing else in that file changes.

Terrain: Copernicus DEM, 30 m near the mountain and 90 m around it. Photos: Sentinel-2, at 10 m. Both are free to use as
long as the atlas credits them, which it does.
"""

import argparse, datetime, json, math, os, re, tomllib, urllib.request
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

os.environ.setdefault("GDAL_DISABLE_READDIR_ON_OPEN", "EMPTY_DIR")
os.environ.setdefault("GDAL_HTTP_MAX_RETRY", "4")

import cv2
import numpy as np
import rasterio
from rasterio.enums import Resampling
from rasterio.transform import from_bounds
from rasterio.vrt import WarpedVRT

MOUNTAINS = Path(__file__).resolve().parent.parent / "mountains"
FAR = 448                       # heights along one side of the surroundings
PHOTO, PHOTO_FAR = 2048, 1024   # pixels along one side of the photos


class Square:
    """A square of the earth, `km` wide, measured the same way as `Origin` in crates/atlas/src/model.rs."""

    def __init__(self, centre, km):
        self.lat, self.lon = centre
        self.half = km * 500
        self.east = 111_320 * math.cos(math.radians(self.lat))
        self.north = 110_950

    def bounds(self, spare=0.0):
        """West, south, east and north, with some spare metres all around."""
        dx, dy = (self.half + spare) / self.east, (self.half + spare) / self.north
        return self.lon - dx, self.lat - dy, self.lon + dx, self.lat + dy

    def cell(self, point, n):
        """The row and column of a latitude and longitude, among `n` along each side."""
        x, y = (point[1] - self.lon) * self.east, (point[0] - self.lat) * self.north
        step = 2 * self.half / (n - 1)
        return (self.half - y) / step, (x + self.half) / step


def read(urls, bounds, size, resampling, band=1):
    """Joins several map tiles into one square picture. Tiles that don't exist are open sea."""
    out = np.zeros((size, size), np.float32)
    for url in urls:
        try:
            tile = rasterio.open("/vsicurl/" + url)
        except rasterio.errors.RasterioIOError:
            continue
        with tile, WarpedVRT(tile, crs="EPSG:4326", transform=from_bounds(*bounds, size, size), width=size, height=size,
                             resampling=resampling, src_nodata=0, nodata=0) as view:
            part = view.read(band)
            out = np.where(out == 0, part, out)
    return out


# Terrain

def heights(square, n, metres):
    """Heights at `n` by `n` points. The outer ones are right on the edge of the square."""
    west, south, east, north = square.bounds(square.half / (n - 1))
    urls = []
    for lat in range(math.floor(south), math.floor(north) + 1):
        for lon in range(math.floor(west), math.floor(east) + 1):
            place = f"{'N' if lat >= 0 else 'S'}{abs(lat):02d}_00_{'E' if lon >= 0 else 'W'}{abs(lon):03d}_00"
            name = f"Copernicus_DSM_COG_{10 if metres == 30 else 30}_{place}_DEM"
            urls.append(f"https://copernicus-dem-{metres}m.s3.amazonaws.com/{name}/{name}.tif")
    coarse = 2 * square.half / (n - 1) > metres * 1.3
    return read(urls, (west, south, east, north), n, Resampling.average if coarse else Resampling.cubic)


def raise_summit(h, square, summit, height):
    """A grid rounds sharp summits off. Puts the missing metres back, on a cone that fades out over 500 m."""
    n = len(h)
    step = 2 * square.half / (n - 1)
    row, column = square.cell(summit, n)
    rows, columns = np.mgrid[0:n, 0:n]
    near = np.hypot(rows - row, columns - column) * step < 130
    top = np.unravel_index(np.argmax(np.where(near, h, -1)), h.shape)
    missing = height - h[top]
    print(f"The terrain has the summit at {h[top]:.0f} m, so {missing:+.0f} m to go")
    if abs(missing) > 150:
        print("  That's a lot. Check `summit` and `height`.")
    cone = np.clip(1 - np.hypot(rows - top[0], columns - top[1]) * step / 500, 0, 1) ** 1.35
    return h + missing * cone


def terrain(folder, facts):
    km = facts["near"]["km"]
    square = Square(facts["centre"], km)
    n = min(1024, round(km * 1000 / 24 / 64) * 64)   # a height every 24 m or so
    near = raise_summit(heights(square, n, 30), square, facts["summit"], facts["height"])
    far = heights(Square(facts["centre"], facts["far"]["km"]), FAR, 90)
    for name, h, step in (("near", near, 0.2), ("far", far, 1)):
        base = math.floor(h.min())
        grey = np.round((h - base) / step).astype(np.uint16)
        file = folder / ("terrain.png" if name == "near" else "terrain-far.png")
        cv2.imwrite(str(file), grey, [cv2.IMWRITE_PNG_COMPRESSION, 9, cv2.IMWRITE_PNG_STRATEGY, 0])
        change(folder, rf"^{name} = .*$", f"{name} = {{ km = {facts[name]['km']}, base = {base}, step = {step} }}")
        print(f"{file.name}: {len(h)} by {len(h)}, {h.min():.0f} to {h.max():.0f} m, {file.stat().st_size / 1e6:.2f} MB")


def change(folder, pattern, line):
    file = folder / "mountain.toml"
    text, count = re.subn(pattern, line, file.read_text(), count=1, flags=re.M)
    assert count == 1, f"mountain.toml needs a line like: {line}"
    file.write_text(text)


# Photos

def search(bounds, start, end, clouds):
    """Sentinel-2 pictures of a place, sorted by day, with one for each tile of the map."""
    query = {"collections": ["sentinel-2-l2a"], "bbox": bounds, "limit": 200,
             "datetime": f"{start}T00:00:00Z/{end}T23:59:59Z", "query": {"eo:cloud_cover": {"lt": clouds}},
             "sortby": [{"field": "properties.eo:cloud_cover", "direction": "asc"}]}
    request = urllib.request.Request("https://earth-search.aws.element84.com/v1/search", json.dumps(query).encode(),
                                     {"Content-Type": "application/json"})
    days = defaultdict(dict)
    for picture in json.load(urllib.request.urlopen(request, timeout=60))["features"]:
        if picture["assets"]["scl"]["href"].startswith("https"):
            days[picture["properties"]["datetime"][:10]].setdefault(picture["id"].split("_")[1], picture)
    return {day: list(tiles.values()) for day, tiles in days.items()}


def band(pictures, name, bounds, size, resampling=Resampling.cubic):
    return read([p["assets"][name]["href"] for p in pictures], bounds, size, resampling)


def clearest(bounds):
    """The day of the last four years with the fewest clouds right here, and with no part missing."""
    today = datetime.date.today()
    days = search(bounds, today.replace(year=today.year - 4, day=1), today, 30)

    def score(day):
        kinds = band(days[day], "scl", bounds, 96, Resampling.nearest)
        # 0 is missing, 3 shadow of clouds, 8 and 9 clouds, 10 thin clouds. Low sun leaves half the mountain in the dark.
        sun = days[day][0]["properties"].get("view:sun_elevation") or 45
        return (np.mean(kinds == 0) * 9 + np.mean(np.isin(kinds, [3, 8, 9])) + np.mean(kinds == 10) * 0.3
                + max(0, 50 - sun) * 0.01, day)

    with ThreadPoolExecutor(8) as pool:
        best = sorted(pool.map(score, days))
    print("The clearest days:", ", ".join(day for _, day in best[:5]))
    return best[0][1]


def color(pictures, bounds, size):
    """Light as the satellite measured it, turned into a photo: bright snow keeps its detail and rock its colour."""
    with ThreadPoolExecutor(3) as pool:
        x = np.dstack(list(pool.map(lambda name: band(pictures, name, bounds, size), ("red", "green", "blue"))))
    facts = pictures[0]["properties"]
    if str(facts.get("s2:processing_baseline")) >= "04.00" and not facts.get("earthsearch:boa_offset_applied"):
        x = np.maximum(x - 1000, 1)
    x = x / 10_000
    white = 1.18
    x = x * (1 + x / white**2) / (1 + x) / (white * (1 + 1 / white) / (1 + white))
    x = np.clip(x, 0, 1.05) ** (1 / 1.95)
    grey = x.mean(2, keepdims=True)
    x = grey + (x - grey) * 1.18
    # A little local contrast, so that ice and rock keep their structure.
    light = x.mean(2).astype(np.float32)
    wide, fine = (light - cv2.GaussianBlur(light, (0, 0), s) for s in (9, 1.4))
    x += (0.42 * wide + 0.55 * fine)[..., None]
    x = np.where(x > 0.9, 0.9 + (x - 0.9) * 0.55, x)
    return (np.clip(x, 0, 1) * 255 + 0.5).astype(np.uint8)


def photo(folder, facts, day):
    near = Square(facts["centre"], facts["near"]["km"]).bounds()
    far = Square(facts["centre"], facts["far"]["km"]).bounds()
    day = day or clearest(near)
    pictures = search(far, day, day, 101)[day]
    for name, bounds, size in (("photo.jpg", near, PHOTO), ("photo-far.jpg", far, PHOTO_FAR)):
        picture = color(pictures, bounds, size)
        file = folder / name
        cv2.imwrite(str(file), picture[:, :, ::-1], [cv2.IMWRITE_JPEG_QUALITY, 80, cv2.IMWRITE_JPEG_PROGRESSIVE, 1])
        empty = np.mean(picture.max(2) == 0)
        print(f"{name}: {day}, {file.stat().st_size / 1e6:.2f} MB" + (f", {empty:.0%} is missing" if empty > 0.01 else ""))
    date = datetime.date.fromisoformat(day)
    change(folder, r"^photographed = .*$", f'photographed = "{date.day} {date:%B %Y}"')


# The little model

def model(folder, facts, radius=None):
    """A round piece of the mountain, cut out and seen from the side that the camera starts on."""
    near = facts["near"]
    square = Square(facts["centre"], near["km"])
    grey = cv2.imread(str(folder / "terrain.png"), cv2.IMREAD_UNCHANGED)
    ground = grey.astype(np.float32) * near["step"] + near["base"]
    skin = cv2.imread(str(folder / "photo.jpg")).astype(np.float32) / 255
    n, step = len(ground), 2 * square.half / (len(ground) - 1)
    row, column = square.cell(facts["summit"], n)
    top = facts["height"]
    radius = radius or min(square.half * 0.62, 1.55 * (top - np.percentile(ground, 20)))

    # The sun is behind the left shoulder of whoever looks.
    side = math.radians(facts["view"]["side"])
    sun = np.array([math.sin(side + 0.9), math.cos(side + 0.9), 0.75])
    sun /= np.linalg.norm(sun)
    slope_row, slope_column = np.gradient(cv2.GaussianBlur(ground, (0, 0), 0.8), step)
    normal = np.dstack([-slope_column, slope_row, np.ones_like(ground)])
    normal /= np.linalg.norm(normal, axis=2, keepdims=True)
    light = 0.42 + 0.95 * np.clip(normal @ sun, 0, 1)

    # One ray for each pixel, at three times the final size.
    width, height, scale = 480, 320, 3
    tilt, away = math.radians(13), radius * 2.62
    look = np.array([-math.sin(side) * math.cos(tilt), -math.cos(side) * math.cos(tilt), -math.sin(tilt)])
    right = np.array([-math.cos(side), math.sin(side), 0])
    up = np.cross(right, look)
    edge = np.linspace(0, 2 * math.pi, 720)
    around = cv2.remap(ground, np.float32(column + radius * np.sin(edge) / step)[None],
                       np.float32(row - radius * np.cos(edge) / step)[None], cv2.INTER_LINEAR)
    floor = float(around.min()) - radius * 0.055
    eye = np.array([0, 0, floor + (top - floor) * 0.4]) - look * away
    across, along = np.meshgrid((np.arange(width * scale) + 0.5) / scale / width * 2 - 1,
                                1 - (np.arange(height * scale) + 0.5) / scale / height * 2)
    spread = math.tan(math.radians(19))
    ray = look + right * (across * spread * width / height)[..., None] + up * (along * spread)[..., None]
    ray = ray.astype(np.float32)

    # Where each ray enters the upright cylinder that the piece is cut from, and where it leaves it.
    a = (ray[..., :2] ** 2).sum(2)
    b = (ray[..., :2] * eye[:2]).sum(2)
    c = (eye[:2] ** 2).sum() - radius**2
    inside = b * b - a * c
    root = np.sqrt(np.maximum(inside, 0))
    enter, leave = (-b - root) / a, (-b + root) / a
    out = np.zeros((*a.shape, 4), np.float32)
    waiting = inside > 0

    def sample(picture, x, y, size):
        """The picture at some metres from the summit. `size` is its number of pixels along a side."""
        k = (size - 1) / (n - 1)
        return cv2.remap(picture, np.float32((column + x / step) * k), np.float32((row - y / step) * k), cv2.INTER_LINEAR)

    steps = 420
    for i in range(steps + 1):
        t = enter + (leave - enter) * i / steps
        x, y, z = (eye[k] + ray[..., k] * t for k in range(3))
        hit = waiting & (z < sample(ground, x, y, n)) & (z > floor)
        if i == 0:
            # Rays that start inside the ground see the cut, which is a pale wall.
            wall = np.clip(0.5 + 0.62 * (x * sun[0] + y * sun[1]) / radius / math.hypot(*sun[:2]), 0, 1)
            shade = np.array([0.76, 0.69, 0.60]) + (np.array([0.985, 0.965, 0.93]) - np.array([0.76, 0.69, 0.60])) * wall[..., None]
            out[hit, :3] = shade[hit]
        else:
            lit = sample(skin, x, y, len(skin)) * sample(light, x, y, n)[..., None]
            out[hit, :3] = lit[hit]
        out[hit, 3] = 1
        waiting &= ~hit
    small = cv2.resize(out * np.dstack([out[..., 3]] * 3 + [np.ones_like(out[..., 3])]), (width, height), interpolation=cv2.INTER_AREA)
    alpha = small[..., 3:]
    small[..., :3] = np.where(alpha > 0.003, small[..., :3] / np.maximum(alpha, 0.003), 0)
    picture = (np.clip(small, 0, 1) * 255 + 0.5).astype(np.uint8)
    # Every model stands on the lower edge of its picture.
    lowest = np.where(alpha[..., 0].max(1) > 0.02)[0][-1] + 1
    picture = np.vstack([np.zeros((height, width, 4), np.uint8), picture[:lowest]])[-272:, 43:437]
    file = folder / "model.webp"
    cv2.imwrite(str(file), picture, [cv2.IMWRITE_WEBP_QUALITY, 86])
    print(f"{file.name}: {file.stat().st_size / 1e3:.0f} KB")


def main():
    parser = argparse.ArgumentParser(description="Makes the pictures for a mountain from open data.")
    parser.add_argument("mountain", help="the name of a folder in mountains/")
    parser.add_argument("--date", help="the day of the satellite picture, such as 2023-10-28")
    parser.add_argument("--only", choices=["terrain", "photo", "model"])
    options = parser.parse_args()
    folder = MOUNTAINS / options.mountain
    facts = lambda: tomllib.loads((folder / "mountain.toml").read_text())
    if options.only in (None, "terrain"):
        terrain(folder, facts())
    if options.only in (None, "photo"):
        photo(folder, facts(), options.date)
    if options.only in (None, "model"):
        model(folder, facts())


if __name__ == "__main__":
    main()
