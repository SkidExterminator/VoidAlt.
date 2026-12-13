import { Suspense, type ComponentType } from "react";
import type { ProFeatureCode } from "./catalog";
import { ProLockedPage } from "./ProLockedPage";

export function ProPage({
  Page,
  feature,
  active,
  onLeave,
}: {
  Page: ComponentType<{ active: boolean; onLeave: () => void }> | null;
  feature: ProFeatureCode;
  active: boolean;
  onLeave: () => void;
}) {
  if (Page) {
    return (
      <Suspense fallback={null}>
        <Page active={active} onLeave={onLeave} />
      </Suspense>
    );
  }
  if (!active) return null;
  return (
    <section className="page-enter theme-modal-scope theme-panel flex flex-1 min-w-0 min-h-0 flex-col">
      <ProLockedPage feature={feature} />
    </section>
  );
}
