"""Exercise the packaged editor offline. Requires Playwright, Pillow and Edge."""

from io import BytesIO
import json
from pathlib import Path
from tempfile import TemporaryDirectory
from zipfile import ZipFile

from PIL import Image
from playwright.sync_api import expect, sync_playwright


def exercise(root, browser):
    context = browser.new_context(offline=True, viewport={"width": 1200, "height": 820})
    page = context.new_page()
    errors = []
    requests = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    page.on("request", lambda request: requests.append(request.url))
    page.goto((root / "index.html").as_uri())
    rows = page.locator(".layer")
    expect(rows).to_have_count(3)
    def pixel():
        return page.locator("#art").evaluate(
            "c => Array.from(c.getContext('2d').getImageData(400,450,1,1).data)"
        )

    def click(label):
        page.get_by_role("button", name=label, exact=True).click()

    initial = pixel()
    sample = Image.new("RGB", (80, 80), "#08d390")
    png = BytesIO()
    sample.save(png, format="PNG")
    page.locator("#file").set_input_files(
        {"name": "mint.png", "mimeType": "image/png", "buffer": png.getvalue()}
    )
    expect(rows).to_have_count(4)
    mint = [8, 211, 144, 255]
    assert pixel() == mint
    click("Hide mint.png")
    assert pixel() == initial
    click("Show mint.png")
    click("Raise layer")
    assert "mint.png" in rows.first.inner_text()
    click("Lower layer")
    page.locator("#opacity").focus()
    page.keyboard.press("Home")
    assert pixel() == initial
    page.keyboard.press("End")
    assert pixel() == mint
    box = page.locator("#art").bounding_box()
    cx, cy = box["x"] + box["width"] / 2, box["y"] + box["height"] / 2
    page.mouse.move(cx, cy)
    page.mouse.down()
    page.mouse.move(cx + box["width"] / 4, cy)
    page.mouse.up()
    assert pixel() == initial
    page.keyboard.press("Control+z")
    assert pixel() == mint
    click("Add blank layer")
    click("Brush")
    page.mouse.click(cx, cy)
    ink = [22, 61, 114, 255]
    assert pixel() == ink
    page.keyboard.press("Control+z")
    assert pixel() == mint
    page.keyboard.press("Control+Shift+z")
    assert pixel() == ink
    page.reload()
    expect(rows).to_have_count(5)
    assert pixel() == ink
    with page.expect_download() as event:
        page.locator("#export").click()
    with Image.open(event.value.path()) as exported:
        assert exported.size == (800, 900)
        assert list(exported.convert("RGBA").getpixel((400, 450))) == ink
    click("Delete layer")
    assert pixel() == mint
    page.set_viewport_size({"width": 390, "height": 780})
    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
    assert not errors, errors
    assert not any(url.startswith(("http:", "https:")) for url in requests)
    context.close()


if __name__ == "__main__":
    package = Path(__file__).resolve().parents[1] / "inkplate.relic"
    with TemporaryDirectory() as temp, ZipFile(package) as archive, sync_playwright() as pw:
        root = Path(temp)
        assert archive.testzip() is None
        manifest = json.loads(archive.read("relic.json"))
        assert manifest["id"] == "inkplate" and manifest["entry"] == "web/index.html"
        for filename in ["index.html", "editor.js", "style.css"]:
            (root / filename).write_bytes(archive.read("web/" + filename))
        browser = pw.chromium.launch(channel="msedge")
        exercise(root, browser)
        browser.close()
    print("Passed offline launch, layer edits, history, restore, PNG export and narrow layout.")
