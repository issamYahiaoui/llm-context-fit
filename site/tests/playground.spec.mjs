import { expect, test } from "@playwright/test";

const status = (page) => page.getByRole("status").first();

/** The fitted messages, read back through the block's Copy button as a visitor would. */
async function copiedFitted(page) {
  await page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
  await page.locator("#fitted-wrap").getByRole("button", { name: "Copy" }).click();
  return JSON.parse(await page.evaluate(() => navigator.clipboard.readText()));
}

test("the default example runs the core and shows a valid cut", async ({ page }) => {
  await page.goto("/playground/");
  await expect(status(page)).toContainText("Fits:", { timeout: 10_000 });
  await expect(page.getByRole("button", { name: "Agent with a big tool result" })).toHaveAttribute("aria-pressed", "true");

  const rows = page.locator("#changes tr");
  await expect(rows).toHaveCount(6);
  await expect(rows.nth(3)).toContainText("Cut:");

  await expect(page.locator("#fitted .tree")).toBeVisible();
  await expect(page.locator("#report .tree")).toContainText("changes");
  const fitted = await copiedFitted(page);
  const tool = fitted.find((m) => m.role === "tool");
  const items = JSON.parse(tool.content);
  expect(items.at(-1)).toMatch(/^\[truncated: \d+ of 40 items omitted\]$/);
});

test("an edited conversation and budget are fitted again", async ({ page }) => {
  await page.goto("/playground/");
  await expect(status(page)).toContainText("Fits:", { timeout: 10_000 });

  const conversation = [
    { role: "system", content: "Be brief." },
    ...Array.from({ length: 6 }, (_, i) => ({ role: i % 2 ? "assistant" : "user", content: `Turn ${i}: ${"words ".repeat(20)}` })),
    { role: "user", content: "Last question?" },
  ];
  await page.locator("#messages").fill(JSON.stringify(conversation));
  await page.locator("#policy").fill('{"strategies": ["drop_oldest"]}');
  await page.locator("#budget").fill("80");

  await expect(status(page)).toContainText("budget 80");
  await expect(page.getByRole("button", { name: "Long chat" })).toHaveAttribute("aria-pressed", "false");
  await expect(page.locator("#changes")).toContainText("Dropped");
  const fitted = await copiedFitted(page);
  expect(fitted[0].content).toBe("Be brief.");
  expect(fitted.at(-1).content).toBe("Last question?");
});

test("the build log keeps its first and last lines", async ({ page }) => {
  await page.goto("/playground/");
  await expect(status(page)).toContainText("Fits:", { timeout: 10_000 });
  await page.getByRole("button", { name: "Build log" }).click();
  await expect(page.locator("#changes")).toContainText("Cut:");
  const tool = (await copiedFitted(page)).find((m) => m.role === "tool");
  expect(tool.content).toMatch(/^Checking out revision 4f2a9c1/);
  expect(tool.content).toMatch(/\n\[truncated: \d+ of \d+ chars omitted\]\n/);
  expect(tool.content).toMatch(/because shard 8 did not finish\.$/);
});

test("broken input and an unreachable budget give readable errors", async ({ page }) => {
  await page.goto("/playground/");
  await expect(status(page)).toContainText("Fits:", { timeout: 10_000 });

  await page.locator("#messages").fill("[{ not json");
  await expect(status(page)).toContainText("The messages could not be read");
  await expect(page.locator("#error")).toBeVisible();

  await page.getByRole("button", { name: "Build log" }).click();
  await expect(status(page)).toContainText("Fits:");
  await page.locator("#budget").fill("5");
  await expect(status(page)).toContainText("This budget cannot be reached");
});

test("presets are reachable by keyboard", async ({ page }) => {
  await page.goto("/playground/");
  await expect(status(page)).toContainText("Fits:", { timeout: 10_000 });
  const chip = page.getByRole("button", { name: "Long chat" });
  await chip.focus();
  await page.keyboard.press("Enter");
  await expect(chip).toHaveAttribute("aria-pressed", "true");
  await expect(page.locator("#changes")).toContainText("Dropped");
});
