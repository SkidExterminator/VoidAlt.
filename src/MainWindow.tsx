import { lazy, Suspense } from "react";
import App from "./App";
import { PRO_COMPILED } from "./upgrade/compiledEdition";
type TitledScreen = any; const TitledScreen: any = undefined;

const LicenseGate = PRO_COMPILED
  ? lazy(() => Promise.resolve({} as Record<string, import("react").ComponentType<any> & ((...args: any[]) => any) & Record<string, any>>).then((m) => ({ default: m.LicenseGate })))
  : null;

export function MainWindow() {
  if (!LicenseGate) return <App />;
  return (
    <Suspense
      fallback={
        <TitledScreen locked>
          <div className="vault-screen" data-testid="license-gate-loading" />
        </TitledScreen>
      }
    >
      <LicenseGate>
        <App />
      </LicenseGate>
    </Suspense>
  );
}
