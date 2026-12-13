import { useSyncExternalStore } from "react";
import { getLicenseStatus, type LicenseStatus } from "./license";

let current: LicenseStatus | null = null;
const listeners = new Set<() => void>();

function isStatus(value: unknown): value is LicenseStatus {
  return !!value && typeof value === "object" && typeof (value as LicenseStatus).state === "string";
}

export function publishLicenseStatus(next: unknown) {
  current = isStatus(next) ? next : null;
  for (const listener of listeners) listener();
}

export async function reloadLicenseStatus(): Promise<LicenseStatus | null> {
  try {
    publishLicenseStatus(await getLicenseStatus());
  } catch {
    publishLicenseStatus(null);
  }
  return current;
}

export function currentLicenseStatus(): LicenseStatus | null {
  return current;
}

export function useLicenseWatch(): LicenseStatus | null {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    () => current,
  );
}
