// Vista del catálogo: exploración, búsqueda, alta manual y edición.
import { api } from '../api';
import { categoryOf, subcategoryLabel, taxonomyFilters } from '../taxonomy';
import { openProductForm } from './product_form';
import { kindLabel, PICKABLE_KINDS } from '../meta';
import { ComponentDto, TaxonomyEntry } from '../types';
import { el, money, mxn } from '../ui';
import { Lock, Pencil, Plus, X, icon } from '../icons';

interface CatalogState {
  components: ComponentDto[];
  filterKind: string; // '' = todos los armables
  filterCategory: string; // '' = todas
  filterSubcategory: string; // '' = todas
  query: string;
  taxonomy: TaxonomyEntry[];
}

export function createCatalogView(
  components: ComponentDto[],
  /** Recarga la lista compartida IN-PLACE (misma referencia). */
  refresh: () => Promise<ComponentDto[]>,
): HTMLElement {
  const state: CatalogState = {
    components, filterKind: '', filterCategory: '', filterSubcategory: '', query: '', taxonomy: [],
  };

  const view = el('section', { class: 'view catalog-view' });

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
      return (
        c.sku.toUpperCase().includes(q) ||
        c.description.toUpperCase().includes(q) ||
        c.brand.toUpperCase().includes(q)
      );
    });
  }

  async function afterSaved() {
    await refresh();
    tableZone.replaceChildren(renderTable());
  }

  function editButton(c: ComponentDto): HTMLElement {
    const btn = el('button', { class: 'icon-btn', title: `Editar ${c.sku}` }, icon(Pencil));
    btn.addEventListener('click', () => {
      openProductForm({ initial: c, onSaved: afterSaved });
    });
    return btn;
  }

  function renderTable() {
    const rows = filtered();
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
        ...rows.slice(0, 400).map((c) =>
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
    const info = el('p', { class: 'muted' },
      `Mostrando ${Math.min(rows.length, 400)} de ${rows.length} componentes.`);
    const wrap = el('div', { class: 'table-wrap' });
    wrap.replaceChildren(table, info);
    return wrap;
  }

  function render() {
    const search = el('input', {
      class: 'input search',
      placeholder: 'Buscar por descripción, SKU o marca…',
      value: state.query,
      oninput: (e) => {
        state.query = (e.target as HTMLInputElement).value;
        tableZone.replaceChildren(renderTable());
      },
      onchange: (e) => {
        state.query = (e.target as HTMLInputElement).value;
        tableZone.replaceChildren(renderTable());
      },
    }) as HTMLInputElement;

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
      tableZone.replaceChildren(renderTable());
    }

    const clearSearch = el('button', { class: 'icon-btn', title: 'Limpiar búsqueda' }, icon(X));
    clearSearch.addEventListener('click', () => {
      state.query = '';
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

    tableZone.replaceChildren(renderTable());

    view.replaceChildren(
      el('div', { class: 'toolbar' }, search, clearSearch, kindSel, tax.category, tax.subcategory, manualBtn),
      tableZone,
    );
  }

  const tableZone = el('div');
  render();
  // La taxonomía llega del backend: hasta entonces los filtros de categoría
  // solo traen «Todas» y la etiqueta del renglón cae en «Sin clasificar».
  api.catalogTaxonomy()
    .then((taxonomy) => {
      state.taxonomy = taxonomy;
      render();
    })
    .catch(() => []);
  return view;
}
