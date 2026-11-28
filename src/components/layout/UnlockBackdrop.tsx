
/**
 * O fundo da tela de senha (PasswordScreen).
 *
 * Por baixo de tudo, o chão e a luz da marca vêm de tokens (`--unlock-wash`,
 * `--unlock-vignette` no index.css): na build grátis eles viram `none`, e o
 * estilo "flat" leva só `--unlock-free-wash` — um degradê linear simples de dois
 * tons, a única exceção ao "grátis sem degradê" (pedido do dono, 12/11/2026;
 * ver editionGradients.test.ts).
 * Por cima, só no PRO, a arte do estilo que a pessoa escolheu em Settings ›
 * Privacy & security (`General.RestrictedBackgroundStyle`):
 *
 * - `warp` (padrão): uma aurora da marca em shader WebGL, fluindo devagar;
 * - `warpLegacy`: a mesma aurora, mais calma (menos dobra, mais lenta);
 * - `waves`: fios de contorno na cor da marca, à deriva (CSS + SVG);
 * - `bubbles`: três luzes grandes e lentas (CSS, por token).
 *
 * O shader custa pouco de propósito (ver shaderFrame.ts): 30 quadros por
 * segundo, metade da resolução, e parado enquanto a janela está minimizada ou
 * sem foco. Sem WebGL (ou com "reduzir movimento"), fica a luz dos tokens.
 */
export type UnlockBackdropStyle = "warp" | "warpLegacy" | "waves" | "bubbles";

export function normalizeUnlockBackdropStyle(value: string | undefined): UnlockBackdropStyle {
  return value === "warp" || value === "warpLegacy" || value === "waves" || value === "bubbles" ? value : "warp";
}

export function UnlockBackdrop({}: { style: UnlockBackdropStyle }) {
  return (
    <div className="unlock-art" aria-hidden="true" data-style={"flat"}>
    </div>
  );
}
