// Tipos que espejan los DTOs de Rust (serde, snake_case).

export type Kind =
  | 'cpu'
  | 'motherboard'
  | 'ram'
  | 'storage'
  | 'psu'
  | 'case'
  | 'cooler_air'
  | 'cooler_liquid'
  | 'gpu'
  | 'monitor'
  | 'keyboard'
  | 'mouse'
  | 'keyboard_mouse_kit'
  | 'expansion_card'
  | 'software'
  | 'other';

export type SlotId =
  | 'cpu'
  | 'motherboard'
  | 'ram'
  | 'storage'
  | 'psu'
  | 'case'
  | 'cooling'
  | 'gpu'
  | 'monitor'
  | 'keyboard'
  | 'mouse'
  | 'expansion_card'
  | 'software'
  | 'extra';

export interface Money {
  amount: string;
  currency: 'USD' | 'MXP';
}

export interface Specs {
  socket?: string | null;
  includes_cooler?: boolean | null;
  form_factor?: string | null;
  ddr?: string | null;
  capacity_gb?: number | null;
  ram_form?: string | null;
  wattage?: number | null;
  includes_psu?: boolean | null;
  psu_watts?: number | null;
  storage_kind?: 'ssd' | 'hdd' | null;
  internal?: boolean | null;
  capacity_raw?: string | null;
  vram?: string | null;
  inches?: string | null;
  card_type?: string | null;
}

/** Oferta de un SKU por proveedor (detalle completo del producto). */
export interface Offer {
  supplier: string;
  price: Money;
  on_promotion: boolean;
  /** Existencias por almacén del proveedor. */
  stocks: Record<string, number>;
  /** Desglose legible construido por la base. */
  stock_label: string;
  stock_ensamble: number;
  stock_individual: number;
  cd_only: boolean;
  /** Precio corregido a mano (protegido del import). */
  price_overridden: boolean;
  /** Existencia corregida a mano (misma protección). */
  stock_overridden: boolean;
  /** Precio/existencia de la lista, presentes solo con override activo. */
  list_price: Money | null;
  list_stock: number | null;
  /** Clave propia del proveedor (CVA: su clave interna). */
  supplier_key?: string | null;
}

/** Una oferta del renglón ligero de la lista compartida: lo que las
 *  listas leen de ella; los campos de corrección van solo en el detalle. */
export interface OfferRow {
  supplier: string;
  price: Money;
  stock_ensamble: number;
  stock_individual: number;
  cd_only: boolean;
  stock_label?: string | null;
}

/** Correcciones manuales protegidas de la importación de listas. */
export interface Overrides {
  kind?: Kind | null;
  /** Subcategoría corregida a mano: gana sobre la de la lista. */
  subcategory?: string | null;
  /** Claves de `Specs` corregidas a mano (valor tal como se serializa). */
  specs?: Partial<Record<keyof Specs, unknown>>;
}

/** Una categoría del catálogo con sus subcategorías (comando `catalog_taxonomy`). */
export interface TaxonomyEntry {
  code: string;
  label: string;
  subcategories: { code: string; label: string; kind: Kind | null }[];
}

/** Lo que sugiere la app al capturar un producto a mano (comando `suggest_classification`). */
export interface ClassificationSuggestion {
  subcategory: string;
  kind: Kind;
  specs: Partial<Specs>;
}

// Herramientas de mantenimiento del catálogo (Ajustes → Avanzado).

/** Una fusión: el SKU duplicado (con coma) desaparece y sus ofertas pasan al que queda. */
export interface MergeGroup {
  sku: string;
  sku_duplicado: string;
  descripcion: string;
  ofertas_movidas: string[];
  ofertas_descartadas: string[];
  /** El duplicado tenía una corrección manual de oferta que no se conservó. */
  correccion_descartada: boolean;
}

export interface MergeReport {
  aplicado: boolean;
  /** Ruta de la copia de respaldo; solo al aplicar. */
  respaldo: string | null;
  fusiones: MergeGroup[];
  renombres: { sku: string; sku_anterior: string; descripcion: string }[];
  /** SKU con coma sin código utilizable: no se tocan. */
  sin_codigo: number;
}

export interface ReclassifyChange {
  sku: string;
  descripcion: string;
  tipo_antes: Kind;
  tipo_despues: Kind;
  subcategoria_antes: string;
  subcategoria_despues: string;
}

export interface ReclassifyReport {
  aplicado: boolean;
  respaldo: string | null;
  total: number;
  cambian_tipo: number;
  cambian_subcategoria: number;
  /** Quedan «sin clasificar» después de la reclasificación. */
  sin_clasificar: number;
  /** Con corrección manual: se respetaron. */
  con_correccion_manual: number;
  /** Solo las primeras 500. */
  cambios: ReclassifyChange[];
}

/** El producto COMPLETO que devuelve `getComponent` (formulario de
 *  producto y recargas que necesitan todo). */
export interface Component {
  id: string;
  sku: string;
  barcode: string | null;
  description: string;
  brand: string;
  department: string;
  kind: Kind;
  /** Subcategoría efectiva: la de la lista o la corregida a mano. */
  subcategory: string;
  condition: 'nuevo' | 'usado';
  /** Precio de la MEJOR oferta (menor precio disponible). */
  price: Money;
  on_promotion: boolean;
  source: 'lista' | 'manual';
  specs: Specs;
  /** Proveedor de la mejor oferta: 'arroba' | 'cva' | 'manual'. */
  supplier: string;
  /** Desglose por almacén de la oferta ganadora. */
  offer_stocks: Record<string, number>;
  /** Existencia total elegible para ensambles. */
  stock_ensamble_total: number;
  /** Existencia total para venta individual. */
  stock_individual_total: number;
  /** La mejor oferta es solo-CD: no usable en ensambles. */
  cd_only_best: boolean;
  /** Desglose de inventario por proveedor. */
  offers: Offer[];
  /** Correcciones manuales (ya aplicadas en `kind` y `specs`). */
  overrides: Overrides;
  /** Tipo y specs tal como los trajo la lista, sin correcciones. */
  list_kind: Kind;
  list_specs: Specs;
}

export interface ComponentDetail extends Component {
  price_mxp: Money;
}

/** Un renglón de la lista compartida (`list_components` /
 *  `get_component_row`): lo que leen las listas, nada más. Con una sola
 *  oferta no viaja el desglose: la vista lo deduce de los totales. */
export interface ComponentDto {
  id: string;
  kind: Kind;
  subcategory: string;
  sku: string;
  description: string;
  brand: string;
  condition: 'nuevo' | 'usado';
  source: 'lista' | 'manual';
  supplier: string;
  price: Money;
  on_promotion: boolean;
  stock_ensamble_total: number;
  stock_individual_total: number;
  cd_only_best: boolean;
  /** Solo los valores presentes (sin nulos). */
  specs: Partial<Specs>;
  overrides: Overrides;
  /** Solo con más de una oferta. */
  offers?: OfferRow[];
  price_mxp: Money;
}

/** Componente de un ensamble vigente afectado por una importación. */
export interface AffectedAssembly {
  id: string;
  name: string;
  quote_type: QuoteType;
  quote_number: string | null;
  quantity: number;
}

/** Un clic, dos viajes: lo que devuelve `assembly_tick` (la cotización,
 *  su validación, su costo y la lista de resúmenes). */
export interface AssemblyTick {
  assembly: Assembly;
  report: ValidationReport;
  cost: CostBreakdown;
  summaries: AssemblySummary[];
}

/** Una entrada del registro de tiempos (Rust `perf_snapshot` o interfaz). */
export interface PerfEntry {
  op: string;
  ms: number;
  at: string;
  bytes?: number | null;
}

// ---------------------------------------------------------------------
// Módulos de la descripción final de la hoja (Ajustes → Cotización)
// ---------------------------------------------------------------------

/** Variante de la hoja: equipo armado o productos sueltos. */
export type VarianteModulos = 'ensamble' | 'productos';

/** Alcance de un módulo (identificadores snake_case que manda Rust). */
export type AlcanceModulo = 'ambos' | 'equipos' | 'productos';

/** Un módulo de la descripción final (fijo o propio). */
export interface ModuloHoja {
  id: string;
  titulo: string;
  activo: boolean;
  alcance: AlcanceModulo;
  /** `true`: cada línea se imprime como viñeta. */
  lista: boolean;
  /** Textos por variante y trato; un párrafo por línea. Claves:
   *  `ensamble.tu`, `ensamble.usted`, `ensamble.usado`, `productos.tu`,
   *  `productos.usted`, `productos.usado`, `tu`, `usted`. */
  textos: Record<string, string>;
}

/** Los módulos guardados más la promoción de garantía de 2 años. */
export interface ModulosHoja {
  garantia_dos_anos: boolean;
  modulos: ModuloHoja[];
}

/** Lo que devuelve `get_quote_modulos`: guardados más textos de fábrica. */
export interface ModulosHojaDto extends ModulosHoja {
  /** Para el botón «Restaurar texto original». */
  originales: ModulosHoja;
}

/** Un bloque ya resuelto, listo para imprimir (sin marcas). */
export interface BloqueHoja {
  id: string;
  titulo: string;
  lista: boolean;
  /** El bloque lleva la tabla de pagos (solo «Cómo pagar»). */
  con_tabla: boolean;
  /** Líneas antes de la tabla (todas, si no lleva). */
  introduccion: string[];
  /** Líneas después de la tabla. */
  cierre: string[];
}

export interface OutOfStockHit {
  component_id: string;
  sku: string;
  description: string;
  kind: Kind;
  supplier: string | null;
  stock_after: number;
  /** Antes de importar sí alcanzaba: se acaba de agotar. */
  newly_out: boolean;
  assemblies: AffectedAssembly[];
}

/** Resultado por SKU del refresh del feed CVA en un preensamble. */
export interface AssemblyRefreshItem {
  sku: string;
  found: boolean;
  description: string;
  price: string;
  currency: string;
  stock_ensamble: number;
  stock_individual: number;
  promo_description: string | null;
}

export interface AssemblyRefreshReport {
  items: AssemblyRefreshItem[];
  skipped: number;
  not_found: number;
  out_of_stock: OutOfStockHit[];
}

export interface XlsxImportSummary {
  updated: number;
  inserted: number;
  /** SKUs del proveedor que ya no venían y quedaron agotados. */
  zeroed: number;
  total: number;
  supplier: string;
  out_of_stock: OutOfStockHit[];
}

/** Configuración del feed XML de CVA: número de cliente (la auth es por
 *  IP, dada de alta en el portal de CVA). */
export interface CvaFeedConfig {
  cliente: string;
  configured?: boolean;
}

/** Resumen de importación del feed CVA (mismo informe que el XLSX más el
 *  conteo de artículos descargados por grupo). */
export interface CvaImportSummary {
  updated: number;
  inserted: number;
  zeroed: number;
  /** Artículos omitidos por datos inválidos (p. ej. "Sin Descuento"). */
  skipped: number;
  total: number;
  groups: [string, number][];
  out_of_stock: OutOfStockHit[];
}

export interface ExchangeRate {
  pesos_per_dollar: string;
}

export interface CatalogOverview {
  source_file: string;
  list_date: string;
  exchange_rate: ExchangeRate;
  effective_rate: ExchangeRate;
  exchange_rule: string;
  rate_is_overridden: boolean;
  total_components: number;
  counts_by_kind: Record<string, number>;
}

export interface RateInfo {
  rate: ExchangeRate;
  list_rate: ExchangeRate;
  effective_rate: ExchangeRate;
  exchange_rule: string;
  source_file: string;
  list_date: string;
  is_overridden: boolean;
  /** ¿Hay clave API de Z.ai guardada? La clave nunca viaja al frontend. */
  zai_configured: boolean;
}

export interface AssemblyItem {
  component_id: string;
  quantity: number;
  /** Proveedor elegido para esta partida (null = mejor precio). */
  supplier?: string | null;
  /** Pieza usada o reacondicionada: la cotización imprime su marca. */
  used?: boolean;
}

export type QuoteType = 'preensamble' | 'personalizado';
export type QuoteStatus = 'vigente' | 'en_fabricacion' | 'caducada';

/** Partida del carrito de una cotización individual. */
export interface DirectQuoteItem {
  component_id: string;
  quantity: number;
  /** Pieza usada o reacondicionada: la hoja imprime su marca. */
  used?: boolean;
}

/** Cotización individual (flujo de ventas): un carrito de cualquier
 *  producto con cliente y folio propios. No caduca. */
export interface DirectQuote {
  id: string;
  /** Folio DDMMYY-N del contador compartido de cotizaciones. */
  quote_number: string | null;
  client_name: string | null;
  /** Quién atiende (se imprime bajo «Atiende:»). */
  attended_by: string | null;
  created_at: string;
  updated_at: string;
  /** Partidas en el orden en que se agregaron. */
  items: DirectQuoteItem[];
  /** Última nota de venta emitida a partir de esta cotización. */
  note_number: string | null;
  /** Fecha de archivado; null = no archivada. */
  archived_at: string | null;
}

/** Resumen para el selector de la vista de Carrito. */
export interface DirectQuoteSummary {
  id: string;
  quote_number: string | null;
  client_name: string | null;
  /** Productos distintos en el carrito. */
  item_count: number;
  /** Unidades en total. */
  total_quantity: number;
  note_number: string | null;
  updated_at: string;
  /** Fecha de archivado; null = no archivada. */
  archived_at: string | null;
}

export interface Assembly {
  id: string;
  name: string;
  created_at: string;
  updated_at: string;
  confirmed_at: string | null;
  quote_type: QuoteType;
  in_fabrication: boolean;
  quote_number: string | null;
  /** Origen de un personalizado creado desde un preensamble. */
  based_on: string | null;
  /** Cliente al que va dirigida la cotización (los preensambles van sin él). */
  client_name: string | null;
  /** Quién atiende (se imprime bajo «Atiende:»). */
  attended_by: string | null;
  /** Fecha de archivado; null = no archivada. */
  archived_at: string | null;
  slots: Partial<Record<SlotId, AssemblyItem[]>>;
}

/** Un renglón de la lista de cotizaciones del flujo de ensambles. */
export interface AssemblySummary {
  id: string;
  name: string;
  updated_at: string;
  is_valid: boolean;
  confirmed: boolean;
  missing_count: number;
  item_count: number;
  quote_type: QuoteType;
  status: QuoteStatus;
  expiry_date: string;
  quote_number: string | null;
  based_on: string | null;
  /** Cliente al que va (se imprime bajo «Para:»). */
  client_name: string | null;
  /** Quién atiende (se imprime bajo «Atiende:»). */
  attended_by: string | null;
  /** Fecha de archivado; null = no archivada. */
  archived_at: string | null;
}

export type Severity = 'error' | 'warning' | 'info';

export interface ValidationIssue {
  severity: Severity;
  code: string;
  message: string;
}

export interface PsuCoverage {
  kind: 'dedicated' | 'included_in_case' | 'missing';
  detail?: string;
}

export interface CoolingCoverage {
  kind: 'included_in_cpu' | 'provided' | 'missing';
  detail?: string;
}

export interface ValidationReport {
  is_valid: boolean;
  issues: ValidationIssue[];
  psu: PsuCoverage;
  cooling: CoolingCoverage;
}

/** Desglose de costo del ensamble (fase 2), todo en MXN. */
export interface CostBreakdown {
  subtotal: Money;
  iva: Money;
  total: Money;
}

/** Renglón de la tabla de ganancias (fase 3), montos en MXN. */
export interface ProfitLine {
  component_id: string;
  description: string;
  sku: string;
  quantity: number;
  unit_cost: string;
  cost: string;
  base_profit: string;
  adjustment: string;
  final_profit: string;
  iva: string;
  price: string;
}

export interface ProfitTotals {
  cost: string;
  base_profit: string;
  adjustment: string;
  final_profit: string;
  iva: string;
  price: string;
}

export interface ProfitReport {
  percent: string;
  target: string | null;
  difference: string | null;
  adjustment_per_line: string | null;
  lines: ProfitLine[];
  totals: ProfitTotals;
}

/** Trato al cliente en los textos de la hoja. */
export type Trato = 'tu' | 'usted';

/** A qué tipo de cotización de ensamble se aplica el redondeo a la centena. */
export type AlcanceRedondeo = 'preensambles' | 'personalizados' | 'ambos';

/** Ajustes de la cotización (Ajustes → Cotización). Los importes son el
 *  Decimal del backend, en texto. */
export interface QuoteSettings {
  /** Comisión mensual del proveedor de pagos, en porcentaje (1 = 1%). */
  tasa_mensual: string;
  /** Plazos activos de meses sin intereses, de menor a mayor. */
  meses: number[];
  trato: Trato;
  razon_social: string;
  rfc: string;
  /** Quién atiende por defecto en las cotizaciones individuales. */
  attended_by: string;
  /** Redondea el precio final con MSI a la centena superior (9,056 → 9,100). */
  redondear_centena: boolean;
  /** Tipo de cotización de ensamble al que aplica el redondeo a la centena. */
  redondear_alcance: AlcanceRedondeo;
}

/** Pagos iguales de un plazo sin intereses. */
export interface PagoMsi {
  meses: number;
  /** Pago mensual (los primeros `meses − 1`). */
  pago: string;
  /** Solo si difiere del pago mensual: absorbe el residuo de centavos. */
  ultimo_pago: string | null;
  /** Suma de los pagos: siempre el total de la hoja. */
  total: string;
}

/** Precio de la hoja con la comisión cargada y su plan de pagos. El
 *  descuento de contado es la diferencia con el precio base. */
export interface PrecioLista {
  /** Comisión cargada, en porcentaje; es también el descuento de contado. */
  comision_pct: string;
  /** Recargo implícito sobre el precio base, en porcentaje. */
  recargo_pct: string;
  /** Plazo que fija la comisión cargada: el más largo activo. `null` =
   *  sin meses sin intereses (la hoja va al precio base). */
  plazo_referencia: number | null;
  /** Precio cargado de cada renglón, en el mismo orden que los del reporte. */
  lineas: string[];
  /** Precio de contado de cada renglón (la suma cierra en total_contado). */
  lineas_contado: string[];
  /** Suma de los renglones base: el precio de contado (lo que sale de Ganancias). */
  total_base: string;
  /** Total a pagar de contado (base exacta sin redondeo; base − descuento sobre el redondeado). */
  total_contado: string;
  /** Subtotal del total de contado (sin IVA), calculado en el dominio. */
  subtotal_contado: string;
  /** IVA del total de contado, calculado en el dominio. */
  iva_contado: string;
  /** Precio que va en la hoja. */
  total_lista: string;
  /** Subtotal del total de la hoja (sin IVA), calculado en el dominio. */
  subtotal_lista: string;
  /** IVA del total de la hoja, calculado en el dominio. */
  iva_lista: string;
  /** Ajuste añadido por el redondeo a la centena (0.00 si está apagado). */
  ajuste_redondeo: string;
  descuento: string;
  /** Un plan por plazo activo, de menor a mayor. */
  pagos: PagoMsi[];
}

/** Desglose exacto de un total CON IVA (subtotal + IVA = total), siempre
 * calculado en el dominio; el navegador solo lo muestra. */
export interface DesgloseIva {
  subtotal: string;
  iva: string;
  total: string;
}

/** Estado de la última carga de la lista de arroba: si ya está la lista del
 *  día, «Actualizar» no vuelve a pedir el XLSX. */
export interface ListLoadStatus {
  arroba_loaded_today: boolean;
  arroba_loaded_at: string | null;
  arroba_list_date: string | null;
}

/** Ajustes tal como los entrega el backend, con la vista previa que muestra
 *  Ajustes sobre un precio base de ejemplo. */
export interface QuoteSettingsDto extends QuoteSettings {
  /** Plazos que la interfaz ofrece (3, 6, 9, 12 y 18 meses). */
  meses_disponibles: number[];
  vista_previa: PrecioLista;
}

/** Todo lo que necesita la hoja de cotización, en una sola llamada. */
export interface QuoteData {
  report: ProfitReport;
  settings: QuoteSettings;
  precio: PrecioLista;
  /** Bloques de la descripción final ya resueltos, listos para imprimir. */
  modulos: BloqueHoja[];
}

export interface SaleNoteLine {
  component_id: string;
  sku: string;
  description: string;
  kind: string;
  serial: string;
  price: string;
}

export interface SaleNoteRecord {
  number: string;
  quote_number: string | null;
  /** NULL en ventas individuales de ensambles y en notas de ensamble. */
  assembly_id: string | null;
  /** Cotización individual de origen (flujo de ventas). */
  direct_quote_id: string | null;
  created_at: string;
  lines: SaleNoteLine[];
}

export interface CartItem {
  component_id: string;
  quantity: number;
}

export interface CatalogFilters {
  brands: string[];
  departments: string[];
}
