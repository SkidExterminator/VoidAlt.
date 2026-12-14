import { Activity, Cpu, MemoryStick, MonitorDot } from "lucide-react";
import { useStore } from "../../store";
import { useTr } from "../../i18n/text";
import { PageShell } from "./PageShell";

function formatUptime(seconds: number): string {
  const safe = Math.max(0, Math.floor(seconds));
  const hours = Math.floor(safe / 3600);
  const minutes = Math.floor((safe % 3600) / 60);
  const secs = safe % 60;
  if (hours > 0) return `${hours}h ${minutes}m`;
  if (minutes > 0) return `${minutes}m ${secs}s`;
  return `${secs}s`;
}

/**
 * VOID Live is an independent, read-only overview of Roblox clients already
 * tracked by the app. It reuses the app's existing process sampler; it never
 * launches, focuses, closes, or changes a client.
 */
export function VoidLivePage({ active, onLeave }: { active: boolean; onLeave: () => void }) {
  const t = useTr();
  const store = useStore();
  if (!active) return null;

  const clients = [...store.launchedByProgram].map((userId) => {
    const account = store.accounts.find((item) => item.UserID === userId);
    const usage = store.clientUsage.get(userId);
    return {
      userId,
      name: account?.Alias?.trim() || account?.Username || `Account ${userId}`,
      usage,
      adopted: store.adoptedClients.has(userId),
    };
  });

  const totalRam = clients.reduce((sum, client) => sum + (client.usage?.ramMb ?? 0), 0);
  const knownCpu = clients.map((client) => client.usage?.cpuPercent).filter((value): value is number => typeof value === "number");
  const averageCpu = knownCpu.length ? knownCpu.reduce((sum, value) => sum + value, 0) / knownCpu.length : null;

  return (
    <PageShell
      title="VOID Live"
      description="A live, read-only overview of Roblox clients tracked by VOIDALT."
      onLeave={onLeave}
      dataTour="void-live-page"
      bodyClassName="overflow-y-auto px-6 py-5"
    >
      <div className="mx-auto flex w-full max-w-5xl flex-col gap-5">
        <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
          <div className="rounded-xl border theme-border bg-[var(--panel-bg)] p-4">
            <div className="flex items-center gap-2 text-xs text-[var(--panel-muted)]"><MonitorDot size={15} /> {t("Running clients")}</div>
            <div className="mt-2 text-3xl font-semibold tabular-nums text-[var(--panel-fg)]">{clients.length}</div>
          </div>
          <div className="rounded-xl border theme-border bg-[var(--panel-bg)] p-4">
            <div className="flex items-center gap-2 text-xs text-[var(--panel-muted)]"><Cpu size={15} /> {t("Average client CPU")}</div>
            <div className="mt-2 text-3xl font-semibold tabular-nums text-[var(--panel-fg)]">{averageCpu === null ? "—" : `${averageCpu.toFixed(1)}%`}</div>
          </div>
          <div className="rounded-xl border theme-border bg-[var(--panel-bg)] p-4">
            <div className="flex items-center gap-2 text-xs text-[var(--panel-muted)]"><MemoryStick size={15} /> {t("Total client RAM")}</div>
            <div className="mt-2 text-3xl font-semibold tabular-nums text-[var(--panel-fg)]">{totalRam.toLocaleString()} MB</div>
          </div>
        </div>

        <section className="overflow-hidden rounded-xl border theme-border">
          <div className="flex items-center justify-between border-b theme-border px-4 py-3">
            <div className="flex items-center gap-2 text-sm font-semibold text-[var(--panel-fg)]"><Activity size={16} /> {t("Live client monitor")}</div>
            <span className="text-[11px] text-[var(--panel-muted)]">{t("Updates automatically")}</span>
          </div>
          {clients.length === 0 ? (
            <div className="px-5 py-12 text-center">
              <MonitorDot className="mx-auto mb-3 text-[var(--ink-dim)]" size={28} />
              <p className="text-sm font-medium text-[var(--panel-fg)]">{t("No tracked Roblox clients")}</p>
              <p className="mt-1 text-xs text-[var(--panel-muted)]">{t("Open a client through the Accounts page and it will appear here.")}</p>
            </div>
          ) : (
            <div className="divide-y theme-border">
              {clients.map((client) => (
                <div key={client.userId} className="grid grid-cols-1 gap-3 px-4 py-4 sm:grid-cols-[minmax(0,1fr)_110px_110px_100px] sm:items-center">
                  <div className="min-w-0">
                    <div className="truncate text-sm font-medium text-[var(--panel-fg)]">{client.name}</div>
                    <div className="mt-1 text-[11px] text-[var(--panel-muted)]">ID {client.userId} · {client.adopted ? t("Recognized external client") : t("Opened by VOIDALT")}</div>
                  </div>
                  <div><div className="text-[10px] uppercase tracking-wide text-[var(--panel-muted)]">CPU</div><div className="mt-1 text-sm tabular-nums text-[var(--panel-fg)]">{client.usage?.cpuPercent == null ? "Measuring…" : `${client.usage.cpuPercent.toFixed(1)}%`}</div></div>
                  <div><div className="text-[10px] uppercase tracking-wide text-[var(--panel-muted)]">RAM</div><div className="mt-1 text-sm tabular-nums text-[var(--panel-fg)]">{client.usage ? `${client.usage.ramMb.toLocaleString()} MB` : "—"}</div></div>
                  <div><div className="text-[10px] uppercase tracking-wide text-[var(--panel-muted)]">Uptime</div><div className="mt-1 text-sm tabular-nums text-[var(--panel-fg)]">{client.usage ? formatUptime(client.usage.uptimeSecs) : "—"}</div></div>
                </div>
              ))}
            </div>
          )}
        </section>
        <p className="text-[11px] leading-relaxed text-[var(--panel-muted)]">{t("Read-only monitor. VOID Live does not control or modify Roblox clients.")}</p>
      </div>
    </PageShell>
  );
}
