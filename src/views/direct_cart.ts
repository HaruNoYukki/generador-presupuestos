// Vista de Carrito (paso 1 del flujo de ventas): cotizaciones individuales
// con su carrito de cualquier producto del catálogo, ganancia con
// presets/objetivo y desglose. La hoja es el paso 2 y la nota el paso 3.
import { api } from '../api';
import {
  ComponentDto, DirectQuote, DirectQuoteSummary, ProfitLine, ProfitReport,
} from '../types';
import { confirmar, el, fechaCorta, mxn, modal, closeModal, runBusy } from '../ui';
import { createQuoteList, QuoteRow } from './quote_list';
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

  const components = () => deps.components;
  const byId = () => new Map(components().map((c) => [c.id, c]));

  async function loadQuotes(selectId?: string) {
    // Archivadas incluidas: la lista con pestañas las muestra.
    quotes = await api.listDirectQuotes(true);
    // Sin objetivo, la primera no archivada (decisión O).
    const target = (selectId && quotes.find((q) => q.id === selectId))
      || quotes.find((q) => !q.archived_at)
      || quotes[0];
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
  // Lista de cotizaciones (mismo componente que el flujo de ensambles):
  // las individuales no vencen, solo traen Vigentes y Archivadas.
  // ------------------------------------------------------------------
  const lista = createQuoteList({
    rows: [],
    selectedId: null,
    tabs: ['vigentes', 'archivadas'],
    onSelect: (id) => { void select(id); },
    onNueva: () => abrirModalNueva(),
  });

  /** Filas para la lista: cliente (o «sin cliente»), productos y nota. */
  function filasLista(): QuoteRow[] {
    return quotes.map((q) => ({
      id: q.id,
      folio: q.quote_number,
      tipo: 'individual' as const,
      titulo: q.client_name?.trim() ? q.client_name : 'Sin cliente',
      subtitulo: q.note_number ? `Nota de venta #${q.note_number}` : null,
      estado: q.archived_at ? ('archivada' as const) : ('vigente' as const),
      detalle: `${q.item_count} producto${q.item_count === 1 ? '' : 's'} · ${q.total_quantity} ud.`,
      acciones: q.archived_at
        ? [
            { texto: 'Restaurar', alHacerClic: async () => { await api.archiveDirectQuote(q.id, false); await loadQuotes(q.id); } },
            { texto: 'Eliminar', peligro: true, alHacerClic: async () => {
                const ok = await confirmar({
                  titulo: '¿Eliminar esta cotización?',
                  detalle: `${q.quote_number ? `#${q.quote_number} · ` : ''}${q.client_name ?? 'sin cliente'} · creada el ${fechaCorta(q.updated_at)}`,
                  aviso: 'Se borra la cotización con su carrito y ya no se puede recuperar. Si solo quieres quitarla de la lista, archívala: se puede restaurar.',
                  accion: 'Eliminar cotización',
                });
                if (!ok) return;
                try { await api.deleteDirectQuote(q.id); } catch (e) { avisoAqui(String(e)); }
                await loadQuotes();
              } },
          ]
        : undefined,
    }));
  }

  /** Aviso dentro de la vista (las acciones de la lista). */
  function avisoAqui(texto: string) {
    const banner = el('p', { class: 'form-error confirm-msg' }, texto);
    view.prepend(banner);
    window.setTimeout(() => banner.remove(), 6000);
  }

  function abrirModalNueva() {
    const cliente = el('input', {
      class: 'input',
      placeholder: 'Nombre del cliente (p. ej. María López)',
    }) as HTMLInputElement;
    // Atiende prellenado con el valor de Ajustes (si falla, vacío).
    const atiende = el('input', { class: 'input', placeholder: 'Quién atiende' }) as HTMLInputElement;
    void api.getQuoteSettings().then((cfg) => {
      atiende.value = cfg.attended_by;
    }).catch(() => {});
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
        const quote = await api.createDirectQuote(cliente.value.trim(), atiende.value);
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
      el('div', { class: 'form-row' },
        el('label', {},
          'Atiende',
          el('span', { class: 'muted small' },
            ' Se imprime bajo «Atiende:». Viene de Ajustes y lo puedes cambiar aquí.'),
          atiende)),
      el('div', { class: 'form-actions' }, btn),
    ));
  }

  function renderSelector() {
    // El botón Eliminar se construye con el render: depende de la cotización
    // elegida (con nota emitida no se puede borrar).
    const delBtn = current
      ? el('button', {
          class: 'btn btn-danger',
          title: current.note_number
            ? 'Tiene nota emitida: no se puede borrar'
            : 'Borrar la cotización y su carrito',
        }, 'Eliminar')
      : null;
    delBtn?.addEventListener('click', async () => {
      if (!current) return;
      const ok = await confirmar({
        titulo: '¿Eliminar esta cotización?',
        detalle: `${current.quote_number ? `#${current.quote_number} · ` : ''}${current.client_name ?? 'sin cliente'} · creada el ${fechaCorta(current.created_at)}`,
        aviso: 'Se borra la cotización con su carrito y ya no se puede recuperar. Si solo quieres quitarla de la lista, archívala: se puede restaurar.',
        accion: 'Eliminar cotización',
      });
      if (!ok) return;
      try {
        await api.deleteDirectQuote(current.id);
        await loadQuotes();
        await deps.onChanged?.();
      } catch (e) {
        avisoAqui(String(e));
      }
    });
    return el('div', { class: 'filters-wrap' },
      current && current.note_number
        ? el('p', { class: 'ok-note small' },
            `Esta cotización ya tiene la nota #${current.note_number} emitida: los cambios ya no alteran esa nota.`)
        : null,
      delBtn,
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
    // La lista con pestañas se repinta con lo último en cada render.
    lista.repintar(filasLista(), current?.id ?? null);
    const children: HTMLElement[] = [];
    children.push(
      el('h2', { class: 'view-title' }, 'Venta individual'),
      lista.node,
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
