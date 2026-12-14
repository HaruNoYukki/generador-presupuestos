// Punto de entrada de la interfaz gráfica.
import { api, clearCatalogFiltersCache } from './api';
import { Assembly, DirectQuote } from './types';
import { createAssemblyView } from './views/assembly';
import { createCatalogView } from './views/catalog';
import { createDirectCartView } from './views/direct_cart';
import { createDirectNoteView } from './views/direct_note';
import { createDirectQuoteView } from './views/direct_quote_view';
import { createProfitView } from './views/profit';
import { createQuoteView } from './views/quote';
import { createSaleView } from './views/sale';
import { createSettingsView } from './views/settings';
import { aviso, el, etiquetaCotizacion } from './ui';
import { ChevronLeft, ChevronRight, icon } from './icons';
import markUrl from './assets/nykniu-mark.png';
import type { CatalogOverview, ComponentDto } from './types';

type Tab =
  | 'ensamble' | 'ganancias' | 'cotizacion' | 'venta'
  | 'carrito' | 'cotDirecta' | 'notaDirecta'
  | 'catalogo' | 'ajustes';
type TabDef = { id: Tab; label: string };

// Flujo de cotización de ensambles: pasos en orden, recorridos con la barra
// de pasos.
const FLOW: TabDef[] = [
  { id: 'ensamble', label: 'Ensamble' },
  { id: 'ganancias', label: 'Ganancias' },
  { id: 'cotizacion', label: 'Cotización' },
  { id: 'venta', label: 'Nota de venta' },
];

// Flujo de ventas: carrito individual → cotización → nota de venta.
const VENTAS: TabDef[] = [
  { id: 'carrito', label: 'Carrito' },
  { id: 'cotDirecta', label: 'Cotización' },
  { id: 'notaDirecta', label: 'Nota de venta' },
];

// Secciones de la barra lateral. Los dos flujos (ensambles y venta
// individual) llevan barra de pasos.
const SECTIONS: { title: string; tabs: TabDef[]; flow?: TabDef[] }[] = [
  { title: 'Flujo de cotización', tabs: FLOW, flow: FLOW },
  { title: 'Ventas', tabs: VENTAS, flow: VENTAS },
  {
    title: 'Administración',
    tabs: [
      { id: 'catalogo', label: 'Catálogo' },
      { id: 'ajustes', label: 'Ajustes' },
    ],
  },
];

const state = {
  overview: null as CatalogOverview | null,
  components: [] as ComponentDto[],
  selectedAssembly: null as Assembly | null,
  /** Cotización individual seleccionada (flujo de ventas). */
  selectedDirectQuote: null as DirectQuote | null,
  // Parámetros de ganancia compartidos: Ganancias (ensambles), Carrito y
  // las dos hojas de cotización.
  quoteParams: { percent: '20', target: '' },
  tab: 'ensamble' as Tab,
};

const root = document.getElementById('app')!;
// Contexto de la barra de pasos; se repinta en su lugar cuando cambia la
// selección del flujo activo, sin recrear la vista.
let stepContext: HTMLElement | null = null;

function renderShell() {
  root.replaceChildren(
    renderSidebar(),
    el('div', { class: 'app-body' }, renderStepBar(), renderContent()),
  );
}

/** Barra lateral: lockup de marca, secciones (los dos flujos numerados y
 * administración) y, al pie, el tipo de cambio vigente. */
function renderSidebar(): HTMLElement {
  const overview = state.overview;
  return el('aside', { class: 'sidebar' },
    // Lockup canónico del manual (§1.1): gato + NYKNIU + Just Incredible.
    el('div', { class: 'brand-lockup' },
      el('img', { class: 'brand-mark', src: markUrl, alt: 'Logo Nykniu', width: '48', height: '48' }),
      el('div', { class: 'brand-text' },
        el('span', { class: 'brand-wordmark' }, 'Nykniu'),
        el('span', { class: 'brand-tagline' }, 'Just Incredible'),
      ),
    ),
    el('nav', { class: 'side-nav' },
      ...SECTIONS.map((section) =>
        el('div', { class: 'side-section' },
          el('div', { class: 'side-title' }, section.title),
          ...section.tabs.map((t, i) =>
            el('button', {
              class: `side-item${state.tab === t.id ? ' active' : ''}`,
              onclick: () => setTab(t.id),
            },
              section.flow ? el('span', { class: 'step-num' }, String(i + 1)) : null,
              el('span', {}, t.label),
            ),
          ),
        ),
      ),
    ),
    overview
      ? el('div', { class: 'rate-chip side-rate', title: overview.exchange_rule },
          `T.C ${overview.exchange_rate.pesos_per_dollar} → efectivo ${overview.effective_rate.pesos_per_dollar}`,
          el('span', { class: 'side-rate-date' }, `lista ${overview.list_date}`),
        )
      : null,
  );
}

/** Barra de pasos del flujo activo: ‹ paso anterior · Paso N de M · siguiente ›.
 * Solo en los pasos de un flujo; cada vista conserva su propio aviso. */
function renderStepBar(): HTMLElement | null {
  const flow = SECTIONS.find((s) => s.flow?.some((t) => t.id === state.tab))?.flow;
  if (!flow) {
    stepContext = null;
    return null;
  }
  const i = flow.findIndex((s) => s.id === state.tab);
  const prev = flow[i - 1];
  const next = flow[i + 1];
  stepContext = el('span', { class: 'step-ctx' });
  paintStepContext();
  return el('div', { class: 'step-bar' },
    el('button', {
      class: 'btn btn-outline btn-sm',
      disabled: !prev,
      onclick: () => {
        if (prev) setTab(prev.id);
      },
    }, icon(ChevronLeft), prev ? prev.label : 'Anterior'),
    el('div', { class: 'step-info' },
      el('span', { class: 'step-count' }, `Paso ${i + 1} de ${flow.length}`),
      el('strong', {}, flow[i].label),
      stepContext,
    ),
    el('button', {
      class: 'btn btn-primary btn-sm',
      disabled: !next,
      onclick: () => {
        if (next) setTab(next.id);
      },
    }, next ? next.label : 'Siguiente', icon(ChevronRight)),
  );
}

function paintStepContext() {
  if (!stepContext) return;
  if (state.tab === 'carrito' || state.tab === 'cotDirecta' || state.tab === 'notaDirecta') {
    const q = state.selectedDirectQuote;
    stepContext.textContent = q
      ? `${q.quote_number ? `#${q.quote_number} · ` : ''}${q.client_name ?? 'sin cliente'}` +
        (q.note_number ? ` · nota #${q.note_number}` : '')
      : 'Sin cotización seleccionada';
    return;
  }
  const asm = state.selectedAssembly;
  stepContext.textContent = asm
    ? `${asm.quote_number ? `#${asm.quote_number} · ` : ''}${etiquetaCotizacion(asm)}` +
      (asm.confirmed_at ? '' : ' · sin confirmar')
    : 'Sin cotización seleccionada';
}

function renderContent(): HTMLElement {
  const content = el('main', { class: 'app-main' });
  if (state.tab === 'ensamble') {
    content.append(
      createAssemblyView({
        components: state.components,
        refreshComponents,
        refreshComponent: patchComponent,
        initialAssemblyId: state.selectedAssembly?.id,
        onSelected: (asm) => {
          state.selectedAssembly = asm;
          paintStepContext();
        },
        onConfirmed: () => setTab('ganancias'),
      }),
    );
  } else if (state.tab === 'ganancias') {
    content.append(
      createProfitView({
        getSelectedAssembly: () => state.selectedAssembly,
        getParams: () => state.quoteParams,
        setParams: (p) => {
          state.quoteParams = p;
        },
      }),
    );
  } else if (state.tab === 'cotizacion') {
    content.append(
      createQuoteView({
        getSelectedAssembly: () => state.selectedAssembly,
        getParams: () => state.quoteParams,
        // Los extras de la hoja muestran el tipo de su producto.
        components: () => state.components,
        // Al asignar folio se vuelve a leer la cotización: así la hoja, la
        // barra de pasos y la nota de venta usan el folio nuevo al instante.
        onChanged: async () => {
          const id = state.selectedAssembly?.id;
          if (!id) return;
          state.selectedAssembly = await api.getAssembly(id);
          paintStepContext();
        },
      }),
    );
  } else if (state.tab === 'venta') {
    content.append(
      createSaleView({
        getSelectedAssembly: () => state.selectedAssembly,
        getParams: () => state.quoteParams,
        // Los extras de la nota muestran el tipo de su producto.
        components: () => state.components,
      }),
    );
  } else if (state.tab === 'carrito') {
    content.append(
      createDirectCartView({
        components: state.components,
        getParams: () => state.quoteParams,
        setParams: (p) => {
          state.quoteParams = p;
        },
        initialId: state.selectedDirectQuote?.id,
        onSelected: (quote) => {
          state.selectedDirectQuote = quote;
          paintStepContext();
        },
        onChanged: async () => {
          const id = state.selectedDirectQuote?.id;
          if (!id) return;
          state.selectedDirectQuote = await api.getDirectQuote(id);
          paintStepContext();
        },
      }),
    );
  } else if (state.tab === 'cotDirecta') {
    content.append(
      createDirectQuoteView({
        getSelected: () => state.selectedDirectQuote,
        components: () => state.components,
        getParams: () => state.quoteParams,
        onChanged: async () => {
          const id = state.selectedDirectQuote?.id;
          if (!id) return;
          state.selectedDirectQuote = await api.getDirectQuote(id);
          paintStepContext();
        },
      }),
    );
  } else if (state.tab === 'notaDirecta') {
    content.append(
      createDirectNoteView({
        getSelected: () => state.selectedDirectQuote,
        components: () => state.components,
        getParams: () => state.quoteParams,
        onChanged: async () => {
          const id = state.selectedDirectQuote?.id;
          if (!id) return;
          state.selectedDirectQuote = await api.getDirectQuote(id);
          paintStepContext();
        },
      }),
    );
  } else if (state.tab === 'catalogo') {
    content.append(createCatalogView(state.components, patchComponent));
  } else {
    // Tras importar una lista cambian precios y existencias: se recarga la
    // lista compartida (in-place) para que ensambles y picker la vean.
    content.append(createSettingsView(async () => {
      await refreshComponents();
      await refreshOverview();
    }));
  }
  return content;
}

async function refreshComponents(): Promise<ComponentDto[]> {
  // Mutación in-place: las vistas conservan la referencia a la lista.
  // Incluye los tipo «otro»: la venta individual vende cualquier cosa y el
  // picker de ensambles los descarta por kinds del slot.
  const fresh = await api.listComponents(true);
  // Tras un import o alta manual pueden existir marcas nuevas: invalida la
  // memoización de filtros para que el picker las vea.
  clearCatalogFiltersCache();
  state.components.length = 0;
  state.components.push(...fresh);
  return state.components;
}

/** Recarga puntual (decisión K): SOLO un producto cambió; se pide su
 *  renglón y se sustituye el objeto en la misma lista, sin recargar todo
 *  el catálogo. Un producto nuevo (alta manual) se agrega al final. */
async function patchComponent(id: string): Promise<void> {
  const fresh = await api.getComponentRow(id);
  const idx = state.components.findIndex((c) => c.id === id);
  if (idx >= 0) state.components[idx] = fresh;
  else state.components.push(fresh);
}

/** Recarga el T.C y la lista vigente. Solo los muestra la barra lateral:
 * se repinta ella sola, sin recrear la vista activa (Ajustes perdería su
 * estado: sección abierta, mensajes, catálogo elegido). */
async function refreshOverview() {
  state.overview = await api.catalogOverview();
  root.querySelector('.sidebar')?.replaceWith(renderSidebar());
}

function setTab(tab: Tab) {
  state.tab = tab;
  renderShell();
}

async function boot() {
  // Ambas lecturas son independientes: una sola tanda en paralelo en lugar
  // de dos idas y vueltas serializadas al arranque.
  const [overview, components] = await Promise.all([
    api.catalogOverview(),
    api.listComponents(true),
  ]);
  state.overview = overview;
  state.components = components;
  renderShell();
}

// Errores no atendidos (decisión M): un fallo sin try/catch se muestra en
// pantalla en lugar de perderse en silencio.
window.addEventListener('unhandledrejection', (e) => {
  const motivo = e.reason instanceof Error ? e.reason.message : String(e.reason ?? 'Error inesperado');
  aviso(motivo, 'error');
});

boot();
