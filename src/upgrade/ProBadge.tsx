import { useTr } from "../i18n/text";
import type { ProFeatureCode } from "./catalog";

export function ProBadge({ className = "", feature }: { className?: string; feature?: ProFeatureCode }) {
  const t = useTr();
  const tone = "text-violet-300 border-violet-400/50 bg-violet-500/10";
  return (
    <span
      data-testid="pro-badge"
      data-pro-feature={feature}
      aria-label={t("PRO feature")}
      className={`inline-flex items-center rounded px-1 py-px text-[11px] font-bold leading-none tracking-wider border ${tone} ${className}`}
    >
      PRO
    </span>
  );
}
