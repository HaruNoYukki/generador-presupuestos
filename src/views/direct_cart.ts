// Vista de Carrito (paso 1 del flujo de ventas): cotizaciones individuales
// con su carrito de cualquier producto del catálogo, ganancia con
// presets/objetivo y desglose. La hoja es el paso 2 y la nota el paso 3.
import { api } from '../api';
import {
  ComponentDto, DirectQuote, DirectQuoteSummary, ProfitLine, ProfitReport,
} from '../types';
import { el, mxn, modal, closeModal, runBusy } from '../ui';
import { kindLabel } from '../meta';
import { Minus, Plus, X, icon } from '../icons';

export interface DirectCartDeps {
  components: ComponentDto[];
  getParams: () => { percent: string; target: string };
  setParams: (p: { percent: string; target: string }) => void;
  /** Cotización a mostrar al montar la vista. La vista se recrea en cada
   *  cambio de sección: sin esto se volvería a elegir la primera. */
  initialId?: string | null;
  /** Notifica la cotización seleccionada (para la barra de pasos). */
  onSelected?: (quote: DirectQuote | null) => void;
  /** Recarga la selección cuando cambia algo suyo (folio, cliente, nota). */
  onChanged?: () => Promise<void> | void;
}

export function createDirectCartView(deps: DirectCartDeps): HTMLElement {
  const view = el('section', { class: 'view direct-cart-view' });
  let quotes: DirectQuoteSummary[] = [];
  let current: DirectQuote | null = null;
  let report: ProfitReport | null = null;
  let error = '';
  // Búsqueda de cotizaciones por folio o cliente.
  let search = '';

  const components = () => deps.components;
  const byId = () => new Map(components().map((c) => [c.id, c]));

  async function loadQuotes(selectId?: string) {
    quotes = await api.listDirectQuotes();
    const target = (selectId && quotes.find((q) => q.id === selectId)) || quotes[0];
    if (target) {
      await select(target.id);
    } else {
      current = null;
      report = null;
      deps.onSelected?.(null);
      render();
    }
  }

  // Número de secuencia (decisión H): si dos lecturas se pisan, gana la
  // última que se PIDIÓ, no la última que llegó.
  let secuencia = 0;

  async function select(id: string) {
    const n = ++secuencia;
    const fresh = await api.getDirectQuote(id);
    if (n !== secuencia) return;
    current = fresh;
    await recalcular();
    deps.onSelected?.(current);
    render();
  }

  /** Ganancias del carrito: una ida y vuelta con los parámetros vigentes. */
  async function recalcular() {
    error = '';
    const cart = current?.items.map((i) => ({
      component_id: i.component_id,
      quantity: i.quantity,
    })) ?? [];
    if (cart.length === 0) {
      report = null;
      return;
    }
    try {
      const { percent, target } = deps.getParams();
      report = await api.cartProfit(
        cart,
        percent,
        target.trim() === '' ? null : target.trim(),
      );
    } catch (e) {
      error = String(e);
      report = null;
    }
  }

  /** Ejecuta una mutación y recarga la lista, la cotización y la ganancia
   *  en una tanda; un fallo se avisa y se recarga igual, por si el
   *  catálogo cambió debajo. */
  async function mutate(p: Promise<unknown>, quoteId?: string) {
    let aviso: string | null = null;
    try {
      await p;
    } catch (e) {
      aviso = String(e);
    }
    const id = quoteId ?? current?.id;
    if (!id) {
      await loadQuotes();
      return;
    }
    const n = ++secuencia;
    const [list, fresh] = await Promise.all([
      api.listDirectQuotes(),
      api.getDirectQuote(id).catch(() => null),
    ]);
    if (n !== secuencia) return;
    quotes = list;
    if (!fresh) {
      await loadQuotes();
      return;
    }
    current = fresh;
    await recalcular();
    deps.onSelected?.(current);
    render();
    if (aviso) {
      const banner = el('p', { class: 'form-error confirm-msg' }, aviso);
      view.prepend(banner);
      window.setTimeout(() => banner.remove(), 6000);
    }
  }

  /** Aplica la cantidad EN LOCAL antes de que responda el servidor: con
   *  dos clics rápidos el segundo ve la cantidad del primero y un + seguido
   *  de − no borra la partida. La recarga que llega corrige. */
  function aplicarCantidadLocal(componentId: string, qty: number) {
    if (!current) return;
    const it = current.items.find((i) => i.component_id === componentId);
    if (!it) return;
    if (qty <= 0) {
      const idx = current.items.indexOf(it);
      current.items.splice(idx, 1);
    } else {
      it.quantity = qty;
    }
  }

  /** Venta individual: la regla por sucursal vive en Rust. */
  function sellableStock(c: ComponentDto): number {
    return c.stock_individual_total;
  }

  // ------------------------------------------------------------------
  // Selector de cotizaciones y alta
  // ------------------------------------------------------------------
  const GRUPOS: { label: string; match: (q: DirectQuoteSummary) => boolean }[] = [
    { label: 'Sin nota emitida', match: (q) => q.note_number === null },
    { label: 'Con nota emitida', match: (q) => q.note_number !== null },
  ];

  function applyFilters(list: DirectQuoteSummary[]): DirectQuoteSummary[] {
    const q = search.trim().toUpperCase();
    if (q === '') return list;
    return list.filter(
      (x) =>
        (x.quote_number ?? '').includes(q) ||
        (x.client_name ?? '').toUpperCase().includes(q),
    );
  }

  function renderSelector() {
    const searchInput = el('input', {
      class: 'input',
      placeholder: 'Buscar por folio o cliente…',
      value: search,
    }) as HTMLInputElement;
    searchInput.addEventListener('input', () => {
      search = searchInput.value;
      refreshSelector();
    });
    const clearBtn = el('button', { class: 'icon-btn', title: 'Limpiar búsqueda' }, icon(X));
    clearBtn.addEventListener('click', () => {
      search = '';
      searchInput.value = '';
      refreshSelector();
    });

    const sel = el('select', { class: 'input' }) as HTMLSelectElement;
    const optionFor = (q: DirectQuoteSummary) =>
      el('option', { value: q.id },
        `${q.quote_number ? `#${q.quote_number} · ` : ''}${q.client_name ?? 'sin cliente'} ` +
        `(${q.item_count} producto${q.item_count === 1 ? '' : 's'})` +
        (q.note_number ? ` · nota #${q.note_number}` : ''));
    function fill(list: DirectQuoteSummary[]) {
      sel.replaceChildren();
      for (const g of GRUPOS) {
        const items = list.filter(g.match);
        if (items.length === 0) continue;
        sel.append(el('optgroup', { label: g.label }, ...items.map(optionFor)));
      }
      // Si la cotización en edición quedó fuera de la búsqueda, se muestra
      // aparte, para que las acciones no operen a escondidas.
      if (current && !list.some((q) => q.id === current!.id)) {
        const oculta = quotes.find((q) => q.id === current!.id);
        if (oculta) sel.append(el('optgroup', { label: 'Fuera de la búsqueda' }, optionFor(oculta)));
      }
      if (current) sel.value = current.id;
    }
    function refreshSelector() {
      fill(applyFilters(quotes));
    }
    refreshSelector();
    sel.addEventListener('change', () => select(sel.value));

    const newBtn = el('button', { class: 'btn btn-primary' }, 'Nueva cotización');
    newBtn.addEventListener('click', async () => {
      const cliente = el('input', {
        class: 'input',
        placeholder: 'Nombre del cliente (p. ej. María López)',
      }) as HTMLInputElement;
      const btn = el('button', {
        class: 'btn btn-primary', disabled: true,
      }, 'Escribe el nombre del cliente…') as HTMLButtonElement;
      cliente.addEventListener('input', () => {
        const ok = cliente.value.trim() !== '';
        btn.disabled = !ok;
        btn.textContent = ok ? 'Crear cotización' : 'Escribe el nombre del cliente…';
      });
      let creando = false;
      const create = async () => {
        if (cliente.value.trim() === '' || creando) return;
        creando = true;
        try {
          const quote = await api.createDirectQuote(cliente.value.trim());
          deps.onChanged?.();
          closeModal();
          await loadQuotes(quote.id);
        } finally {
          creando = false;
        }
      };
      cliente.addEventListener('keydown', (e) => e.key === 'Enter' && create());
      btn.addEventListener('click', () => runBusy(btn, create));
      modal('Nueva cotización individual', el('div', { class: 'form' },
        el('div', { class: 'form-row' }, el('label', {}, 'Cliente', cliente)),
        el('div', { class: 'form-actions' }, btn),
      ));
    });

    const delBtn = current
      ? el('button', { class: 'btn btn-danger', title: current.note_number ? 'Tiene nota emitida: no se puede borrar' : 'Borrar la cotización y su carrito' }, 'Eliminar')
      : null;
    delBtn?.addEventListener('click', async () => {
      if (!current) return;
      try {
        await api.deleteDirectQuote(current.id);
        await loadQuotes();
        await deps.onChanged?.();
      } catch (e) {
        const banner = el('p', { class: 'form-error confirm-msg' }, String(e));
        view.prepend(banner);
        window.setTimeout(() => banner.remove(), 6000);
      }
    });

    return el('div', { class: 'filters-wrap' },
      current && current.note_number
        ? el('p', { class: 'ok-note small' },
            `Esta cotización ya tiene la nota #${current.note_number} emitida: los cambios ya no alteran esa nota.`)
        : null,
      el('div', { class: 'toolbar filter-bar' }, searchInput, clearBtn),
      el('div', { class: 'toolbar' }, sel, newBtn, delBtn),
    );
  }

  // ------------------------------------------------------------------
  // Búsqueda de productos y carrito
  // ------------------------------------------------------------------
  // La venta individual vende CUALQUIER producto con existencias — incluidos
  // los tipo «otro» (cámaras, cables, memorias USB, etc.). El texto coincide
  // contra SKU, descripción (ahí viene el modelo) y marca.
  function searchResults(query: string, brand: string): ComponentDto[] {
    const q = query.trim().toUpperCase();
    const list = components().filter((c) => brand === '' || c.brand === brand);
    if (!q && brand === '') return [];
    return list
      .filter(
        (c) =>
          !q ||
          c.sku.toUpperCase().includes(q) ||
          c.description.toUpperCase().includes(q) ||
          c.brand.toUpperCase().includes(q),
      )
      .slice(0, 50);
  }

  function renderSearch() {
    let brandFilter = '';
    const brandSel = el('select', { class: 'input' },
      el('option', { value: '' }, 'Todas las marcas'),
    ) as HTMLSelectElement;
    api.catalogFilters()
      .then((f) => {
        brandSel.replaceChildren(
          el('option', { value: '' }, 'Todas las marcas'),
          ...f.brands.map((b) => el('option', { value: b }, b)),
        );
      })
      .catch(() => {});
    brandSel.addEventListener('change', () => {
      brandFilter = brandSel.value;
      runSearch();
    });

    const input = el('input', {
      class: 'input search',
      placeholder: 'Agregar por SKU, modelo, descripción o marca…',
    }) as HTMLInputElement;
    const results = el('div', { class: 'search-results' });
    function runSearch() {
      const found = searchResults(input.value, brandFilter);
      results.replaceChildren(
        ...found.map((c) => {
          const row = el('div', { class: 'picker-row' },
            el('div', { class: 'picker-desc' },
              el('div', { class: 'desc' }, c.description, procChip(c)),
              el('div', { class: 'sub' },
                `${c.sku} · ${c.brand} · vendible: ${sellableStock(c)}`)),
            el('div', { class: 'picker-side' },
              el('div', { class: 'strong' }, mxn(c.price_mxp.amount)),
              el('span', { class: 'chip chip-ok' }, icon(Plus, 12), ' agregar')),
          );
          row.addEventListener('click', () => {
            if (!current) return;
            const actual = current.items.find((i) => i.component_id === c.id)?.quantity ?? 0;
            mutate(api.setDirectQuoteItem(current.id, c.id, actual + 1));
            input.value = '';
            results.replaceChildren();
            input.focus();
          });
          return row;
        }),
        found.length === 0 && (input.value.trim() || brandFilter)
          ? el('p', { class: 'muted' }, 'Sin resultados.')
          : el('span'),
      );
    }
    // Debounce: filtrar el catálogo completo en cada pulsación se siente
    // lagged con listas grandes; se repinta 120 ms tras la última tecla.
    let debounce = 0;
    input.addEventListener('input', () => {
      window.clearTimeout(debounce);
      debounce = window.setTimeout(runSearch, 120);
    });
    return el('div', {},
      el('div', { class: 'toolbar' }, brandSel, input),
      results,
    );
  }

  function renderCart() {
    const cart = current?.items ?? [];
    if (cart.length === 0) {
      return el('p', { class: 'panel-muted' },
        'Busca un producto por SKU o descripción y agrégalo al carrito.');
    }
    const map = byId();
    const rows = cart.map((item) => {
      const c = map.get(item.component_id);
      if (!c) return el('tr', {}, el('td', { colspan: '6' }, 'Producto no encontrado'));
      const stock = sellableStock(c);
      return el('tr', {},
        el('td', {}, kindLabel(c.kind), procChip(c)),
        el('td', {},
          el('div', { class: 'desc', title: c.description }, c.description,
            item.used ? el('span', { class: 'chip chip-used on' }, 'USADO') : null),
          el('div', { class: 'sub' }, `${c.sku} · inventario vendible: ${stock}`)),
        el('td', { class: 'num' },
          el('div', { class: 'qty-stepper' },
            el('button', { class: 'icon-btn', title: 'Quitar una' }, icon(Minus)),
            el('span', { class: 'qty' }, `×${item.quantity}`),
            el('button', { class: 'icon-btn', title: 'Agregar una' }, icon(Plus)),
          ),
        ),
        el('td', { class: 'num strong' }, mxn(c.price_mxp.amount)),
        el('td', {}, el('button', { class: 'icon-btn', title: 'Quitar del carrito' }, icon(X))),
      );
    });

    const table = el('table', { class: 'catalog-table cart-table' },
      el('thead', {}, el('tr', {},
        el('th', {}, 'Tipo'), el('th', {}, 'Producto'),
        el('th', { class: 'num' }, 'Cantidad'), el('th', { class: 'num' }, 'Costo c/u (s/IVA)'),
        el('th', {}, ''))),
      el('tbody', {}, ...rows),
    );

    // Cable de eventos (steppers, marcar usado y quitar)
    const buttons = table.querySelectorAll('button');
    let bi = 0;
    for (const item of cart) {
      // La siguiente cantidad se lee de `current` AL HACER CLIC (con la
      // parte optimista ya aplicada), no de la copia capturada al pintar.
      const qtyAhora = () =>
        current?.items.find((i) => i.component_id === item.component_id)?.quantity
          ?? item.quantity;
      buttons[bi++]?.addEventListener('click', () => {
        if (!current) return;
        const next = qtyAhora() - 1;
        aplicarCantidadLocal(item.component_id, next);
        mutate(api.setDirectQuoteItem(current.id, item.component_id, next));
      });
      buttons[bi++]?.addEventListener('click', () => {
        if (!current) return;
        const next = qtyAhora() + 1;
        aplicarCantidadLocal(item.component_id, next);
        mutate(api.setDirectQuoteItem(current.id, item.component_id, next));
      });
      buttons[bi++]?.addEventListener('click', () =>
        current && mutate(api.setDirectQuoteItem(current.id, item.component_id, 0)));
    }
    return table;
  }

  // ------------------------------------------------------------------
  // Ganancia y desglose
  // ------------------------------------------------------------------
  function renderProfitControls() {
    const { percent } = deps.getParams();
    const presets = ['10', '20', '30'];
    const presetBtns = presets.map((p) =>
      el('button', {
        class: `btn ${percent === p ? 'btn-primary' : 'btn-outline'}`,
        onclick: () => {
          deps.setParams({ ...deps.getParams(), percent: p });
          recalcular().then(render);
        },
      }, `${p}%`),
    );
    const custom = el('input', {
      class: 'input', type: 'number', min: '0', step: '0.01',
      placeholder: 'Otro %', value: !presets.includes(percent) ? percent : '',
    }) as HTMLInputElement;
    custom.addEventListener('change', () => {
      const v = custom.value.trim();
      if (v !== '' && !isNaN(parseFloat(v))) {
        deps.setParams({ ...deps.getParams(), percent: v });
        recalcular().then(render);
      }
    });
    const target = el('input', {
      class: 'input', type: 'number', min: '0', step: '0.01',
      placeholder: 'Precio objetivo (total con IVA)',
      value: deps.getParams().target,
    }) as HTMLInputElement;
    const apply = el('button', { class: 'btn btn-outline' }, 'Aplicar');
    const aplicar = () => {
      deps.setParams({ ...deps.getParams(), target: target.value });
      recalcular().then(render);
    };
    target.addEventListener('change', aplicar);
    apply.addEventListener('click', aplicar);
    const clear = el('button', { class: 'icon-btn', title: 'Quitar precio objetivo' }, icon(X));
    clear.addEventListener('click', () => {
      deps.setParams({ ...deps.getParams(), target: '' });
      recalcular().then(render);
    });
    return el('div', { class: 'toolbar' },
      el('span', { class: 'muted' }, 'Ganancia:'), ...presetBtns, custom,
      el('span', { class: 'toolbar-sep' }), target, apply, clear,
    );
  }

  function renderLines(r: ProfitReport) {
    const hasTarget = r.difference !== null;
    const rows = r.lines.map((l: ProfitLine) =>
      el('tr', {},
        el('td', {},
          el('div', { class: 'desc', title: l.description }, l.description),
          el('div', { class: 'sub' }, l.sku)),
        el('td', { class: 'num' }, `×${l.quantity}`),
        el('td', { class: 'num' }, mxn(l.cost)),
        el('td', { class: 'num' }, mxn(hasTarget ? l.final_profit : l.base_profit)),
        hasTarget
          ? el('td', { class: `num adj ${parseFloat(l.adjustment) < 0 ? 'adj-neg' : 'adj-pos'}` },
              `${parseFloat(l.adjustment) > 0 ? '+' : ''}${mxn(l.adjustment)}`)
          : null,
        el('td', { class: 'num' }, mxn(l.iva)),
        el('td', { class: 'num strong' }, mxn(l.price)),
      ),
    );
    const t = r.totals;
    return el('div', { class: 'table-wrap' },
      el('table', { class: 'catalog-table' },
        el('thead', {}, el('tr', {},
          el('th', {}, 'Producto'), el('th', { class: 'num' }, 'Cant.'),
          el('th', { class: 'num' }, 'Costo (s/IVA)'),
          el('th', { class: 'num' }, `Ganancia (${r.percent}%)`),
          hasTarget ? el('th', { class: 'num' }, 'Ajuste') : null,
          el('th', { class: 'num' }, 'IVA (16%)'),
          el('th', { class: 'num' }, 'Precio'))),
        el('tbody', {},
          ...rows,
          el('tr', { class: 'totals-row' },
            el('td', { class: 'strong' }, 'Sumas'), el('td'),
            el('td', { class: 'num strong' }, mxn(t.cost)),
            el('td', { class: 'num strong' }, mxn(hasTarget ? t.final_profit : t.base_profit)),
            hasTarget
              ? el('td', { class: `num strong ${parseFloat(t.adjustment) < 0 ? 'adj-neg' : 'adj-pos'}` },
                  `${parseFloat(t.adjustment) > 0 ? '+' : ''}${mxn(t.adjustment)}`)
              : null,
            el('td', { class: 'num strong' }, mxn(t.iva)),
            el('td', { class: 'num strong grand-total' }, mxn(t.price))),
        ),
      ),
    );
  }

  /** Chip de procedencia del precio (+ SOLO CD si aplica). */
  function procChip(c: ComponentDto): HTMLElement {
    const label = c.supplier === 'cva' ? 'CVA' : c.supplier === 'arroba' ? '@' : 'MANUAL';
    return el('span', { class: `chip chip-supplier supplier-${c.supplier}` },
      label,
      c.cd_only_best ? el('span', { class: 'chip chip-cd-only' }, 'SOLO CD') : null);
  }

  // ------------------------------------------------------------------
  // Render
  // ------------------------------------------------------------------
  function render() {
    const children: HTMLElement[] = [];
    children.push(
      el('h2', { class: 'view-title' }, 'Venta individual'),
      renderSelector(),
    );
    if (!current) {
      children.push(el('div', { class: 'panel-muted' },
        'Crea una cotización individual con «Nueva cotización» y agrégale productos.'));
      view.replaceChildren(...children);
      return;
    }
    children.push(renderSearch(), renderCart());
    if (report) {
      children.push(renderProfitControls(), renderLines(report));
    } else if (error) {
      children.push(el('p', { class: 'form-error' }, error));
    }
    children.push(el('p', { class: 'muted small' },
      'La hoja con meses sin intereses se genera en Cotización (paso 2) y la nota de venta, en el paso 3.'));
    view.replaceChildren(...children);
  }

  loadQuotes(deps.initialId ?? undefined);
  return view;
}
