// Helpers de DOM, formato y modales.
import { icon, X } from './icons';

export function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  attrs: Record<string, string | boolean | undefined | ((e: Event) => void)> = {},
  ...children: (Node | string | null | undefined)[]
): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  for (const [key, value] of Object.entries(attrs)) {
    if (value === undefined || value === null) continue;
    if (key === 'class') node.className = String(value);
    else if (key.startsWith('on') && typeof value === 'function')
      node.addEventListener(key.slice(2), value as EventListener);
    else if (typeof value === 'boolean') {
      if (value) node.setAttribute(key, '');
    } else node.setAttribute(key, String(value));
  }
  for (const child of children) {
    if (child === null || child === undefined) continue;
    node.append(child instanceof Node ? child : document.createTextNode(child));
  }
  return node;
}

const mxnFmt = new Intl.NumberFormat('es-MX', {
  style: 'currency',
  currency: 'MXN',
  minimumFractionDigits: 2,
});

export function money(m: { amount: string; currency: string }): string {
  const n = parseFloat(m.amount);
  return `${m.currency === 'USD' ? 'US$' : ''}${mxnFmt.format(n)}`;
}

export function mxn(amount: string): string {
  return mxnFmt.format(parseFloat(amount));
}

/** Fecha corta: «25 dic». Acepta fecha ISO (día calentario) o completa. */
export function fechaCorta(fechaIso: string): string {
  const d = new Date(`${fechaIso.slice(0, 10)}T12:00:00`);
  return Number.isNaN(d.getTime())
    ? fechaIso
    : d.toLocaleDateString('es-MX', { day: 'numeric', month: 'short' });
}

/** Título de una cotización en listas y barras (decisión C): el cliente;
 *  si no tiene, la referencia. En plantillas, su nombre. */
export function etiquetaCotizacion(a: {
  quote_type: string | null | undefined;
  name: string;
  client_name?: string | null;
}): string {
  if (a.quote_type === 'preensamble') return a.name;
  return a.client_name?.trim() ? a.client_name : a.name || 'Sin título';
}

/** Chip compacto del tipo de cotización (preensamble/personalizado). */
export function typeChip(quoteType: string | null | undefined): HTMLElement {
  const isPre = quoteType === 'preensamble';
  return el('span', { class: `chip-type ${isPre ? 'preensamble' : 'personalizado'}` },
    isPre ? 'PREENSAMBLE' : 'PERSONALIZADO');
}

export function clear(node: HTMLElement) {
  while (node.firstChild) node.removeChild(node.firstChild);
}

/** Corre una acción asíncrona con el botón deshabilitado: evita el doble
 *  clic. Conserva el ícono; solo cambia el último texto. El error lo
 *  maneja quien llama (el try/catch va dentro de la acción). */
export async function runBusy(
  btn: HTMLButtonElement,
  accion: () => Promise<void>,
  texto = 'Un momento…',
): Promise<void> {
  if (btn.disabled) return;
  btn.disabled = true;
  // El texto de ocupado va en el último nodo de texto (los íconos SVG
  // quedan intactos); sin nodo de texto, se agrega uno y se retira al final.
  const ultimoTexto = [...btn.childNodes]
    .reverse()
    .find((n): n is Text => n.nodeType === Node.TEXT_NODE && (n.textContent ?? '').trim() !== '');
  const previo = ultimoTexto?.textContent ?? null;
  const agregado = !ultimoTexto && texto ? document.createTextNode(` ${texto}`) : null;
  if (ultimoTexto && texto) ultimoTexto.textContent = ` ${texto}`;
  if (agregado) btn.append(agregado);
  try {
    await accion();
  } finally {
    if (agregado) agregado.remove();
    else if (ultimoTexto) ultimoTexto.textContent = previo;
    btn.disabled = false;
  }
}

let activeOverlay: HTMLElement | null = null;

export function closeModal() {
  activeOverlay?.remove();
  activeOverlay = null;
}

export function modal(title: string, body: HTMLElement): HTMLElement {
  closeModal();
  const box = el('div', { class: 'modal-box' },
    el('header', { class: 'modal-head' },
      el('h3', {}, title),
      el('button', { class: 'icon-btn', title: 'Cerrar', onclick: closeModal }, icon(X)),
    ),
    body,
  );
  const overlay = el('div', { class: 'modal-overlay', onclick: (e) => {
    if (e.target === overlay) closeModal();
  } }, box);
  document.body.append(overlay);
  activeOverlay = overlay;
  // El foco va al primer campo o botón del diálogo (teclado desde el arranque).
  const focable = box.querySelector<HTMLElement>('input, select, textarea, button');
  focable?.focus();
  // Escape cierra.
  const onKey = (e: KeyboardEvent) => {
    if (e.key === 'Escape') {
      e.stopPropagation();
      closeModal();
    }
  };
  document.addEventListener('keydown', onKey);
  // Al cerrar, retira el listener (closeModal limpia activeOverlay).
  const observer = new MutationObserver(() => {
    if (!document.body.contains(overlay)) {
      document.removeEventListener('keydown', onKey);
      observer.disconnect();
    }
  });
  observer.observe(document.body, { childList: true, subtree: true });
  return box;
}

/** Diálogo de confirmación (decisión L): Cancelar + la acción en rojo.
 *  Escape o clic fuera responden false. */
export function confirmar(opts: {
  titulo: string;
  detalle?: string;
  aviso?: string;
  accion: string;
}): Promise<boolean> {
  return new Promise((resolve) => {
    let respondido = false;
    const responder = (valor: boolean) => {
      if (respondido) return;
      respondido = true;
      closeModal();
      resolve(valor);
    };
    const cancelar = el('button', { class: 'btn btn-outline' }, 'Cancelar');
    cancelar.addEventListener('click', () => responder(false));
    const aceptar = el('button', { class: 'btn btn-danger' }, opts.accion);
    aceptar.addEventListener('click', () => responder(true));
    const box = el('div', { class: 'modal-box' },
      el('header', { class: 'modal-head' },
        el('h3', {}, opts.titulo),
        el('button', { class: 'icon-btn', title: 'Cerrar', onclick: () => responder(false) }, icon(X)),
      ),
      el('div', { class: 'form' },
        opts.detalle ? el('p', {}, opts.detalle) : null,
        opts.aviso ? el('p', { class: 'form-error' }, opts.aviso) : null,
        el('div', { class: 'form-actions' }, cancelar, aceptar),
      ),
    );
    const overlay = el('div', { class: 'modal-overlay', onclick: (e) => {
      if (e.target === overlay) responder(false);
    } }, box);
    document.body.append(overlay);
    activeOverlay = overlay;
    // El foco va a Cancelar: Enter no dispara la acción peligrosa.
    cancelar.focus();
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.stopPropagation();
        responder(false);
      }
    };
    document.addEventListener('keydown', onKey);
    const observer = new MutationObserver(() => {
      if (!document.body.contains(overlay)) {
        document.removeEventListener('keydown', onKey);
        observer.disconnect();
      }
    });
    observer.observe(document.body, { childList: true, subtree: true });
  });
}

let activeAviso: HTMLElement | null = null;
let activeAvisoTimer: number | null = null;

/** Aviso flotante abajo a la derecha (6 segundos, uno a la vez). */
export function aviso(texto: string, tipo: 'error' | 'ok' = 'error'): void {
  if (activeAvisoTimer !== null) {
    window.clearTimeout(activeAvisoTimer);
    activeAvisoTimer = null;
  }
  activeAviso?.remove();
  const node = el('div', {
    class: `aviso-flotante aviso-${tipo}`,
    role: tipo === 'error' ? 'alert' : 'status',
  }, texto);
  document.body.append(node);
  activeAviso = node;
  activeAvisoTimer = window.setTimeout(() => {
    node.remove();
    if (activeAviso === node) activeAviso = null;
    activeAvisoTimer = null;
  }, 6000);
}
