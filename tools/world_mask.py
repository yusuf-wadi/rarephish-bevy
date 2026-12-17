"""Bakes the world chart mask: 480x224 cells, 0.75 degrees each, equirectangular,
lon -180..180, lat 80..-88. One byte per cell:
  0 sea, 1 land, 2 Volga-Don canal (gate), 3 Suez canal (gate), 4 Panama canal (gate)
Needs `pip install global-land-mask pillow numpy`. The mask treats the Caspian as
land, so it is carved in by hand, along with straits too narrow for the grid.
Run: python3 tools/world_mask.py  (writes assets/data/world_mask.bin)"""
import numpy as np
from PIL import Image, ImageDraw
from global_land_mask import globe

W, H, DEG, LON0, LAT0 = 480, 224, 0.75, -180.0, 80.0
lons = LON0 + DEG * (np.arange(W) + 0.5)
lats = LAT0 - DEG * (np.arange(H) + 0.5)
LO, LA = np.meshgrid(lons, lats)
cells = globe.is_land(LA, LO).astype(np.uint8)

def px(lat, lon):
    return ((lon - LON0) / DEG, (LAT0 - lat) / DEG)

def poly(points, value):
    m = Image.new('L', (W, H), 0)
    ImageDraw.Draw(m).polygon([px(la, lo) for la, lo in points], fill=1)
    cells[np.array(m).astype(bool)] = value

def line(points, value, width=2):
    m = Image.new('L', (W, H), 0)
    ImageDraw.Draw(m).line([px(la, lo) for la, lo in points], fill=1, width=width)
    sel = np.array(m).astype(bool)
    # gates only cross land; straits overwrite anything
    cells[sel & ((cells == 1) | (value == 0))] = value

CASPIAN = [(46.8, 49.0), (47.1, 51.5), (46.5, 53.0), (45.0, 52.8), (44.5, 50.3), (43.0, 51.3),
           (41.8, 52.6), (40.0, 53.0), (38.0, 53.9), (37.3, 53.9), (36.6, 52.5), (37.4, 49.4),
           (38.5, 48.9), (40.3, 49.6), (41.0, 49.2), (42.3, 48.0), (43.5, 47.5), (44.5, 47.0),
           (45.6, 47.5), (46.5, 48.5)]
poly(CASPIAN, 0)
line([(36.1, -3.8), (35.95, -6.6)], 0)                                        # Gibraltar
line([(46.0, 36.6), (45.0, 36.5)], 0)                                         # Kerch strait
line([(41.25, 29.1), (40.95, 28.6), (40.4, 26.9), (40.0, 26.2)], 0)          # Bosphorus + Dardanelles
line([(46.3, 48.4), (47.6, 46.4), (48.6, 44.5), (48.0, 41.5), (47.2, 39.4), (46.9, 37.4)], 2)  # Volga-Don
line([(31.6, 32.3), (30.4, 32.4), (29.6, 32.6), (28.2, 33.4), (27.0, 34.2)], 3)                           # Suez
line([(9.6, -79.9), (8.9, -79.5)], 4)                                         # Panama
cells.astype(np.uint8).tofile('assets/data/world_mask.bin')
print('sea', (cells == 0).sum(), 'land', (cells == 1).sum(), 'gates', [(cells == g).sum() for g in (2, 3, 4)])
