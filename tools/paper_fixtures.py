"""Run with Python, ReportLab and Pillow. Only synthetic reading examples are written."""
from pathlib import Path
from reportlab.pdfgen.canvas import Canvas
from reportlab.lib.pagesizes import letter, landscape
from reportlab.lib.utils import simpleSplit
from PIL import Image, ImageDraw, ImageFont

OUT = Path(__file__).resolve().parents[1] / "target" / "papers"
ABSTRACT = (
    "Can changes in pedaling rhythm predict how absorbed a cyclist feels? "
    "We compared cadence measurements with ratings collected just after each ride. "
    "Two riders can maintain the same speed while reporting very different experiences."
)
METHOD = (
    "Each rider followed a virtual trail for twelve minutes. We divided the route into "
    "short sections and measured the variation in pedal speed within each section. "
    "The riders then marked the places where they remembered losing track of time."
)
RESULT = (
    "On the steepest hill, cadence fell even when riders reported sustained attention. "
    "After accounting for the slope, changes in rhythm were less informative. "
    "This pattern suggests that terrain can confound estimates of absorption."
)
LIMIT = (
    "A stable rhythm can reflect a fixed gear or a familiar route. Future studies should "
    "vary the resistance independently of the scenery and evaluate predictions on new riders."
)


def paragraph(c, text, y, width=500, x=52, size=13):
    c.setFont("Times-Roman", size)
    for line in simpleSplit(text, "Times-Roman", size, width):
        c.drawString(x, y, line)
        y -= size + 5
    return y - 16


def heading(c, text, y):
    c.setFont("Helvetica-Bold", 19)
    c.drawString(52, y, text)


def scan(c, text):
    im = Image.new("RGB", (1224, 1584), "#faf9f2")
    draw = ImageDraw.Draw(im)
    font = ImageFont.truetype("arial.ttf", 29)
    draw.text((108, 116), "Cycling and attention", font=font, fill="#223833")
    for i, line in enumerate(simpleSplit(text, "Helvetica", 29, 950)):
        draw.text((108, 216 + 47*i), line, font=font, fill="#223833")
    c.drawInlineImage(im, 0, 0, *letter)


def columns(c, y):
    left = ("LeftAlpha. " + ABSTRACT, "LeftBeta. " + METHOD)
    right = ("RightAlpha. " + RESULT, "RightBeta. " + LIMIT)
    c.setFont("Times-Roman", 12)
    for a, b in zip(left, right):
        pair = [simpleSplit(t, "Times-Roman", 12, 236) for t in (a, b)]
        for line in range(max(map(len, pair))):
            for x, lines in zip((52, 320), pair):
                if line < len(lines):
                    c.drawString(x, y, lines[line])
            y -= 17
        y -= 26


def build(name):
    page = landscape(letter) if name == "07-landscape" else letter
    c = Canvas(str(OUT / (name + ".pdf")), pagesize=page, invariant=1)
    c.setTitle(name + " | Synthetic cycling study")
    y = page[1] - 68
    if name == "08-mixed":
        c.showPage()
    if name == "05-scan":
        scan(c, ABSTRACT)
    else:
        heading(c, "Abstract", y)
        y -= 40
        if name == "02-columns":
            columns(c, y)
        else:
            y = paragraph(c, ABSTRACT, y)
            if name == "03-equations":
                heading(c, "Comparing cadence profiles", y)
                y = paragraph(c, "Let x and y be vectors of cadence samples. First measure the length of each vector.", y-38)
                c.setFont("Courier", 14)
                c.drawString(52, y, "||x|| = sqrt(x_1^2 + x_2^2 + ... + x_n^2)")
                c.drawString(52, y-32, "cos(theta) = (x . y) / (||x|| * ||y||)")
                paragraph(c, "When both vectors are nonzero, their normalized dot product measures how closely their directions agree.", y-80)
            elif name == "04-figures":
                c.setStrokeColorRGB(.1, .38, .34)
                c.setLineWidth(3)
                c.lines([(52+i*100, y-a, 152+i*100, y-b) for i,(a,b) in enumerate([(70,50),(50,130),(130,80),(80,97),(97,59)])])
                paragraph(c, "Figure 1. Cadence decreased during the climb and recovered on the descent.", y-175)
                heading(c, "Table 1. Route segments", y-270)
                for i, row in enumerate([("Stage", "Cadence (rpm)", "Rating"), ("Climb", "62", "4"), ("Descent", "86", "4")]):
                    for j, value in enumerate(row):
                        paragraph(c, value, y-310-i*32, x=52+160*j)
            elif name == "06-links":
                url = "https://doi.org/10.0000/" + "cadence" * 20
                c.setFont("Courier", 5)
                c.drawString(52, y, url)
                paragraph(c, " ".join([METHOD, RESULT, LIMIT, ABSTRACT, METHOD, RESULT]), y-32, size=11)
            elif name == "07-landscape":
                paragraph(c, METHOD + " " + RESULT, y, width=680, size=17)
            else:
                heading(c, "Methods", y)
                paragraph(c, METHOD, y-38)
    c.showPage()
    if name in ("05-scan", "08-mixed"):
        scan(c, RESULT)
    else:
        heading(c, "Discussion", page[1]-68)
        y = paragraph(c, RESULT, page[1]-110)
        heading(c, "Limitations", y)
        paragraph(c, LIMIT, y-38)
    c.showPage()
    c.save()


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    for fixture in ("01-prose", "02-columns", "03-equations", "04-figures",
                    "05-scan", "06-links", "07-landscape", "08-mixed"):
        build(fixture)
