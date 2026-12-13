import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, renderHook } from "@testing-library/react";

vi.mock("@tauri-apps/api/core", async () => (await import("../../test-utils/tauriMocks")).tauriCoreMock());
vi.mock("@tauri-apps/api/event", async () => (await import("../../test-utils/tauriMocks")).tauriEventMock());
const edition = vi.hoisted(() => ({ pro: true }));
vi.mock("../../upgrade/edition", async (orig) => ({
  ...(await orig<typeof import("../../upgrade/edition")>()),
  get IS_PRO_BUILD() {
    return edition.pro;
  },
}));

import { useRemoteAccessOn } from "./useRemoteAccessOn";
import { invokeMock, resetTauriMocks, setInvokeHandler } from "../../test-utils/tauriMocks";

let enabled = false;
beforeEach(() => {
  resetTauriMocks();
  edition.pro = true;
  enabled = false;
  setInvokeHandler((cmd) => (cmd === "phone_remote_status" ? { enabled } : undefined));
});
afterEach(cleanup);

describe("sidebar: remote access on", () => {

  it("asks nothing in the free build", async () => {
    edition.pro = false;
    const { result } = renderHook(() => useRemoteAccessOn());
    await new Promise((r) => setTimeout(r, 20));
    expect(result.current).toBe(false);
    expect(invokeMock).not.toHaveBeenCalledWith("phone_remote_status");
  });
});
