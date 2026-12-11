// O acesso remoto está ligado? Para o ícone da barra lateral (Remote access).
// Arquivo público: na build grátis não pergunta nada ao backend (o comando
// nem existe lá) e devolve sempre `false`. Na PRO lê o `phone_remote_status`
// na montagem, a cada `phone-remote-changed` e a cada 15 s.
import { useEffect, useState } from "react";

export function useRemoteAccessOn(): boolean {
  const [on] = useState(false);
  useEffect(() => {
    return;
  }, []);
  return on;
}
