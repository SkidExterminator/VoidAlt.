import "@testing-library/jest-dom/vitest";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";

vi.mock("@tauri-apps/api/core", async () => (await import("../../test-utils/tauriMocks")).tauriCoreMock());
vi.mock("../../upgrade/edition", () => ({ IS_PRO_BUILD: true }));
vi.mock("../../upgrade/upgradeDialogState", () => ({ openUpgradeDialog: vi.fn() }));

import { ExecutionOverlaySetting } from "./ExecutionOverlaySetting";
import { resetTauriMocks, setInvokeHandler } from "../../test-utils/tauriMocks";

let saved = false;

beforeEach(() => {
  resetTauriMocks();
  saved = false;
  setInvokeHandler((cmd, args) => {
    if (cmd === "get_execution_overlay_enabled") return saved;
    if (cmd === "set_execution_overlay_enabled") {
      saved = (args as { enabled: boolean }).enabled;
      return saved;
    }
    return undefined;
  });
});
afterEach(cleanup);

describe("Settings › App › Overlay › run overlay (PRO)", () => {

  it("shows locked when the licence refuses", async () => {
    setInvokeHandler((cmd) => {
      if (cmd === "get_execution_overlay_enabled") throw "PRO_REQUIRED:execution_overlay";
      return undefined;
    });
    render(<ExecutionOverlaySetting />);
    expect(await screen.findByTestId("pro-locked-setting-execution_overlay")).toBeInTheDocument();
  });
});
