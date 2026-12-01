// Renders assets/social.png (1280x640) for the repository's social preview.
// Run: node scripts/render_social.mjs  (needs Playwright with Chromium)
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const { chromium } = require("playwright");

const logo = readFileSync(new URL("../assets/logo-dark.svg", import.meta.url), "utf8");
const page = `<!doctype html><html><body style="margin:0;width:1280px;height:640px;background:#161513;
  font-family:ui-sans-serif,system-ui,sans-serif;color:#ece8e2;display:flex;align-items:center">
  <div style="position:absolute;left:0;top:0;width:16px;height:640px;background:#fb923c"></div>
  <div style="margin-left:110px;width:200px;height:200px">${logo.replace('width="24" height="24"', 'width="200" height="200"')}</div>
  <div style="margin-left:56px">
    <div style="font-size:112px;font-weight:700;line-height:1">Tailor</div>
    <div style="font-size:34px;color:#a39d95;margin-top:22px;max-width:760px;line-height:1.3">
      Fit a conversation into a token budget without breaking it.</div>
    <div style="font:28px ui-monospace,monospace;color:#fb923c;margin-top:26px">llm-context-fit</div>
  </div></body></html>`;

const browser = await chromium.launch();
const tab = await browser.newPage({ viewport: { width: 1280, height: 640 }, deviceScaleFactor: 1 });
await tab.setContent(page);
await tab.screenshot({ path: new URL("../assets/social.png", import.meta.url).pathname });
await browser.close();
