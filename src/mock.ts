// Mock del backend para desarrollo en navegador (sin Tauri).
// Reproduce las reglas del dominio en TypeScript usando la MISMA semilla
// data/catalog_seed.json. En la app real (Tauri) este archivo nunca se usa:
// api.ts enruta a los comandos Rust cuando window.__TAURI_INTERNALS__ existe.
import { SLOTS } from './meta';
import { TAXONOMY } from './mockTaxonomy';
import { OWN_SUBCATEGORY, findSubcategory } from './taxonomy';
import type {
  AlcanceModulo,
  AlcanceRedondeo,
  Assembly,
  BloqueHoja,
  CartItem,
  AssemblySummary,
  CatalogOverview,
  ClassificationSuggestion,
  ComponentDetail,
  ComponentDto,
  Kind,
  CostBreakdown,
  DesgloseIva,
  DirectQuote,
  ListLoadStatus,
  MergeReport,
  ModuloHoja,
  ModulosHoja,
  ModulosHojaDto,
  PrecioLista,
  ProfitLine,
  ProfitReport,
  ProfitTotals,
  QuoteSettings,
  QuoteSettingsDto,
  RateInfo,
  ReclassifyReport,
  ValidationIssue,
  ValidationReport,
} from './types';

interface SeedComponent {
  id: string;
  sku: string;
  barcode: string | null;
  description: string;
  brand: string;
  department: string;
  kind: string;
  condition: 'nuevo' | 'usado';
  price: { amount: string; currency: 'USD' | 'MXP' };
  on_promotion: boolean;
  stock: Record<string, number>;
  source: 'lista' | 'manual';
  supplier?: string;
  specs: Record<string, unknown>;
  /** Corrección manual de precio (oferta de lista, protegida del import). */
  price_override?: { amount: string; currency: 'USD' | 'MXP' } | null;
  /** Corrección manual de existencia (misma protección). */
  stock_override?: number | null;
  /** Subcategoría puesta a mano en el formulario; sin ella se deduce del
   *  tipo y de la descripción. */
  subcategory?: string;
  /** Corrección manual de la subcategoría sobre un SKU de lista (protegida
   *  del import, como en el backend). */
  subcategory_override?: string | null;
}

// Semilla opcional: en el navegador se intenta leer /data/catalog_seed.json
// (el archivo NO va en el repo; cada instalación genera el suyo con el
// script de Python o importa un Excel). Sin semilla, catálogo vacío.
interface SeedFile {
  source_file: string;
  list_date: string;
  exchange_rate: string;
  exchange_rule: string;
  components: SeedComponent[];
}

let seedData: SeedFile | null = null;

async function ensureSeed(): Promise<SeedFile> {
  if (seedData) return seedData;
  try {
    const r = await fetch('/data/catalog_seed.json');
    if (!r.ok) throw new Error(String(r.status));
    seedData = (await r.json()) as SeedFile;
  } catch {
    seedData = {
      source_file: 'sin lista importada',
      list_date: '',
      exchange_rate: '19',
      exchange_rule: 'Importa un Excel de proveedor en Ajustes → Catálogo.',
      components: [],
    };
  }
  state.rate = seedData.exchange_rate;
  state.components = [...seedFile().components].sort(
    (a, b) =>
      KIND_ORDER.indexOf(a.kind) - KIND_ORDER.indexOf(b.kind) ||
      a.description.localeCompare(b.description),
  );
  return seedData;
}

function seedFile(): SeedFile {
  return seedData as SeedFile;
}

const KIND_ORDER = [
  'cpu', 'motherboard', 'ram', 'storage', 'psu', 'case',
  'cooler_air', 'cooler_liquid', 'gpu', 'monitor',
  'keyboard', 'mouse', 'keyboard_mouse_kit', 'expansion_card', 'software', 'other',
];

function ceilRate(rate: string): number {
  return Math.ceil(parseFloat(rate));
}

function toMxp(price: { amount: string; currency: string }, eff: number): string {
  if (price.currency === 'MXP') return price.amount;
  return (parseFloat(price.amount) * eff).toFixed(2);
}

interface MockState {
  components: SeedComponent[];
  rate: string;
  rateOverridden: boolean;
  assemblies: Map<string, Assembly>;
  /** Cotizaciones individuales (flujo de ventas). */
  directQuotes: Map<string, DirectQuote>;
  quoteCounters: Map<string, number>;
  saleNoteCounters: Map<string, number>;
  saleNotes: unknown[];
}

// Configuración del feed XML de CVA (mock en memoria; el import real
// solo existe en la app de escritorio).
let mockFeedConfig: { cliente: string; configured: boolean } = {
  cliente: '',
  configured: false,
};

// Ajustes de la cotización (mock en memoria; sin guardar = los de fábrica).
let mockQuoteSettings: QuoteSettings | null = null;

const AJUSTES_DE_FABRICA: QuoteSettings = {
  tasa_mensual: '1',
  meses: [3, 6],
  trato: 'tu',
  razon_social: 'Distribuidora, Comercializadora y Fabricante de Hardware y Software Nykniu',
  rfc: 'DCF260701TR0',
  attended_by: '',
  redondear_centena: false,
  redondear_alcance: 'ambos',
};

const MESES_DISPONIBLES = [3, 6, 9, 12, 18];

/** Precio base de la vista previa de Ajustes ($10,000.00, en centavos). */
const VISTA_PREVIA_BASE = 1000000;

/** Ajustes tal como llegan en los argumentos del comando. */
function ajustesDesde(raw: unknown): QuoteSettings {
  const r = (raw ?? {}) as Record<string, unknown>;
  return {
    tasa_mensual: String(r.tasa_mensual ?? '').trim(),
    meses: Array.isArray(r.meses)
      ? r.meses.map(Number).filter((n) => Number.isInteger(n) && n > 0)
      : [],
    trato: r.trato === 'usted' ? 'usted' : 'tu',
    razon_social: String(r.razon_social ?? ''),
    rfc: String(r.rfc ?? ''),
    attended_by: String(r.attended_by ?? ''),
    redondear_centena: Boolean(r.redondear_centena),
    redondear_alcance: ((): AlcanceRedondeo => {
      const rawAlcance = String(r.redondear_alcance ?? '').trim().toLowerCase();
      return rawAlcance === 'preensambles' || rawAlcance === 'personalizados' || rawAlcance === 'ambos'
        ? rawAlcance
        : 'ambos';
    })(),
  };
}

/** Mismas reglas de captura que QuoteSettings::validate del dominio. La
 *  lista vacía de meses es válida (meses apagados) y la comisión cargada
 *  (mensual × plazo más largo) no puede llegar al 100 %. */
function validarAjustes(s: QuoteSettings): void {
  const tasa = Number(s.tasa_mensual);
  if (s.tasa_mensual === '' || Number.isNaN(tasa) || tasa < 0 || tasa > 20) {
    throw new Error('La comisión mensual debe estar entre 0 y 20%.');
  }
  // Dos decimales con tolerancia (1e-6): la igualdad exacta rechaza valores
  // legítimos como 0.07 o 1.1 por el error de punto flotante.
  if (Math.abs(Math.round(tasa * 100) - tasa * 100) > 1e-6) {
    throw new Error('La comisión mensual admite hasta 2 decimales.');
  }
  const meses = [...new Set(s.meses)].sort((a, b) => a - b);
  // Vacío = meses sin intereses apagados: captura válida.
  if (meses.some((n) => n < 1 || n > 48)) throw new Error('Los plazos deben ir de 1 a 48 meses.');
  if (meses.length > 0 && meses[meses.length - 1] * tasa >= 100) {
    throw new Error('La comisión cargada (mensual × plazo más largo) debe ser menor al 100%.');
  }
  if (s.razon_social.trim() === '') throw new Error('Captura la razón social.');
  const rfc = s.rfc.trim().toUpperCase();
  if ((rfc.length !== 12 && rfc.length !== 13) || !/^[A-Z0-9]+$/.test(rfc)) {
    throw new Error('El RFC debe tener 12 o 13 letras y números.');
  }
}

/** Centena superior en centavos: 905,600 → 910,000; múltiplo exacto no sube. */
function ceilCentenaCents(c: number): number {
  return c <= 0 ? 0 : Math.ceil(c / 10000) * 10000;
}

/** Misma regla que `escalar_lineas` del dominio: escala cada renglón
 *  (los 0.00 se quedan en 0) y el residuo de centavos lo absorbe el último
 *  renglón con precio > 0, para que la suma cierre en el objetivo. */
function escalarCentavos(
  origen: number[],
  num: number,
  den: number,
  objetivo: number,
): number[] {
  const out = origen.map((v) => (v > 0 ? Math.round((v * num) / den) : 0));
  const residuo = objetivo - out.reduce((n, v) => n + v, 0);
  if (residuo !== 0) {
    for (let i = origen.length - 1; i >= 0; i--) {
      if (origen[i] > 0) {
        out[i] += residuo;
        break;
      }
    }
  }
  return out;
}

/** Misma regla que `aplica_redondeo` del dominio: el redondeo a la centena
 *  aplica a cotizaciones de ENSAMBLE según el alcance; las ventas
 *  individuales no se redondean. */
function aplicaRedondeo(ajustes: QuoteSettings, quoteType: 'preensamble' | 'personalizado'): boolean {
  if (!ajustes.redondear_centena) return false;
  if (ajustes.redondear_alcance === 'ambos') return true;
  return ajustes.redondear_alcance === (quoteType === 'preensamble' ? 'preensambles' : 'personalizados');
}

/** Misma regla que precio_lista del dominio: cada renglón se carga
 *  DIVIDIENDO entre (1 − c) con c = tasa × plazo más largo, el total es la
 *  suma de los renglones cargados y el descuento regresa al precio base.
 *  Con `redondear` el total sube al múltiplo de $100 superior
 *  (prorrateado) y el descuento conserva el porcentaje exacto. Sin plazos
 *  activos no hay meses sin intereses: comisión 0, sin pagos y sin
 *  redondeo — la hoja va al precio base.
 *  Los importes van en centavos enteros. */
function precioLista(base: number[], ajustes: QuoteSettings, redondear = ajustes.redondear_centena): PrecioLista {
  const meses = [...new Set(ajustes.meses)].sort((a, b) => a - b);
  if (meses.length === 0) {
    // Misma regla que Rust: sin meses la hoja va al precio base.
    const totalBase = base.reduce((n, c) => n + c, 0);
    const sub = Math.round((totalBase * 100) / 116);
    return {
      comision_pct: '0',
      recargo_pct: '0',
      plazo_referencia: null,
      lineas: base.map((c) => (c / 100).toFixed(2)),
      lineas_contado: base.map((c) => (c / 100).toFixed(2)),
      total_base: (totalBase / 100).toFixed(2),
      total_contado: (totalBase / 100).toFixed(2),
      subtotal_contado: (sub / 100).toFixed(2),
      iva_contado: ((totalBase - sub) / 100).toFixed(2),
      total_lista: (totalBase / 100).toFixed(2),
      subtotal_lista: (sub / 100).toFixed(2),
      iva_lista: ((totalBase - sub) / 100).toFixed(2),
      ajuste_redondeo: '0.00',
      descuento: '0.00',
      pagos: [],
    };
  }
  const masLargo = meses[meses.length - 1];
  const cBp = Math.round(Number(ajustes.tasa_mensual) * masLargo * 100);
  if (!(cBp >= 0) || cBp >= 10000) {
    throw new Error('La comisión cargada debe ser menor al 100%.');
  }
  const lineasBrutas = base.map((c) => Math.round((c * 10000) / (10000 - cBp)));
  const totalBase = base.reduce((n, c) => n + c, 0);
  const totalBruto = lineasBrutas.reduce((n, c) => n + c, 0);

  let lineas: number[];
  let totalLista: number;
  let ajusteRedondeo: number;
  let descuento: number;
  let totalContado: number;
  let lineasContado: number[];
  if (redondear && totalBruto > 0) {
    totalLista = ceilCentenaCents(totalBruto);
    ajusteRedondeo = totalLista - totalBruto;
    lineas = ajusteRedondeo === 0
      ? lineasBrutas
      : escalarCentavos(lineasBrutas, totalLista, totalBruto, totalLista);
    descuento = Math.round((totalLista * cBp) / 10000);
    totalContado = totalLista - descuento;
    lineasContado = cBp === 0
      ? [...lineas]
      : escalarCentavos(lineas, 10000 - cBp, 10000, totalContado);
  } else {
    lineas = lineasBrutas;
    totalLista = totalBruto;
    ajusteRedondeo = 0;
    totalContado = totalBase;
    descuento = totalLista - totalContado;
    lineasContado = [...base];
  }

  const pagos = meses.map((n) => {
    const pago = Math.round(totalLista / n);
    const ultimo = totalLista - pago * (n - 1);
    return {
      meses: n,
      pago: (pago / 100).toFixed(2),
      ultimo_pago: ultimo === pago ? null : (ultimo / 100).toFixed(2),
      total: (totalLista / 100).toFixed(2),
    };
  });
  // Desglose del total en centavos enteros (sin dividir entre 1.16 en
  // flotante), igual que hace el dominio en Rust.
  const subLista = Math.round((totalLista * 100) / 116);
  const subContado = Math.round((totalContado * 100) / 116);
  return {
    comision_pct: String(cBp / 100),
    recargo_pct: String((cBp / (10000 - cBp)) * 100),
    plazo_referencia: masLargo,
    lineas: lineas.map((c) => (c / 100).toFixed(2)),
    lineas_contado: lineasContado.map((c) => (c / 100).toFixed(2)),
    total_base: (totalBase / 100).toFixed(2),
    total_contado: (totalContado / 100).toFixed(2),
    subtotal_contado: (subContado / 100).toFixed(2),
    iva_contado: ((totalContado - subContado) / 100).toFixed(2),
    total_lista: (totalLista / 100).toFixed(2),
    subtotal_lista: (subLista / 100).toFixed(2),
    iva_lista: ((totalLista - subLista) / 100).toFixed(2),
    ajuste_redondeo: (ajusteRedondeo / 100).toFixed(2),
    descuento: (descuento / 100).toFixed(2),
    pagos,
  };
}

function quoteSettingsDto(s: QuoteSettings): QuoteSettingsDto {
  return {
    ...s,
    meses_disponibles: MESES_DISPONIBLES,
    vista_previa: precioLista([VISTA_PREVIA_BASE], s),
  };
}

// ---------------------------------------------------------------------
// Módulos de la descripción final (misma regla que domain/quote_modules.rs)
// ---------------------------------------------------------------------

const IDS_FIJOS = ['incluye', 'pagar', 'entrega', 'vigencia', 'garantia'] as const;
const MAX_MODULOS_NUEVOS = 10;

/** Los cinco módulos de fábrica con los textos de la hoja fija (los mismos
 *  que domain/quote_modules.rs). */
const MODULOS_DE_FABRICA: ModulosHoja = {
  garantia_dos_anos: true,
  modulos: [
    {
      id: 'incluye',
      titulo: 'Qué incluye',
      activo: true,
      alcance: 'equipos',
      lista: true,
      textos: {
        'ensamble.tu': [
          'Ensamble y acomodo de cables',
          'Instalación y actualización de Windows 11 Pro',
          'Pruebas de estrés y temperatura antes de enviar',
          'Empaque con protección para envío',
          'Envío gratis a todo México con número de guía para rastrearlo',
          'Factura a tu nombre',
          '{garantia_corta} de garantía por escrito',
        ].join('\n'),
        'ensamble.usted': [
          'Ensamble y acomodo de cables',
          'Instalación y actualización de Windows 11 Pro',
          'Pruebas de estrés y temperatura antes de enviar',
          'Empaque con protección para envío',
          'Envío gratis a todo México con número de guía para rastrearlo',
          'Factura a su nombre',
          '{garantia_corta} de garantía por escrito',
        ].join('\n'),
      },
    },
    {
      id: 'pagar',
      titulo: 'Cómo pagar',
      activo: true,
      alcance: 'ambos',
      lista: false,
      textos: {
        tu: [
          'El pago es completo al ordenar: con él compramos tus piezas y reservamos el precio.',
          'Transferencia, efectivo en OXXO o tarjeta por enlace de pago.',
          '{solo-msi}Con tarjeta también puedes pagar a meses:',
          '{tabla}',
          '{solo-msi}A meses el total es el mismo: no pagas intereses.',
        ].join('\n'),
        usted: [
          'El pago es completo al ordenar: con él compramos sus piezas y reservamos el precio.',
          'Transferencia, efectivo en OXXO o tarjeta por enlace de pago.',
          '{solo-msi}Con tarjeta también puede pagar a meses:',
          '{tabla}',
          '{solo-msi}A meses el total es el mismo: no paga intereses.',
        ].join('\n'),
      },
    },
    {
      id: 'entrega',
      titulo: 'Tiempo de entrega',
      activo: true,
      alcance: 'equipos',
      lista: true,
      textos: {
        'ensamble.tu': [
          'Armado: 2 días hábiles a partir de tu pago.',
          'Envío: 5 días hábiles más, con número de guía para rastrearlo.',
          'Te enviamos fotos de la compra de tus piezas y del armado.',
        ].join('\n'),
        'ensamble.usted': [
          'Armado: 2 días hábiles a partir de su pago.',
          'Envío: 5 días hábiles más, con número de guía para rastrearlo.',
          'Le enviamos fotos de la compra de sus piezas y del armado.',
        ].join('\n'),
      },
    },
    {
      id: 'vigencia',
      titulo: 'Vigencia',
      activo: true,
      alcance: 'ambos',
      lista: false,
      textos: {
        tu: 'Los precios se mantienen fijos durante los 15 días naturales de vigencia.\nLas piezas están sujetas a la existencia de nuestros proveedores.',
        usted: 'Los precios se mantienen fijos durante los 15 días naturales de vigencia.\nLas piezas están sujetas a la existencia de nuestros proveedores.',
      },
    },
    {
      id: 'garantia',
      titulo: 'Garantía',
      activo: true,
      alcance: 'ambos',
      lista: false,
      textos: {
        'ensamble.tu': 'Tu equipo está cubierto por {garantia} de garantía por Nykniu sobre el ensamble, además de la garantía del fabricante de cada componente. No cubre daños físicos, software no original, malware ni ransomware. Para un reclamo se necesita la nota o factura y se hace una revisión previa.',
        'ensamble.usted': 'Su equipo está cubierto por {garantia} de garantía por Nykniu sobre el ensamble, además de la garantía del fabricante de cada componente. No cubre daños físicos, software no original, malware ni ransomware. Para un reclamo se necesita la nota o factura y se hace una revisión previa.',
        'ensamble.usado': 'Las piezas marcadas como usadas o reacondicionadas tienen 6 meses de garantía sobre esa pieza; el resto del equipo conserva sus {garantia_corta}.',
        'productos.tu': 'Tus productos están cubiertos por 365 días naturales de garantía por Nykniu, además de la garantía del fabricante de cada uno. No cubre daños físicos, software no original, malware ni ransomware. Para un reclamo se necesita la nota o factura y se hace una revisión previa.',
        'productos.usted': 'Sus productos están cubiertos por 365 días naturales de garantía por Nykniu, además de la garantía del fabricante de cada uno. No cubre daños físicos, software no original, malware ni ransomware. Para un reclamo se necesita la nota o factura y se hace una revisión previa.',
        'productos.usado': 'Las piezas marcadas como usadas o reacondicionadas tienen 6 meses de garantía sobre esa pieza; el resto conserva sus 365 días.',
      },
    },
  ],
};

// Los módulos guardados en memoria (el mock no tiene base persistente).
let mockModulos: ModulosHoja | null = null;

function moduloFabrica(id: string): ModuloHoja {
  const m = MODULOS_DE_FABRICA.modulos.find((x) => x.id === id);
  if (!m) throw new Error('id fijo desconocido: ' + id);
  return JSON.parse(JSON.stringify(m)) as ModuloHoja;
}

/** Misma regla que `ModulosHoja::normalizada` en Rust. */
function modulosNormalizados(m: ModulosHoja): ModulosHoja {
  const fijos = IDS_FIJOS.map((id) => {
    const fabrica = moduloFabrica(id);
    const existente = m.modulos.find((x) => x.id === id);
    if (!existente) return fabrica;
    return {
      ...existente,
      titulo: existente.titulo.trim(),
      // Alcance y formato de los fijos: atados a la hoja.
      alcance: fabrica.alcance,
      lista: fabrica.lista,
    };
  });
  const propios = m.modulos
    .filter((x) => !(IDS_FIJOS as readonly string[]).includes(x.id))
    .map((x) => ({ ...x, titulo: x.titulo.trim() }));
  return { garantia_dos_anos: m.garantia_dos_anos, modulos: [...fijos, ...propios] };
}

/** Misma regla que `ModulosHoja::validar` en Rust. */
function validarModulos(m: ModulosHoja): void {
  let propios = 0;
  const vistos = new Set<string>();
  for (const mod of m.modulos) {
    if (mod.titulo.trim() === '') throw new Error('Escribe el título del módulo.');
    if ([...mod.titulo].length > 60) throw new Error('El título del módulo admite hasta 60 caracteres.');
    const esFijo = (IDS_FIJOS as readonly string[]).includes(mod.id);
    let hayTexto = false;
    for (const texto of Object.values(mod.textos)) {
      const lineas = texto.split('\n').map((l) => l.trim()).filter((l) => l !== '');
      if ([...texto].length > 2000 || lineas.length > 30 || lineas.some((l) => [...l].length > 400)) {
        throw new Error('Un módulo admite hasta 30 líneas de 400 caracteres.');
      }
      if (!esFijo && lineas.some((l) => l.includes('{tabla}'))) {
        throw new Error('La tabla de pagos ({tabla}) solo puede ir en «Cómo pagar».');
      }
      if (lineas.length > 0) hayTexto = true;
    }
    if (!esFijo) {
      propios++;
      if (!hayTexto) {
        throw new Error(`El módulo «${mod.titulo}» no tiene texto: escribe al menos uno o quítalo.`);
      }
    }
  }
  if (propios > MAX_MODULOS_NUEVOS) throw new Error('No se pueden agregar más de 10 módulos.');
  for (const mod of m.modulos) {
    if (!/^[a-z0-9-]{1,40}$/.test(mod.id)) {
      throw new Error('El identificador del módulo debe tener entre 1 y 40 letras minúsculas, números o guiones.');
    }
    if (vistos.has(mod.id)) throw new Error('Hay dos módulos con el mismo identificador.');
    vistos.add(mod.id);
  }
}

/** Misma regla que `ModulosHoja::bloques` en Rust. */
function bloquesDe(
  m: ModulosHoja,
  variante: 'ensamble' | 'productos',
  trato: 'tu' | 'usted',
  conMsi: boolean,
  hayUsado: boolean,
): BloqueHoja[] {
  let garantia: string;
  let garantiaCorta: string;
  if (variante === 'ensamble') {
    [garantia, garantiaCorta] = m.garantia_dos_anos
      ? ['2 años (730 días naturales)', '2 años']
      : ['1 año (365 días naturales)', '1 año'];
  } else {
    [garantia, garantiaCorta] = ['365 días naturales', '365 días'];
  }
  const enAlcance = (alcance: AlcanceModulo) =>
    // Misma regla que Rust: 'ambos' cubre las dos variantes; 'equipos' es la
    // hoja de ensamble y 'productos' la de productos sueltos.
    alcance === 'ambos'
    || (alcance === 'equipos' && variante === 'ensamble')
    || (alcance === 'productos' && variante === 'productos');
  // Reglas 3, 5 y 6: recortar, descartar vacías, quitar `{solo-msi}` sin
  // meses y sustituir las marcas de garantía.
  const sustituir = (l: string) =>
    l.split('{garantia_corta}').join(garantiaCorta).split('{garantia}').join(garantia);
  const lineasLimpias = (texto: string): (string | null)[] =>
    texto.split('\n').map((linea) => {
      const l = linea.trim();
      if (l === '') return null;
      if (l.startsWith('{solo-msi}')) {
        if (!conMsi) return null;
        return sustituir(l.slice('{solo-msi}'.length));
      }
      return sustituir(l);
    });

  const out: BloqueHoja[] = [];
  for (const mod of m.modulos) {
    if (!mod.activo || !enAlcance(mod.alcance)) continue;
    // Regla 2: `"{variante}.{trato}"` y luego `"{trato}"`.
    const texto = mod.textos[`${variante}.${trato}`] ?? mod.textos[trato];
    if (texto === undefined) continue;
    const introduccion: string[] = [];
    const cierre: string[] = [];
    let conTabla = false;
    for (const linea of lineasLimpias(texto)) {
      if (linea === null) continue;
      // Regla 4: la primera `{tabla}` parte el texto; las demás se descartan.
      if (linea === '{tabla}') {
        conTabla = true;
        continue;
      }
      (conTabla ? cierre : introduccion).push(linea);
    }
    // Regla 7: el aviso de piezas usadas, al final del cierre.
    if (hayUsado) {
      const usado = mod.textos[`${variante}.usado`];
      if (usado !== undefined) {
        for (const linea of lineasLimpias(usado)) {
          if (linea !== null) cierre.push(linea);
        }
      }
    }
    out.push({
      id: mod.id,
      titulo: mod.titulo,
      lista: mod.lista,
      con_tabla: conTabla,
      introduccion,
      cierre,
    });
  }
  return out;
}

function modulosDto(): ModulosHojaDto {
  const guardados = modulosNormalizados(mockModulos ?? MODULOS_DE_FABRICA);
  return { ...guardados, originales: MODULOS_DE_FABRICA };
}

const state: MockState = {
  saleNoteCounters: new Map(),
  saleNotes: [],
  quoteCounters: new Map(),
  components: [], // se llena en ensureSeed() con la semilla opcional
  rate: '19',
  rateOverridden: false,
  assemblies: new Map(),
  directQuotes: new Map(),
};

/** Folio DDMMAA-NC del día. Es el MISMO contador para las cotizaciones de
 *  ensamble y las individuales: no se repite entre flujos. */
function siguienteFolioCotizacion(): string {
  const now = new Date();
  const key = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}-${String(now.getDate()).padStart(2, '0')}`;
  const n = (state.quoteCounters.get(key) ?? 0) + 1;
  state.quoteCounters.set(key, n);
  const dd = String(now.getDate()).padStart(2, '0');
  const mm = String(now.getMonth() + 1).padStart(2, '0');
  const yy = String(now.getFullYear()).slice(-2);
  return `${dd}${mm}${yy}-${n}`;
}

// ---------------------------------------------------------------------
// Cotizaciones individuales (flujo de ventas)
// ---------------------------------------------------------------------

function textoOp(texto: unknown): string | null {
  const s = String(texto ?? '').trim();
  return s === '' ? null : s;
}

function newDirectQuote(clientName: unknown, attendedBy: unknown): DirectQuote {
  const now = new Date().toISOString();
  return {
    id: crypto.randomUUID(),
    quote_number: null,
    client_name: textoOp(clientName),
    attended_by: textoOp(attendedBy),
    created_at: now,
    updated_at: now,
    items: [],
    note_number: null,
    archived_at: null,
  } as DirectQuote;
}

function directQuoteSummary(q: DirectQuote) {
  return {
    id: q.id,
    quote_number: q.quote_number,
    client_name: q.client_name,
    item_count: q.items.length,
    total_quantity: q.items.reduce((n, i) => n + i.quantity, 0),
    note_number: q.note_number,
    updated_at: q.updated_at,
    archived_at: q.archived_at,
  };
}

/** Misma regla que `ensure_sellable` en Rust: una cotización archivada o
 *  vencida no se confirma, no toma folio y no emite nota. */
function rechazarNoVendible(asm: Assembly): void {
  const folio = asm.quote_number ?? 'sin folio';
  if (asm.archived_at) {
    throw new Error(`La cotización ${folio} está archivada: restáurala para usarla.`);
  }
  if (statusOf(asm) === 'caducada') {
    const vence = expiryDate(asm.quote_type ?? 'personalizado', new Date(asm.created_at));
    throw new Error(
      `La cotización ${folio} está vencida (desde el ${vence.split('-').reverse().join('/')}): ` +
      'genera una nueva desde aquí para venderla.',
    );
  }
}

/** Ganancia del carrito con objetivo (misma regla que los ensambles: el
 *  ajuste reparte sobre el subtotal y el IVA se recalcula). */
function cartReportMock(
  items: CartItem[],
  percent: number,
  target: string | null | undefined,
): ProfitReport {
  const report = computeCartProfit(items, percent);
  const t = target != null && target !== '' ? parseFloat(target) : null;
  if (t != null && !isNaN(t) && report.lines.length > 0) {
    const current = report.totals.price;
    const difference = r2(t - parseFloat(current));
    const deltaSubtotal = r2(difference / 1.16);
    const per = r2(deltaSubtotal / report.lines.length);
    report.lines.forEach((l, i) => {
      const adj = i === report.lines.length - 1
        ? r2(deltaSubtotal - per * (report.lines.length - 1))
        : per;
      l.adjustment = adj.toFixed(2);
      l.final_profit = r2(parseFloat(l.base_profit) + adj).toFixed(2);
      l.iva = r2((parseFloat(l.cost) + parseFloat(l.final_profit)) * 0.16).toFixed(2);
      l.price = r2(parseFloat(l.cost) + parseFloat(l.final_profit) + parseFloat(l.iva)).toFixed(2);
    });
    const totalNow = r2(report.lines.reduce((n, l) => n + parseFloat(l.price), 0));
    const residual = r2(t - totalNow);
    if (residual !== 0) {
      const last = report.lines[report.lines.length - 1];
      last.iva = r2(parseFloat(last.iva) + residual).toFixed(2);
      last.price = r2(parseFloat(last.cost) + parseFloat(last.final_profit) + parseFloat(last.iva)).toFixed(2);
    }
    report.target = t.toFixed(2);
    report.difference = difference.toFixed(2);
    report.adjustment_per_line = per.toFixed(2);
    recomputeTotals(report);
  }
  return report;
}

/** Subcategoría propia del tipo de ensamble (la semilla del navegador no
 *  trae la suya). Es la de `Subcategory::fallback_for` en Rust, salvo que el
 *  tipo «otro» cae en «Otros»: aquí no hay productos sin clasificar. */
const SUBCATEGORIA_PROPIA: Record<string, string> = {
  ...OWN_SUBCATEGORY,
  other: 'misc',
};

function subcategoryForKind(kind: string, specs: Record<string, unknown>, descripcion = ''): string {
  if (kind === 'storage' && specs.storage_kind === 'hdd') return 'internal_hdd';
  // Los tipo «otro» de la semilla no traen subcategoría: se deducen del texto.
  if (kind === 'other') return classifyMock(descripcion) ?? SUBCATEGORIA_PROPIA.other;
  return SUBCATEGORIA_PROPIA[kind] ?? 'unclassified';
}

/** Reglas de texto mínimas sobre la misma taxonomía, de la más específica a
 *  la más general. Sirven a la sugerencia de la captura manual y para ubicar
 *  los tipo «otro» de la semilla. La app de escritorio usa el clasificador de
 *  Rust (`suggest_classification`), que es más fino. */
const SUGERENCIAS: [RegExp, string][] = [
  [/^POWER ?BANK|^CARGADOR/, 'chargers'],
  [/MICRO ?SD|^MEMORIA SD\b/, 'memory_cards'],
  [/^MEMORIA USB|DATA TRAVELER/, 'usb_drives'],
  [/\bEXTERNO\b/, 'external_drives'],
  [/^GABINETE .*PARA (SSD|SDD|HDD)/, 'drive_enclosures'],
  [/^QUEMADOR/, 'optical_drives'],
  [/^MINI PC\b/, 'mini_pcs'],
  [/\bSWITCH\b/, 'switches'],
  [/CABLE (DE )?CORRIENTE/, 'power_cables'],
  [/MOUSEPAD|^PAD PARA TECLADO/, 'mouse_pads'],
  [/^SILLA/, 'furniture'],
  [/^ESCRITORIO/, 'desks'],
  [/^SOPORTE (PARA ESCRITORIO|ACTECK)/, 'mounts'],
  [/^BOCINAS/, 'speakers'],
  [/^AUD[IÍ]FONOS|^AURICULARES/, 'headsets'],
  [/^CAMARA /, 'webcams'],
  [/^HUB |^ADAPTADOR ACTECK USB/, 'usb_adapters'],
  [/^ADAPTADOR DE RED WIFI/, 'network_cards'],
  [/^LECTOR DE MEMORIA|^BRACKET|^BASE ENFRIADORA/, 'computer_accessory'],
  [/\bTECLADO\b/, 'keyboards'],
  [/\bMOUSE\b|\bRATON\b/, 'mice'],
  [/\bMONITOR\b/, 'monitors'],
  [/\bPROCESADOR\b|\bCPU\b/, 'cpus'],
  [/TARJETA MADRE|MOTHERBOARD/, 'motherboards'],
  [/\bFUENTE\b|\bPSU\b/, 'psus'],
  [/\bGABINETE\b/, 'cases'],
  [/TARJETA DE VIDEO|GRAFICA|\bGPU\b|\bRTX|\bGTX/, 'gpus'],
  [/\bMEMORIA\b|SODIMM|\bDIMM\b|\bDDR\d/, 'ram'],
  [/\bIMPRESORA/, 'printers'],
  [/\bTONER\b|\bCARTUCHO/, 'printer_supplies'],
  [/\bLAPTOP\b|\bNOTEBOOK\b/, 'laptops'],
  [/\bCABLE/, 'cables'],
  [/\bSSD\b|DISCO DURO|\bHDD\b/, 'internal_ssd'],
];

function classifyMock(descripcion: string): string | undefined {
  const texto = descripcion.trim().toUpperCase();
  return SUGERENCIAS.find(([re]) => re.test(texto))?.[1];
}

function suggestMock(descripcion: string): ClassificationSuggestion {
  const texto = descripcion.trim().toUpperCase();
  const subcategory = classifyMock(descripcion) ?? 'unclassified';
  const specs: Record<string, unknown> = {};
  const ddr = texto.match(/\bDDR(\d)\b/)?.[1];
  if (ddr) specs.ddr = `DDR${ddr}`;
  const capacidad = texto.match(/(\d+)\s?(GB|TB)\b/);
  if (capacidad) {
    specs.capacity_gb = Number(capacidad[1]) * (capacidad[2] === 'TB' ? 1000 : 1);
    specs.capacity_raw = `${capacidad[1]}${capacidad[2]}`;
  }
  if (subcategory === 'psus') {
    const watts = texto.match(/(\d{3,4})\s?W\b/)?.[1];
    if (watts) specs.wattage = Number(watts);
  }
  return {
    subcategory,
    kind: findSubcategory(TAXONOMY, subcategory)?.kind ?? 'other',
    specs,
  } as ClassificationSuggestion;
}

/** Informe del mock para probar la interfaz de mantenimiento: sale del
 *  propio catálogo del navegador y no cambia nada (la app de escritorio
 *  hace la fusión y la reclasificación de verdad). */
function mergeMock(aplicado: boolean): MergeReport {
  const base = state.components.find((c) => c.source !== 'manual') ?? state.components[0];
  if (!base) {
    return { aplicado, respaldo: null, fusiones: [], renombres: [], sin_codigo: 0 };
  }
  return {
    aplicado,
    respaldo: aplicado ? '/Mock/presupuestos.respaldo-20261211-101500.db' : null,
    fusiones: [{
      sku: base.sku,
      sku_duplicado: `${base.sku},7501234567890`,
      descripcion: base.description,
      ofertas_movidas: ['cva'],
      ofertas_descartadas: [],
      correccion_descartada: false,
    }],
    renombres: [],
    sin_codigo: 1,
  };
}

function reclassifyMock(aplicado: boolean): ReclassifyReport {
  const cambios = state.components.slice(0, 3).map((c) => ({
    sku: c.sku,
    descripcion: c.description,
    tipo_antes: c.kind as Kind,
    tipo_despues: c.kind as Kind,
    subcategoria_antes: 'unclassified',
    subcategoria_despues: subcategoryForKind(c.kind, c.specs ?? {}, c.description),
  }));
  return {
    aplicado,
    respaldo: aplicado ? '/Mock/presupuestos.respaldo-20261211-101500.db' : null,
    total: state.components.length,
    cambian_tipo: 0,
    cambian_subcategoria: cambios.length,
    sin_clasificar: 0,
    con_correccion_manual: 0,
    cambios,
  };
}

function asDetail(c: SeedComponent): ComponentDetail {
  const stock = {
    a_cen: c.stock?.a_cen ?? 0,
    ave_2: c.stock?.ave_2 ?? 0,
    cedis: c.stock?.cedis ?? 0,
    cmal: c.stock?.cmal ?? 0,
    gdl: c.stock?.gdl ?? 0,
  };
  const sellableBase = stock.a_cen + stock.ave_2 + stock.cedis;
  // Corrección manual de existencia: gana sobre la lista, como en el backend.
  const stockOverride = c.stock_override ?? null;
  const sellable = stockOverride ?? sellableBase;
  const price = c.price_override ?? c.price;
  // Misma regla que Rust: el DTO no expone `stock` (solo totales y ofertas).
  const { stock: _rawStock, ...rest } = c;
  return {
    ...rest,
    specs: c.specs ?? {},
    subcategory: c.subcategory_override ?? c.subcategory ?? subcategoryForKind(c.kind, c.specs ?? {}, c.description),
    price,
    supplier: c.supplier ?? 'arroba',
    offer_stocks: stock,
    stock_ensamble_total: sellable,
    stock_individual_total: sellable,
    cd_only_best: false,
    offers: [
      {
        supplier: c.supplier ?? 'arroba',
        price,
        on_promotion: c.on_promotion,
        stocks: stock,
        stock_label: stockOverride != null ? `Editado a mano: ${stockOverride}` : `CEN ${stock.a_cen} · AVE-2 ${stock.ave_2} · CEDIS ${stock.cedis}`,
        stock_ensamble: sellable,
        stock_individual: sellable,
        cd_only: false,
        price_overridden: c.price_override != null,
        stock_overridden: stockOverride != null,
        list_price: c.price_override != null ? c.price : null,
        list_stock: stockOverride != null ? sellableBase : null,
      },
    ],
    overrides: c.subcategory_override ? { subcategory: c.subcategory_override } : {},
    list_kind: c.kind,
    list_specs: c.specs ?? {},
    price_mxp: { amount: toMxp(price, ceilRate(state.rate)), currency: 'MXP' },
  } as ComponentDetail;
}

/** Misma regla que Rust (commands::row): renglón ligero para la lista
 *  compartida — sin nulos en specs, sin barcode/department/offer_stocks/
 *  list_kind/list_specs, y sin offers cuando hay una sola oferta. */
function asRow(c: SeedComponent): ComponentDto {
  const detail = asDetail(c);
  const specs: Record<string, unknown> = {};
  for (const [k, v] of Object.entries(detail.specs ?? {})) {
    if (v !== null && v !== undefined) specs[k] = v;
  }
  const row: ComponentDto = {
    id: detail.id,
    kind: detail.kind,
    subcategory: detail.subcategory,
    sku: detail.sku,
    description: detail.description,
    brand: detail.brand,
    condition: detail.condition,
    source: detail.source,
    supplier: detail.supplier,
    price: detail.price,
    on_promotion: detail.on_promotion,
    stock_ensamble_total: detail.stock_ensamble_total,
    stock_individual_total: detail.stock_individual_total,
    cd_only_best: detail.cd_only_best,
    specs,
    overrides: detail.overrides,
    price_mxp: detail.price_mxp,
  };
  if (detail.offers.length > 1) {
    row.offers = detail.offers.map((o) => ({
      supplier: o.supplier,
      price: o.price,
      stock_ensamble: o.stock_ensamble,
      stock_individual: o.stock_individual,
      cd_only: o.cd_only,
      stock_label: o.stock_label || null,
    }));
  }
  return row;
}

const localDate = (d: Date) =>
  `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;

// Reglas de caducidad (idénticas a domain/assembly.rs), en fecha local.
function expiryDate(quoteType: string, created: Date): string {
  const d = new Date(created);
  if (quoteType === 'personalizado') {
    d.setDate(d.getDate() + 15);
    return localDate(d);
  }
  const firstNext = new Date(d.getFullYear(), d.getMonth() + 1, 1);
  const isLastDay = (firstNext.getTime() - d.getTime()) === 86400000;
  if (isLastDay) d.setDate(d.getDate() + 15);
  else d.setTime(firstNext.getTime());
  return localDate(d);
}

function statusOf(a: Assembly, today = new Date()): string {
  if (a.in_fabrication) return 'en_fabricacion';
  const expiry = expiryDate(a.quote_type ?? 'personalizado', new Date(a.created_at));
  return localDate(today) >= expiry ? 'caducada' : 'vigente';
}

function newAssembly(
  name: string,
  quoteType = 'personalizado',
  clientName: string | null = null,
): Assembly {
  const now = new Date().toISOString();
  return {
    id: crypto.randomUUID(),
    name,
    created_at: now,
    updated_at: now,
    confirmed_at: null,
    quote_type: quoteType as Assembly['quote_type'],
    in_fabrication: false,
    quote_number: null,
    based_on: null,
    client_name: clientName,
    attended_by: null,
    archived_at: null,
    slots: {},
  } as Assembly;
}

function summarize(a: Assembly): AssemblySummary {
  const r = validate(a);
  return {
    id: a.id,
    name: a.name,
    updated_at: a.updated_at,
    is_valid: r.is_valid,
    confirmed: !!a.confirmed_at,
    quote_type: (a.quote_type ?? 'personalizado') as AssemblySummary['quote_type'],
    status: statusOf(a) as AssemblySummary['status'],
    expiry_date: expiryDate(a.quote_type ?? 'personalizado', new Date(a.created_at)),
    quote_number: a.quote_number ?? null,
    based_on: a.based_on ?? null,
    client_name: a.client_name ?? null,
    attended_by: a.attended_by ?? null,
    archived_at: a.archived_at ?? null,
    missing_count: r.issues.filter((i) => i.severity === 'error').length,
    item_count: Object.values(a.slots).reduce((n, v) => n + (v?.length ?? 0), 0),
  };
}

/** Los 16 tipos de producto: el slot «extra» acepta todo el catálogo. */
const TODOS_LOS_TIPOS = [
  'cpu',
  'motherboard',
  'ram',
  'storage',
  'psu',
  'case',
  'cooler_air',
  'cooler_liquid',
  'gpu',
  'monitor',
  'keyboard',
  'mouse',
  'keyboard_mouse_kit',
  'expansion_card',
  'software',
  'other',
];

const SLOT_KINDS: Record<string, string[]> = {
  cpu: ['cpu'],
  motherboard: ['motherboard'],
  ram: ['ram'],
  storage: ['storage'],
  psu: ['psu'],
  case: ['case'],
  cooling: ['cooler_air', 'cooler_liquid'],
  gpu: ['gpu'],
  monitor: ['monitor'],
  keyboard: ['keyboard', 'keyboard_mouse_kit'],
  mouse: ['mouse', 'keyboard_mouse_kit'],
  expansion_card: ['expansion_card'],
  software: ['software'],
  extra: TODOS_LOS_TIPOS,
};

const MINIMUMS: [string, string][] = [
  ['cpu', 'Falta el procesador.'],
  ['motherboard', 'Falta la tarjeta madre.'],
  ['ram', 'Falta la memoria RAM.'],
  ['storage', 'Falta el dispositivo de almacenamiento (SSD o HDD).'],
  ['case', 'Falta el gabinete.'],
];

// Ganancia del carrito de venta individual (mismas reglas que ensambles).
function computeCartProfit(items: CartItem[], percent: number): ProfitReport {
  const eff = ceilRate(state.rate);
  const factor = percent / 100;
  const lines: ProfitLine[] = [];
  for (const item of items) {
    const c = state.components.find((x) => x.id === item.component_id);
    if (!c) continue;
    const up = effectivePrice(c);
    const unit = up.currency === 'USD' ? parseFloat(up.amount) * eff : parseFloat(up.amount);
    const cost = r2(unit * item.quantity);
    const base_profit = r2(cost * factor);
    const iva = r2((cost + base_profit) * 0.16);
    lines.push({
      component_id: c.id,
      description: c.description,
      sku: c.sku,
      quantity: item.quantity,
      unit_cost: unit.toFixed(2),
      cost: cost.toFixed(2),
      base_profit: base_profit.toFixed(2),
      adjustment: '0.00',
      final_profit: base_profit.toFixed(2),
      iva: iva.toFixed(2),
      price: r2(cost + base_profit + iva).toFixed(2),
    });
  }
  const report: ProfitReport = {
    percent: String(percent),
    target: null,
    difference: null,
    adjustment_per_line: null,
    lines,
    totals: emptyTotals(),
  };
  recomputeTotals(report);
  return report;
}

// Fase 3: ganancias — ganancia = costo × %, IVA UNA vez sobre (costo+ganancia
// base) × 16%; precio objetivo reparte la diferencia en partes iguales.
const r2 = (n: number) => Math.round(n * 100) / 100;

function computeProfit(a: Assembly, percent: number, target?: string | null): ProfitReport {
  const eff = ceilRate(state.rate);
  const factor = percent / 100;
  const lines: ProfitLine[] = [];
  // En el ORDEN de los slots (como el BTreeMap del backend): la hoja y la
  // nota ubican cada renglón suponiendo ese orden.
  const partidas = SLOTS.flatMap((s) => a.slots[s.id] ?? []);
  for (const item of partidas) {
    const c = state.components.find((x) => x.id === item.component_id);
    if (!c) continue;
    const up = effectivePrice(c);
    const unit = up.currency === 'USD' ? parseFloat(up.amount) * eff : parseFloat(up.amount);
    const cost = r2(unit * item.quantity);
    const base_profit = r2(cost * factor);
    const iva = r2((cost + base_profit) * 0.16);
    lines.push({
      component_id: c.id,
      description: c.description,
      sku: c.sku,
      quantity: item.quantity,
      unit_cost: unit.toFixed(2),
      cost: cost.toFixed(2),
      base_profit: base_profit.toFixed(2),
      adjustment: '0.00',
      final_profit: base_profit.toFixed(2),
      iva: iva.toFixed(2),
      price: r2(cost + base_profit + iva).toFixed(2),
    });
  }
  const report: ProfitReport = {
    percent: String(percent),
    target: null,
    difference: null,
    adjustment_per_line: null,
    lines,
    totals: emptyTotals(),
  };
  recomputeTotals(report);
  if (target != null && target !== '' && lines.length > 0) {
    const t = parseFloat(target);
    const current = report.totals.price;
    const difference = r2(t - parseFloat(current));
    const per = r2(difference / lines.length);
    lines.forEach((l, i) => {
      const adj = i === lines.length - 1
        ? r2(difference - per * (lines.length - 1))
        : per;
      l.adjustment = adj.toFixed(2);
      l.final_profit = r2(parseFloat(l.base_profit) + adj).toFixed(2);
      l.price = r2(parseFloat(l.cost) + parseFloat(l.final_profit) + parseFloat(l.iva)).toFixed(2);
    });
    report.target = t.toFixed(2);
    report.difference = difference.toFixed(2);
    report.adjustment_per_line = per.toFixed(2);
    recomputeTotals(report);
  }
  return report;
}

function emptyTotals(): ProfitTotals {
  const z = '0.00';
  return { cost: z, base_profit: z, adjustment: z, final_profit: z, iva: z, price: z };
}

function recomputeTotals(r: ProfitReport) {
  const t = emptyTotals();
  const acc = (key: keyof ProfitLine) =>
    r.lines.reduce((n, l) => n + parseFloat(String(l[key])), 0);
  t.cost = r2(acc('cost')).toFixed(2);
  t.base_profit = r2(acc('base_profit')).toFixed(2);
  t.adjustment = r2(acc('adjustment')).toFixed(2);
  t.final_profit = r2(acc('final_profit')).toFixed(2);
  t.iva = r2(acc('iva')).toFixed(2);
  t.price = r2(acc('price')).toFixed(2);
  r.totals = t;
}

// Fase 2: costo del ensamble — precios a MXN (T.C efectivo), subtotal,
// IVA 16% y total. Mismo redondeo comercial (mitad hacia arriba) que Rust.
function computeCost(a: Assembly): CostBreakdown {
  const eff = ceilRate(state.rate);
  let subtotal = 0;
  // En el ORDEN de los slots, igual que computeProfit.
  const partidas = SLOTS.flatMap((s) => a.slots[s.id] ?? []);
  for (const item of partidas) {
    const c = state.components.find((x) => x.id === item.component_id);
    if (!c) continue;
    const p = effectivePrice(c);
    const price =
      p.currency === 'USD' ? parseFloat(p.amount) * eff : parseFloat(p.amount);
    subtotal += price * item.quantity;
  }
  subtotal = Math.round(subtotal * 100) / 100;
  const iva = Math.round(subtotal * 16) / 100;
  const mxp = (n: number) => ({ amount: n.toFixed(2), currency: 'MXP' as const });
  return { subtotal: mxp(subtotal), iva: mxp(iva), total: mxp(subtotal + iva) };
}

function sellableOf(c: SeedComponent): number {
  if (c.stock_override != null) return c.stock_override;
  return (c.stock?.a_cen ?? 0) + (c.stock?.ave_2 ?? 0) + (c.stock?.cedis ?? 0);
}

/** Precio EFECTIVO de un componente del mock (override si hay, si no lista). */
function effectivePrice(c: SeedComponent): { amount: string; currency: 'USD' | 'MXP' } {
  return c.price_override ?? c.price;
}

function validate(a: Assembly): ValidationReport {
  const issues: ValidationIssue[] = [];
  const qty = (slot: string) =>
    (a.slots[slot as keyof typeof a.slots] ?? []).reduce((n, i) => n + i.quantity, 0);
  const items = (slot: string) => a.slots[slot as keyof typeof a.slots] ?? [];
  const comp = (id: string) => state.components.find((c) => c.id === id);

  // Existencia para ensamble: error si se pide más de lo disponible.
  for (const slot of Object.keys(SLOT_KINDS)) {
    for (const item of items(slot)) {
      const c = comp(item.component_id);
      if (!c) continue;
      const disponible = sellableOf(c);
      if (item.quantity > disponible) {
        issues.push({
          severity: 'error',
          code: 'out_of_stock',
          message: `Sin existencia para ensamble: "${c.description.slice(0, 60)}" (pedido ${item.quantity}, disponible ${disponible}).`,
        });
      }
    }
  }

  for (const [slot, msg] of MINIMUMS) {
    if (qty(slot) === 0) {
      issues.push({ severity: 'error', code: `missing_${slot}`, message: msg });
    }
  }

  // PSU: dedicada, o incluida en gabinete
  const caseWithPsu = items('case')
    .map((i) => comp(i.component_id))
    .find((c) => c && (c.specs as Record<string, unknown>).includes_psu === true);
  let psu: ValidationReport['psu'];
  if (qty('psu') > 0) {
    psu = { kind: 'dedicated' };
    if (caseWithPsu) {
      issues.push({
        severity: 'info',
        code: 'psu_discarded',
        message: 'El gabinete incluye fuente; al elegir una dedicada, la incluida se descarta.',
      });
    }
  } else if (caseWithPsu) {
    const watts = (caseWithPsu.specs as Record<string, unknown>).psu_watts;
    const detail = `${caseWithPsu.description.slice(0, 60)}… — Fuente incluida de ${watts ?? '?'}W`;
    psu = { kind: 'included_in_case', detail };
    issues.push({
      severity: 'info',
      code: 'psu_from_case',
      message: `La fuente de poder queda cubierta por la del gabinete: ${detail}`,
    });
  } else {
    psu = { kind: 'missing' };
    issues.push({
      severity: 'error',
      code: 'missing_psu',
      message: 'Falta la fuente de poder: agrega una dedicada o elige un gabinete que la incluya.',
    });
  }

  // Enfriamiento según disipador del CPU
  const cpus = items('cpu').map((i) => comp(i.component_id)).filter(Boolean) as SeedComponent[];
  const allIncludeCooler =
    cpus.length > 0 && cpus.every((c) => (c.specs as Record<string, unknown>).includes_cooler === true);
  let cooling: ValidationReport['cooling'];
  if (allIncludeCooler) {
    if (qty('cooling') > 0) {
      issues.push({
        severity: 'info',
        code: 'cooling_optional',
        message: 'El procesador ya incluye disipador; el enfriamiento extra es opcional.',
      });
    }
    cooling = { kind: 'included_in_cpu', detail: cpus.map((c) => c.description.slice(0, 60)).join(', ') };
  } else if (qty('cooling') > 0) {
    cooling = {
      kind: 'provided',
      detail: items('cooling').map((i) => comp(i.component_id)?.description.slice(0, 60)).join(', ') ?? '',
    };
  } else {
    cooling = { kind: 'missing' };
    issues.push({
      severity: 'error',
      code: 'missing_cooling',
      message: 'El procesador no incluye disipador: agrega enfriamiento por aire o líquido.',
    });
  }

  // Componentes usados → info; SODIMM en slots de equipo → error (regla de
  // escritorio: como extra sí pueden ir). El aviso de usado aplica a todos.
  for (const [slot, items] of Object.entries(a.slots)) {
    for (const i of items ?? []) {
      const c = comp(i.component_id);
      if (
        slot !== 'extra' &&
        c?.kind === 'ram' &&
        (c.specs as Record<string, unknown>).ram_form === 'SODIMM'
      ) {
        issues.push({
          severity: 'error',
          code: 'sodimm_not_supported',
          message: `"${c.description.slice(0, 60)}" es una memoria SODIMM (para laptop) y no puede ir en un ensamble de escritorio.`,
        });
      }
      if (c?.condition === 'usado') {
        issues.push({
          severity: 'info',
          code: 'used_component',
          message: `"${c.description.slice(0, 60)}" es un componente usado.`,
        });
      }
    }
  }

  return { is_valid: !issues.some((i) => i.severity === 'error'), issues, psu, cooling };
}

export async function mockInvoke(cmd: string, args: Record<string, unknown> = {}): Promise<unknown> {
  await ensureSeed();
  await new Promise((r) => setTimeout(r, 20));
  switch (cmd) {
    case 'catalog_overview': {
      const counts: Record<string, number> = {};
      for (const c of state.components) counts[c.kind] = (counts[c.kind] ?? 0) + 1;
      return {
        source_file: seedFile().source_file,
        list_date: seedFile().list_date,
        exchange_rate: { pesos_per_dollar: state.rate },
        effective_rate: { pesos_per_dollar: String(ceilRate(state.rate)) },
        exchange_rule: seedFile().exchange_rule,
        rate_is_overridden: state.rateOverridden,
        total_components: state.components.length,
        counts_by_kind: counts,
      } satisfies CatalogOverview;
    }
    case 'list_components':
      // includeOther: la venta individual ve TODO el catálogo; el picker
      // de ensambles y el catálogo filtran por kinds del lado del cliente.
      // El mock lee las mismas claves camelCase que Tauri.
      if (!args.includeOther) {
        return state.components.filter((c) => c.kind !== 'other').map(asRow);
      }
      return state.components.map(asRow);
    case 'get_component': {
      const found = state.components.find((c) => c.id === args.id);
      if (!found) throw new Error('Componente no encontrado');
      return asDetail(found);
    }
    case 'get_component_row': {
      const found = state.components.find((c) => c.id === args.id);
      if (!found) throw new Error('Componente no encontrado');
      return asRow(found);
    }
    case 'add_manual_component': {
      const input = args.input as Record<string, unknown>;
      const esPch = input.supplier === 'pch';
      // El tipo es el de la subcategoría si lo trae, y si no el del formulario.
      const subcategory = typeof input.subcategory === 'string' && input.subcategory !== 'unclassified'
        ? input.subcategory
        : undefined;
      const c: SeedComponent = {
        id: crypto.randomUUID(),
        sku: (input.sku as string) || (esPch ? `PCH-${Date.now()}` : `MANUAL-${Date.now()}`),
        barcode: null,
        description: input.description as string,
        brand: (input.brand as string) || 'SIN MARCA',
        department: 'CAPTURA MANUAL',
        kind: (subcategory && findSubcategory(TAXONOMY, subcategory)?.kind) || (input.kind as string),
        subcategory,
        condition: (input.condition as 'nuevo' | 'usado') ?? 'usado',
        price: {
          amount: input.price_amount as string,
          currency: input.price_currency as 'USD' | 'MXP',
        },
        on_promotion: false,
        stock: { a_cen: Number(input.stock ?? 0) || 0 },
        source: 'manual',
        supplier: esPch ? 'pch' : 'manual',
        specs: (input.specs ?? {}) as Record<string, unknown>,
      };
      state.components.push(c);
      return asDetail(c);
    }
    case 'update_component': {
      const c = state.components.find((x) => x.id === args.id);
      if (!c) throw new Error('Componente no encontrado en el catálogo');
      const input = args.input as Record<string, unknown>;
      if (!String(input.description ?? '').trim()) throw new Error('La descripción es obligatoria');
      c.description = String(input.description).trim();
      c.brand = (input.brand as string) || 'SIN MARCA';
      c.kind = input.kind as string;
      const subcategory = typeof input.subcategory === 'string' ? input.subcategory : undefined;
      if (c.source === 'lista') {
        // Como en el backend: sobre un SKU de lista solo se protege la
        // subcategoría que difiere de la que le toca.
        const deLista = subcategoryForKind(c.kind, c.specs ?? {}, c.description);
        c.subcategory_override = subcategory && subcategory !== deLista ? subcategory : null;
      } else {
        c.subcategory = subcategory;
      }
      c.condition = input.condition as 'nuevo' | 'usado';
      c.specs = (input.specs ?? {}) as Record<string, unknown>;
      const supplier = input.supplier as string | null | undefined;
      if (supplier) {
        if (supplier === 'manual' || supplier === 'pch') {
          // Captura a mano: directo.
          if (input.price_amount != null) {
            c.price = {
              amount: String(input.price_amount),
              currency: (input.price_currency as 'USD' | 'MXP') ?? c.price.currency,
            };
          }
          if (input.stock != null) c.stock = { a_cen: Number(input.stock) || 0 };
        } else {
          // Oferta de lista: solo se protege lo que difiere del vigente.
          // `price`/`stock` conservan el valor de LISTA para poder revertir.
          if (input.price_amount != null) {
            const next = {
              amount: String(input.price_amount),
              currency: (input.price_currency as 'USD' | 'MXP') ?? (c.price_override?.currency ?? c.price.currency),
            };
            if (next.amount !== (c.price_override?.amount ?? c.price.amount) || next.currency !== (c.price_override?.currency ?? c.price.currency)) {
              c.price_override = next;
            }
          }
          if (input.stock != null) {
            const nextStock = Number(input.stock) || 0;
            if (nextStock !== (c.stock_override ?? (c.stock.a_cen ?? 0) + (c.stock.ave_2 ?? 0) + (c.stock.cedis ?? 0))) {
              c.stock_override = nextStock;
            }
          }
        }
      }
      return asDetail(c);
    }
    case 'clear_offer_override': {
      const c = state.components.find((x) => x.id === args.id);
      if (!c) throw new Error('Componente no encontrado en el catálogo');
      c.price_override = null;
      c.stock_override = null;
      return asDetail(c);
    }
    case 'get_cva_feed_config':
      return mockFeedConfig;
    case 'set_cva_feed_config':
      mockFeedConfig = {
        cliente: String((args.config as Record<string, unknown>).cliente ?? ''),
        configured: !!mockFeedConfig.cliente,
      };
      return;
    case 'cva_feed_query':
      return [];
    case 'get_quote_settings':
      return quoteSettingsDto(mockQuoteSettings ?? AJUSTES_DE_FABRICA);
    case 'quote_preview':
      return precioLista([VISTA_PREVIA_BASE], ajustesDesde(args.settings));
    case 'set_quote_settings': {
      const s = ajustesDesde(args.settings);
      validarAjustes(s);
      // Lo guardado manda: plazos ordenados y sin repetir, texto sin espacios.
      s.meses = [...new Set(s.meses)].sort((a, b) => a - b);
      s.razon_social = s.razon_social.trim();
      s.rfc = s.rfc.trim().toUpperCase();
      s.attended_by = s.attended_by.trim();
      mockQuoteSettings = s;
      return quoteSettingsDto(s);
    }
    case 'import_catalog_cva':
      throw new Error('Importar del feed CVA solo está disponible en la aplicación de escritorio.');
    case 'remove_manual_component':
      state.components = state.components.filter((c) => c.id !== args.id);
      return true;
    case 'get_rate':
    case 'set_rate': {
      if (cmd === 'set_rate') {
        state.rate = String(args.rate);
        state.rateOverridden = true;
      }
      return {
        rate: { pesos_per_dollar: state.rate },
        list_rate: { pesos_per_dollar: seedFile().exchange_rate },
        effective_rate: { pesos_per_dollar: String(ceilRate(state.rate)) },
        exchange_rule: seedFile().exchange_rule,
        source_file: seedFile().source_file,
        list_date: seedFile().list_date,
        is_overridden: state.rateOverridden,
        zai_configured: false,
      } satisfies RateInfo;
    }
    case 'create_assembly': {
      // Misma regla que Rust: la plantilla necesita nombre; el nombre se
      // recorta y el personalizado puede quedarse sin él.
      const nombre = String(args.name ?? '').trim();
      const tipo = String(args.quoteType ?? 'personalizado');
      if (nombre === '' && tipo === 'preensamble') {
        throw new Error('La plantilla necesita un nombre.');
      }
      const cliente = String(args.clientName ?? '').trim();
      const atiende = String(args.attendedBy ?? '').trim();
      const asm = newAssembly(nombre, tipo, cliente || null);
      asm.attended_by = atiende || null;
      state.assemblies.set(asm.id, asm);
      return asm;
    }
    case 'duplicate_assembly': {
      // Misma regla que Rust (decisión F): el personalizado hereda cliente y
      // atiende; la plantilla nace sin cliente y con «{nombre} (personalizado)».
      const src = state.assemblies.get(String(args.id));
      if (!src) throw new Error('Cotización no encontrada.');
      const copy: Assembly = JSON.parse(JSON.stringify(src));
      copy.id = crypto.randomUUID();
      copy.name = src.quote_type === 'preensamble'
        ? `${src.name} (personalizado)`
        : src.name;
      copy.created_at = new Date().toISOString();
      copy.updated_at = copy.created_at;
      copy.confirmed_at = null;
      copy.quote_type = 'personalizado';
      copy.in_fabrication = false;
      copy.quote_number = null;
      copy.client_name = src.quote_type === 'personalizado' ? src.client_name : null;
      copy.archived_at = null;
      copy.based_on = src.quote_number
        ? `#${src.quote_number} ${src.name}`
        : src.name;
      state.assemblies.set(copy.id, copy);
      return copy;
    }
    case 'set_fabrication': {
      const asm = state.assemblies.get(String(args.id));
      if (!asm) throw new Error('Cotización no encontrada.');
      if (asm.archived_at) {
        throw new Error(`La cotización ${asm.quote_number ?? 'sin folio'} está archivada: restáurala para usarla.`);
      }
      asm.in_fabrication = !!args.inFabrication;
      asm.updated_at = new Date().toISOString();
      return asm;
    }
    case 'assign_quote_number': {
      // Misma regla que Rust: validar ANTES de sacar folio, para no quemarlo.
      const asm = state.assemblies.get(String(args.id));
      if (!asm) throw new Error('Cotización no encontrada.');
      rechazarNoVendible(asm);
      asm.quote_number = siguienteFolioCotizacion();
      return asm.quote_number;
    }
    case 'list_assemblies': {
      const incluir = args.includeArchived === true;
      return [...state.assemblies.values()]
        .filter((a) => incluir || !a.archived_at)
        .sort((a, b) => b.updated_at.localeCompare(a.updated_at))
        .map(summarize);
    }
    case 'assembly_tick': {
      // Misma regla que Rust (AppState::tick): cotización + validación +
      // costo + lista en un solo viaje; inexistente → «Ensamble no encontrado».
      const asm = state.assemblies.get(String(args.assemblyId));
      if (!asm) throw new Error('Ensamble no encontrado');
      return {
        assembly: asm,
        report: validate(asm),
        cost: computeCost(asm),
        summaries: [...state.assemblies.values()]
          .sort((a, b) => b.updated_at.localeCompare(a.updated_at))
          .map(summarize),
      };
    }
    case 'get_assembly':
      return state.assemblies.get(String(args.id)) ?? null;
    case 'rename_assembly': {
      // Misma regla que Rust: referencia vacía solo en personalizados.
      const asm = state.assemblies.get(String(args.id));
      if (!asm) throw new Error('Cotización no encontrada.');
      const nombre = String(args.name ?? '').trim();
      if (nombre === '' && asm.quote_type === 'preensamble') {
        throw new Error('La plantilla necesita un nombre.');
      }
      asm.name = nombre;
      return asm;
    }
    case 'set_assembly_client': {
      const asm = state.assemblies.get(String(args.id));
      if (!asm) throw new Error('Ensamble no encontrado');
      const cliente = String(args.clientName ?? '').trim();
      asm.client_name = cliente || null;
      asm.updated_at = new Date().toISOString();
      return asm;
    }
    case 'set_assembly_attended_by': {
      const asm = state.assemblies.get(String(args.assemblyId));
      if (!asm) throw new Error('Cotización no encontrada.');
      const atiende = String(args.attendedBy ?? '').trim();
      asm.attended_by = atiende || null;
      asm.updated_at = new Date().toISOString();
      return asm;
    }
    case 'archive_assembly': {
      // Misma regla que Rust: no toca updated_at.
      const asm = state.assemblies.get(String(args.assemblyId));
      if (!asm) throw new Error('Cotización no encontrada.');
      asm.archived_at = args.archived ? new Date().toISOString() : null;
      return asm;
    }
    case 'archive_expired_assemblies': {
      // Misma regla que Rust: solo personalizadas caducadas no archivadas.
      const ahora = new Date().toISOString();
      let n = 0;
      for (const a of state.assemblies.values()) {
        if (!a.archived_at && a.quote_type === 'personalizado' && statusOf(a) === 'caducada') {
          a.archived_at = ahora;
          n++;
        }
      }
      return n;
    }
    case 'delete_assembly': {
      // Misma regla que Rust: con nota emitida no se borra.
      const id = String(args.id);
      const conNota = state.saleNotes.some((n) => (n as Record<string, unknown>).assembly_id === id);
      if (conNota) {
        throw new Error('Esta cotización ya tiene nota de venta emitida y no se puede borrar.');
      }
      return state.assemblies.delete(id);
    }
    case 'renew_assembly': {
      const asm = state.assemblies.get(String(args.assemblyId));
      if (!asm) throw new Error('Ensamble no encontrado');
      if ((asm.quote_type ?? 'personalizado') !== 'preensamble') {
        throw new Error('Solo los preensambles se renuevan');
      }
      if (statusOf(asm) !== 'caducada') {
        throw new Error('El preensamble sigue vigente: no hace falta renovarlo.');
      }
      asm.created_at = new Date().toISOString();
      asm.confirmed_at = null;
      asm.updated_at = asm.created_at;
      return asm;
    }
    case 'refresh_assembly_feed':
      return { items: [], skipped: 0, not_found: 0, out_of_stock: [] };
    case 'set_assembly_item': {
      const asm = state.assemblies.get(String(args.assemblyId));
      if (!asm) throw new Error('Ensamble no encontrado');
      const slot = String(args.slot);
      const compId = String(args.componentId);
      const c = state.components.find((x) => x.id === compId);
      if (!c) throw new Error('Componente no encontrado en el catálogo');
      if (!SLOT_KINDS[slot]?.includes(c.kind)) {
        throw new Error(`Un componente de tipo ${c.kind} no puede ir en el slot ${slot}`);
      }
      // La regla SODIMM es de los slots de equipo; como extra sí pueden ir.
      if (
        slot !== 'extra' &&
        c.kind === 'ram' &&
        (c.specs as Record<string, unknown>).ram_form === 'SODIMM'
      ) {
        throw new Error('Las memorias SODIMM son para laptop y no pueden ir en un ensamble de escritorio');
      }
      const list = (asm.slots[slot as keyof typeof asm.slots] ??= []);
      const existing = list.find((i) => i.component_id === compId);
      const quantity = Number(args.quantity);
      // No se pide más de lo disponible; reducir o quitar siempre se permite.
      if (quantity > (existing?.quantity ?? 0) && quantity > sellableOf(c)) {
        throw new Error(
          `Sin existencia para ensamble: ${c.sku} (pedido ${quantity}, disponible ${sellableOf(c)}).`,
        );
      }
      if (existing) {
        if (quantity === 0) list.splice(list.indexOf(existing), 1);
        else existing.quantity = quantity;
      } else if (quantity > 0) {
        // Un producto dado de alta como USADO nace marcado en el ensamble.
        list.push({ component_id: compId, quantity, used: c.condition === 'usado' });
      }
      asm.updated_at = new Date().toISOString();
      return asm;
    }
    case 'set_assembly_item_used': {
      const asm = state.assemblies.get(String(args.assemblyId));
      if (!asm) throw new Error('Ensamble no encontrado');
      const item = asm.slots[String(args.slot) as keyof typeof asm.slots]?.find(
        (i) => i.component_id === String(args.componentId),
      );
      if (!item) throw new Error('El componente no está en ese slot del ensamble.');
      item.used = !!args.used;
      asm.updated_at = new Date().toISOString();
      return asm;
    }
    case 'clear_assembly_slot': {
      const asm = state.assemblies.get(String(args.assemblyId));
      if (!asm) throw new Error('Ensamble no encontrado');
      delete asm.slots[String(args.slot) as keyof typeof asm.slots];
      asm.updated_at = new Date().toISOString();
      return asm;
    }
    case 'validate_assembly': {
      const asm = state.assemblies.get(String(args.assemblyId));
      if (!asm) throw new Error('Ensamble no encontrado');
      return validate(asm);
    }
    case 'assembly_cost': {
      const asm = state.assemblies.get(String(args.assemblyId));
      if (!asm) throw new Error('Ensamble no encontrado');
      return computeCost(asm);
    }
    case 'confirm_assembly': {
      const asm = state.assemblies.get(String(args.assemblyId));
      if (!asm) throw new Error('Cotización no encontrada.');
      // Misma regla que Rust: archivada o vencida no se confirma.
      rechazarNoVendible(asm);
      const r = validate(asm);
      if (!r.is_valid) {
        throw new Error('El ensamble está incompleto: ' +
          r.issues.filter(i => i.severity === 'error').map(i => i.message).join(' '));
      }
      asm.confirmed_at = new Date().toISOString();
      return asm;
    }
    case 'catalog_taxonomy':
      // Misma taxonomía que el comando de escritorio (copia generada).
      return TAXONOMY;
    case 'suggest_classification':
      return suggestMock(String(args.descripcion ?? ''));
    case 'merge_duplicate_skus':
      return mergeMock(args.dryRun !== true);
    case 'reclassify_catalog':
      return reclassifyMock(args.dryRun !== true);
    case 'catalog_filters': {
      const brands = [...new Set(state.components.map((c) => c.brand))].sort();
      const departments = [...new Set(state.components.map((c) => c.department))].sort();
      return { brands, departments };
    }
    case 'list_spec_options': {
      const seed: Record<string, string[]> = {
        socket: ['AM4', 'AM5', 'LGA1700', 'LGA1851', 'LGA1200', 'LGA1151'],
        ddr: ['DDR3', 'DDR4', 'DDR5'],
        form_factor: ['ATX', 'MICRO ATX', 'MINI ITX'],
        ram_form: ['DIMM', 'SODIMM'],
      };
      return seed[String(args.kind)] ?? [];
    }
    case 'add_spec_option':
      throw new Error('Los catálogos de atributos solo se administran en la aplicación de escritorio.');
    case 'add_brand':
      throw new Error('Las marcas solo se administran en la aplicación de escritorio.');
    case 'import_catalog':
    case 'import_catalog_xlsx':
      throw new Error('Importar catálogo solo está disponible en la aplicación de escritorio.');
    case 'ai_normalize_titles':
      throw new Error('La normalización con IA solo está disponible en la aplicación de escritorio.');
    case 'set_zai_key':
      return null;
    case 'get_component_by_sku': {
      const found = state.components.find((c) => c.sku === String(args.sku));
      return found ? asDetail(found) : null;
    }
    case 'next_quote_number': {
      const now = new Date();
      const key = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}-${String(now.getDate()).padStart(2, '0')}`;
      const n = (state.quoteCounters.get(key) ?? 0) + 1;
      state.quoteCounters.set(key, n);
      const dd = String(now.getDate()).padStart(2, '0');
      const mm = String(now.getMonth() + 1).padStart(2, '0');
      const yy = String(now.getFullYear()).slice(-2);
      return `${dd}${mm}${yy}-${n}`;
    }
    case 'next_sale_note_number': {
      const now = new Date();
      const key = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}-${String(now.getDate()).padStart(2, '0')}`;
      const n = (state.saleNoteCounters.get(key) ?? 0) + 1;
      state.saleNoteCounters.set(key, n);
      const dd = String(now.getDate()).padStart(2, '0');
      const mm = String(now.getMonth() + 1).padStart(2, '0');
      const yyyy = now.getFullYear();
      return `${dd}${mm}${yyyy}-${n}`;
    }
    case 'record_sale_note': {
      const asmId = args.assemblyId ?? null;
      if (asmId) {
        const asm = state.assemblies.get(String(asmId));
        if (!asm) throw new Error('Ensamble no encontrado');
        // Misma regla que Rust: archivada o vencida no vende.
        rechazarNoVendible(asm);
        const r = validate(asm);
        if (!r.is_valid) {
          throw new Error('El ensamble está incompleto: ' +
            r.issues.filter(i => i.severity === 'error').map(i => i.message).join(' '));
        }
        asm.confirmed_at = new Date().toISOString();
      }
      // Nota de una cotización individual: hereda su folio y la cotización
      // recuerda la nota (que a partir de ahí no deja borrarla).
      const dqId = args.directQuoteId ?? null;
      let quoteNumber = (args.quoteNumber as string | null) ?? null;
      if (dqId) {
        const dq = state.directQuotes.get(String(dqId));
        if (!dq) throw new Error('Cotización individual no encontrada');
        if (dq.archived_at) {
          throw new Error(`La cotización ${dq.quote_number ?? 'sin folio'} está archivada: restáurala para usarla.`);
        }
        if (!quoteNumber) quoteNumber = dq.quote_number;
      }
      const record = {
        number: String(args.number),
        quote_number: quoteNumber,
        assembly_id: asmId ? String(asmId) : null,
        direct_quote_id: dqId ? String(dqId) : null,
        created_at: new Date().toISOString(),
        lines: (args.lines ?? []) as unknown[],
      };
      state.saleNotes.push(record);
      if (dqId) {
        const dq = state.directQuotes.get(String(dqId))!;
        dq.note_number = record.number;
        dq.updated_at = new Date().toISOString();
      }
      return record;
    }
    case 'cart_profit': {
      const items = (args.items ?? []) as CartItem[];
      const percent = parseFloat(String(args.percent));
      if (isNaN(percent) || percent < 0) throw new Error('Porcentaje inválido');
      return cartReportMock(items, percent, args.target as string | null);
    }
    case 'list_sale_notes':
      return state.saleNotes;
    // -----------------------------------------------------------------
    // Cotizaciones individuales (flujo de ventas)
    // -----------------------------------------------------------------
    case 'create_direct_quote': {
      // Sin atendente explícito cae el «Atiende por defecto» de Ajustes.
      const atendente = textoOp(args.attendedBy)
        ?? textoOp((mockQuoteSettings ?? AJUSTES_DE_FABRICA).attended_by);
      const dq = newDirectQuote(args.clientName, atendente);
      state.directQuotes.set(dq.id, dq);
      return dq;
    }
    case 'list_direct_quotes': {
      // Misma regla que Rust: las archivadas solo con includeArchived.
      const incluir = args.includeArchived === true;
      return [...state.directQuotes.values()]
        .filter((q) => incluir || !q.archived_at)
        .sort((a, b) => b.updated_at.localeCompare(a.updated_at))
        .map(directQuoteSummary);
    }
    case 'get_direct_quote':
      return state.directQuotes.get(String(args.id)) ?? null;
    case 'set_direct_quote_item': {
      const dq = state.directQuotes.get(String(args.directQuoteId));
      if (!dq) throw new Error('Cotización individual no encontrada');
      const compId = String(args.componentId);
      const c = state.components.find((x) => x.id === compId);
      if (!c) throw new Error('Componente no encontrado en el catálogo');
      const quantity = Number(args.quantity);
      const existing = dq.items.find((i) => i.component_id === compId);
      // No se pide más de lo vendible; reducir o quitar siempre se permite.
      if (quantity > (existing?.quantity ?? 0) && quantity > sellableOf(c)) {
        throw new Error(
          `Sin inventario suficiente: ${c.sku} (pedido ${quantity}, disponible ${sellableOf(c)}).`,
        );
      }
      // La partida se reconstruye conservando la marca de usado; una nueva
      // partida de un producto USADO nace marcada.
      const used = existing?.used ?? (quantity > 0 && c.condition === 'usado');
      dq.items = dq.items.filter((i) => i.component_id !== compId);
      if (quantity > 0) dq.items.push({ component_id: compId, quantity, used });
      dq.updated_at = new Date().toISOString();
      state.directQuotes.set(dq.id, dq);
      return dq;
    }
    case 'set_direct_quote_item_used': {
      const dq = state.directQuotes.get(String(args.directQuoteId));
      if (!dq) throw new Error('Cotización individual no encontrada');
      const item = dq.items.find((i) => i.component_id === String(args.componentId));
      if (!item) throw new Error('El producto no está en este carrito.');
      item.used = !!args.used;
      dq.updated_at = new Date().toISOString();
      return dq;
    }
    case 'set_direct_quote_client': {
      const dq = state.directQuotes.get(String(args.id));
      if (!dq) throw new Error('Cotización individual no encontrada');
      dq.client_name = textoOp(args.clientName);
      dq.updated_at = new Date().toISOString();
      return dq;
    }
    case 'set_direct_quote_attended_by': {
      const dq = state.directQuotes.get(String(args.id));
      if (!dq) throw new Error('Cotización individual no encontrada');
      dq.attended_by = textoOp(args.attendedBy);
      dq.updated_at = new Date().toISOString();
      return dq;
    }
    case 'assign_direct_quote_number': {
      const dq = state.directQuotes.get(String(args.id));
      if (!dq) throw new Error('Cotización individual no encontrada');
      // Misma regla que Rust: validar antes de sacar folio.
      if (dq.archived_at) {
        throw new Error(`La cotización ${dq.quote_number ?? 'sin folio'} está archivada: restáurala para usarla.`);
      }
      dq.quote_number = siguienteFolioCotizacion();
      dq.updated_at = new Date().toISOString();
      state.directQuotes.set(dq.id, dq);
      return dq.quote_number;
    }
    case 'archive_direct_quote': {
      // Misma regla que Rust: no toca updated_at.
      const dq = state.directQuotes.get(String(args.quoteId));
      if (!dq) throw new Error('Cotización individual no encontrada');
      dq.archived_at = args.archived ? new Date().toISOString() : null;
      return dq;
    }
    case 'delete_direct_quote': {
      const dq = state.directQuotes.get(String(args.id));
      if (!dq) throw new Error('Cotización individual no encontrada');
      if (dq.note_number) {
        throw new Error('Esta cotización ya tiene nota de venta emitida y no se puede borrar.');
      }
      return state.directQuotes.delete(String(args.id));
    }
    case 'direct_quote_data': {
      const dq = state.directQuotes.get(String(args.directQuoteId));
      if (!dq) throw new Error('Cotización individual no encontrada');
      const percent = parseFloat(String(args.percent));
      if (isNaN(percent) || percent < 0) throw new Error('Porcentaje inválido');
      const items = dq.items.map((i) => ({ component_id: i.component_id, quantity: i.quantity }));
      const report = cartReportMock(items, percent, args.target as string | null);
      const ajustes = mockQuoteSettings ?? AJUSTES_DE_FABRICA;
      const base = report.lines.map((l) => Math.round(parseFloat(l.price) * 100));
      // Las ventas individuales NO se redondean a la centena.
      const precio = precioLista(base, ajustes, false);
      // Misma regla que Rust: las individuales son SIEMPRE productos sueltos.
      const modulos = bloquesDe(
        modulosNormalizados(mockModulos ?? MODULOS_DE_FABRICA),
        'productos',
        ajustes.trato,
        precio.pagos.length > 0,
        dq.items.some((i) => i.used),
      );
      return { report, settings: ajustes, precio, modulos };
    }
    case 'save_export':
      // En navegador la descarga la maneja el <a download>; no hay disco.
      return String(args.path);
    case 'assembly_profit': {
      const asm = state.assemblies.get(String(args.assemblyId));
      if (!asm) throw new Error('Ensamble no encontrado');
      const percent = parseFloat(String(args.percent));
      if (isNaN(percent) || percent < 0) throw new Error('Porcentaje inválido');
      return computeProfit(asm, percent, args.target as string | null);
    }
    // La hoja en una sola llamada: ganancias (precio base) + ajustes + el
    // precio cargado con su plan de pagos + los bloques resueltos.
    case 'quote_data': {
      const asm = state.assemblies.get(String(args.assemblyId));
      if (!asm) throw new Error('Ensamble no encontrado');
      const percent = parseFloat(String(args.percent));
      if (isNaN(percent) || percent < 0) throw new Error('Porcentaje inválido');
      const report = computeProfit(asm, percent, args.target as string | null);
      const ajustes = mockQuoteSettings ?? AJUSTES_DE_FABRICA;
      const base = report.lines.map((l) => Math.round(parseFloat(l.price) * 100));
      const precio = precioLista(base, ajustes, aplicaRedondeo(ajustes, asm.quote_type));
      // Misma regla que Rust: con procesador es equipo armado; el trato y
      // los módulos se leen con el precio.
      const variante = (asm.slots.cpu?.length ?? 0) > 0 ? 'ensamble' : 'productos';
      const hayUsado = Object.values(asm.slots).some((items) => items.some((i) => i.used));
      const modulos = bloquesDe(
        modulosNormalizados(mockModulos ?? MODULOS_DE_FABRICA),
        variante,
        ajustes.trato,
        precio.pagos.length > 0,
        hayUsado,
      );
      return { report, settings: ajustes, precio, modulos };
    }
    case 'get_quote_modulos':
      return modulosDto();
    case 'set_quote_modulos': {
      // Misma regla que Rust: normalizar, validar y guardar.
      const m = modulosNormalizados(args.modulos as ModulosHoja);
      validarModulos(m);
      mockModulos = m;
      return modulosDto();
    }
    case 'quote_modules_vista': {
      const m = args.modulos as ModulosHoja;
      const variante = args.variante === 'productos' ? 'productos' : 'ensamble';
      const trato = args.trato === 'usted' ? 'usted' : 'tu';
      return bloquesDe(m, variante, trato, Boolean(args.conMsi), false);
    }
    case 'convert_money': {
      const eff = ceilRate(state.rate);
      const amount = String(args.currency) === 'USD'
        ? (parseFloat(String(args.amount)) * eff).toFixed(2)
        : String(args.amount);
      return { amount, currency: 'MXP' };
    }
    case 'iva_breakdown': {
      // En centavos enteros, sin dividir entre 1.16 en flotante:
      // subtotal = total × 100 ÷ 116 redondeado al centavo.
      const totalC = Math.round(parseFloat(String(args.total)) * 100);
      const subC = Math.round((totalC * 100) / 116);
      return {
        subtotal: (subC / 100).toFixed(2),
        iva: ((totalC - subC) / 100).toFixed(2),
        total: (totalC / 100).toFixed(2),
      } satisfies DesgloseIva;
    }
    case 'list_load_status':
      // El mock no carga listas reales: nunca hay registro de arroba.
      return { arroba_loaded_today: false, arroba_loaded_at: null, arroba_list_date: null } satisfies ListLoadStatus;
    case 'perf_snapshot': {
      // Tres ejemplos representativos para probar el panel «Rendimiento» en
      // el navegador sin base real.
      const ahora = Date.now();
      return [
        { op: 'carga inicial del catálogo', ms: 64, at: new Date(ahora - 30000).toISOString() },
        {
          op: 'list_components',
          ms: 28,
          at: new Date(ahora - 29000).toISOString(),
          bytes: Math.round(state.components.length * 420),
        },
        { op: 'reload_catalog', ms: 41, at: new Date(ahora - 5000).toISOString() },
      ];
    }
    default:
      throw new Error(`Mock: comando desconocido ${cmd}`);
  }
}
