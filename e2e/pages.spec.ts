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

/** Presses the stick counter's + past the limit. */
async function expectEightSticks(page: Page) {
  const more = page.getByRole("button", { name: "Increase", exact: true });
  for (let i = 0; i < 9; i++) await more.click();
  await expect(more.locator("xpath=preceding-sibling::span[1]")).toHaveText("8");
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
  // The current rank is an accent chip: its text must not be accent too.
  await expect(page.locator(".tier-label-active")).toHaveCSS("color", "rgb(11, 12, 14)");
  await expectEightSticks(page);
});

test("build maker finds builds", async ({ page }) => {
  await page.goto("/build-maker");
  await page.getByLabel("Budget").fill("3000");
  await page.getByRole("button", { name: "Find best build" }).click();
  await expect(page.getByText("Best match")).toBeVisible();

  // Changing an option drops the old results; the new ones start with the lowest price.
  await page.getByRole("button", { name: "Full build" }).click();
  await page.getByLabel("Target 3DMark score", { exact: true }).fill("5000");
  await page.getByRole("switch", { name: "Cheapest builds first" }).click();
  await page.getByRole("switch", { name: "RGB parts only" }).click();
  await page.getByRole("button", { name: "Find best build" }).click();
  await expect(page.getByText("Best match")).toBeVisible();
  const totals = (await page.locator(".spec-val.text-xl").allTextContents()).map((t) => Number(t.replace(/[^0-9.]/g, "")));
  expect(totals.length).toBe(5);
  expect(totals).toEqual([...totals].sort((a, b) => a - b));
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
  await expectEightSticks(page);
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
  await expectEightSticks(page);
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

test("language switches without reload and is remembered", async ({ page }) => {
  await page.goto("/calculator");
  await pickSystem(page);
  await page.evaluate(() => Object.assign(window, { marker: true }));
  const language = page.locator("select#language");
  await language.selectOption("fr");
  await expect(page.locator("html")).toHaveAttribute("lang", "fr");
  await expect(page.getByRole("heading", { name: "Calculateur 3DMark" })).toBeVisible();
  await expect(page.getByPlaceholder("Choisir un CPU...")).not.toHaveValue("");
  expect(await page.evaluate(() => "marker" in window)).toBe(true);
  await language.selectOption("ar");
  await expect(page.locator("html")).toHaveAttribute("dir", "rtl");
  // Numbers with units keep their order in right-to-left text.
  await expect(page.getByText(/^\d+ MHz$/).first()).toHaveCSS("direction", "ltr");
  await page.reload();
  await expect(page.locator("html")).toHaveAttribute("lang", "ar");
  await expect(language).toHaveValue("ar");
});

test("a junk saved language falls back to the browser's", async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem("pcbs2_lang", "klingon"));
  await page.goto("/calculator");
  await expect(page.locator("html")).toHaveAttribute("lang", "en");
  await expect(page.locator("html")).toHaveAttribute("dir", "ltr");
});

test.describe("German browser", () => {
  test.use({ locale: "de-DE" });
  test("starts in German", async ({ page }) => {
    await page.goto("/calculator");
    await expect(page.getByRole("heading", { name: "3DMark-Rechner" })).toBeVisible();
  });
});

// English that must be gone from every page once another language is picked.
const ENGLISH = /Budget\b|Select|Pick |Find |Upgrade|Manual|Calculator|calculator|Build |Reserve|Current|Options|Allow |Overclock|Motherboard|Storage|Score|score|Language|Level|Sandbox|Parts data|Load parts|Files/;

/** All the words a reader or screen reader gets, minus part and program names. */
const words = (page: Page) =>
  page.evaluate(() => {
    const attrs = [...document.querySelectorAll("[aria-label],[placeholder],[title]")].flatMap((e) =>
      ["aria-label", "placeholder", "title"].map((a) => e.getAttribute(a) ?? ""),
    );
    const copy = document.body.cloneNode(true) as HTMLElement;
    copy.querySelectorAll("option,script,style").forEach((o) => o.remove());
    return [copy.textContent, ...attrs].join("\n");
  });

const TABS = ["/calculator", "/build-maker", "/upgrader", "/will-it-run", "/overclock", "/help", "/data"];

for (const tab of TABS) {
  test(`${tab} is fully translated after a switch`, async ({ page }) => {
    await page.goto(tab);
    await expect(page.locator("main h2").first()).toBeVisible();
    await page.locator("select#language").selectOption("ru");
    await expect(page.locator("html")).toHaveAttribute("lang", "ru");
    expect((await words(page)).split("\n").filter((line) => ENGLISH.test(line))).toEqual([]);
  });
}

test("results and typed values survive a switch, messages included", async ({ page }) => {
  await page.goto("/will-it-run");
  await page.getByLabel("Budget").fill("100");
  await page.getByLabel("Programs and games").selectOption({ label: "Colorful Chaos Royale" });
  await page.getByRole("button", { name: "Find builds" }).click();
  await expect(page.getByText(/^The cheapest build that runs it costs \$/)).toBeVisible();
  await page.locator("select#language").selectOption("fr");
  await expect(page.getByText(/^La config la moins chère/)).toBeVisible();
  await expect(page.getByLabel("Budget")).toHaveValue("100");
  await expect(page.getByLabel("Niveau pour Colorful Chaos Royale").locator("option:checked")).toHaveText("Recommandé");
  await page.getByLabel("Budget").fill("5000");
  await page.getByRole("button", { name: "Trouver des configs" }).click();
  await expect(page.getByText("La moins chère qui le fait tourner")).toBeVisible();
  await page.locator("select#language").selectOption("de");
  await expect(page.getByText("Günstigster, der es schafft")).toBeVisible();

  await page.goto("/data");
  await page.getByLabel("Dateien", { exact: true }).setInputFiles({ name: "notes.txt", mimeType: "text/plain", buffer: Buffer.from("nothing here") });
  await page.getByRole("button", { name: "Teile laden" }).click();
  await expect(page.getByRole("alert")).toContainText("keine Teile");
  await page.locator("select#language").selectOption("es");
  await expect(page.getByRole("alert")).toContainText("No se encontraron piezas");
});

test("the longest wording fits a phone screen", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 800 });
  await page.goto("/build-maker");
  await page.locator("select#language").selectOption("de");
  await expect(page.locator("html")).toHaveAttribute("lang", "de");
  await expect.poll(() => page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)).toBeLessThanOrEqual(0);
});

test("the side menu controls line up in full-width rows", async ({ page }) => {
  await page.goto("/calculator");
  const box = async (name: string) => (await page.locator("header").locator(name).boundingBox())!;
  const level = await box("button[title='Change level settings']");
  const language = await box("select#language");
  const icons = [await box("button[aria-label='Parts data']"), await box("button[aria-label='Toggle dark mode']"), await box("a[aria-label='GitHub']")];
  expect(language.width).toBeCloseTo(level.width, 0);
  expect(new Set(icons.map((b) => b.y)).size).toBe(1);
  expect(icons[0].x).toBeCloseTo(level.x, 0);
  expect(icons[2].x + icons[2].width).toBeCloseTo(level.x + level.width, 0);
});

test("right-to-left layout mirrors without misplacing anything", async ({ page }) => {
  await page.goto("/calculator");
  await pickSystem(page);
  const scoreTitle = page.getByRole("heading", { name: "Estimated 3DMark score" });
  await expect(scoreTitle).toBeVisible();
  // Where the score mark sits, from the left of its scale.
  const mark = () => page.locator("[style*='left']").first().evaluate((e) => e.getBoundingClientRect().x - e.parentElement!.getBoundingClientRect().x);
  const before = await mark();
  await page.locator("select#language").selectOption("ar");
  await expect(page.locator("html")).toHaveAttribute("dir", "rtl");
  expect(Math.abs((await mark()) - before)).toBeLessThan(2);
  // The tiers must not flip under the mark: the scale reads left to right in every language.
  await expect(page.locator("[style*='left']").first().locator("..")).toHaveCSS("direction", "ltr");
  await expect(page.locator(".numbered > .slot").first()).toHaveCSS("padding-right", "56px");
  await expect(page.locator("header")).toHaveCSS("border-left-width", "1px");
  await page.locator("main input[type=text]").first().click();
  await expect(page.locator("[data-lenis-prevent] button").first()).toHaveCSS("text-align", "start");
  await page.goto("/help");
  await expect(page.locator("main ul").first()).toHaveCSS("padding-right", "20px");
});

test("reset puts the open tab back to its start", async ({ page }) => {
  const reset = page.locator("header").getByRole("button", { name: "Reset", exact: true });

  await page.goto("/calculator");
  await pickSystem(page);
  await reset.click();
  await expect(page.getByPlaceholder("Select CPU...", { exact: true })).toHaveValue("");
  await expect(page).toHaveURL(/\/calculator$/);

  await page.goto("/upgrader");
  await page.getByLabel("Budget", { exact: true }).fill("900");
  await pickSystem(page);
  await reset.click();
  await expect(page.getByLabel("Budget", { exact: true })).toHaveValue("0");
  await expect(page.getByPlaceholder("Select GPU...", { exact: true })).toHaveValue("");

  await page.goto("/build-maker");
  await page.getByLabel("Budget").fill("3000");
  await page.getByRole("button", { name: "Find best build" }).click();
  await expect(page.getByText("Best match")).toBeVisible();
  await reset.click();
  await expect(page.getByLabel("Budget")).toHaveValue("0");
  await expect(page.getByText("Best match")).toBeHidden();

  await page.goto("/will-it-run");
  await page.getByLabel("Programs and games").selectOption({ label: "Colorful Chaos Royale" });
  await reset.click();
  await expect(page.getByLabel("Level for Colorful Chaos Royale")).toHaveCount(0);

  await page.goto("/overclock");
  const pickers = page.getByPlaceholder("Select...", { exact: true });
  await pickFirst(page, "Select...");
  await page.evaluate(() => localStorage.setItem("other", "kept"));
  await reset.click();
  await expect(pickers.first()).toHaveValue("");
  await page.reload();
  await expect(pickers.first()).toHaveValue("");

  await page.goto("/help");
  await expect(reset).toHaveCount(0);
});

test("defaults to the redesigned UI and switches to classic mode and back", async ({ page }) => {
  await page.goto("/calculator");
  await expect(page.locator("html")).not.toHaveClass(/\bclassic\b/);
  await expect(page.locator("#favicon")).toHaveAttribute("href", "/icon.svg");
  const toggle = page.locator("header").getByRole("switch", { name: "Classic UI" });
  await expect(toggle).toHaveAttribute("aria-checked", "false");
  await toggle.click();
  await expect(page.locator("html")).toHaveClass(/\bclassic\b/);
  await expect(page.locator("#favicon")).toHaveAttribute("href", "/icon-classic.svg");
  await expect(toggle).toHaveAttribute("aria-checked", "true");
  expect(await page.evaluate(() => localStorage.getItem("pcbs2_classic"))).toBe("true");
  await page.reload();
  await expect(page.locator("html")).toHaveClass(/\bclassic\b/);
  await expect(page.locator("#favicon")).toHaveAttribute("href", "/icon-classic.svg");
  await expect(toggle).toHaveAttribute("aria-checked", "true");
  await toggle.click();
  await expect(page.locator("html")).not.toHaveClass(/\bclassic\b/);
  await expect(page.locator("#favicon")).toHaveAttribute("href", "/icon.svg");
  expect(await page.evaluate(() => localStorage.getItem("pcbs2_classic"))).toBe("false");
});

test("a feedback message is sent", async ({ page }) => {
  await page.goto("/calculator");
  await page.getByRole("button", { name: "Feedback", exact: true }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("Your message").fill("Sent by the browser tests");
  await dialog.getByRole("button", { name: "Send", exact: true }).click();
  await expect(dialog.getByRole("status")).toHaveText("Thank you, your message was sent.");
  await dialog.getByRole("button", { name: "Close", exact: true }).click();
  await expect(dialog).toBeHidden();
});
