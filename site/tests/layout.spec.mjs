// Spacing and alignment, measured in the browser. Runs at every viewport in the config
// (1440, 768 and 375 px wide) and in both themes.
import { expect, test } from "@playwright/test";

const PAGES = ["/", "/playground/"];

/** Every edge and gap the layout promises, read with getBoundingClientRect. */
function measure() {
  const box = (node) => node.getBoundingClientRect();
  const wrap = document.querySelector("main.wrap");
  const style = getComputedStyle(wrap);
  const left = box(wrap).left + Number.parseFloat(style.paddingLeft);
  const right = box(wrap).right - Number.parseFloat(style.paddingRight);
  const theme = box(document.querySelector("header .theme"));
  const icon = 20;

  const edges = {
    brand: box(document.querySelector(".brand")).left,
    h1: box(document.querySelector("main h1")).left,
    themeIcon: theme.right - (theme.width - icon) / 2,
  };
  const visible = (node) => node.getClientRects().length > 0;
  const blocks = [...document.querySelectorAll("main .block, main .media, main .note")].filter(visible);
  // A block spans its column: the page on the home page, one of the two playground columns.
  const blockEdges = blocks.map((node) => {
    const column = node.closest(".play > *");
    return {
      left: box(node).left,
      right: box(node).right,
      columnLeft: column ? box(column).left : left,
      columnRight: column ? box(column).right : right,
    };
  });

  const sections = [...document.querySelectorAll("main > section")];
  const sectionGaps = sections.map((section) => box(section).top - box(section.previousElementSibling).bottom);
  const rhythm = sections
    .filter((section) => section.querySelector(":scope > .intro"))
    .map((section) => {
      const heading = section.querySelector(":scope > h2");
      const intro = section.querySelector(":scope > .intro");
      return {
        id: heading.id,
        headingToIntro: box(intro).top - box(heading).bottom,
        introToContent: box(intro.nextElementSibling).top - box(intro).bottom,
      };
    });

  // Inside a block: the title, code, cells and the Copy label all sit 16px from the inner edge.
  const insets = blocks
    .filter((node) => node.matches(".block"))
    .flatMap((block) => {
      const inner = box(block).left + block.clientLeft;
      const innerRight = box(block).right - block.clientLeft;
      const caption = block.querySelector("figcaption");
      const range = document.createRange();
      range.selectNodeContents(caption.firstChild);
      const out = [{ what: "title", gap: box(range).left - inner }];
      const code = block.querySelector("pre code");
      if (code) out.push({ what: "code", gap: box(code).left - inner });
      const cell = block.querySelector("tbody td, thead th");
      if (cell) {
        const text = document.createRange();
        text.selectNodeContents(cell);
        out.push({ what: "cell", gap: box(text).left - inner });
      }
      const copy = block.querySelector(".copy");
      if (copy) {
        const text = document.createRange();
        text.selectNodeContents(copy);
        out.push({ what: "copy", gap: innerRight - box(text).right });
      }
      return out;
    });

  // Items in the header share one centre line.
  const header = [...document.querySelectorAll("header .brand, header nav a, header .theme")].filter(visible);
  const centres = header.map((node) => box(node).top + box(node).height / 2);

  return {
    left,
    right,
    edges,
    blockEdges,
    sectionGaps,
    rhythm,
    insets,
    centreSpread: Math.max(...centres) - Math.min(...centres),
    overflow: document.documentElement.scrollWidth - window.innerWidth,
  };
}

const near = (value, target) => expect(Math.abs(value - target), `${value} vs ${target}`).toBeLessThanOrEqual(0.5);

for (const theme of ["dark", "light"]) {
  for (const path of PAGES) {
    test(`${path} lines up on one left and one right edge, ${theme} theme`, async ({ page }) => {
      await page.addInitScript((value) => localStorage.setItem("theme", value), theme);
      await page.goto(path);
      if (path.startsWith("/playground")) {
        await expect(page.getByRole("status").first()).toContainText("Fits:", { timeout: 10_000 });
      }
      await page.evaluate(() => document.fonts.ready);
      const m = await page.evaluate(measure);
      test.info().annotations.push({ type: "measured", description: JSON.stringify(m) });

      expect(m.overflow).toBeLessThanOrEqual(0);
      near(m.edges.brand, m.left);
      near(m.edges.h1, m.left);
      near(m.edges.themeIcon, m.right);
      for (const edge of m.blockEdges) {
        near(edge.left, edge.columnLeft);
        near(edge.right, edge.columnRight);
      }
      for (const edge of m.blockEdges.filter((e) => e.columnRight === m.right)) near(edge.right, m.right);
      for (const gap of m.sectionGaps) near(gap, 88);
      for (const { headingToIntro, introToContent } of m.rhythm) {
        near(headingToIntro, 12);
        near(introToContent, 24);
      }
      for (const { gap } of m.insets) near(gap, 16);
      expect(m.centreSpread).toBeLessThanOrEqual(1);
    });
  }
}

test("the playground columns start at the same height, labels and controls both", async ({ page }) => {
  await page.goto("/playground/");
  await expect(page.getByRole("status").first()).toContainText("Fits:", { timeout: 10_000 });
  const [form, result] = await page.evaluate(() =>
    [...document.querySelectorAll(".play > *")].map((column) => {
      const label = column.querySelector(".label");
      return { top: column.getBoundingClientRect().top, label: label.getBoundingClientRect().top };
    }),
  );
  const width = page.viewportSize().width;
  if (width > 820) {
    near(form.top, result.top);
    near(form.label, result.label);
  }
  const range = await page.locator("#budget-range").boundingBox();
  const number = await page.locator("#budget").boundingBox();
  near(range.height, number.height);
  near(range.y + range.height / 2, number.y + number.height / 2);
});
