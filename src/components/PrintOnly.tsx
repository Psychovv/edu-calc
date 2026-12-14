import type { ReactNode } from "react";
import { createPortal } from "react-dom";

/**
 * Conteúdo que só aparece na impressão (Imprimir / salvar PDF).
 * Fica fora do #root, que some na impressão, para paginar sem cortes.
 */
export function PrintOnly({ children }: { children: ReactNode }) {
  return createPortal(<div className="print-only">{children}</div>, document.body);
}
