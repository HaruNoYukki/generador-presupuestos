// Capa fina de invocación de comandos Tauri.
// En navegador (vite dev sin Tauri) se enruta al mock con las mismas reglas.
import { invoke } from '@tauri-apps/api/core';
import { recordUiPerf } from './perf';
import type {
  Assembly,
  AssemblyRefreshReport,
  AssemblyTick,
  BloqueHoja,
  CartItem,
  AssemblySummary,
  CatalogOverview,
  ClassificationSuggestion,
  ComponentDto,
  ComponentDetail,
  CostBreakdown,
  CvaFeedConfig,
  DesgloseIva,
  ListLoadStatus,
  CvaImportSummary,
  DirectQuote,
  DirectQuoteSummary,
  MergeReport,
  ModulosHoja,
  ModulosHojaDto,
  PerfEntry,
  PrecioLista,
  ReclassifyReport,
  ProfitReport,
  QuoteData,
  QuoteSettings,
  QuoteSettingsDto,
  RateInfo,
  TaxonomyEntry,
  Trato,
  ValidationReport,
  XlsxImportSummary,
} from './types';

const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

export async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const t0 = performance.now();
  try {
    if (isTauri) return await invoke<T>(cmd, args);
    const { mockInvoke } = await import('./mock');
    return await (mockInvoke(cmd, args) as Promise<T>);
  } finally {
    recordUiPerf(cmd, performance.now() - t0);
  }
}

// Marcas y departamentos cambian solo al importar listas o dar de alta
// marcas: se memoizan para que abrir el picker o la venta individual no
// pague una ida y vuelta cada vez. Invalidar con clearCatalogFiltersCache.
let filtersCache: Promise<{ brands: string[]; departments: string[] }> | null = null;

export function clearCatalogFiltersCache(): void {
  filtersCache = null;
}

// La taxonomía vive en el código: no cambia durante la sesión, se memoiza.
let taxonomyCache: Promise<TaxonomyEntry[]> | null = null;

export interface NewManualComponent {
  description: string;
  sku?: string | null;
  brand?: string | null;
  kind: string;
  /** Subcategoría elegida (o sugerida); si trae tipo de ensamble, manda sobre `kind`. */
  subcategory?: string;
  price_amount: string;
  price_currency: 'USD' | 'MXP';
  condition: 'nuevo' | 'usado';
  specs: Record<string, unknown>;
  /** Proveedor de la captura manual: 'pch' | 'manual'. */
  supplier?: string;
  /** Existencia capturada a mano (PCH / manual). */
  stock?: number;
}

/** Edición de un componente existente. Precio/existencia aplican a la
 *  oferta indicada en `supplier`: manual/pch se escriben directo; las de
 *  lista (arroba/cva) quedan como corrección protegida del import. */
export interface UpdateComponentInput {
  description: string;
  brand?: string | null;
  kind: string;
  /** Subcategoría corregida; si no se envía se conserva la del producto. */
  subcategory?: string;
  condition: 'nuevo' | 'usado';
  specs: Record<string, unknown>;
  supplier?: string | null;
  price_amount?: string | null;
  price_currency?: 'USD' | 'MXP' | null;
  stock?: number | null;
}

export const api = {
  catalogOverview: () => call<CatalogOverview>('catalog_overview'),

  catalogFilters: () => {
    if (!filtersCache) {
      filtersCache = call<{ brands: string[]; departments: string[] }>('catalog_filters')
        .catch((e) => {
          // No perpetuar un fallo: la siguiente llamada reintenta.
          filtersCache = null;
          throw e;
        });
    }
    return filtersCache;
  },

  /** Categorías → subcategorías del catálogo, en el orden en que se muestran. */
  catalogTaxonomy: () => {
    if (!taxonomyCache) {
      taxonomyCache = call<TaxonomyEntry[]>('catalog_taxonomy').catch((e) => {
        // No perpetuar un fallo: la siguiente llamada reintenta.
        taxonomyCache = null;
        throw e;
      });
    }
    return taxonomyCache;
  },

  /** Sugiere subcategoría, tipo y especificaciones a partir de la descripción. */
  suggestClassification: (descripcion: string) =>
    call<ClassificationSuggestion>('suggest_classification', { descripcion }),

  /** Mantenimiento del catálogo (Ajustes → Avanzado). Con `dryRun` solo
   *  simulan: no escriben nada ni crean respaldo. */
  mergeDuplicateSkus: (dryRun: boolean) => call<MergeReport>('merge_duplicate_skus', { dryRun }),
  reclassifyCatalog: (dryRun: boolean) => call<ReclassifyReport>('reclassify_catalog', { dryRun }),

  listSpecOptions: (kind: string) => call<string[]>('list_spec_options', { kind }),

  addSpecOption: (kind: string, value: string) =>
    call<boolean>('add_spec_option', { kind, value }),

  addBrand: (name: string) =>
    call<void>('add_brand', { name }).then(() => clearCatalogFiltersCache()),

  setZaiKey: (key: string) => call<void>('set_zai_key', { key }),

  aiNormalizeTitles: (limit: number) =>
    call<{ improved: number; remaining: number }>('ai_normalize_titles', { limit }),

  /** includeOther: incluye los tipo «otro» (venta individual vende todo).
   *  Tauri lee las claves en camelCase: en snake_case llega vacía sin error.
   *  Devuelve renglones ligeros (ComponentRow). */
  listComponents: (includeOther?: boolean) =>
    call<ComponentDto[]>('list_components', {
      kind: null,
      search: null,
      includeOther: includeOther ?? false,
    }),

  /** El detalle COMPLETO de un producto (formulario de edición). */
  getComponent: (id: string) => call<ComponentDetail>('get_component', { id }),

  /** El renglón ligero de UN producto (recarga puntual). */
  getComponentRow: (id: string) => call<ComponentDto>('get_component_row', { id }),

  addManualComponent: (input: NewManualComponent) =>
    call<ComponentDetail>('add_manual_component', { input }),

  updateComponent: (id: string, input: UpdateComponentInput) =>
    call<ComponentDetail>('update_component', { id, input }),

  /** Quita la corrección manual de una oferta de lista ("usar lista"). */
  clearOfferOverride: (id: string, supplier: string) =>
    call<ComponentDetail>('clear_offer_override', { id, supplier }),

  getCvaFeedConfig: () =>
    call<CvaFeedConfig | null>('get_cva_feed_config'),

  setCvaFeedConfig: (config: CvaFeedConfig) =>
    call<void>('set_cva_feed_config', { config }),

  /** Consulta puntual de precio/existencia de un SKU al feed CVA. */
  cvaFeedQuery: (sku: string) =>
    call<unknown[]>('cva_feed_query', { sku }),

  /** Importa del feed XML de CVA los grupos pedidos (vacío = catálogo
   *  completo; solo sirve en el horario 19:01–08:59 y SÍ barre ausentes). */
  importCatalogCva: (grupos: string[], marca?: string | null) =>
    call<CvaImportSummary>('import_catalog_cva', {
      grupos,
      marca: marca ?? null,
    }),

  removeManualComponent: (id: string) =>
    call<boolean>('remove_manual_component', { id }),

  getRate: () => call<RateInfo>('get_rate'),

  setRate: (rate: string) => call<RateInfo>('set_rate', { rate }),

  createAssembly: (name: string, quoteType?: string, clientName?: string | null, attendedBy?: string | null) =>
    call<Assembly>('create_assembly', {
      name,
      quoteType: quoteType ?? null,
      clientName: clientName?.trim() || null,
      attendedBy: attendedBy?.trim() || null,
    }),

  duplicateAssembly: (id: string) => call<Assembly>('duplicate_assembly', { id }),

  setFabrication: (id: string, inFabrication: boolean) =>
    call<Assembly>('set_fabrication', { id, inFabrication }),

  assignQuoteNumber: (id: string) => call<string>('assign_quote_number', { id }),

  listAssemblies: (includeArchived?: boolean) =>
    call<AssemblySummary[]>('list_assemblies', { includeArchived: includeArchived ?? false }),

  getAssembly: (id: string) => call<Assembly>('get_assembly', { id }),

  /** Un clic, dos viajes: cotización + validación + costo + lista. */
  assemblyTick: (assemblyId: string) => call<AssemblyTick>('assembly_tick', { assemblyId }),

  renameAssembly: (id: string, name: string) =>
    call<Assembly>('rename_assembly', { id, name }),

  /** Cliente al que va dirigida la cotización; vacío lo quita. */
  setAssemblyClient: (id: string, clientName: string) =>
    call<Assembly>('set_assembly_client', { id, clientName: clientName.trim() || null }),

  /** Quién atiende la cotización; vacío lo quita. */
  setAssemblyAttendedBy: (assemblyId: string, attendedBy: string) =>
    call<Assembly>('set_assembly_attended_by', { assemblyId, attendedBy: attendedBy.trim() || null }),

  /** Archiva o restaura una cotización (no borra nada). */
  archiveAssembly: (assemblyId: string, archived: boolean) =>
    call<Assembly>('archive_assembly', { assemblyId, archived }),

  /** Archiva todas las personalizadas vencidas; devuelve cuántas. */
  archiveExpiredAssemblies: () => call<number>('archive_expired_assemblies'),

  deleteAssembly: (id: string) => call<boolean>('delete_assembly', { id }),

  /** Renueva un preensamble caducado: re-fecha la vigencia. */
  renewAssembly: (id: string) => call<Assembly>('renew_assembly', { assemblyId: id }),

  /** Actualiza precios/existencias CVA de los componentes del preensamble
   *  consultando el feed XML SKU por SKU. */
  refreshAssemblyFeed: (id: string, marca?: string | null) =>
    call<AssemblyRefreshReport>('refresh_assembly_feed', {
      assemblyId: id,
      marca: marca ?? null,
    }),

  setAssemblyItem: (
    assemblyId: string,
    slot: string,
    componentId: string,
    quantity: number,
    supplier?: string | null,
  ) =>
    call<Assembly>('set_assembly_item', {
      assemblyId,
      slot,
      componentId,
      quantity,
      supplier: supplier ?? null,
    }),

  clearAssemblySlot: (assemblyId: string, slot: string) =>
    call<Assembly>('clear_assembly_slot', { assemblyId, slot }),

  /** Marca (o desmarca) una partida como usada / reacondicionada. */
  setAssemblyItemUsed: (assemblyId: string, slot: string, componentId: string, used: boolean) =>
    call<Assembly>('set_assembly_item_used', { assemblyId, slot, componentId, used }),

  validateAssembly: (assemblyId: string) =>
    call<ValidationReport>('validate_assembly', { assemblyId }),

  assemblyCost: (assemblyId: string) =>
    call<CostBreakdown>('assembly_cost', { assemblyId }),

  confirmAssembly: (assemblyId: string) =>
    call<Assembly>('confirm_assembly', { assemblyId }),

  assemblyProfit: (assemblyId: string, percent: string, target?: string | null) =>
    call<ProfitReport>('assembly_profit', {
      assemblyId,
      percent,
      target: target ?? null,
    }),

  nextQuoteNumber: () => call<string>('next_quote_number'),

  // Ajustes de la cotización (Ajustes → Cotización): comisión por mes,
  // plazos de meses sin intereses, trato y datos fiscales.
  getQuoteSettings: () => call<QuoteSettingsDto>('get_quote_settings'),

  setQuoteSettings: (settings: QuoteSettings) =>
    call<QuoteSettingsDto>('set_quote_settings', { settings }),

  /** Vista previa de unos ajustes sin guardarlos (precio base de ejemplo). */
  quotePreview: (settings: QuoteSettings) =>
    call<PrecioLista>('quote_preview', { settings }),

  /** Reporte de ganancias + ajustes + precio cargado de la hoja, en una
   *  sola ida y vuelta. */
  quoteData: (assemblyId: string, percent: string, target?: string | null) =>
    call<QuoteData>('quote_data', { assemblyId, percent, target: target ?? null }),

  /** Módulos de la descripción de la hoja, con los textos de fábrica. */
  getQuoteModulos: () => call<ModulosHojaDto>('get_quote_modulos'),

  /** Guarda los módulos tras validarlos; devuelve lo guardado. */
  setQuoteModulos: (modulos: ModulosHoja) =>
    call<ModulosHojaDto>('set_quote_modulos', { modulos }),

  /** Vista previa de los bloques que imprimirían los módulos, sin guardar. */
  quoteModulosVista: (
    modulos: ModulosHoja,
    variante?: 'ensamble' | 'productos',
    trato?: Trato,
    conMsi?: boolean,
  ) =>
    call<BloqueHoja[]>('quote_modules_vista', {
      modulos,
      variante: variante ?? null,
      trato: trato ?? null,
      conMsi: conMsi ?? true,
    }),

  /** Desglose exacto de un total CON IVA (subtotal + IVA = total), calculado
   *  en el dominio: el navegador nunca divide entre 1.16. */
  ivaBreakdown: (total: string) => call<DesgloseIva>('iva_breakdown', { total }),

  /** ¿Ya se cargó hoy la lista completa de arroba? */
  listLoadStatus: () => call<ListLoadStatus>('list_load_status'),

  /** Importa un catálogo JSON con UPSERT por SKU (solo app de escritorio). */
  importCatalog: (path: string) =>
    call<{ updated: number; inserted: number; total: number }>('import_catalog', { path }),

  /** Importa un Excel de lista de precios (cualquier proveedor registrado).
   *  Devuelve también el informe de componentes de ensambles vigentes que
   *  quedaron sin existencia suficiente. */
  importCatalogXlsx: (path: string) =>
    call<XlsxImportSummary>('import_catalog_xlsx', { path }),

  getComponentBySku: (sku: string) =>
    call<ComponentDetail | null>('get_component_by_sku', { sku }),

  nextSaleNoteNumber: () => call<string>('next_sale_note_number'),

  cartProfit: (items: CartItem[], percent: string, target?: string | null) =>
    call<ProfitReport>('cart_profit', {
      items,
      percent,
      target: target ?? null,
    }),

  recordSaleNote: (note: {
    number: string;
    quote_number: string | null;
    assembly_id: string | null;
    direct_quote_id?: string | null;
    lines: {
      component_id: string;
      sku: string;
      description: string;
      kind: string;
      serial: string;
      price: string;
    }[];
  }) => call<unknown>('record_sale_note', {
    number: note.number,
    quoteNumber: note.quote_number,
    assemblyId: note.assembly_id,
    directQuoteId: note.direct_quote_id ?? null,
    lines: note.lines,
  }),

  listSaleNotes: () => call<unknown[]>('list_sale_notes'),

  // -----------------------------------------------------------------
  // Cotizaciones individuales (flujo de ventas: Carrito → Cotización → Nota)
  // -----------------------------------------------------------------

  /** Alta de una cotización individual. El cliente se pide desde el alta;
   *  quién atiende queda editable en la hoja. */
  createDirectQuote: (clientName: string, attendedBy?: string | null) =>
    call<DirectQuote>('create_direct_quote', {
      clientName: clientName.trim() || null,
      attendedBy: attendedBy?.trim() || null,
    }),

  listDirectQuotes: (includeArchived?: boolean) =>
    call<DirectQuoteSummary[]>('list_direct_quotes', { includeArchived: includeArchived ?? false }),

  /** Archiva o restaura una cotización individual. */
  archiveDirectQuote: (quoteId: string, archived: boolean) =>
    call<DirectQuote>('archive_direct_quote', { quoteId, archived }),

  getDirectQuote: (id: string) => call<DirectQuote>('get_direct_quote', { id }),

  /** Fija la cantidad de un producto en el carrito (0 lo quita). */
  setDirectQuoteItem: (directQuoteId: string, componentId: string, quantity: number) =>
    call<DirectQuote>('set_direct_quote_item', { directQuoteId, componentId, quantity }),

  /** Marca (o desmarca) una partida del carrito como usada / reacondicionada. */
  setDirectQuoteItemUsed: (directQuoteId: string, componentId: string, used: boolean) =>
    call<DirectQuote>('set_direct_quote_item_used', { directQuoteId, componentId, used }),

  /** Cliente al que va dirigida la hoja; vacío lo quita. */
  setDirectQuoteClient: (id: string, clientName: string) =>
    call<DirectQuote>('set_direct_quote_client', { id, clientName: clientName.trim() || null }),

  /** Quién atiende la cotización; vacío lo quita. */
  setDirectQuoteAttendedBy: (id: string, attendedBy: string) =>
    call<DirectQuote>('set_direct_quote_attended_by', { id, attendedBy: attendedBy.trim() || null }),

  /** Folio DDMMYY-N con el contador compartido de cotizaciones. */
  assignDirectQuoteNumber: (id: string) => call<string>('assign_direct_quote_number', { id }),

  /** Borra la cotización y su carrito (no si ya tiene nota de venta). */
  deleteDirectQuote: (id: string) => call<boolean>('delete_direct_quote', { id }),

  /** Ganancias + ajustes + precio cargado de la hoja, en una llamada. */
  directQuoteData: (directQuoteId: string, percent: string, target?: string | null) =>
    call<QuoteData>('direct_quote_data', {
      directQuoteId,
      percent,
      target: target ?? null,
    }),

  saveExport: (path: string, bytesBase64: string) =>
    call<string>('save_export', { path, bytesBase64 }),

  /** Últimas operaciones lentas registradas en Rust (panel «Rendimiento»). */
  perfSnapshot: () => call<PerfEntry[]>('perf_snapshot'),
};
