
import { ProLockedSetting } from "../../upgrade/ProLockedSetting";

const LABEL = "Show run progress on the account window";
const DESCRIPTION = "Off by default. The panel never takes clicks or focus from the game.";

/**
 * Settings › App › Overlay, a última linha: o overlay de execução (PRO) — um
 * painel no canto da janela do Roblox da conta com os passos da gravação ou do
 * script Python rodando. **Desligado por padrão.** Arquivo público: na grátis
 * (e na PRO sem licença) aparece travado com o selo e não chama comando
 * nenhum. Ver docs/features/overlay.md, "Overlay de execução".
 */
export function ExecutionOverlaySetting() {
  // Na grátis o `IS_PRO_BUILD` é falso na compilação: a parte que chama os
  // comandos fica de fora do bundle (canário em scripts/pro-canary.ts).
  return <ExecutionOverlayLocked />;
}

function ExecutionOverlayLocked() {
  return <ProLockedSetting feature="execution_overlay" label={LABEL} description={DESCRIPTION} />;
}
