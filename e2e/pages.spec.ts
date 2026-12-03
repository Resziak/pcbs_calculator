import { expect, Page, test as base } from "@playwright/test";

// Every test also fails on a script error or a console error.
const test = base.extend<{ errors: void }>({
  errors: [
    async ({ page }, use) => {
      const errors: string[] = [];
      page.on("pageerror", (error) => errors.push(error.message));
      page.on("console", (message) => message.type() === "error" && errors.push(message.text()));
      // Saved level settings, so the first-visit dialog stays away.
      await page.addInitScript(() => localStorage.setItem("pcbs2_level_pcbs2", '{"level":30,"percent":100,"isSandbox":true}'));
      await use();
      expect(errors).toEqual([]);
    },
    { auto: true },
  ],
});

/** Opens a searchable list and takes its first entry. */
async function pickFirst(page: Page, placeholder: string, nth = 0) {
  const input = page.getByPlaceholder(placeholder, { exact: true }).nth(nth);
  await input.click();
  // The list is the only block of buttons without a label of their own inside this box.
  await input.locator("..").locator("div > button").first().click();
  await expect(input).not.toHaveValue("");
}

async function pickSystem(page: Page) {
  await pickFirst(page, "Select CPU...");
  await pickFirst(page, "Select GPU...");
  await pickFirst(page, "Select RAM...");
}

test("calculator shows a score", async ({ page }) => {
  await page.goto("/calculator");
  await pickSystem(page);
  await expect(page.getByText("CPU score", { exact: true }).locator("xpath=following-sibling::div")).toHaveText(/^[\d,.]+$/);
});

test("build maker finds builds", async ({ page }) => {
  await page.goto("/build-maker");
  await page.getByLabel("Budget").fill("3000");
  await page.getByRole("button", { name: "Find best build" }).click();
  await expect(page.getByText("Best match")).toBeVisible();
});

test("will it run finds builds for the picked games", async ({ page }) => {
  await page.goto("/will-it-run");
  await page.getByLabel("Budget").fill("5000");
  await page.getByLabel("Programs and games").selectOption({ label: "Colorful Chaos Royale" });
  // Starts on Recommended; another level changes the needs.
  const level = page.getByLabel("Level for Colorful Chaos Royale");
  await expect(level.locator("option:checked")).toHaveText("Recommended");
  await expect(page.getByText(/^Needs: CPU 4,?685/)).toBeVisible();
  await level.selectOption({ label: "Minimum" });
  await expect(page.getByText(/^Needs: CPU 4,?685/)).toBeHidden();
  await level.selectOption({ label: "Recommended" });
  await expect(page.getByText(/^Needs: CPU 4,?685/)).toBeVisible();
  await page.getByRole("button", { name: "Find builds" }).click();
  await expect(page.getByText("Cheapest that runs it")).toBeVisible();
  await expect(page.getByText("Strongest in budget")).toBeVisible();
  await page.getByRole("switch", { name: /Custom water loop/ }).click();
  await page.getByRole("button", { name: "Find builds" }).click();
  await expect(page.getByText(/Eis|Pacific|Coolant/).filter({ visible: true }).first()).toBeVisible();
  await page.getByLabel("Budget").fill("100");
  await page.getByRole("button", { name: "Find builds" }).click();
  await expect(page.getByText(/^The cheapest build that runs it costs \$/)).toBeVisible();
});

test("upgrader rates the current system", async ({ page }) => {
  await page.goto("/upgrader");
  await pickSystem(page);
  await expect(page.getByText("Current score:").locator("xpath=following-sibling::span[1]")).toHaveText(/^[\d,.]+$/);
});

test("overclock gives settings once every part is picked", async ({ page }) => {
  await page.goto("/overclock");
  const waiting = page.getByText("Pick every part to see settings.");
  await expect(waiting).toBeVisible();
  const pickers = page.getByPlaceholder("Select...", { exact: true });
  await expect(pickers).toHaveCount(8);
  for (let i = 0; i < 8; i++) await pickFirst(page, "Select...", i);
  await expect(waiting).toBeHidden();
  await expect(page.getByText(/^Estimated draw: \d+ W of \d+ W$/)).toBeVisible();
});

test("the menu opens the manual", async ({ page }) => {
  await page.goto("/calculator");
  await page.getByRole("button", { name: "Manual" }).click();
  await expect(page.getByRole("heading", { name: "Set your level" })).toBeVisible();
});

test("parts data rejects a useless file", async ({ page }) => {
  await page.goto("/data");
  await page.getByLabel("Files", { exact: true }).setInputFiles({ name: "notes.txt", mimeType: "text/plain", buffer: Buffer.from("nothing here") });
  await page.getByRole("button", { name: "Load parts" }).click();
  await expect(page.getByRole("alert")).toContainText("No parts were found");
});
