// Hoja de cotización NYKNIU compartida por los dos flujos (ensamble e
// individual): construcción, paginación del PDF por límites de bloque, modo
// compacto y exportación. Los textos viven en quote_text.ts.
//
// La hoja muestra UN precio que ya trae cargada la comisión de los meses sin
// intereses (Ajustes → Cotización) y el descuento por pago de contado.
import { api } from '../api';
import { BloqueHoja, PrecioLista, QuoteSettings } from '../types';
import { el, mxn } from '../ui';
import logoUrl from '../assets/nykniu-logo.png';
import {
  EMPRESA, ROTULOS, fechaLarga, fechaVencimiento, pct, piePagina, quoteTexts,
} from './quote_text';

/** Un renglón de la tabla de componentes, ya con su precio cargado. */
export interface RenglonHoja {
  /** Etiqueta de la columna «Tipo» (Procesador, Monitor, Producto…). */
  tipo: string;
  descripcion: string;
  cantidad: number;
  /** Precio del renglón con IVA y con la comisión cargada. */
  cargado: string;
  usado: boolean;
}

export interface OpcionesHoja {
  folio: string | null;
  cliente: string | null;
  /** Quién atiende (se imprime bajo «Atiende:»); viene de la cotización
   *  y el valor vacío imprime «—». */
  atiende: string | null;
  renglones: RenglonHoja[];
  precio: PrecioLista;
  settings: QuoteSettings;
  /** Bloques de la descripción final ya resueltos (Ajustes → Cotización). */
  modulos: BloqueHoja[];
  /** Equipo armado: la garantía es la del ensamble y añade «Qué incluye» y
   *  «Tiempo de entrega» (lo decide el alcance de los módulos). */
  equipoCompleto: boolean;
  /** Añade la fila fija «Sistema operativo · Windows 11 Pro · Incluido». */
  filaWindows: boolean;
  id?: string;
}

// --- Paginación del PDF -------------------------------------------------
// La hoja entra en 540 pt de ancho (carta, margen de 36 pt) y cada página
// muestra 720 pt de alto de hoja. Las medidas van en px de hoja.
/** Marca de corte: una página solo puede EMPEZAR en un elemento con esta
 *  clase (límite de bloque); lo demás va pegado a lo anterior. */
const CORTE = 'q-cut';
/** Aire arriba de cada página (el relleno de la hoja). */
const AIRE_SUPERIOR = 24;
/** Banda inferior reservada al pie (línea + texto). */
const BANDA_PIE = 46;
/** Lo que ahorra el modo compacto (ver `.q-compact` en styles.css). Una hoja
 *  corta de productos (p. ej. dos renglones) queda a ~140 px del corte: con
 *  este margen entra en una sola página en vez de mandar la firma sola. */
const GANANCIA_COMPACTO = 145;
/** El PDF lleva la hoja en JPEG: jsPDF incrusta los JPEG tal cual
 *  (DCTDecode), mientras que un PNG lo descomprime y lo vuelve a guardar
 *  como píxeles crudos — PDFs de ~11 MB. Calidad 0.97 a escala 2: texto
 *  prácticamente perfecto. */
const JPEG_Q = 0.97;

interface Unidad {
  top: number;
  bottom: number;
}

/** Bloques con los que se pagina. La tabla de componentes se parte entre
 *  renglones (desde el segundo), nunca dentro de uno; su encabezado va pegado
 *  al primer renglón. Requiere la hoja ya montada en el DOM. */
function unidadesDe(sheet: HTMLElement): Unidad[] {
  const techo = sheet.getBoundingClientRect().top;
  const caja = (n: HTMLElement): Unidad => {
    const r = n.getBoundingClientRect();
    return { top: r.top - techo, bottom: r.bottom - techo };
  };
  const unidades: Unidad[] = [];
  for (const hijo of Array.from(sheet.children)) {
    const nodo = hijo as HTMLElement;
    if (nodo.classList.contains('q-components')) {
      const tabla = nodo as HTMLTableElement;
      const filas = Array.from(tabla.tBodies[0]?.rows ?? []) as HTMLTableRowElement[];
      const primera = filas[0];
      const cajaTabla = caja(nodo);
      unidades.push(primera ? { top: cajaTabla.top, bottom: caja(primera).bottom } : cajaTabla);
      for (const fila of filas.slice(1)) unidades.push(caja(fila));
    } else if (nodo.classList.contains(CORTE) || unidades.length === 0) {
      unidades.push(caja(nodo));
    } else {
      // Sin marca de corte: va pegado al bloque anterior.
      unidades[unidades.length - 1].bottom = caja(nodo).bottom;
    }
  }
  return unidades;
}

/** Inicios de página (px desde el techo de la hoja). Un bloque entra en la
 *  página solo si cabe COMPLETO por encima del pie. */
function iniciosDePagina(sheet: HTMLElement, capacidad: number): number[] {
  const unidades = unidadesDe(sheet);
  const inicios = [0];
  let i = 0;
  while (i < unidades.length) {
    const inicio = unidades[i].top;
    let j = i;
    while (j + 1 < unidades.length && unidades[j + 1].bottom - inicio <= capacidad) j++;
    i = j + 1;
    if (i < unidades.length) inicios.push(unidades[i].top);
  }
  return inicios;
}

/** Alto de una página en px de hoja (720 pt de alto para 540 pt de ancho). */
const altoPagina = (sheet: HTMLElement) =>
  sheet.getBoundingClientRect().width * (720 / 540);

/** Hoja corta que no cabe en una página con el espaciado normal pero sí
 *  con el compacto (menos aire entre bloques): se compacta para no mandar
 *  la firma sola a una segunda página. Requiere la hoja en el DOM. */
export function aplicarDisposicion(sheet: HTMLElement) {
  sheet.classList.remove('q-compact');
  const pagina = altoPagina(sheet);
  const alto = sheet.getBoundingClientRect().height;
  if (alto > pagina && alto <= pagina + GANANCIA_COMPACTO) {
    sheet.classList.add('q-compact');
  }
}

const esCero = (monto: string) => parseFloat(monto) === 0;

// -----------------------------------------------------------------------
// Construcción de la hoja (lo que se exporta)
// -----------------------------------------------------------------------
export function construirHoja(op: OpcionesHoja): HTMLElement {
  const { precio, settings } = op;
  const tx = quoteTexts(settings.trato);
  const hoy = new Date();
  const vence = fechaVencimiento(hoy);

  // Tabla de componentes: precios ya cargados con la comisión.
  const tbody = el('tbody', {});
  let indice = 0;
  const agregar = (
    tipo: string, descripcion: string, cantidad: number, costo: string,
    usado: boolean, incluido: boolean,
  ) => {
    tbody.append(
      el('tr', indice > 0 ? { class: CORTE } : {},
        el('td', { class: 'q-type' }, tipo),
        el('td', { class: 'q-desc' },
          el('span', {}, descripcion,
            ...(usado ? [' ', el('span', { class: 'q-used-mark' }, ROTULOS.usadoMark)] : [])),
          usado ? el('span', { class: 'q-used-note' }, ROTULOS.usadoNote) : null),
        el('td', { class: 'q-ud' }, String(cantidad)),
        el('td', { class: incluido ? 'q-cost q-included' : 'q-cost' },
          incluido ? ROTULOS.incluido : mxn(costo))),
    );
    indice++;
  };
  for (const r of op.renglones) {
    agregar(r.tipo, r.descripcion, r.cantidad, r.cargado, r.usado, esCero(r.cargado));
  }
  if (op.filaWindows) agregar(ROTULOS.soTipo, ROTULOS.soDesc, 1, '0', false, true);
  const components = el('table', { class: 'q-table q-components' },
    el('thead', {},
      el('tr', {},
        el('th', { class: 'q-type' }, ROTULOS.colTipo),
        el('th', { class: 'q-desc' }, ROTULOS.colComponente),
        el('th', { class: 'q-ud' }, ROTULOS.colUd),
        el('th', { class: 'q-cost' }, ROTULOS.colCosto))),
    tbody);

  // Totales sobre el precio de la hoja. La columna ya incluye el IVA de
  // cada renglón, así Subtotal + IVA = Total coincide siempre. El desglose
  // lo calcula el dominio (decimal exacto): aquí solo se muestra.
  const total = precio.total_lista;
  const subtotal = precio.subtotal_lista;
  const iva = precio.iva_lista;
  const totals = el('div', { class: CORTE },
    el('table', { class: 'q-table q-totals' },
      el('tbody', {},
        el('tr', {},
          el('td', { class: 'q-type q-totlabel' }, ROTULOS.subtotal),
          el('td', { class: 'q-totvalue num' }, mxn(String(subtotal)))),
        el('tr', {},
          el('td', { class: 'q-type q-totlabel' }, ROTULOS.iva),
          el('td', { class: 'q-totvalue num' }, mxn(String(iva)))),
        el('tr', {},
          el('td', { class: 'q-type q-totlabel q-total-label' }, ROTULOS.total),
          el('td', { class: 'q-totvalue num q-total-value' }, mxn(total)))),
    ),
    el('p', { class: 'q-note' }, tx.notaIva(precio.pagos.length > 0, pct(precio.comision_pct))));

  // Cómo pagar (la tabla que el módulo «pagar» coloca con `{tabla}`):
  // contado con su descuento y los plazos sin intereses. Sin meses activos
  // queda una sola fila: el total de contado.
  const conMeses = precio.pagos.length > 0;
  const payBody = el('tbody', {});
  if (conMeses) {
    payBody.append(
      el('tr', { class: 'q-group-start' },
        el('td', { class: 'q-opt q-strong' }, ROTULOS.deContado),
        el('td', { class: 'q-pay' }),
        el('td', { class: 'q-amt' }, mxn(total))),
      el('tr', {},
        el('td', { class: 'q-opt q-indent' }, tx.descuentoContado(pct(precio.comision_pct))),
        el('td', { class: 'q-pay' }),
        el('td', { class: 'q-amt' }, `-${mxn(precio.descuento)}`)),
      el('tr', {},
        el('td', { class: 'q-opt q-indent q-strong' }, ROTULOS.totalContado),
        el('td', { class: 'q-pay' }, ROTULOS.unPago),
        el('td', { class: 'q-amt q-strong' }, mxn(precio.total_contado))));
    for (const x of precio.pagos) {
      payBody.append(
        el('tr', { class: 'q-group-start' },
          el('td', { class: 'q-opt' }, tx.mesesSinIntereses(x.meses)),
          el('td', { class: 'q-pay' }, `${x.meses} × ${mxn(x.pago)}${x.ultimo_pago ? ' *' : ''}`),
          el('td', { class: 'q-amt' }, mxn(x.total))),
      );
    }
  } else {
    payBody.append(
      el('tr', { class: 'q-group-start' },
        el('td', { class: 'q-opt q-strong' }, ROTULOS.totalContado),
        el('td', { class: 'q-pay' }, ROTULOS.unPago),
        el('td', { class: 'q-amt q-strong' }, mxn(precio.total_contado))),
    );
  }
  const tablaPagos = el('table', { class: 'q-table q-pay-table' },
    el('thead', {},
      el('tr', {},
        el('th', { class: 'q-opt' }, ROTULOS.opcion),
        el('th', { class: 'q-pay' }, ROTULOS.pagosDe),
        el('th', { class: 'q-amt' }, ROTULOS.totalAPagar))),
    payBody);

  // Descripción final: los bloques que resolvieron los módulos. Cada uno es
  // hijo directo de la hoja con la marca de corte (la paginación no cambia).
  const bloques = op.modulos.map((b) => {
    const cuerpo: (Node | string | null | undefined)[] = [];
    if (b.lista) {
      cuerpo.push(el('ul', { class: 'q-list' }, ...b.introduccion.map((i) => el('li', {}, i))));
    } else {
      for (const linea of b.introduccion) cuerpo.push(el('p', {}, linea));
    }
    if (b.con_tabla) {
      cuerpo.push(tablaPagos);
      // En una sola nota: las líneas de cierre del módulo y los ajustes de
      // centavos con asterisco, como en la tabla.
      const ajustes = precio.pagos.filter((x) => x.ultimo_pago);
      const nota: (Node | string)[] = [
        ...b.cierre,
        ...ajustes.map((x) => ` * ${tx.ultimoPago(x.meses, mxn(x.ultimo_pago ?? x.pago))}`),
      ];
      if (nota.length > 0) cuerpo.push(el('p', { class: 'q-pay-note' }, ...nota));
    } else {
      for (const linea of b.cierre) cuerpo.push(el('p', {}, linea));
    }
    return el('section', { class: `q-block ${CORTE}` },
      el('h3', { class: 'q-block-title' }, b.titulo),
      ...cuerpo);
  });

  return el('div', { class: 'quote-sheet', id: op.id },
    el('div', { class: 'q-topline' }),
    // Encabezado: marca, folio, cliente, fechas, quién atiende y datos fiscales.
    el('div', { class: 'q-header' },
      el('div', { class: 'q-head-left' },
        el('div', { class: 'q-brand' }, 'NYKNIU'),
        el('div', { class: 'q-title' }, `${ROTULOS.titulo} #${op.folio ?? '——————'}`),
        el('div', { class: 'q-meta' },
          el('div', {}, el('b', {}, ROTULOS.para), op.cliente ?? '—'),
          el('div', {},
            el('b', {}, ROTULOS.fecha), fechaLarga(hoy),
            ' · ', el('b', {}, ROTULOS.vence), fechaLarga(vence)),
          el('div', {}, el('b', {}, ROTULOS.atiende), op.atiende ?? '—', ` · ${EMPRESA.mail}`),
          el('div', {}, EMPRESA.contacto),
          el('div', {}, el('b', {}, tx.factura), `${settings.razon_social} · RFC ${settings.rfc}`))),
      el('img', { class: 'q-logo', src: logoUrl, alt: 'NYKNIU — Just Incredible' })),
    components,
    totals,
    ...bloques,
    el('div', { class: `q-signoff ${CORTE}` },
      el('p', {}, tx.despedida),
      el('p', {}, ROTULOS.atentamente),
      el('div', { class: 'q-signline' }, ROTULOS.firma)),
  );
}

// -----------------------------------------------------------------------
// Exportación
// -----------------------------------------------------------------------
async function captureSheet(sheet: HTMLElement): Promise<HTMLCanvasElement> {
  const html2canvas = (await import('html2canvas-pro')).default;
  // Ceder un instante antes de capturar: html2canvas es síncrono y congela
  // lo que haya en pantalla; sin esta pausa el «Generando…» del botón no
  // alcanza a pintarse.
  await new Promise((r) => setTimeout(r, 30));
  return html2canvas(sheet, { scale: 2, backgroundColor: '#ffffff' });
}

/** Guarda el archivo (diálogo en escritorio, descarga en el navegador).
 *  Devuelve el aviso para la vista, o null si el usuario canceló. */
export async function guardarBlob(blob: Blob, nombre: string): Promise<string | null> {
  const isTauri = '__TAURI_INTERNALS__' in window;
  if (isTauri) {
    const { save } = await import('@tauri-apps/plugin-dialog');
    const path = await save({ defaultPath: nombre });
    if (!path) return null;
    await api.saveExport(path, await blobToBase64(blob));
    return `Guardado en ${path}`;
  }
  const url = URL.createObjectURL(blob);
  const a = el('a', { href: url, download: nombre });
  document.body.append(a);
  a.click();
  a.remove();
  URL.revokeObjectURL(url);
  return `Descargado ${nombre}`;
}

function blobToBase64(blob: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => {
      const dataUrl = String(reader.result);
      resolve(dataUrl.slice(dataUrl.indexOf(',') + 1));
    };
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(blob);
  });
}

/** Compone la hoja ya capturada en canvases de una página carta cada uno,
 *  cortando por límites de bloque (la misma paginación del PDF, sin pie).
 *  Requiere la hoja en el DOM (se mide). */
function componerPaginas(sheet: HTMLElement, canvas: HTMLCanvasElement): HTMLCanvasElement[] {
  const anchoHoja = sheet.getBoundingClientRect().width;
  const escala = canvas.width / anchoHoja;
  const pagina = altoPagina(sheet);
  const inicios = iniciosDePagina(sheet, pagina - AIRE_SUPERIOR - BANDA_PIE);
  const cortes = [...inicios, sheet.getBoundingClientRect().height];
  const paginas: HTMLCanvasElement[] = [];
  for (let n = 0; n < inicios.length; n++) {
    const inset = n === 0 ? 0 : AIRE_SUPERIOR;
    const desde = cortes[n];
    // La franja de cuerpo nunca invade la banda del pie.
    const alto = Math.min(cortes[n + 1] - desde, pagina - inset - BANDA_PIE - 2);
    const page = document.createElement('canvas');
    page.width = canvas.width;
    page.height = Math.round(pagina * escala);
    const ctx = page.getContext('2d')!;
    ctx.fillStyle = '#ffffff';
    ctx.fillRect(0, 0, page.width, page.height);
    ctx.drawImage(
      canvas,
      0, Math.round(desde * escala), canvas.width, Math.round(alto * escala),
      0, Math.round(inset * escala), canvas.width, Math.round(alto * escala),
    );
    paginas.push(page);
  }
  return paginas;
}

/** Exporta la hoja a PDF: una página por bloque que quepa completo, con el
 *  pie de identidad fiscal y numeración. Requiere la hoja en el DOM (se mide).
 *  Devuelve el aviso para la vista, o null si el usuario canceló. */
export async function exportarHojaPdf(
  sheet: HTMLElement,
  rfc: string,
  archivo: string,
): Promise<string | null> {
  const canvas = await captureSheet(sheet);
  const { jsPDF } = await import('jspdf');
  const pdf = new jsPDF({ orientation: 'p', unit: 'pt', format: 'letter' });
  const pw = pdf.internal.pageSize.getWidth();
  const margin = 36;
  const w = pw - margin * 2;

  // Geometría para el pie: todo se mide en px de hoja; `escala` lo pasa al
  // canvas (x2) y `pt` a puntos del PDF (540 pt de ancho por página).
  const anchoHoja = sheet.getBoundingClientRect().width;
  const escala = canvas.width / anchoHoja;
  const pt = w / anchoHoja;
  const pagina = altoPagina(sheet);
  const paginas = componerPaginas(sheet, canvas);

  for (const [n, page] of paginas.entries()) {
    const ctx = page.getContext('2d')!;
    // Pie: línea y datos fiscales con numeración, con la misma fuente de
    // la hoja (se dibuja aquí, sin capturar otro elemento).
    ctx.fillStyle = '#000000';
    ctx.fillRect(
      Math.round(28 * escala), Math.round((pagina - 43) * escala),
      Math.round((anchoHoja - 56) * escala), Math.round(1 * escala),
    );
    ctx.font = `${11 * escala}px 'Courier New', Courier, monospace`;
    ctx.textBaseline = 'alphabetic';
    ctx.fillText(
      piePagina(rfc, n + 1, paginas.length),
      Math.round(28 * escala), Math.round((pagina - 25) * escala),
    );
    if (n > 0) pdf.addPage();
    pdf.addImage(page.toDataURL('image/jpeg', JPEG_Q), 'JPEG', margin, margin, w, pagina * pt);
  }
  return guardarBlob(pdf.output('blob'), archivo);
}

function canvasABlob(canvas: HTMLCanvasElement): Promise<Blob> {
  return new Promise((res, rej) =>
    canvas.toBlob((b) => (b ? res(b) : rej(new Error('No se pudo generar la imagen'))), 'image/png'));
}

/** Exporta la hoja a PNG, UNA IMAGEN POR PÁGINA (sin pie de página). Una
 *  imagen larga aplastada por Messenger se vuelve ilegible al comprimirla;
 *  cada página carta separada sobrevive a la compresión. Si la hoja cabe en
 *  una página se genera un solo archivo con el nombre pedido; si necesita
 *  varias, un solo diálogo define la carpeta y el prefijo y se guardan como
 *  «…-pagina1.png», «…-pagina2.png»… */
export async function exportarHojaPng(sheet: HTMLElement, archivo: string): Promise<string | null> {
  const canvas = await captureSheet(sheet);
  const paginas = componerPaginas(sheet, canvas);
  if (paginas.length === 1) {
    return guardarBlob(await canvasABlob(paginas[0]), archivo);
  }
  const base = archivo.replace(/\.png$/i, '');
  const isTauri = '__TAURI_INTERNALS__' in window;
  if (isTauri) {
    const { save } = await import('@tauri-apps/plugin-dialog');
    const path = await save({ defaultPath: `${base}-pagina1.png` });
    if (!path) return null;
    // El nombre elegido define carpeta y prefijo (se ignora si traía -paginaN).
    const prefijo = path.replace(/\.png$/i, '').replace(/-pagina\d+$/, '');
    for (const [i, page] of paginas.entries()) {
      await api.saveExport(
        `${prefijo}-pagina${i + 1}.png`,
        await blobToBase64(await canvasABlob(page)),
      );
    }
    return `Guardado en ${prefijo}-pagina1.png … -pagina${paginas.length}.png`;
  }
  // Navegador: una descarga por página.
  const avisos: string[] = [];
  for (const [i, page] of paginas.entries()) {
    const aviso = await guardarBlob(await canvasABlob(page), `${base}-pagina${i + 1}.png`);
    if (aviso) avisos.push(aviso);
  }
  return avisos.join(' · ') || null;
}
