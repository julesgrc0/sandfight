import struct
import sys
import zlib

CHANNEL_TOLERANCE = 8
PNG_SIGNATURE = b"\x89PNG\r\n\x1a\n"
PNG_CHANNELS = {2: 3, 6: 4}


def load(path):
    with open(path, "rb") as file:
        data = file.read()
    if len(data) < 8:
        sys.exit(f"capture illisible : {path}")
    if data.startswith(PNG_SIGNATURE):
        return load_png(source=path, data=data)
    width, height = struct.unpack_from("<II", data)
    size = width * height * 4
    if size == 0 or len(data) < size:
        sys.exit(f"capture illisible : {path}")
    return width, height, data[len(data) - size :]


def nearest(left, up, corner):
    guess = left + up - corner
    to_left, to_up, to_corner = abs(guess - left), abs(guess - up), abs(guess - corner)
    if to_left <= to_up and to_left <= to_corner:
        return left
    return up if to_up <= to_corner else corner


def unfilter(kind, line, previous, step):
    for at in range(len(line)):
        left = line[at - step] if at >= step else 0
        up = previous[at]
        corner = previous[at - step] if at >= step else 0
        if kind == 1:
            line[at] = (line[at] + left) & 255
        elif kind == 2:
            line[at] = (line[at] + up) & 255
        elif kind == 3:
            line[at] = (line[at] + (left + up) // 2) & 255
        elif kind == 4:
            line[at] = (line[at] + nearest(left, up, corner)) & 255


def load_png(source, data):
    header, body, at = None, [], len(PNG_SIGNATURE)
    while at + 8 <= len(data):
        length, kind = struct.unpack_from(">I4s", data, at)
        content = data[at + 8 : at + 8 + length]
        if kind == b"IHDR":
            header = struct.unpack(">IIBBBBB", content)
        elif kind == b"IDAT":
            body.append(content)
        at += length + 12
    if header is None:
        sys.exit(f"capture illisible : {source}")
    width, height, depth, color, _, _, interlace = header
    if depth not in (8, 16) or color not in PNG_CHANNELS or interlace:
        sys.exit(f"format PNG non géré : {source}")
    channels, sample = PNG_CHANNELS[color], depth // 8
    step = channels * sample
    row = width * step
    lines = zlib.decompress(b"".join(body))
    previous = bytearray(row)
    pixels = bytearray(b"\xff" * (width * height * 4))
    for y in range(height):
        start = y * (row + 1)
        line = bytearray(lines[start + 1 : start + 1 + row])
        if lines[start]:
            unfilter(lines[start], line, previous, step)
        for channel in range(channels):
            pixels[y * width * 4 + channel : (y + 1) * width * 4 : 4] = line[channel * sample :: step]
        previous = line
    return width, height, bytes(pixels)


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


def count_colors(source):
    width, height, pixels = load(source)
    found = len(set(memoryview(pixels).cast("I")))
    print(f"{width}x{height}, {found} couleurs")
    return width, height, found


def colors(source, minimum):
    width, height, found = count_colors(source)
    if width <= height or found <= int(minimum):
        sys.exit(1)


def varied(source, minimum):
    _, _, found = count_colors(source)
    if found <= int(minimum):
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


COMMANDS = {"png": png, "colors": colors, "varied": varied, "differ": differ}

if __name__ == "__main__":
    COMMANDS[sys.argv[1]](*sys.argv[2:])
