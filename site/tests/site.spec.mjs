import { expect, test } from "@playwright/test";

test("the home page links to the playground and the header is complete", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("link", { name: "Try it in your browser" })).toHaveAttribute("href", "/playground/");
  const header = page.locator("header.top");
  await expect(header.getByRole("link", { name: "Tailor" })).toBeVisible();
  await expect(header.getByRole("link", { name: "GitHub" })).toBeVisible();
  await expect(header.getByRole("link", { name: "All projects" })).toBeVisible();
});

test("dark by default; the theme button switches to light and remembers it", async ({ page }) => {
  await page.goto("/");
  const html = page.locator("html");
  await expect(html).not.toHaveAttribute("data-theme", "light");
  await page.getByRole("button", { name: "Switch to the light theme" }).click();
  await expect(html).toHaveAttribute("data-theme", "light");
  await page.goto("/playground/");
  await expect(html).toHaveAttribute("data-theme", "light");
});

test("no page scrolls sideways", async ({ page }) => {
  for (const path of ["/", "/playground/"]) {
    await page.goto(path);
    const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
    expect(overflow, path).toBeLessThanOrEqual(0);
  }
});
