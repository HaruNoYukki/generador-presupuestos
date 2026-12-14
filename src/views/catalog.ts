// Vista del catálogo: exploración, búsqueda, alta manual y edición.
// La tabla es paginada (50 renglones por página): el catálogo puede tener
// miles de SKUs y pintarlos todos por cada tecla congelaba la ventana.
import { api } from '../api';
import { categoryOf, subcategoryLabel, taxonomyFilters } from '../taxonomy';
import { openProductForm } from './product_form';
import { kindLabel, PICKABLE_KINDS } from '../meta';
import { ComponentDetail, ComponentDto, TaxonomyEntry } from '../types';
import { el, money, mxn, runBusy } from '../ui';
import { ChevronLeft, ChevronRight, Lock, Pencil, Plus, X, icon } from '../icons';

/** Renglones por página del catálogo (decisión I). */
const PAGE_SIZE = 50;

interface CatalogState {
  components: ComponentDto[];
  filterKind: string; // '' = todos los armables
  filterCategory: string; // '' = todas
  filterSubcategory: string; // '' = todas
  query: string;
  taxonomy: TaxonomyEntry[];
  page: number;
}

export function createCatalogView(
  components: ComponentDto[],
  /** Recarga puntual (decisión K): sustituye SOLO ese renglón en la lista
   *  compartida sin pedir todo el catálogo. */
  refreshOne: (id: string) => Promise<void>,
): HTMLElement {
  const state: CatalogState = {
    components, filterKind: '', filterCategory: '', filterSubcategory: '', query: '', taxonomy: [],
    page: 0,
  };

  const view = el('section', { class: 'view catalog-view' });

  // Clave de búsqueda calculada UNA VEZ por producto: cada tecla ya no pasa
  // tres veces por toUpperCase() de sku+descripción+marca. Los objetos
  // reemplazados por la recarga puntual son nuevos y se recalculan solos.
  const clavesBusqueda = new WeakMap<ComponentDto, string>();
  function claveBusqueda(c: ComponentDto): string {
    let k = clavesBusqueda.get(c);
    if (k === undefined) {
      k = `${c.sku}\n${c.description}\n${c.brand}`.toUpperCase();
      clavesBusqueda.set(c, k);
    }
    return k;
  }

  function specBadges(c: ComponentDto): (Node | string)[] {
    const s = c.specs ?? {};
    // Las specs corregidas a mano (protegidas del import) llevan candado.
    const locked = new Set(Object.keys(c.overrides?.specs ?? {}));
    const lk = (key: string, text: string): Node | string =>
      locked.has(key) ? el('span', { class: 'spec-lock' }, icon(Lock, 12), ` ${text}`) : text;
    const out: (Node | string)[] = [];
    if (s.socket) out.push(lk('socket', s.socket));
    if (s.includes_cooler === true) out.push(lk('includes_cooler', 'trae disipador'));
    if (s.includes_cooler === false) out.push(lk('includes_cooler', 'sin disipador'));
    if (s.wattage) out.push(lk('wattage', `${s.wattage}W`));
    if (s.psu_watts && s.includes_psu !== false) out.push(lk('psu_watts', `PSU ${s.psu_watts}W incluida`));
    if (s.includes_psu === true && !s.psu_watts) out.push(lk('includes_psu', 'PSU incluida'));
    if (s.includes_psu === false && c.kind === 'case') out.push(lk('includes_psu', 'sin PSU'));
    if (s.ddr) out.push(lk('ddr', s.ddr));
    if (s.capacity_gb && (c.kind === 'ram')) out.push(lk('capacity_gb', `${s.capacity_gb}GB`));
    if (s.capacity_raw) out.push(lk('capacity_raw', s.capacity_raw));
    if (s.ram_form && c.kind === 'ram') out.push(lk('ram_form', s.ram_form));
    if (s.vram) out.push(lk('vram', s.vram));
    if (s.inches) out.push(lk('inches', `${s.inches}"`));
    return out;
  }

  function supplierLabel(supplier: string): string {
    if (supplier === 'cva') return 'CVA';
    if (supplier === 'arroba') return '@';
    if (supplier === 'manual') return 'MANUAL';
    return supplier.toUpperCase();
  }

  /** Desglose de inventario por proveedor, con la regla de cada flujo:
   * ensamble usa la existencia de prioridad; venta individual suma todo. */
  function inventoryBreakdown(c: ComponentDto): HTMLElement {
    const offers = c.offers?.length
      ? c.offers
      : [{ supplier: c.supplier, stock_ensamble: c.stock_ensamble_total, stock_individual: c.stock_individual_total, price: c.price }];
    const rows = offers.map((o) => {
      const label = supplierLabel(o.supplier);
      const detail = o.supplier === 'cva'
        ? `ensamble ${o.stock_ensamble} · venta ${o.stock_individual}`
        : `${o.stock_ensamble} (CEN/AVE-2/CEDIS)`;
      return el('div', { class: 'inv-line' },
        el('span', { class: `chip chip-supplier supplier-${o.supplier}` }, label),
        el('span', { class: 'inv-detail' }, detail),
      );
    });
    return el('div', { class: 'inv-breakdown' },
      ...rows,
      el('div', { class: 'inv-total sub' },
        `Ensamble: ${c.stock_ensamble_total} · Venta: ${c.stock_individual_total}`),
    );
  }

  function filtered(): ComponentDto[] {
    const q = state.query.trim().toUpperCase();
    // Sin filtro alguno se listan los armables; los tipo «otro» solo
    // aparecen al filtrar por tipo, categoría, subcategoría o texto (así se
    // localizan para corregirles el tipo) o con el filtro «Otros».
    const sinFiltro =
      state.filterKind === '' && state.filterCategory === '' &&
      state.filterSubcategory === '' && !q;
    return state.components.filter((c) => {
      if (sinFiltro) {
        if (c.kind === 'other') return false;
      } else if (state.filterKind !== '' && c.kind !== state.filterKind) return false;
      // Categoría y subcategoría comparan la subcategoría del producto.
      if (state.filterCategory !== '' && categoryOf(state.taxonomy, c.subcategory) !== state.filterCategory) {
        return false;
      }
      if (state.filterSubcategory !== '' && c.subcategory !== state.filterSubcategory) return false;
      if (!q) return true;
      return claveBusqueda(c).includes(q);
    });
  }

  async function afterSaved(dto: ComponentDetail) {
    await refreshOne(dto.id);
    tableZone.replaceChildren(renderTable());
  }

  function editButton(c: ComponentDto): HTMLElement {
    const btn = el('button', { class: 'icon-btn', title: `Editar ${c.sku}` }, icon(Pencil)) as HTMLButtonElement;
    btn.addEventListener('click', () => runBusy(btn, async () => {
      // El detalle completo (campos de corrección, list_specs, todas las
      // ofertas) se pide solo al abrir el formulario de producto.
      const detail = await api.getComponent(c.id);
      await openProductForm({ initial: detail, onSaved: afterSaved });
    }, ''));
    return btn;
  }

  function renderTable() {
    const rows = filtered();
    const total = rows.length;
    const paginas = Math.max(1, Math.ceil(total / PAGE_SIZE));
    if (state.page >= paginas) state.page = paginas - 1;
    if (state.page < 0) state.page = 0;
    const desde = state.page * PAGE_SIZE;
    const visibles = rows.slice(desde, desde + PAGE_SIZE);

    const table = el('table', { class: 'catalog-table' },
      el('thead', {},
        el('tr', {},
          el('th', {}, 'Tipo'),
          el('th', {}, 'Descripción'),
          el('th', {}, 'Marca'),
          el('th', { class: 'col-cond' }, 'Cond.'),
          el('th', { class: 'num' }, 'Mejor precio'),
          el('th', { class: 'num' }, 'En pesos'),
          el('th', {}, 'Inventario'),
          el('th', { class: 'col-actions' }, ''),
        ),
      ),
      el('tbody', {},
        ...visibles.map((c) =>
          el('tr', {
            class: [
              c.condition === 'usado' ? 'row-used' : '',
              c.stock_ensamble_total === 0 ? 'row-out' : '',
            ].join(' ').trim(),
          },
            el('td', {}, el('span', { class: `chip chip-${c.kind}` }, kindLabel(c.kind))),
            el('td', {},
              el('div', { class: 'desc' },
                c.description,
                c.on_promotion ? el('span', { class: 'chip chip-promo' }, 'PROMO') : null,
                c.source === 'manual' ? el('span', { class: 'chip chip-manual' }, 'MANUAL') : null,
                c.stock_ensamble_total === 0 ? el('span', { class: 'chip chip-danger' }, 'AGOTADO') : null,
              ),
              el('div', { class: 'sub' },
                ...[subcategoryLabel(state.taxonomy, c.subcategory), c.sku, ...specBadges(c)]
                  .flatMap((part, i) => (i ? [' · ', part] : [part]))),
            ),
            el('td', {}, c.brand),
            el('td', { class: 'col-cond' }, c.condition === 'usado' ? 'Usado' : 'Nuevo'),
            el('td', { class: 'num' },
              el('span', { class: 'strong' }, money(c.price)),
              el('span', { class: `chip chip-supplier supplier-${c.supplier}` }, supplierLabel(c.supplier)),
            ),
            el('td', { class: 'num strong' }, mxn(c.price_mxp.amount)),
            el('td', {}, inventoryBreakdown(c)),
            el('td', { class: 'col-actions' }, editButton(c)),
          ),
        ),
      ),
    );

    // Conteo y paginador arriba de la tabla; el aviso de siempre queda
    // también al final.
    const pager = el('div', { class: 'catalog-pager' },
      el('span', { class: 'muted' },
        total === 0
          ? 'Sin resultados'
          : `Mostrando ${desde + 1}–${desde + visibles.length} de ${total.toLocaleString('es-MX')}`),
      el('div', { class: 'pager-controls' },
        el('button', {
          class: 'btn btn-outline btn-sm',
          disabled: state.page === 0,
          onclick: () => {
            state.page -= 1;
            tableZone.replaceChildren(renderTable());
          },
        }, icon(ChevronLeft), ' Anterior'),
        el('span', { class: 'muted' }, `Página ${state.page + 1} de ${paginas.toLocaleString('es-MX')}`),
        el('button', {
          class: 'btn btn-outline btn-sm',
          disabled: state.page >= paginas - 1,
          onclick: () => {
            state.page += 1;
            tableZone.replaceChildren(renderTable());
          },
        }, 'Siguiente ', icon(ChevronRight)),
      ),
    );
    const info = el('p', { class: 'muted' },
      `Mostrando ${visibles.length} de ${total.toLocaleString('es-MX')} componentes.`);
    const wrap = el('div', { class: 'table-wrap' });
    wrap.replaceChildren(pager, table, info);
    return wrap;
  }

  function buildToolbar(): HTMLElement {
    const search = el('input', {
      class: 'input search',
      placeholder: 'Buscar por descripción, SKU o marca…',
      value: state.query,
    }) as HTMLInputElement;
    // Pausa al teclear (decisión I): 150 ms tras la última tecla. Sin el
    // onchange duplicado: input basta.
    let busquedaTimer: number | null = null;
    search.addEventListener('input', () => {
      if (busquedaTimer !== null) window.clearTimeout(busquedaTimer);
      busquedaTimer = window.setTimeout(() => {
        busquedaTimer = null;
        state.query = search.value;
        state.page = 0;
        tableZone.replaceChildren(renderTable());
      }, 150);
    });

    const kindSel = el('select', { class: 'input' },
      el('option', { value: '' }, 'Todos los armables'),
      ...PICKABLE_KINDS.map((k) => el('option', { value: k }, kindLabel(k))),
      // Los tipo «otro» no van en los slots del equipo (se venden sueltos o
      // como extras), pero tienen que poder editarse: una pieza mal
      // clasificada por el proveedor se corrige desde aquí.
      el('option', { value: 'other' }, 'Otros (accesorios y no ensamblables)'),
    ) as HTMLSelectElement;
    kindSel.value = state.filterKind;
    kindSel.addEventListener('change', () => {
      state.filterKind = kindSel.value;
      state.page = 0;
      tableZone.replaceChildren(renderTable());
    });

    // Categoría y subcategoría. Sin categoría elegida, la lista de
    // subcategorías trae todas, agrupadas por categoría.
    const tax = taxonomyFilters(state.taxonomy, {
      allCategories: 'Todas las categorías',
      allSubcategories: 'Todas',
      onChange: (category, subcategory) => {
        state.filterCategory = category;
        state.filterSubcategory = subcategory;
        state.page = 0;
        tableZone.replaceChildren(renderTable());
      },
    });
    // Si la vista se repinta con filtros puestos, los select los reflejan:
    // elegir la categoría reconstruye la lista de subcategorías.
    if (state.filterCategory !== '') {
      const subcategory = state.filterSubcategory;
      tax.category.value = state.filterCategory;
      tax.category.dispatchEvent(new Event('change'));
      state.filterSubcategory = subcategory;
      tax.subcategory.value = subcategory;
    }

    const clearSearch = el('button', { class: 'icon-btn', title: 'Limpiar búsqueda' }, icon(X));
    clearSearch.addEventListener('click', () => {
      if (busquedaTimer !== null) {
        window.clearTimeout(busquedaTimer);
        busquedaTimer = null;
      }
      state.query = '';
      state.page = 0;
      search.value = '';
      tableZone.replaceChildren(renderTable());
      search.focus();
    });

    const manualBtn = el('button', { class: 'btn btn-primary' },
      icon(Plus), 'Agregar producto (manual / PCH)');
    manualBtn.addEventListener('click', () => {
      openProductForm({
        title: 'Agregar producto',
        defaultSupplier: 'manual',
        onSaved: afterSaved,
      });
    });

    return el('div', { class: 'toolbar' }, search, clearSearch, kindSel, tax.category, tax.subcategory, manualBtn);
  }

  const tableZone = el('div');
  // Un solo pintado al abrir: la barra de filtros se pinta una vez y la
  // tabla llega con la taxonomía (el select de categoría la necesita para
  // sus opciones).
  const toolbar = buildToolbar();
  view.replaceChildren(toolbar, tableZone);
  api.catalogTaxonomy()
    .then((taxonomy) => {
      state.taxonomy = taxonomy;
      // Los selects de categoría/subcategoría se reconstruyen con opciones;
      // la tabla se pinta UNA vez.
      view.replaceChildren(buildToolbar(), tableZone);
      tableZone.replaceChildren(renderTable());
    })
    .catch(() => {
      // Sin taxonomía las etiquetas caen en «Sin clasificar»: la tabla
      // sigue pintiéndose una vez.
      tableZone.replaceChildren(renderTable());
    });
  return view;
}
