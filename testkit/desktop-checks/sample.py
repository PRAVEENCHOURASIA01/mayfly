import zipfile
from pathlib import Path

folder = Path("/home/user/Documents")
(folder / "sample.txt").write_text("sample\n")
with zipfile.ZipFile(folder / "sample.zip", "w") as archive:
    archive.writestr("inside.txt", "inside\n")
objects = [
    b"<</Type/Catalog/Pages 2 0 R>>",
    b"<</Type/Pages/Kids[3 0 R]/Count 1>>",
    b"<</Type/Page/Parent 2 0 R/MediaBox[0 0 300 200]>>",
]
body = b"%PDF-1.4\n"
offsets = []
for number, content in enumerate(objects, 1):
    offsets.append(len(body))
    body += b"%d 0 obj%sendobj\n" % (number, content)
table = len(body)
body += b"xref\n0 4\n0000000000 65535 f \n" + b"".join(b"%010d 00000 n \n" % offset for offset in offsets)
body += b"trailer<</Size 4/Root 1 0 R>>\nstartxref\n%d\n%%%%EOF\n" % table
(folder / "sample.pdf").write_bytes(body)
