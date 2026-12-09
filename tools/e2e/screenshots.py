"""Screenshot tour of the UI against the mock backend.

npm run build:mock && npx vite preview --port 4173 &
python3 tools/e2e/screenshots.py '[["overview", null, null, null], ["send", "Send", null, null]]'

Each target: [file name, sidebar label to open, "dark"/"light"/null, list of steps].
Steps: ["click", button name], ["css", selector], ["tab", tab name], ["fill", [selector, text]],
["key", key], ["wait", ms], ["text", font scale], ["contrast", null], ["move", [x, y]].
"""
import asyncio, sys, json, re
from playwright.async_api import async_playwright

import os
BASE = os.environ.get("GBW_URL", "http://127.0.0.1:4173/")
OUT = os.environ.get("GBW_SHOTS", "screenshots/") 
CHROME = os.environ.get("CHROME")

async def nav(page, label):
    await page.locator("nav.nav, .sidebar-foot").get_by_role("button", name=re.compile("^"+re.escape(label))).first.click()
    await page.wait_for_timeout(700)

async def main(targets):
    async with async_playwright() as p:
        b = await p.chromium.launch(executable_path=CHROME) if CHROME else await p.chromium.launch()
        ctx = await b.new_context(viewport={"width": 1440, "height": 960}, device_scale_factor=1)
        page = await ctx.new_page()
        errors = []
        page.on("console", lambda m: errors.append(f"{m.type}: {m.text}") if m.type in ("error","warning") else None)
        page.on("pageerror", lambda e: errors.append(f"pageerror: {e}"))
        await page.goto(BASE)
        await page.wait_for_timeout(1800)
        for t in targets:
            name, label, theme, extra = t
            if theme:
                cur = await page.evaluate("document.documentElement.dataset.theme")
                if cur != theme:
                    await page.get_by_role("button", name="Light mode" if theme=="light" else "Dark mode").click()
                    await page.wait_for_timeout(400)
            if label:
                await nav(page, label)
            if extra:
                for step in extra:
                    kind, arg = step
                    if kind == "click": await page.get_by_role("button", name=arg).first.click()
                    elif kind == "css": await page.locator(arg).first.click()
                    elif kind == "move": await page.mouse.move(arg[0], arg[1])
                    elif kind == "text": await page.evaluate("(s)=>document.documentElement.style.setProperty('--font-scale', s)", arg)
                    elif kind == "contrast": await page.evaluate("()=>document.documentElement.dataset.contrast='high'")
                    elif kind == "tab": await page.get_by_role("tab", name=arg).click()
                    elif kind == "fill": await page.locator(arg[0]).fill(arg[1])
                    elif kind == "check": await page.get_by_label(arg).first.check()
                    elif kind == "wait": await page.wait_for_timeout(arg)
                    elif kind == "key": await page.keyboard.press(arg)
                    await page.wait_for_timeout(500)
            await page.screenshot(path=OUT+name+".png", full_page=False)
        print("\n".join(errors[:30]) or "no console errors")
        await b.close()

targets = json.loads(sys.argv[1])
asyncio.run(main(targets))
