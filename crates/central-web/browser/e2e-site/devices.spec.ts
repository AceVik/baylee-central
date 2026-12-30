// The devices that sign in with a key of their own, on the page of an account's
// sign-ins (docs/accounts/device-sign-in.md): the list, the removal of one and of
// all, and the section that is not there without one.
import { expect, test, type Page } from "@playwright/test";
import { axe } from "./check.ts";

const ACCOUNT = Array.from({ length: 16 }, () => 7);
const id = (last: number) => [...Array.from({ length: 15 }, () => 1), last];

type Device = { id: number[]; label: string; platform: string; added_at: number; last_used_at: number | null };
type Body = { operation: string; request?: { action: string; device?: number[] } };

const PHONE: Device = { id: id(1), label: "Kitchen <phone>", platform: "android", added_at: 1_794_000_000, last_used_at: 1_794_600_000 };
const LAPTOP: Device = { id: id(2), label: "Laptop", platform: "macos", added_at: 1_793_000_000, last_used_at: null };

/** The security page of somebody signed in who has these devices. What was asked about them. */
async function open(page: Page, devices: Device[] | null, path = "/en/account/security") {
  let left = devices;
  const asked: unknown[] = [];
  await page.addInitScript(() => localStorage.setItem("baylee-central-session", JSON.stringify({ expiresAt: 4_102_444_800 })));
  await page.route("**/api/v1", (route) => {
    const body = JSON.parse(route.request().postData() ?? "{}") as Body;
    const json = (value: unknown) => route.fulfill({ status: 200, contentType: "application/json", body: JSON.stringify(value) });
    if (body.operation === "account_summary") {
      return json({
        result: "account_summary", identity: { account: ACCOUNT, epoch: 1 }, username: "erika", display_name: "Erika", tag: 0x1a2b,
        source: "registered", recovery: true, admin: false, signed_in_at: 1_794_000_000, expires_at: 4_102_444_800,
      });
    }
    const action = body.request?.action;
    if (action === "sessions" || action === "play_sessions") return json({ result: "owner", answer: { answer: action, sessions: [] } });
    if (action === "devices" && left) return json({ result: "owner", answer: { answer: "devices", devices: left } });
    if (action === "remove_device" || action === "remove_devices") {
      asked.push(body.request);
      left = action === "remove_devices" ? [] : (left ?? []).filter((one) => String(one.id) !== String(body.request?.device));
      return json({ result: "done" });
    }
    return route.fulfill({ status: 401, body: "account request rejected\n" });
  });
  await page.goto(path);
  await expect(page.getByRole("button").first()).toBeVisible();
  return asked;
}

test("the devices are listed, and one is removed", async ({ page }) => {
  const asked = await open(page, [PHONE, LAPTOP]);
  const list = page.getByRole("region", { name: "Devices that sign in without a password" });
  await expect(list.getByRole("listitem")).toHaveCount(2);
  await expect(list).toContainText("Sign in the same way you unlock each device.");
  await expect(list).toContainText("Kitchen <phone>");
  await expect(list).toContainText("Android");
  await expect(list).toContainText("macOS");
  await expect(list).toContainText("Not yet");
  expect(await axe(page)).toEqual([]);
  await list.getByRole("button", { name: "Remove (Kitchen <phone>)" }).click();
  await expect(list).toContainText("Removed. The device needs the password next time.");
  await expect(list.getByRole("listitem")).toHaveCount(1);
  await expect(list.getByRole("heading", { level: 2 })).toBeFocused();
  await expect(list.getByRole("button", { name: "Remove all" })).toHaveCount(0);
  expect(asked).toEqual([{ action: "remove_device", device: PHONE.id }]);
});

test("all are removed at once, and the section says that none is left", async ({ page }) => {
  const asked = await open(page, [PHONE, LAPTOP]);
  const list = page.getByRole("region", { name: "Devices that sign in without a password" });
  await list.getByRole("button", { name: "Remove all" }).click();
  await expect(list).toContainText("No device signs in this way.");
  await expect(list).toContainText("All removed.");
  expect(asked).toEqual([{ action: "remove_devices" }]);
});

test("without a device, and with a Central that knows none, there is no section", async ({ page }) => {
  for (const devices of [[], null]) {
    await open(page, devices);
    await expect(page.getByRole("button", { name: "Sign out here" })).toBeVisible();
    await expect(page.locator("#devices-title")).toHaveCount(0);
    await page.unrouteAll({ behavior: "wait" });
  }
});
