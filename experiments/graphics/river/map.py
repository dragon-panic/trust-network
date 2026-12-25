"""Pack one 50 by 30 tile valley for the two builds of the river guest."""
from itertools import groupby
from pathlib import Path
from struct import pack

GRASS, HILL, FIELD, BANK, WATER, TRACK, TREES = range(7)
# Column of the left river bank for each row.
BANKS = (17, 17, 18, 19, 20, 20, 21, 20, 19, 18,
         18, 19, 20, 20, 21, 21, 22, 22, 23, 23,
         23, 23, 22, 22, 21, 20, 20, 19, 19, 18)


def row(y, bank):
    tiles = [GRASS] * 50
    if 3 <= y <= 11:
        tiles[4:16] = [HILL] * 12
    if 14 <= y <= 26:
        for x in (4, 11, 34, 41):
            tiles[x:x + 5] = [FIELD] * 5
    for x in (1, 2, 32, 40, 46, 47):
        if (x * 3 + y) % 11 < 4:
            tiles[x] = TREES
    tiles[bank:bank + 6] = [BANK, WATER, WATER, WATER, WATER, BANK]
    if 9 <= y < 21:
        tiles[13 + (y - 9) // 3] = TRACK
    if y == 21:
        tiles[16:33] = [TRACK] * 17
    return tiles


def maps():
    tiles = bytes(tile for y, bank in enumerate(BANKS) for tile in row(y, bank))
    mills = pack("<4H", 180, 100, 460, 278)
    runs = b"".join(bytes((len(list(run)), tile)) for tile, run in groupby(tiles))
    return {"valley.bin": b"MAP1" + mills + tiles, "alternate.bin": b"RLE1" + mills + runs}


if __name__ == "__main__":
    for name, data in maps().items():
        Path(__file__).with_name(name).write_bytes(data)
