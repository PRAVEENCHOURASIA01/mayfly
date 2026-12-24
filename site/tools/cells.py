from pathlib import Path

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.ttLib import TTFont

SITE = Path(__file__).resolve().parent.parent
TEXT_FACE = SITE / "node_modules/@fontsource/b612-mono/files/b612-mono-latin-400-normal.woff"
TARGET = SITE / "src/assets/mayfly-cells.woff"
LINE_HEIGHT = 1.25
STROKE = 0.05
CORNERS = {"┌": "rd", "┐": "ld", "└": "ru", "┘": "lu", "─": "lr", "│": "ud"}


def rectangle(pen, left, bottom, right, top):
    pen.moveTo((round(left), round(bottom)))
    pen.lineTo((round(left), round(top)))
    pen.lineTo((round(right), round(top)))
    pen.lineTo((round(right), round(bottom)))
    pen.closePath()


def circle(pen, x, y, radius):
    bend = radius * 0.4142
    pen.moveTo((round(x - radius), round(y)))
    pen.qCurveTo((round(x - radius), round(y + bend)), (round(x - bend), round(y + radius)), (round(x), round(y + radius)))
    pen.qCurveTo((round(x + bend), round(y + radius)), (round(x + radius), round(y + bend)), (round(x + radius), round(y)))
    pen.qCurveTo((round(x + radius), round(y - bend)), (round(x + bend), round(y - radius)), (round(x), round(y - radius)))
    pen.qCurveTo((round(x - bend), round(y - radius)), (round(x - radius), round(y - bend)), (round(x - radius), round(y)))
    pen.closePath()


def main():
    face = TTFont(TEXT_FACE)
    size = face["head"].unitsPerEm
    width = face["hmtx"]["zero"][0]
    ascent = face["hhea"].ascent
    descent = face["hhea"].descent
    spare = (size * LINE_HEIGHT - (ascent - descent)) / 2
    bottom = descent - spare
    height = size * LINE_HEIGHT
    middle = bottom + height / 2
    half = size * STROKE / 2
    glyphs = {".notdef": TTGlyphPen(None).glyph()}
    names = {}

    def add(code, draw):
        pen = TTGlyphPen(None)
        draw(pen)
        names[code] = f"uni{code:04X}"
        glyphs[names[code]] = pen.glyph()

    def lines(directions):
        def draw(pen):
            if set("lr") & set(directions):
                rectangle(pen, 0 if "l" in directions else width / 2 - half, middle - half, width if "r" in directions else width / 2 + half, middle + half)
            if set("ud") & set(directions):
                rectangle(pen, width / 2 - half, bottom if "d" in directions else middle - half, width / 2 + half, bottom + height if "u" in directions else middle + half)

        return draw

    for symbol, directions in CORNERS.items():
        add(ord(symbol), lines(directions))
    for eighth in range(1, 9):
        add(0x2580 + eighth, lambda pen, part=eighth: rectangle(pen, 0, bottom, width, bottom + height * part / 8))
    add(ord("●"), lambda pen: circle(pen, width / 2, middle, width * 0.36))
    places = [(0, 0), (0, 1), (0, 2), (1, 0), (1, 1), (1, 2), (0, 3), (1, 3)]
    for value in range(256):

        def dots(pen, value=value):
            for bit, (column, row) in enumerate(places):
                if value >> bit & 1:
                    circle(pen, width * (column + 0.5) / 2, bottom + height * (3.5 - row) / 4, width * 0.13)

        add(0x2800 + value, dots)

    builder = FontBuilder(size, isTTF=True)
    builder.setupGlyphOrder(list(glyphs))
    builder.setupCharacterMap(names)
    builder.setupGlyf(glyphs)
    builder.setupHorizontalMetrics({name: (width, getattr(glyph, "xMin", 0) or 0) for name, glyph in builder.font["glyf"].glyphs.items()})
    builder.setupHorizontalHeader(ascent=ascent, descent=descent)
    builder.setupNameTable({"familyName": "Mayfly Cells", "styleName": "Regular"})
    builder.setupOS2(sTypoAscender=ascent, sTypoDescender=descent, usWinAscent=round(bottom + height), usWinDescent=round(-bottom))
    builder.setupPost(isFixedPitch=1)
    builder.updateHead(created=0, modified=0)
    builder.font.recalcTimestamp = False
    builder.font.flavor = "woff"
    TARGET.parent.mkdir(parents=True, exist_ok=True)
    builder.save(TARGET)


if __name__ == "__main__":
    main()
