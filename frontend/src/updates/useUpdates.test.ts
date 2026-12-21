import { beforeEach, expect, test, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import { useUpdates } from "./useUpdates";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(),
  Channel: class {},
}));

const command = vi.mocked(invoke);
const offer = { version: "1.1.0", notes: "Improved calendar export" };

beforeEach(() => command.mockReset());

test("startup and manual checks share a pending request and never auto-install", async () => {
  command.mockResolvedValueOnce(offer);
  const updates = useUpdates();
  await Promise.all([updates.check(), updates.check()]);
  expect(command).toHaveBeenCalledExactlyOnceWith("check_for_update");
  expect(updates.state.offer).toEqual(offer);
  updates.defer();
  expect(updates.state.deferred).toBe(true);
  command.mockResolvedValueOnce(offer);
  await updates.check();
  expect(updates.state.deferred).toBe(false);
  expect(command).toHaveBeenCalledTimes(2);
});

test("a failed check clears obsolete approval and can be retried", async () => {
  command
    .mockResolvedValueOnce(offer)
    .mockRejectedValueOnce("Offline")
    .mockResolvedValueOnce(null);
  const updates = useUpdates();
  await updates.check();
  await updates.check();
  expect(updates.state.error).toBe("Offline");
  expect(updates.state.offer).toBeNull();
  await updates.install();
  expect(command).toHaveBeenCalledTimes(2);
  await updates.check();
  expect(updates.state.error).toBe("");
  expect(updates.state.offer).toBeNull();
});

test("only one installation runs and a failed download leaves the offer usable", async () => {
  command
    .mockResolvedValueOnce(offer)
    .mockImplementationOnce(async (_, args) => {
      const { progress } = args as {
        progress: { onmessage: (p: number) => void };
      };
      progress.onmessage(40);
      throw new Error("Download interrupted");
    });
  const updates = useUpdates();
  await updates.check();
  await Promise.all([updates.install(), updates.install(), updates.check()]);
  expect(command).toHaveBeenCalledTimes(2);
  expect(command).toHaveBeenLastCalledWith(
    "install_update",
    expect.objectContaining({ version: offer.version }),
  );
  expect(updates.state.progress).toBe(40);
  expect(updates.state.installing).toBe(false);
  expect(updates.state.error).toContain("Download interrupted");
  expect(updates.state.offer).toEqual(offer);
});
