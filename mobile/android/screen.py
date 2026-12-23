import struct
import sys
import zlib

CHANNEL_TOLERANCE = 8


def load(path):
    with open(path, "rb") as file:
        data = file.read()
    if len(data) < 8:
        sys.exit(f"capture illisible : {path}")
    width, height = struct.unpack_from("<II", data)
    size = width * height * 4
    if size == 0 or len(data) < size:
        sys.exit(f"capture illisible : {path}")
    return width, height, data[len(data) - size :]


def chunk(kind, body):
    checked = kind + body
    return struct.pack(">I", len(body)) + checked + struct.pack(">I", zlib.crc32(checked))


def png(source, target):
    width, height, pixels = load(source)
    row = width * 4
    lines = b"".join(b"\0" + pixels[top * row : (top + 1) * row] for top in range(height))
    header = struct.pack(">IIBBBBB", width, height, 8, 6, 0, 0, 0)
    with open(target, "wb") as file:
        file.write(b"\x89PNG\r\n\x1a\n")
        file.write(chunk(b"IHDR", header))
        file.write(chunk(b"IDAT", zlib.compress(lines)))
        file.write(chunk(b"IEND", b""))


def colors(source, minimum):
    width, height, pixels = load(source)
    found = len(set(memoryview(pixels).cast("I")))
    print(f"{width}x{height}, {found} couleurs")
    if width <= height or found <= int(minimum):
        sys.exit(1)


def differ(first, second, left, top, width, height):
    before_width, before_height, before = load(first)
    after_width, after_height, after = load(second)
    if (before_width, before_height) != (after_width, after_height):
        print(1000)
        return
    left, top, width, height = int(left), int(top), int(width), int(height)
    different = 0
    for y in range(top, top + height):
        for x in range(left, left + width):
            at = (y * before_width + x) * 4
            if any(
                abs(before[at + channel] - after[at + channel]) > CHANNEL_TOLERANCE
                for channel in range(3)
            ):
                different += 1
    print(different * 1000 // (width * height))


COMMANDS = {"png": png, "colors": colors, "differ": differ}

if __name__ == "__main__":
    COMMANDS[sys.argv[1]](*sys.argv[2:])
