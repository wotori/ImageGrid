"""Build a tiny valid PNG container with deterministic metadata canaries."""
from pathlib import Path
import struct
import zlib


def chunk(kind, raw):
    return struct.pack(">I", len(raw)) + kind + raw + struct.pack(">I", zlib.crc32(kind + raw))


def ifd(entries, following=0):
    return struct.pack("<H", len(entries)) + b"".join(
        struct.pack("<HHII", *entry) for entry in entries
    ) + struct.pack("<I", following)


# EXIF with an actual GPS IFD and a one-row, uncompressed grayscale thumbnail.
# The thumbnail pixels spell the marker. Never use personal coordinates.
description, datum, pixels = b"s3-exif\0", b"s3-gps\0\0", b"s3-thumbnail"
gps_offset = 8 + 6 + 2 * 12
thumb_offset = gps_offset + 6 + 12
end = thumb_offset + 6 + 9 * 12
primary = ifd([(270, 2, len(description), end), (34853, 4, 1, gps_offset)], thumb_offset)
gps = ifd([(18, 2, len(datum), end + len(description))])
thumb = ifd([
    (256, 4, 1, len(pixels)), (257, 4, 1, 1), (258, 3, 1, 8),
    (259, 3, 1, 1), (262, 3, 1, 1), (273, 4, 1, end + len(description) + len(datum)),
    (277, 3, 1, 1), (278, 4, 1, 1), (279, 4, 1, len(pixels)),
])
header = b"II*\0" + struct.pack("<I", 8) + primary + gps + thumb
assert len(header) == end
exif = header + description + datum + pixels
xmp = b"XML:com.adobe.xmp\0\0\0\0\0<xmpmeta>s3-xmp</xmpmeta>"
png = b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", 1, 1, 8, 2, 0, 0, 0))
png += chunk(b"eXIf", exif) + chunk(b"iTXt", xmp)
png += chunk(b"IDAT", zlib.compress(bytes([0, 45, 99, 167]))) + chunk(b"IEND", b"")
Path(__file__).with_name("metadata.png").write_bytes(png)
