
import { useEffect, useRef } from "react";
import { useStore } from "../store";
import { useTr } from "../i18n/text";
import { useJoinOnlineWarning as useOnlineJoinPrompt } from "./useJoinOnlineWarning";

/**
 * O submenu "Launch preset" da bandeja não lança no backend: ele traz a janela
 * à frente e emite `tray-launch-preset`, para o launch rodar o **fluxo normal
 * da tela** — com a pergunta de "conta online" (`useJoinOnlineWarning`), que
 * conhece a presença e evita derrubar a sessão de uma conta que já está num jogo
 * em outro aparelho (Fix 4). Com o app trancado por inatividade o backend recusa
 * e emite `tray-launch-blocked` (Fix 3).
 *
 * Mora num hook, e não na store, porque precisa do aviso de conta online, que é
 * um hook (usa o PromptProvider). Os ouvintes são registrados uma vez; um `ref`
 * com os valores do render atual evita closure velha.
 *
 * Rodar preset é PRO (`launch_presets`, 13/11/2026): na build grátis a bandeja
 * não tem o submenu, e este hook não ouve nada (o código some do bundle).
 */
export function useTrayPresetLaunch() {
  const store = useStore();
  const t = useTr();
  const confirmJoinOnline = useOnlineJoinPrompt();
  const ref = useRef({ store, t, confirmJoinOnline });
  ref.current = { store, t, confirmJoinOnline };

  useEffect(() => {
    return;
  }, []);
}
