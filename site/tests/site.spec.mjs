import { expect, test } from "@playwright/test";

test("the home page links to the playground and the header is complete", async ({ page }) => {
  await page.goto("/");
  await expect(page.getByRole("link", { name: "Try it in your browser" })).toHaveAttribute("href", "/playground/");
  const header = page.locator("header.top");
  await expect(header.getByRole("link", { name: "Tailor" })).toBeVisible();
  await expect(header.getByRole("link", { name: "GitHub" })).toBeVisible();
  await expect(header.getByRole("link", { name: "All projects" })).toBeVisible();
});

test("dark by default; the icon theme switch goes light and back, and is remembered", async ({ page }) => {
  await page.goto("/");
  const html = page.locator("html");
  await expect(html).not.toHaveAttribute("data-theme", "light");
  const button = page.locator("header.top").getByRole("button", { name: "Light theme" });
  await expect(button).toHaveAttribute("aria-pressed", "false");
  await expect(button).toHaveText("");
  await button.click();
  await expect(html).toHaveAttribute("data-theme", "light");
  await expect(button).toHaveAttribute("aria-pressed", "true");
  await page.goto("/playground/");
  await expect(html).toHaveAttribute("data-theme", "light");
  await page.locator("header.top").getByRole("button", { name: "Light theme" }).click();
  await page.reload();
  await expect(html).not.toHaveAttribute("data-theme", "light");
});

test("code and numbers use the shared blocks", async ({ page }) => {
  await page.goto("/");
  const blocks = page.locator("#main figure.block");
  await expect(blocks).toHaveCount(4);
  await expect(page.locator("code[data-lang] .t-word").first()).toBeVisible();
  await expect(blocks.first().getByRole("button", { name: "Copy" })).toBeVisible();
  await expect(page.locator("table.data th .sort").first()).toBeVisible();
  await expect(page.locator("#main pre:not(.block pre)")).toHaveCount(0);
});

test("no page scrolls sideways", async ({ page }) => {
  for (const path of ["/", "/playground/"]) {
    await page.goto(path);
    const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
    expect(overflow, path).toBeLessThanOrEqual(0);
  }
});
