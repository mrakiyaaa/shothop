import { expect, test, type Page } from "@playwright/test";
import { iphoneSetupSteps } from "../src/content/iphone-setup";

const total = iphoneSetupSteps.length;

function watchErrors(page: Page): string[] {
  const errors: string[] = [];
  page.on("console", (msg) => {
    if (msg.type() === "error") errors.push(msg.text());
  });
  page.on("pageerror", (err) => errors.push(err.message));
  return errors;
}

async function expectStep(page: Page, n: number) {
  await expect(page.getByText(`Step ${n} of ${total}`)).toBeVisible();
  await expect(page.locator("#step-title")).toHaveText(`${n}. ${iphoneSetupSteps[n - 1].title}`);
  await expect(page.getByRole("img", { name: iphoneSetupSteps[n - 1].screenAlt })).toBeVisible();
}

test("the iPhone setup guide loads on step 1 without console errors", async ({ page }) => {
  const errors = watchErrors(page);
  const response = await page.goto("/iphone-setup");
  expect(response?.status()).toBe(200);
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Set up your iPhone");
  await expectStep(page, 1);
  await expect(
    page.getByText("Illustration: your screen may look slightly different."),
  ).toBeVisible();
  await expect(page.getByRole("button", { name: "Back", exact: true })).toBeDisabled();
  await page.waitForLoadState("networkidle");
  expect(errors).toEqual([]);
});

test("Next and Back move between steps and update the link", async ({ page }) => {
  await page.goto("/iphone-setup");
  const next = page.getByRole("button", { name: "Next", exact: true });
  await next.click();
  await expectStep(page, 2);
  await expect(page).toHaveURL(/#step-2$/);
  await expect(page.getByTestId("step")).toContainText("Get Contents of URL");
  await next.click();
  await expectStep(page, 3);
  await page.getByRole("button", { name: "Back", exact: true }).click();
  await expectStep(page, 2);
  await page.getByRole("button", { name: `Step ${total}: Troubleshooting` }).click();
  await expectStep(page, total);
  await expect(next).toBeDisabled();
  await expect(page.getByTestId("step")).toContainText("Personal Hotspot");
});

test("arrow keys move between steps", async ({ page }) => {
  await page.goto("/iphone-setup");
  await expectStep(page, 1);
  await page.keyboard.press("ArrowRight");
  await expectStep(page, 2);
  await page.keyboard.press("ArrowRight");
  await expectStep(page, 3);
  await page.keyboard.press("ArrowLeft");
  await expectStep(page, 2);
  await page.keyboard.press("ArrowLeft");
  await page.keyboard.press("ArrowLeft");
  await expectStep(page, 1);
});

test("the buttons work with the keyboard and show a focus ring", async ({ page }) => {
  await page.goto("/iphone-setup");
  const next = page.getByRole("button", { name: "Next", exact: true });
  await next.focus();
  await page.keyboard.press("Enter");
  await expectStep(page, 2);
  await expect(next).toBeFocused();
  const ring = await next.evaluate((el) => getComputedStyle(el).boxShadow);
  expect(ring).not.toBe("none");
});

test("a deep link opens the right step", async ({ page }) => {
  await page.goto("/iphone-setup#step-5");
  await expectStep(page, 5);
  await expect(page.getByTestId("step")).toContainText("Back Tap > Double Tap");
  await page.goto("/iphone-setup#step-99");
  await expectStep(page, 1);
});

test("/iphone redirects to /iphone-setup", async ({ page, request }) => {
  const res = await request.get("/iphone", { maxRedirects: 0 });
  expect(res.status()).toBe(308);
  expect(res.headers()["location"]).toBe("/iphone-setup");
  await page.goto("/iphone");
  await expect(page).toHaveURL(/\/iphone-setup$/);
});

test.describe("on a phone", () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true });

  test("the phone sits above the text and a swipe changes the step", async ({ page }) => {
    await page.goto("/iphone-setup");
    const phone = page.getByTestId("phone");
    const phoneBox = await phone.boundingBox();
    const textBox = await page.locator("#step-title").boundingBox();
    expect(phoneBox && textBox && phoneBox.y < textBox.y).toBe(true);

    const swipe = async (from: number, to: number) => {
      const box = await phone.boundingBox();
      if (!box) throw new Error("no phone");
      const y = box.y + box.height / 2;
      await page.mouse.move(box.x + box.width * from, y);
      await page.mouse.down();
      await page.mouse.move(box.x + box.width * to, y, { steps: 5 });
      await page.mouse.up();
    };
    await swipe(0.85, 0.15);
    await expectStep(page, 2);
    await swipe(0.85, 0.15);
    await expectStep(page, 3);
    await swipe(0.15, 0.85);
    await expectStep(page, 2);
  });
});

test.describe("with reduced motion", () => {
  test.use({ reducedMotion: "reduce" });

  test("every screen is shown in its final state, without animation", async ({ page }) => {
    await page.goto("/iphone-setup");
    for (let n = 1; n <= total; n++) {
      await expectStep(page, n);
      const cards = page.getByTestId("phone").locator(".phone-card");
      expect(await cards.count()).toBeGreaterThan(2);
      const styles = await cards.evaluateAll((els) =>
        els.map((el) => ({
          animation: getComputedStyle(el).animationName,
          opacity: getComputedStyle(el).opacity,
        })),
      );
      for (const s of styles) expect(s).toEqual({ animation: "none", opacity: "1" });
      if (n < total) await page.getByRole("button", { name: "Next", exact: true }).click();
    }
  });
});

test("the cards slide in one after another", async ({ page }) => {
  await page.goto("/iphone-setup#step-2");
  await expectStep(page, 2);
  const delays = await page
    .getByTestId("phone")
    .locator(".phone-card")
    .evaluateAll((els) => els.map((el) => getComputedStyle(el).animationDelay));
  expect(delays.slice(0, 3)).toEqual(["0s", "0.25s", "0.5s"]);
});

test("the Setup guide and the home page link to the iPhone guide", async ({ page }) => {
  await page.goto("/setup");
  await expect(
    page
      .locator("section#iphone")
      .getByRole("link", { name: "Open the step-by-step iPhone setup guide" }),
  ).toHaveAttribute("href", "/iphone-setup");
  await page.goto("/");
  await expect(page.getByRole("link", { name: "iPhone setup guide" })).toHaveAttribute(
    "href",
    "/iphone-setup",
  );
});
