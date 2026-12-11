
import { AccountsOverTimeLocked } from "./AccountsOverTimeLocked";

/**
 * Contas em jogo ao longo do tempo, no topo da aba History (`session_history`, PRO). Na grátis
 * aparece travado, com o selo PRO e o desenho borrado: função PRO nunca some da tela.
 */
export function AccountsOverTime() {
  return <AccountsOverTimeLocked />;
}
