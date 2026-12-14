// Vista de ensamble: constructor de equipos con validación en vivo.
import { api } from '../api';
import { SLOTS, SlotMeta, kindLabel } from '../meta';
import type { SlotId } from '../types';
import { categoryOf, subcategorySelect, taxonomyFilters } from '../taxonomy';
import { Assembly, AssemblyRefreshReport, AssemblySummary, AssemblyTick, ComponentDto, CostBreakdown, TaxonomyEntry, ValidationReport } from '../types';
import { aviso, closeModal, confirmar, el, etiquetaCotizacion, fechaCorta, modal, mxn, runBusy } from '../ui';
import { createQuoteList, EstadoCotizacion, QuoteRow } from './quote_list';
import {
  ArrowUpRight, ChartColumn, Check, ChevronLeft, ChevronRight, Cog, Copy, Globe,
  Minus, PenLine, Play, Plus, RefreshCw, Repeat, Trash, TriangleExclamationPoint, X, icon,
} from '../icons';
import { openProductForm } from './product_form';

export interface AssemblyViewDeps {
  components: ComponentDto[];
  refreshComponents: () => Promise<ComponentDto[]>;
  /** Recarga puntual de un solo renglón (alta manual desde el selector). */
  refreshComponent: (id: string) => Promise<void>;
  /** Notifica el ensamble seleccionado (para la vista de ganancias). */
  onSelected?: (asm: Assembly | null) => void;
  /** Se llama tras confirmar un ensamble (para saltar a Ganancias). */
  onConfirmed?: () => void;
  /** Cotización a mostrar al montar la vista. La vista se recrea en cada
   * cambio de sección: sin esto se volvería a elegir la primera. */
  initialAssemblyId?: string | null;
}

export function createAssemblyView(deps: AssemblyViewDeps): HTMLElement {
  const view = el('section', { class: 'view assembly-view' });
  let assemblies: AssemblySummary[] = [];
  let current: Assembly | null = null;
  let report: ValidationReport | null = null;
  let cost: CostBreakdown | null = null;
  // Mapa id→componente del render en curso: construirlo una vez por
  // render en vez de uno por slot (el catálogo puede tener miles de SKUs).
  let idMap: Map<string, ComponentDto> | null = null;

  const byId = () => {
    const map = new Map<string, ComponentDto>();
    for (const c of deps.components) map.set(c.id, c);
    return map;
  };

  /** Hora local HH:MM desde una marca de tiempo ISO (para «lista del día
   *  ya cargada (HH:MM)»). */
  const fmtHoraLocal = (iso: string): string => {
    const d = new Date(iso);
    return `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`;
  };

  // Número de secuencia (decisión H): si dos lecturas se pisan (p. ej. el
  // usuario cambia de cotización mientras llega una respuesta), gana la
  // última que se PIDIÓ, no la última que llegó.
  let secuencia = 0;

  async function loadAssemblies(selectId?: string) {
    const n = ++secuencia;
    // Archivadas incluidas: las pestañas las cuentan y muestran.
    const list = await api.listAssemblies(true);
    if (n !== secuencia) return;
    assemblies = list;
    // Decisión O: sin objetivo, se elige la primera no archivada.
    const target =
      (selectId && assemblies.find((a) => a.id === selectId)) ||
      assemblies.find((a) => !a.archived_at) ||
      assemblies[0];
    if (target) {
      await select(target.id);
    } else {
      current = null;
      report = null;
      cost = null;
      // Sin cotizaciones (p. ej. se borró la última): las vistas del flujo
      // no deben seguir mostrando la eliminada.
      deps.onSelected?.(null);
      render();
    }
  }

  async function select(id: string) {
    const n = ++secuencia;
    // Un solo viaje: cotización + validación + costo + lista.
    const tick = await api.assemblyTick(id);
    if (n !== secuencia) return;
    assemblies = tick.summaries;
    current = tick.assembly;
    report = tick.report;
    cost = tick.cost;
    deps.onSelected?.(current);
    render();
  }

  async function mutate(p: Promise<unknown>, assemblyId?: string) {
    try {
      await p;
    } catch (e) {
      // P. ej. "Sin existencia para ensamble": se muestra y se recarga el
      // ensamble igual, por si el catálogo cambió debajo.
      const banner = el('p', { class: 'form-error confirm-msg' }, String(e));
      view.prepend(banner);
      window.setTimeout(() => banner.remove(), 6000);
    }
    const id = assemblyId ?? current?.id;
    if (!id) {
      await loadAssemblies();
      return;
    }
    // Un solo viaje en lugar de list → get → validate → cost: cada clic
    // repinta tras una ida y vuelta.
    const n = ++secuencia;
    let tick: AssemblyTick;
    try {
      tick = await api.assemblyTick(id);
    } catch (e) {
      aviso(`No se pudo validar la cotización: ${String(e)}`, 'error');
      // Raro (solo esta vista borra ensambles y no vía mutate): mismo
      // manejo que loadAssemblies — busca el objetivo o toma el primero.
      await loadAssemblies(id);
      return;
    }
    if (n !== secuencia) return;
    assemblies = tick.summaries;
    current = tick.assembly;
    report = tick.report;
    cost = tick.cost;
    deps.onSelected?.(current);
    render();
  }

  /** Aplica la cantidad EN LOCAL antes de que responda el servidor: con
   *  dos clics rápidos el segundo ve la cantidad del primero (suman dos) y
   *  un + seguido de − no borra la partida. El tick que llega corrige. */
  function aplicarCantidadLocal(slotId: SlotId, componentId: string, qty: number) {
    if (!current) return;
    const list = current.slots[slotId];
    const it = list?.find((i) => i.component_id === componentId);
    if (!it) return;
    if (qty <= 0) {
      const idx = list!.indexOf(it);
      list!.splice(idx, 1);
      if (list!.length === 0) delete current.slots[slotId];
    } else {
      it.quantity = qty;
    }
  }

  /** Existencia que rige el renglón según el slot: 'ensamble' = oferta
   *  fijada o suma de ofertas; 'individual' (extras) = se vende, no se arma. */
  function availableFor(
    c: ComponentDto | undefined,
    rule: SlotMeta['stock'],
    supplier?: string | null,
  ): number {
    if (!c) return 0;
    if (rule === 'individual') return c.stock_individual_total;
    if (supplier) {
      // Con más de una oferta viene el desglose; con una sola se deduce de
      // `c.supplier` y los totales (decisión L).
      if (c.offers && c.offers.length > 0) {
        return c.offers.find((o) => o.supplier === supplier)?.stock_ensamble ?? 0;
      }
      return c.supplier === supplier ? c.stock_ensamble_total : 0;
    }
    return c.stock_ensamble_total;
  }

  // ------------------------------------------------------------------
  // Selector de componentes (modal) para un slot
  // ------------------------------------------------------------------
  async function openPicker(slot: SlotMeta) {
    const esExtra = slot.id === 'extra';
    const search = el('input', {
      class: 'input search',
      placeholder: esExtra ? 'Buscar en todo el catálogo…' : `Buscar en ${slot.label.toLowerCase()}…`,
    }) as HTMLInputElement;

    // Filtro por marca (catálogo de marcas de la base) y taxonomía para
    // los filtros de subcategoría.
    const [filters, taxonomy] = await Promise.all([
      api.catalogFilters().catch(() => ({ brands: [] as string[], departments: [] as string[] })),
      api.catalogTaxonomy().catch(() => [] as TaxonomyEntry[]),
    ]);
    const brandSel = el('select', { class: 'input' },
      el('option', { value: '' }, 'Todas las marcas'),
      ...filters.brands.map((b) => el('option', { value: b }, b)),
    ) as HTMLSelectElement;
    let brandFilter = '';
    brandSel.addEventListener('change', () => {
      brandFilter = brandSel.value;
      page = 1;
      drawList();
    });

    // Slots de equipo: filtro por subcategoría, solo las que son del tipo
    // del slot.
    let subcategoryFilter = '';
    const subcategorySel = !esExtra
      ? subcategorySelect(
          taxonomy,
          { value: '', label: 'Todas' },
          (s) => s.kind !== null && slot.kinds.includes(s.kind),
        )
      : null;
    subcategorySel?.addEventListener('change', () => {
      subcategoryFilter = subcategorySel.value;
      page = 1;
      drawList();
    });

    // Extras: su lista abarca todo el catálogo y allí conviven varios tipos
    // de producto, así que se filtra por categoría y subcategoría.
    let extraCategory = '';
    let extraSubcategory = '';
    const extraTax = esExtra
      ? taxonomyFilters(taxonomy, {
          allCategories: 'Todas las categorías',
          allSubcategories: 'Todas',
          onChange: (category, subcategory) => {
            extraCategory = category;
            extraSubcategory = subcategory;
            page = 1;
            drawList();
          },
        })
      : null;

    const list = el('div', { class: 'picker-list' });
    // Orden por defecto: precio de menor a mayor (en MXN para comparar
    // entre monedas). Las SODIMM son para laptop: se excluyen de los slots
    // de equipo (como extra sí pueden venderse).
    const comps = deps.components
      .filter((c) => slot.kinds.includes(c.kind as never))
      .filter((c) => esExtra || !(c.kind === 'ram' && c.specs?.ram_form === 'SODIMM'))
      .sort((a, b) => parseFloat(a.price_mxp.amount) - parseFloat(b.price_mxp.amount));

    // Paginación del picker: 20 renglones por página.
    const PAGE_SIZE = 20;
    let page = 1; // página actual; cualquier cambio de filtro regresa a la 1

    // Un componente no puede usarse en ensamble si su mejor oferta es
    // SOLO-CD o si se quedó sin existencia. Los extras se VENDEN: solo
    // importa la existencia de venta (sin regla de solo-CD).
    function blockedForAssembly(c: ComponentDto): 'cd' | 'stock' | null {
      if (slot.stock === 'individual') {
        return c.stock_individual_total <= 0 ? 'stock' : null;
      }
      if (c.cd_only_best === true) return 'cd';
      if (c.stock_ensamble_total <= 0) return 'stock';
      return null;
    }

    // Modo reemplazo: el slot ya contiene un componente que dejó de poder
    // usarse (p. ej. una carga de inventario o la renovación lo agotó o lo
    // volvió SOLO-CD). Se fija arriba como referencia "a reemplazar" y los
    // candidatos se ordenan por cercanía de precio para facilitar elegir
    // el sustituto.
    let toReplace: ComponentDto | null = null;
    let replaceQty = 1;
    let replaceSupplier: string | null = null;
    if (current && !esExtra) {
      for (const it of current.slots[slot.id] ?? []) {
        const c = deps.components.find((x) => x.id === it.component_id);
        if (c && blockedForAssembly(c)) {
          toReplace = c;
          replaceQty = it.quantity;
          replaceSupplier = it.supplier ?? null;
          break;
        }
      }
    }
    const replaceBanner = toReplace
      ? el('p', { class: 'replace-banner' },
          icon(Repeat),
          ` “${toReplace.description}” ya no puede usarse en ensamble. ` +
          'La lista muestra solo componentes utilizables, ordenados por cercanía de precio.')
      : null;

    /** Pone `c` en el slot. En modo reemplazo es un intercambio: conserva
     * la cantidad del componente a reemplazar (limitada a la existencia del
     * sustituto) y retira el viejo solo después de agregar el nuevo, así un
     * fallo al agregar (p. ej. sin existencia) deja el ensamble intacto. */
    async function choose(c: ComponentDto, supplier?: string) {
      if (!current) return;
      const asmId = current.id;
      const old = toReplace;
      const qty = old ? Math.max(1, Math.min(replaceQty, availableFor(c, slot.stock, supplier))) : 1;
      await mutate((async () => {
        await api.setAssemblyItem(asmId, slot.id, c.id, qty, supplier);
        if (old) await api.setAssemblyItem(asmId, slot.id, old.id, 0, replaceSupplier);
      })());
      closeModal();
    }

    function drawList() {
      const q = search.value.trim().toUpperCase();
      const rows = comps.filter(
        (c) =>
          (!q ||
            c.description.toUpperCase().includes(q) ||
            c.sku.toUpperCase().includes(q) ||
            c.brand.toUpperCase().includes(q)) &&
          (brandFilter === '' || c.brand === brandFilter) &&
          (subcategoryFilter === '' || c.subcategory === subcategoryFilter) &&
          (extraCategory === '' || categoryOf(taxonomy, c.subcategory) === extraCategory) &&
          (extraSubcategory === '' || c.subcategory === extraSubcategory) &&
          // Se ocultan los no seleccionables (sin existencia, o SOLO-CD en
          // slots de equipo): la lista solo ofrece componentes utilizables.
          !blockedForAssembly(c),
      );
      // En modo reemplazo los candidatos se ordenan por cercanía de precio
      // al componente a reemplazar (en MXN para comparar entre monedas).
      if (toReplace) {
        const base = parseFloat(toReplace.price_mxp.amount);
        rows.sort(
          (a, b) =>
            Math.abs(parseFloat(a.price_mxp.amount) - base) -
            Math.abs(parseFloat(b.price_mxp.amount) - base),
        );
      }
      // Paginación: 20 renglones por página (antes la lista se cortaba en 60).
      const pages = Math.max(1, Math.ceil(rows.length / PAGE_SIZE));
      if (page > pages) page = pages;
      const pageRows = rows.slice((page - 1) * PAGE_SIZE, page * PAGE_SIZE);
      const children: HTMLElement[] = [];
      if (toReplace) children.push(replaceSourceRow(toReplace));
      children.push(...pageRows.map(rowFor));
      if (!rows.length) {
        children.push(el('p', { class: 'muted' }, 'Sin resultados.'));
      } else if (pages > 1) {
        children.push(pagerEl(rows.length, pages));
      }
      list.replaceChildren(...children);
    }

    /** Renglón del componente a reemplazar: solo informativo, no clicable. */
    function replaceSourceRow(c: ComponentDto): HTMLElement {
      const motivo = blockedForAssembly(c) === 'cd'
        ? 'sus ofertas quedaron SOLO-CD (no aptas para ensamble)'
        : 'se quedó sin existencia para ensamble';
      const row = el('div', { class: 'picker-row picker-replace-src' },
        el('div', { class: 'picker-desc' },
          el('div', { class: 'desc' }, c.description),
          el('div', { class: 'sub' },
            [c.sku, c.brand, kindLabel(c.kind), c.condition === 'usado' ? 'USADO' : null]
              .filter(Boolean)
              .join(' · ')),
          el('div', { class: 'replace-note' },
            icon(TriangleExclamationPoint, 12), ` Componente a reemplazar: ${motivo}.`),
        ),
        el('div', { class: 'picker-side' },
          el('div', { class: 'strong' }, mxn(c.price_mxp.amount)),
          el('span', { class: 'chip chip-danger' }, 'A REEMPLAZAR'),
        ),
      );
      row.addEventListener('click', (e) => e.stopPropagation());
      return row;
    }

    /** Controles de paginación (solo cuando hay más de una página). */
    function pagerEl(total: number, pages: number): HTMLElement {
      const prev = el('button', {
        class: 'icon-btn', title: 'Página anterior', disabled: page <= 1,
      }, icon(ChevronLeft));
      const next = el('button', {
        class: 'icon-btn', title: 'Página siguiente', disabled: page >= pages,
      }, icon(ChevronRight));
      prev.addEventListener('click', () => {
        if (page > 1) { page--; drawList(); list.scrollTop = 0; }
      });
      next.addEventListener('click', () => {
        if (page < pages) { page++; drawList(); list.scrollTop = 0; }
      });
      return el('div', { class: 'picker-pager' },
        prev,
        el('span', { class: 'muted' },
          `Página ${page} de ${pages} · ${total} resultado${total === 1 ? '' : 's'}`),
        next);
    }

    /** Renglón seleccionable de un componente del catálogo. En extras
     *  siempre va la mejor oferta: sin «Ver otros proveedores». */
    function rowFor(c: ComponentDto) {
      const item = existingQty(c.id);
      const supplierChip = el('span', { class: `chip chip-supplier supplier-${c.supplier || 'arroba'}` },
        c.supplier === 'cva' ? 'CVA' : c.supplier === 'arroba' ? '@' : (c.supplier || 'manual').toUpperCase());
      const others = esExtra ? [] : (c.offers ?? []).filter((o) => o.supplier !== c.supplier);
      const chosenSupplier = item?.supplier ?? null;

      const offerLines = esExtra
        ? []
        : (c.offers ?? []).map((o) => {
          const oLabel = o.supplier === 'cva' ? 'CVA' : o.supplier === 'arroba' ? '@' : o.supplier.toUpperCase();
          const elegido = chosenSupplier ? chosenSupplier === o.supplier : c.supplier === o.supplier;
          const usable = !(o.cd_only && o.stock_ensamble === 0) && o.stock_ensamble > 0;
          const useBtn = usable
            ? el('button', { class: 'btn btn-sm btn-outline offer-use' },
                elegido ? icon(Check) : null, elegido ? 'Usando' : 'Usar este')
            : el('span', { class: 'chip chip-danger' }, o.stock_ensamble === 0 ? 'sin existencia' : 'solo CD');
          if (usable && current) {
            useBtn.addEventListener('click', async (e) => {
              e.stopPropagation();
              await choose(c, o.supplier);
            });
          }
          return el('div', { class: 'offer-line' },
            el('span', { class: `chip chip-supplier supplier-${o.supplier}` }, oLabel),
            el('span', { class: 'strong' }, mxn(o.price.amount)),
            el('span', { class: 'sub' }, o.stock_label ?? ''),
            useBtn);
        });

      const row = el('div', { class: `picker-row${item ? ' picked' : ''}` },
        el('div', { class: 'picker-desc' },
          el('div', { class: 'desc' }, c.description),
          el('div', { class: 'sub' },
            [c.sku, c.brand, kindLabel(c.kind), c.condition === 'usado' ? 'USADO' : null,
             esExtra
               ? `disponible venta: ${c.stock_individual_total}`
               : `disponible ensamble: ${c.stock_ensamble_total}`]
              .filter(Boolean)
              .join(' · ')),
          // Opción de ver/cambiar proveedores aunque otro sea más barato
          others.length > 0
            ? el('button', { class: 'btn btn-sm btn-outline offer-toggle' },
                `Ver otros proveedores (${others.length})`)
            : null,
          el('div', { class: 'offers-box hidden' }, ...offerLines),
        ),
        el('div', { class: 'picker-side' },
          el('div', { class: 'strong' }, mxn(c.price_mxp.amount), supplierChip),
          el('div', { class: 'sub' }, money0(c)),
          item
            ? el('button', { class: 'btn btn-ghost btn-sm' }, esExtra ? `En extras (${item.qty})` : `En ensamble (${item.qty})`)
            : null,
        ),
      );
      // Toggle de ofertas de otros proveedores
      const toggle = row.querySelector('.offer-toggle');
      if (toggle) {
        toggle.addEventListener('click', (e) => {
          e.stopPropagation();
          row.querySelector('.offers-box')?.classList.toggle('hidden');
        });
      }
      // Clic: agrega el componente (o lo intercambia en modo reemplazo);
      // si ya está en el ensamble, lo quita.
      row.addEventListener('click', async () => {
        if (!current) return;
        if (existingQty(c.id)) {
          await mutate(api.setAssemblyItem(current.id, slot.id, c.id, 0));
          closeModal();
        } else {
          await choose(c);
        }
      });
      return row;
    }

    function existingQty(id: string): { qty: number; supplier?: string | null } | null {
      if (!current) return null;
      const items = current.slots[slot.id] ?? [];
      const it = items.find((i) => i.component_id === id);
      return it ? { qty: it.quantity, supplier: it.supplier ?? null } : null;
    }

    function money0(c: ComponentDto): string {
      return c.price.currency === 'USD' ? `US$${c.price.amount}` : '';
    }

    // Cualquier cambio de filtro regresa a la página 1.
    const resetPageAndDraw = () => {
      page = 1;
      drawList();
    };
    // Botón para limpiar la búsqueda: algunos entornos no disparan 'input'
    // al vaciar el campo, y el usuario necesita volver a la lista completa.
    const clearBtn = el('button', { class: 'icon-btn', title: 'Limpiar búsqueda' }, icon(X));
    clearBtn.addEventListener('click', () => {
      search.value = '';
      resetPageAndDraw();
      search.focus();
    });
    // Debounce: repintar la lista 120 ms tras la última tecla en vez de en
    // cada pulsación (el filtro barre todo el catálogo del slot).
    let searchDebounce = 0;
    const resetDebounced = () => {
      window.clearTimeout(searchDebounce);
      searchDebounce = window.setTimeout(resetPageAndDraw, 120);
    };
    search.addEventListener('input', resetDebounced);
    search.addEventListener('change', resetPageAndDraw);

    // Alta de productos desde el propio picker (p. ej. captura manual de
    // proveedores sin Excel como PCH). Al guardar se auto-selecciona.
    const addNewBtn = el('button', { class: 'btn btn-outline' },
      icon(Plus), esExtra ? 'Agregar producto nuevo' : `Agregar ${slot.label.toLowerCase()} nuevo`);
    addNewBtn.addEventListener('click', () => {
      openProductForm({
        title: esExtra ? 'Agregar producto nuevo' : `Agregar ${slot.label.toLowerCase()} nuevo`,
        fixedKinds: slot.kinds,
        defaultKind: esExtra ? 'other' : slot.kinds[0],
        ...(esExtra ? {} : { defaultSupplier: 'pch' }),
        onSaved: async (dto) => {
          await deps.refreshComponent(dto.id);
          if (current) {
            // El extra siempre usa la mejor oferta: sin proveedor.
            await mutate(api.setAssemblyItem(current.id, slot.id, dto.id, 1, esExtra ? undefined : dto.supplier));
          }
        },
      });
    });

    drawList();
    modal(
      esExtra ? 'Agregar extra' : `Elegir ${slot.label.toLowerCase()}`,
      el('div', {},
        el('div', { class: 'picker-search' }, search, clearBtn),
        el('div', { class: 'toolbar' }, el('span', { class: 'muted' }, 'Marca:'), brandSel),
        subcategorySel
          ? el('div', { class: 'toolbar' }, el('span', { class: 'muted' }, 'Subcategoría:'), subcategorySel)
          : null,
        extraTax
          ? el('div', { class: 'toolbar' },
              el('span', { class: 'muted' }, 'Categoría:'), extraTax.category,
              el('span', { class: 'muted' }, 'Subcategoría:'), extraTax.subcategory)
          : null,
        el('div', { class: 'toolbar' }, addNewBtn),
        replaceBanner,
        list),
    );
  }

  // ------------------------------------------------------------------
  // Render
  // ------------------------------------------------------------------
  function renderSlot(slot: SlotMeta) {
    const items = current?.slots[slot.id] ?? [];
    const map = idMap ?? byId();
    const filled = items.length > 0;

    const body = el('div', { class: 'slot-items' });
    for (const item of items) {
      const c = map.get(item.component_id);
      const available = availableFor(c, slot.stock, item.supplier);
      const outOfStock = item.quantity > available;
      const qtyControls = slot.multiple
        ? [
            el('button', { class: 'icon-btn', title: 'Quitar una unidad' }, icon(Minus)),
            el('button', {
              class: 'icon-btn',
              title: item.quantity >= available ? `Sin más existencia (disponible ${available})` : 'Agregar una unidad',
              disabled: item.quantity >= available,
            }, icon(Plus)),
          ]
        : [];
      if (slot.multiple) {
        // La siguiente cantidad se lee de `current` AL HACER CLIC (con la
        // parte optimista ya aplicada), no de la copia capturada al pintar.
        const qtyAhora = () =>
          current?.slots[slot.id]?.find((i) => i.component_id === item.component_id)?.quantity
            ?? item.quantity;
        qtyControls[0].addEventListener('click', () => {
          if (!current) return;
          const next = qtyAhora() - 1;
          aplicarCantidadLocal(slot.id, item.component_id, next);
          mutate(api.setAssemblyItem(current.id, slot.id, item.component_id, next, item.supplier));
        });
        qtyControls[1].addEventListener('click', () => {
          if (!current) return;
          const next = qtyAhora() + 1;
          aplicarCantidadLocal(slot.id, item.component_id, next);
          mutate(api.setAssemblyItem(current.id, slot.id, item.component_id, next, item.supplier));
        });
      }
      const removeBtn = el('button', { class: 'icon-btn', title: 'Quitar' }, icon(X));
      removeBtn.addEventListener('click', () =>
        current && mutate(api.setAssemblyItem(current.id, slot.id, item.component_id, 0, item.supplier)),
      );

      body.append(
        el('div', { class: `slot-item${outOfStock ? ' out-of-stock' : ''}` },
          el('div', { class: 'slot-item-info' },
            el('div', { class: 'desc', title: c?.description },
              c ? c.description : `Componente eliminado (${item.component_id.slice(0, 8)}…)`,
              outOfStock
                ? el('span', { class: 'chip chip-danger' },
                    available === 0 ? 'SIN EXISTENCIA' : `SOLO ${available} DISPONIBLE${available === 1 ? '' : 'S'}`)
                : null,
            ),
            c
              ? el('div', { class: 'sub' },
                  // En extras conviven varios tipos: cada partida luce el suyo.
                  ...(slot.id === 'extra'
                    ? [el('span', { class: `chip chip-${c.kind}` }, kindLabel(c.kind)), ' ']
                    : []),
                  [c.sku, c.brand, mxn(c.price_mxp.amount),
                   item.supplier ? `proveedor ${item.supplier}` : null,
                   item.used ? 'USADO / REACONDICIONADO' : null,
                   `disponible ${available}`]
                    .filter(Boolean).join(' · '))
              : null,
          ),
          el('div', { class: 'slot-item-actions' },
            // Marca de usado / reacondicionado de ESTA partida: la hoja de
            // cotización la imprime con su garantía de 6 meses.
            el('button', {
              class: `chip chip-used${item.used ? ' on' : ''}`,
              title: item.used
                ? 'Quitar la marca de usado / reacondicionado'
                : 'Marcar como usado o reacondicionado',
              onclick: () =>
                current && mutate(api.setAssemblyItemUsed(current.id, slot.id, item.component_id, !item.used)),
            }, 'USADO'),
            // En slots unitarios la cantidad siempre es 1: el badge sobra.
            slot.multiple || item.quantity !== 1
              ? el('span', { class: 'qty' }, `×${item.quantity}`)
              : null,
            ...qtyControls,
            removeBtn,
          ),
        ),
      );
    }
    if (!filled) {
      body.append(
        el('div', { class: 'slot-empty' },
          slot.required ? 'Obligatorio' : 'Opcional',
          slot.note ? el('span', { class: 'sub' }, ` — ${slot.note}`) : null,
        ),
      );
    }

    // Estado especial del slot PSU cuando el gabinete cubre la fuente
    let psuNote: HTMLElement | null = null;
    if (slot.id === 'psu' && report && report.psu.kind === 'included_in_case') {
      psuNote = el('div', { class: 'slot-note ok' },
        `Cubierta por la fuente del gabinete: ${report.psu.detail}`);
    } else if (slot.id === 'psu' && report && report.psu.kind === 'missing') {
      psuNote = el('div', { class: 'slot-note bad' },
        'Falta fuente: agrega una dedicada o elige un gabinete que incluya una.');
    }

    const addBtn = el('button', { class: 'btn btn-sm btn-outline' },
      icon(Plus), slot.id === 'extra' ? 'Agregar extra' : 'Agregar');
    addBtn.addEventListener('click', () => current && openPicker(slot));

    let clearBtn: HTMLElement | null = null;
    if (filled) {
      clearBtn = el('button', {
        class: 'icon-btn',
        title: slot.id === 'extra' ? 'Quitar todos los extras' : 'Vaciar slot',
      }, icon(Trash));
      clearBtn.addEventListener('click', () =>
        current && mutate(api.clearAssemblySlot(current.id, slot.id)),
      );
    }

    // El slot PSU está "cubierto" también cuando la fuente viene del gabinete.
    const covered =
      slot.id === 'psu'
        ? report
          ? report.psu.kind !== 'missing'
          : filled
        : filled;

    return el('div', { class: `slot${covered ? ' filled' : ''}` },
      el('div', { class: 'slot-head' },
        el('h4', {},
          slot.label,
          slot.required
            ? (covered
                ? el('span', { class: 'chip chip-ok' }, icon(Check, 12), ' cubierto')
                : el('span', { class: 'chip chip-req' }, 'obligatorio'))
            : el('span', { class: 'chip chip-opt' }, 'opcional'),
        ),
        clearBtn,
        addBtn,
      ),
      psuNote,
      body,
    );
  }

  function renderValidation() {
    if (!report) {
      return el('div', { class: 'panel-muted' }, 'Crea un ensamble para validar.');
    }
    const badge = el('span', {
      class: `chip ${report.is_valid ? 'chip-ok' : 'chip-bad'}`,
    }, icon(report.is_valid ? Check : X, 12), report.is_valid ? ' Equipo completo' : ' Incompleto');

    // El aviso "fuente cubierta por gabinete" ya se muestra como nota verde
    // en el slot y en la fila de cobertura: no repetirlo una tercera vez.
    const issueNodes = report.issues
      .filter((i) => i.code !== 'psu_from_case')
      .map((i) =>
      el('div', { class: `issue issue-${i.severity}` },
        el('span', { class: 'issue-dot' }),
        i.message,
      ),
    );

    const coverage = (title: string, text: string) =>
      el('div', { class: 'coverage' },
        el('span', { class: 'muted' }, title),
        el('span', {}, text),
      );

    const psuText =
      report.psu.kind === 'dedicated'
        ? 'Fuente dedicada'
        : report.psu.detail ?? 'Sin fuente';
    const coolText = report.cooling.detail ?? 'Sin enfriamiento';

    return el('div', { class: 'validation-panel' },
      el('h3', {}, 'Validación ', badge),
      coverage('Fuente de poder', psuText),
      coverage('Enfriamiento', coolText),
      issueNodes.length
        ? el('div', { class: 'issues' }, ...issueNodes)
        : el('p', { class: 'muted' }, 'Sin observaciones: el equipo cumple los mínimos.'),
    );
  }

  const STATUS_LABELS: Record<string, string> = {
    vigente: 'Vigente',
    en_fabricacion: 'En fabricación',
    caducada: 'Caducada',
  };

  /** Filas para la lista con pestañas: título con la regla de la decisión C
   *  (cliente, o la referencia si no tiene), subtítulo con ref./atiende. */
  function filasLista(): QuoteRow[] {
    const hoy = Date.now();
    return assemblies.map((a) => {
      const estado: EstadoCotizacion = a.archived_at
        ? 'archivada'
        : a.status === 'caducada'
          ? 'caducada'
          : a.status === 'en_fabricacion'
            ? 'fabricacion'
            : 'vigente';
      const titulo = a.client_name?.trim() ? a.client_name : a.name || 'Sin título';
      const partes: string[] = [];
      if (a.client_name?.trim()) partes.push(`Ref. «${a.name}»`);
      if (a.attended_by?.trim()) partes.push(`Atiende: ${a.attended_by}`);
      const subtitulo = partes.length > 0 ? partes.join(' · ') : null;
      let detalle: string;
      if (estado === 'archivada') {
        detalle = `Archivada el ${fechaCorta(a.archived_at!)}`;
      } else if (estado === 'caducada') {
        const dias = Math.max(0, Math.round((hoy - new Date(a.expiry_date).getTime()) / 86400000));
        detalle = `Vencida el ${fechaCorta(a.expiry_date)} · hace ${dias} día${dias === 1 ? '' : 's'}`;
      } else if (estado === 'fabricacion') {
        detalle = `En fabricación · vence el ${fechaCorta(a.expiry_date)}`;
      } else {
        detalle = `Vigente · vence el ${fechaCorta(a.expiry_date)}`;
      }
      return {
        id: a.id,
        folio: a.quote_number,
        tipo: a.quote_type,
        titulo,
        subtitulo,
        estado,
        detalle,
        acciones: accionesDe({ id: a.id, folio: a.quote_number, tipo: a.quote_type, titulo, subtitulo, estado, detalle }),
      } satisfies QuoteRow;
    });
  }

  /** Acciones por renglón según la pestaña (tarea 5): Vencidas —Nueva desde
   *  aquí y Archivar—; Archivadas —Restaurar y Eliminar—. */
  function accionesDe(row: QuoteRow): QuoteRow['acciones'] {
    if (row.estado === 'caducada') {
      return [
        { texto: 'Nueva desde aquí', alHacerClic: async () => { const copy = await api.duplicateAssembly(row.id); await loadAssemblies(copy.id); } },
        { texto: 'Archivar', alHacerClic: async () => { await api.archiveAssembly(row.id, true); await loadAssemblies(mantenerSeleccion()); } },
      ];
    }
    if (row.estado === 'archivada') {
      return [
        { texto: 'Restaurar', alHacerClic: async () => { await api.archiveAssembly(row.id, false); await loadAssemblies(row.id); } },
        { texto: 'Eliminar', peligro: true, alHacerClic: async () => {
            const ok = await confirmar({
              titulo: '¿Eliminar esta cotización?',
              detalle: `${row.folio ? `#${row.folio} · ` : ''}${row.titulo}${current && current.id === row.id ? ` · creada el ${fechaCorta(current.created_at)}` : ''}`,
              aviso: 'Se borra la cotización con sus componentes y ya no se puede recuperar. Si solo quieres quitarla de la lista, archívala: se puede restaurar.',
              accion: 'Eliminar cotización',
            });
            if (!ok) return;
            try { await api.deleteAssembly(row.id); } catch (e) { avisar(String(e)); }
            await loadAssemblies(mantenerSeleccion());
          } },
      ];
    }
    return undefined;
  }

  /** Tras borrar, la selección pasa a la primera cotización no archivada. */
  function mantenerSeleccion(): string | undefined {
    if (current && !current.archived_at) return current.id;
    return undefined;
  }

  /** El componente vive FUERA del repintado de la vista (decisión 7):
   *  se crea una vez y se repinta con las filas nuevas. */
  const lista = createQuoteList({
    rows: [],
    selectedId: null,
    tabs: ['vigentes', 'vencidas', 'archivadas'],
    onSelect: (id) => { void select(id); },
    onNueva: () => abrirModalNuevaCotizacion(),
    onArchivarVencidas: (n) => {
      void (async () => {
        const ok = await confirmar({
          titulo: '¿Archivar todas las vencidas?',
          detalle: `Se archivarán ${n} cotización(es) personalizada(s) vencida(s).`,
          aviso: 'Las plantillas vencidas no se tocan: se renuevan con «Actualizar». Archivar no borra nada: se pueden restaurar.',
          accion: `Archivar ${n}`,
        });
        if (!ok) return;
        const m = await api.archiveExpiredAssemblies();
        avisar(`Archivadas ${m} cotización(es) vencida(s).`, 'ok');
        await loadAssemblies(mantenerSeleccion());
      })();
    },
  });

  /** Aviso flotante con el manejo de errores de las acciones de la lista. */
  function avisar(texto: string, tipo: 'error' | 'ok' = 'error') {
    const banner = el('p', { class: `form-error confirm-msg${tipo === 'ok' ? ' ok-note' : ''}` }, texto);
    view.prepend(banner);
    window.setTimeout(() => banner.remove(), 5000);
  }

  /** Advertencia de productos PCH cuando el ensamble está en fabricación:
   * la existencia de PCH no se valida por sistema (captura a mano, sin
   * Excel), así que hay que verificarla manualmente. */
  function renderPchWarning() {
    if (!current) return null;
    const map = idMap ?? byId();
    const pchItems: { description: string; sku: string }[] = [];
    for (const items of Object.values(current.slots)) {
      for (const item of items ?? []) {
        const c = map.get(item.component_id);
        if (c && c.supplier === 'pch') {
          pchItems.push({ description: c.description, sku: c.sku });
        }
      }
    }
    if (pchItems.length === 0) return null;
    const lineas = pchItems.map((p) =>
      el('div', { class: 'pch-line' },
        el('strong', {}, p.description),
        el('span', {}, ` — Con SKU: ${p.sku} — Por favor verifica existencia`)),
    );
    return el('div', { class: 'pch-banner', role: 'alert' },
      el('strong', {}, icon(TriangleExclamationPoint), ' Advertencia'),
      el('div', {},
        el('span', {},
          'Este ensamble tiene el siguiente producto de PCH: '),
        ...lineas),
    );
  }

  function renderTypeBanner() {
    if (!current) return null;
    const isPre = current.quote_type === 'preensamble';
    const chips: (Node | string)[] = [];
    const summary = assemblies.find((a) => a.id === current!.id);
    if (summary) {
      chips.push(el('span', { class: `status-chip status-${summary.status}` },
        STATUS_LABELS[summary.status]));
      chips.push(el('span', { class: 'banner-meta' }, `vence el ${fechaCorta(summary.expiry_date)}`));
      if (summary.quote_number) {
        chips.push(el('span', { class: 'banner-meta' }, `folio #${summary.quote_number}`));
      }
      if (summary.archived_at) {
        chips.push(el('span', { class: 'banner-meta' }, `Archivada el ${fechaCorta(summary.archived_at)}`));
      }
    }
    if (current.based_on) {
      chips.push(el('span', { class: 'banner-meta based-on' },
        icon(ArrowUpRight, 12), ` basada en: ${current.based_on}`));
    }
    return el('div', { class: `type-banner type-${current.quote_type}` },
      el('span', { class: 'type-chip' }, isPre ? 'PREENSAMBLE' : 'PERSONALIZADO'),
      el('span', { class: 'banner-name' }, etiquetaCotizacion(current)),
      ...chips,
      el('span', { class: 'banner-hint' },
        isPre
          ? 'plantilla para uno o varios clientes'
          : current.based_on
            ? 'cotización única generada desde una cotización'
            : 'cotización única'),
    );
  }

  // ------------------------------------------------------------------
  // Actualizar cotización: renovación (solo preensambles) + refresh CVA/arroba/PCH
  // ------------------------------------------------------------------
  async function openRefreshWizard() {
    if (!current) return;
    // ¿Ya se cargó hoy la lista de arroba? Si sí, el asistente NO vuelve a
    // pedir el XLSX: se usa la lista ya cargada.
    const status = await api.listLoadStatus();
    const arrobaAlDia = status.arroba_loaded_today;
    const horaArroba = status.arroba_loaded_at ? fmtHoraLocal(status.arroba_loaded_at) : '';
    const map = byId();
    const buckets: { cva: string[]; arroba: string[]; pch: { desc: string; sku: string }[] } = {
      cva: [], arroba: [], pch: [],
    };
    for (const slot of SLOTS) {
      for (const item of current.slots[slot.id] ?? []) {
        const c = map.get(item.component_id);
        if (!c) continue;
        const supplier = item.supplier ?? c.supplier;
        const label = `${c.description} (${c.sku})`;
        if (supplier === 'cva') buckets.cva.push(label);
        else if (supplier === 'arroba') buckets.arroba.push(label);
        else buckets.pch.push({ desc: c.description, sku: c.sku });
      }
    }
    const summary = assemblies.find((a) => a.id === current!.id);
    const caducadaAlAbrir = summary?.status === 'caducada';
    const id = current.id;
    const esPre = current.quote_type === 'preensamble';

    const statusLine = el('p', { class: 'muted' }, 'Listo para actualizar.');
    const notice = el('p', { class: 'muted small' });
    const errorBox = el('p', { class: 'form-error' });
    const reportZone = el('div');

    const pchBlock: HTMLElement[] = [];
    let pchApproved = false;
    if (buckets.pch.length > 0) {
      const approval = el('input', { type: 'checkbox' }) as HTMLInputElement;
      approval.addEventListener('change', () => {
        pchApproved = approval.checked;
        runBtn.disabled = !pchApproved;
      });
      pchBlock.push(
        el('div', { class: 'pch-banner' },
          el('strong', {}, icon(TriangleExclamationPoint), ' Componentes de PCH/captura manual: '),
          el('p', { class: 'pch-line' }, 'No se pueden actualizar automáticamente. Verifica su existencia a mano y aprueba para continuar.'),
          ...buckets.pch.map((p) => el('div', { class: 'pch-line' }, `${p.desc} — SKU: ${p.sku}`)),
          el('label', { class: 'filter-check' },
            approval, ' Verifiqué la existencia de estos componentes'),
        ),
      );
    }

    const runBtn = el('button', {
      class: 'btn btn-primary',
      disabled: buckets.pch.length > 0,
    }, icon(RefreshCw), 'Actualizar ahora') as HTMLButtonElement;

    async function run() {
      runBtn.disabled = true;
      errorBox.textContent = '';
      const avisos: string[] = [];
      let cambioCatalogo = false;
      try {
        // El estado de la cotización se decide AL PULSAR, con la lista al
        // momento (podría haber caducado desde que se abrió el asistente).
        const lista = await api.listAssemblies();
        const caducada = lista.find((a) => a.id === id)?.status === 'caducada';
        // La renovación de vigencia es EXCLUSIVA de los preensambles: en un
        // personalizado caducado se actualizan precios, pero sigue sin poder
        // venderse (no se renueva).
        if (caducada && esPre) {
          statusLine.textContent = 'Renovando vigencia…';
          await api.renewAssembly(id);
        } else if (caducada) {
          avisos.push('Este personalizado está caducado: se actualizan precios, pero no se puede vender. Genera uno nuevo.');
        }
        // La lista de arroba solo se pide si NO está cargada la del día.
        if (buckets.arroba.length > 0 && !arrobaAlDia) {
          statusLine.textContent = 'Pide el XLSX de arroba…';
          try {
            const isTauri = '__TAURI_INTERNALS__' in window;
            if (!isTauri) throw new Error('solo escritorio');
            const { open } = await import('@tauri-apps/plugin-dialog');
            const path = await open({
              multiple: false,
              filters: [{ name: 'Lista de precios arroba (.xlsx)', extensions: ['xlsx', 'xlsm', 'xls'] }],
            });
            if (!path || Array.isArray(path)) {
              avisos.push('arroba SIN actualizar (cancelaste el archivo).');
            } else {
              statusLine.textContent = 'Importando lista de arroba…';
              await api.importCatalogXlsx(String(path));
              cambioCatalogo = true;
            }
          } catch (e) {
            avisos.push(`arroba SIN actualizar (${String(e)}).`);
          }
        } else if (buckets.arroba.length > 0) {
          avisos.push(`arroba: se usó la lista cargada a las ${horaArroba}.`);
        }
        // CVA siempre por SKU vía feed XML; sin SKUs de CVA se omite sin error.
        let report: AssemblyRefreshReport;
        if (buckets.cva.length > 0) {
          statusLine.textContent = `Consultando el feed de CVA (${buckets.cva.length} SKU)…`;
          report = await api.refreshAssemblyFeed(id);
          if (report.items.some((r) => r.found)) cambioCatalogo = true;
        } else {
          report = { items: [], skipped: 0, not_found: 0, out_of_stock: [] };
        }
        if (cambioCatalogo) {
          statusLine.textContent = 'Recargando el catálogo…';
          await deps.refreshComponents();
        }
        await loadAssemblies(id);
        renderReport(report, avisos);
      } catch (e) {
        errorBox.textContent = String(e);
        runBtn.disabled = false;
        if (avisos.length) notice.textContent = avisos.join(' ');
      }
    }
    runBtn.addEventListener('click', run);

    function renderReport(report: AssemblyRefreshReport, avisos: string[]) {
      statusLine.textContent = '';
      const rows = report.items.map((r) =>
        el('tr', {},
          el('td', {}, r.sku),
          el('td', {},
            r.found
              ? el('span', { class: 'chip chip-ok' }, 'actualizado')
              : el('span', { class: 'chip chip-danger' }, 'no encontrado')),
          el('td', { class: 'sub' }, r.description.slice(0, 48)),
          el('td', { class: 'num strong' }, r.found ? `${r.price} ${r.currency}` : '—'),
          el('td', { class: 'num' }, r.found ? `Ens. ${r.stock_ensamble} · Venta ${r.stock_individual}` : '—'),
          el('td', { class: 'sub' }, r.promo_description ?? '')));
      reportZone.replaceChildren(
        el('h4', {}, 'Resultado'),
        el('table', { class: 'catalog-table refresh-table' },
          el('thead', {},
            el('tr', {},
              el('th', {}, 'SKU'), el('th', {}, 'Estado'), el('th', {}, 'Descripción'),
              el('th', { class: 'num' }, 'Precio'), el('th', { class: 'num' }, 'Existencias'),
              el('th', {}, 'Promo'))),
          el('tbody', {}, ...rows)),
        report.out_of_stock.length > 0
          ? el('p', { class: 'form-error' },
              `${report.out_of_stock.length} componente(s) quedaron sin existencia suficiente en ensambles vigentes.`)
          : el('p', { class: 'ok-note' }, 'Ningún ensamble vigente quedó sin existencias.'),
        avisos.length ? el('p', { class: 'muted small' }, avisos.join(' ')) : el('span'),
        el('div', { class: 'form-actions' },
          el('button', {
            class: 'btn btn-primary',
            onclick: async () => {
              closeModal();
              await loadAssemblies(id);
            },
          }, 'Listo')),
      );
      // El botón Listo queda al fondo: desplazar para verlo.
      reportZone.scrollIntoView({ block: 'nearest', behavior: 'smooth' });
    }

    const body = el('div', { class: 'form' },
      el('p', { class: 'muted small' },
        caducadaAlAbrir && esPre
          ? 'El preensamble está CADUCADO: se renovará la vigencia (nueva fecha de expiración) y deberás re-confirmarlo.'
          : caducadaAlAbrir
            ? 'Este personalizado está CADUCADO: se actualizan precios, pero no se puede vender. Genera uno nuevo.'
            : 'La cotización está vigente: solo se refrescan precios y existencias.'),
      el('div', { class: 'rate-rows' },
        el('div', { class: 'rate-row' },
          el('span', { class: 'muted' }, icon(Globe), ' CVA (feed XML: precios y existencias)'),
          el('span', { class: 'strong' }, `${buckets.cva.length}`)),
        el('div', { class: 'rate-row' },
          el('span', { class: 'muted' }, icon(ChartColumn),
            arrobaAlDia ? ' Arroba (lista al día)' : ' Arroba (se pedirá el XLSX)'),
          el('span', { class: 'strong' },
            arrobaAlDia && status.arroba_loaded_at
              ? `lista del día ya cargada (${horaArroba})`
              : `${buckets.arroba.length}`)),
        el('div', { class: 'rate-row' },
          el('span', { class: 'muted' }, icon(PenLine), ' PCH / manual (aprobación manual)'),
          el('span', { class: 'strong' }, `${buckets.pch.length}`)),
      ),
      ...pchBlock,
      statusLine,
      notice,
      errorBox,
      el('div', { class: 'form-actions' }, runBtn),
      reportZone,
    );
    modal('Actualizar cotización', body);
  }

  /** Barra de la cotización elegida (chips + acciones de siempre). La lista
   *  con pestañas vive aparte y se repinta por su cuenta. */
  function renderBarra() {
    // Confirmar: guarda el ensamble como cotización (fase 3). El estado
    // viene del resumen; el backend es la autoridad, esto solo anticipa.
    const summary = assemblies.find((a) => a.id === current?.id);
    const vencida = summary?.status === 'caducada' && !summary.archived_at;
    const archivada = !!summary?.archived_at;
    const confirmBtn = el('button', { class: 'btn btn-primary' }, icon(Check), 'Confirmar') as HTMLButtonElement;
    if (vencida || archivada) {
      confirmBtn.disabled = true;
      confirmBtn.title = archivada
        ? 'Está archivada: restáurala para usarla'
        : 'Está vencida: genera una nueva desde aquí para venderla';
    }
    confirmBtn.addEventListener('click', async () => {
      if (!current) return;
      try {
        await api.confirmAssembly(current.id);
        await loadAssemblies(current.id);
        deps.onConfirmed?.();
      } catch (e) {
        avisar(String(e));
      }
    });

    // «Nueva desde aquí»: copia partidas y marcas de usado; nace sin folio,
    // sin confirmar y sin archivar (decisión F).
    const dupBtn = el('button', {
      class: 'btn btn-outline',
      title: 'Crea una cotización nueva con estas mismas piezas (nace sin folio y sin confirmar)',
    }, icon(Copy), 'Nueva desde aquí');
    dupBtn.addEventListener('click', () => runBusy(dupBtn, async () => {
      if (!current) return;
      const copy = await api.duplicateAssembly(current.id);
      await loadAssemblies(copy.id);
    }));

    // En fabricación: bloquea la caducidad y permite vender aunque pase la
    // fecha. Una archivada no se fabrica (una vencida sí).
    const fabBtn = el('button', { class: 'btn btn-outline' },
      icon(current?.in_fabrication ? Play : Cog),
      current?.in_fabrication ? 'Quitar fabricación' : 'En fabricación') as HTMLButtonElement;
    if (archivada) {
      fabBtn.disabled = true;
      fabBtn.title = 'Está archivada: restáurala para usarla';
    }
    fabBtn.addEventListener('click', async () => {
      if (!current) return;
      try {
        await api.setFabrication(current.id, !current.in_fabrication);
        await loadAssemblies(current.id);
      } catch (e) {
        avisar(String(e));
      }
    });

    // «Actualizar» existe para preensambles Y personalizados: CVA por SKU
    // vía feed XML, arroba con el XLSX solo si no está la lista del día,
    // PCH con aprobación manual. La renovación de vigencia queda exclusiva
    // de los preensambles.
    const refreshBtn = current
      && (current.quote_type === 'preensamble' || current.quote_type === 'personalizado')
      ? el('button', {
          class: 'btn btn-outline',
          title: 'Actualiza precios y existencias (CVA por SKU vía feed XML, arroba con el XLSX solo si no está la lista del día, PCH con tu aprobación)',
        }, icon(RefreshCw), 'Actualizar')
      : null;
    if (refreshBtn) refreshBtn.addEventListener('click', () => { void openRefreshWizard(); });

    // Referencia (decisión A): cómo encontrarla en la lista; no se imprime.
    const renameBtn = el('button', { class: 'btn btn-outline' }, 'Referencia');
    renameBtn.addEventListener('click', () => {
      if (!current) return;
      const esPre = current.quote_type === 'preensamble';
      const name = el('input', {
        class: 'input',
        value: current.name,
        placeholder: esPre ? 'Nombre de la plantilla' : 'Cómo encontrarla en la lista',
      }) as HTMLInputElement;
      const errorBox = el('p', { class: 'form-error' });
      const btn = el('button', { class: 'btn btn-primary' }, 'Guardar');
      btn.addEventListener('click', () => runBusy(btn, async () => {
        try {
          await api.renameAssembly(current!.id, name.value);
          closeModal();
          await loadAssemblies(current!.id);
        } catch (e) {
          // Los errores del backend se ven en el diálogo, no se pierden.
          errorBox.textContent = String(e);
        }
      }));
      modal('Referencia de la cotización', el('div', { class: 'form' },
        el('div', { class: 'form-row' }, el('label', {},
          esPre
            ? 'Nombre de la plantilla'
            : 'Referencia (opcional; no se imprime)',
          name)),
        errorBox,
        el('div', { class: 'form-actions' }, btn),
      ));
    });

    // Eliminar con confirmación (decisión L): folio, título y fecha de alta.
    const delBtn = el('button', { class: 'btn btn-danger' }, 'Eliminar');
    delBtn.addEventListener('click', async () => {
      if (!current) return;
      const ok = await confirmar({
        titulo: '¿Eliminar esta cotización?',
        detalle: `${current.quote_number ? `#${current.quote_number} · ` : ''}${etiquetaCotizacion(current)} · creada el ${fechaCorta(current.created_at)}`,
        aviso: 'Se borra la cotización con sus componentes y ya no se puede recuperar. Si solo quieres quitarla de la lista, archívala: se puede restaurar.',
        accion: 'Eliminar cotización',
      });
      if (!ok) return;
      try {
        await api.deleteAssembly(current.id);
        await loadAssemblies();
      } catch (e) {
        avisar(String(e));
      }
    });

    return el('div', { class: 'filters-wrap' },
      current ? renderTypeBanner() : null,
      current?.in_fabrication ? renderPchWarning() : null,
      el('div', { class: 'toolbar' },
        confirmBtn, fabBtn, dupBtn, refreshBtn, renameBtn, delBtn,
      ),
    );
  }

  /** Alta de una cotización (decisión B, propuesta `?vista=nueva` y
   *  `nueva-pre`). Personalizado: Cliente (obligatorio), Atiende
   *  (prellenado con Ajustes, editable) y Referencia (opcional).
   *  Preensamble: Nombre de la plantilla (obligatorio) y Atiende. */
  function abrirModalNuevaCotizacion() {
    // El «Atiende por defecto» viene de Ajustes; si falla, vacío.
    const name = el('input', {
      class: 'input',
      placeholder: 'Nombre de la plantilla (p. ej. Oficina Básica)',
    }) as HTMLInputElement;
    const cliente = el('input', {
      class: 'input',
      placeholder: 'Cliente (p. ej. María López)',
    }) as HTMLInputElement;
    const atiende = el('input', {
      class: 'input',
      placeholder: 'Quién atiende',
    }) as HTMLInputElement;
    const referencia = el('input', {
      class: 'input',
      placeholder: 'Cómo encontrarla en la lista (opcional)',
    }) as HTMLInputElement;
    void api.getQuoteSettings().then((cfg) => {
      atiende.value = cfg.attended_by;
    }).catch(() => {});

    const cardPre = el('div', { class: 'quote-card card-pre' },
      el('div', { class: 'quote-card-title' }, 'PREENSAMBLE'),
      el('p', { class: 'muted' },
        'Plantilla para uno o varios clientes. Caduca el día 1 del mes siguiente.'),
    );
    const cardPer = el('div', { class: 'quote-card card-per' },
      el('div', { class: 'quote-card-title' }, 'PERSONALIZADO'),
      el('p', { class: 'muted' },
        'Cotización única para un cliente. Caduca 15 días naturales después de crearse.'),
    );
    const btn = el('button', { class: 'btn btn-primary', disabled: true },
      'Selecciona un tipo…') as HTMLButtonElement;
    const faltaCliente = () => chosen === 'personalizado' && cliente.value.trim() === '';
    const faltaNombre = () => chosen === 'preensamble' && name.value.trim() === '';
    const paintCreate = () => {
      btn.disabled = !chosen || faltaCliente() || faltaNombre();
      btn.textContent = !chosen
        ? 'Selecciona un tipo…'
        : faltaCliente()
          ? 'Escribe el nombre del cliente…'
          : faltaNombre()
            ? 'Escribe el nombre de la plantilla…'
            : chosen === 'preensamble' ? 'Crear plantilla' : 'Crear cotización';
    };
    let chosen: 'preensamble' | 'personalizado' | null = null;
    // Campos por tipo: el nombre del alta es la REFERENCIA (decisión A);
    // el cliente va aparte y solo se pide al personalizado.
    const rotuloNombre = el('span', {}, 'Referencia');
    const nameRow = el('div', { class: 'form-row', hidden: true },
      el('label', {}, rotuloNombre, name));
    const clienteRow = el('div', { class: 'form-row', hidden: true },
      el('label', {},
        'Cliente',
        el('span', { class: 'muted small' },
          ' Es lo único que se imprime bajo «Para:». Necesitas capturarlo para exportar.'),
        cliente));
    const atiendeRow = el('div', { class: 'form-row', hidden: true },
      el('label', {},
        'Atiende',
        el('span', { class: 'muted small' },
          ' Se imprime bajo «Atiende:». Viene de Ajustes y lo puedes cambiar por cotización.'),
        atiende));
    const referenciaRow = el('div', { class: 'form-row', hidden: true },
      el('label', {},
        'Referencia',
        el('span', { class: 'muted small' },
          ' Para encontrarla en la lista. Si la dejas vacía, la lista muestra el nombre del cliente.'),
        referencia));
    const choose = (which: 'preensamble' | 'personalizado') => {
      chosen = which;
      cardPre.classList.toggle('selected', which === 'preensamble');
      cardPer.classList.toggle('selected', which === 'personalizado');
      nameRow.hidden = false;
      atiendeRow.hidden = false;
      clienteRow.hidden = which !== 'personalizado';
      referenciaRow.hidden = which !== 'personalizado';
      if (which === 'preensamble') {
        // En plantilla el nombre del alta ES la referencia obligatoria.
        rotuloNombre.textContent = 'Nombre de la plantilla';
        name.placeholder = 'Nombre de la plantilla (p. ej. Oficina Básica)';
      } else {
        rotuloNombre.textContent = 'Referencia';
        name.placeholder = 'Referencia (opcional; no se imprime)';
      }
      paintCreate();
    };
    cardPre.addEventListener('click', () => choose('preensamble'));
    cardPer.addEventListener('click', () => choose('personalizado'));
    cliente.addEventListener('input', paintCreate);
    name.addEventListener('input', paintCreate);

    // El guardia local cubre el Enter y el clic: con la acción corriendo
    // no se crea dos veces (ni quema dos folios).
    let creando = false;
    const create = async () => {
      if (!chosen || faltaCliente() || faltaNombre() || creando) return;
      creando = true;
      try {
        const asm = await api.createAssembly(
          name.value.trim(),
          chosen,
          chosen === 'personalizado' ? cliente.value.trim() : null,
          atiende.value,
        );
        closeModal();
        await loadAssemblies(asm.id);
      } catch (e) {
        modalError.textContent = String(e);
      } finally {
        creando = false;
      }
    };
    const modalError = el('p', { class: 'form-error' });
    const crearConEnter = (e: KeyboardEvent) => e.key === 'Enter' && chosen && create();
    name.addEventListener('keydown', crearConEnter);
    cliente.addEventListener('keydown', crearConEnter);
    btn.addEventListener('click', () => runBusy(btn, create));
    modal('Nueva cotización', el('div', { class: 'form' },
      el('div', { class: 'quote-cards' }, cardPre, cardPer),
      nameRow,
      clienteRow,
      atiendeRow,
      referenciaRow,
      modalError,
      el('div', { class: 'form-actions' }, btn),
    ));
  }

  function renderCost() {
    if (!cost) {
      return el('div', { class: 'panel-muted' }, 'Sin costo: crea un ensamble.');
    }
    return el('div', { class: 'cost-panel' },
      el('h3', {}, 'Costo del ensamble'),
      el('div', { class: 'cost-row' },
        el('span', { class: 'muted' }, 'Subtotal'),
        el('span', {}, mxn(cost.subtotal.amount)),
      ),
      el('div', { class: 'cost-row' },
        el('span', { class: 'muted' }, 'IVA (16%)'),
        el('span', {}, mxn(cost.iva.amount)),
      ),
      el('div', { class: 'cost-row cost-total-row' },
        el('span', {}, 'Total'),
        el('span', { class: 'cost-total' }, mxn(cost.total.amount)),
      ),
      el('p', { class: 'sub' },
        'Precios convertidos a MXN con el T.C efectivo.',
      ),
    );
  }

  function render() {
    // La lista con pestañas se repinta con lo último en cada render.
    lista.repintar(filasLista(), current?.id ?? null);
    if (!current) {
      idMap = null;
      view.replaceChildren(
        lista.node,
        el('div', { class: 'panel-muted' },
          'Aún no hay cotizaciones. Crea una con «Nueva cotización».'),
      );
      return;
    }
    idMap = byId();
    view.replaceChildren(
      lista.node,
      renderBarra(),
      el('div', { class: 'assembly-grid' },
        el('div', { class: 'slots-col' }, ...SLOTS.map(renderSlot)),
        el('aside', { class: 'report-col' }, renderValidation(), renderCost()),
      ),
    );
  }

  // El botón de vaciar slot necesita su listener; se cablea en renderSlot
  async function boot() {
    await loadAssemblies(deps.initialAssemblyId ?? undefined);
  }
  boot();

  return view;
}
