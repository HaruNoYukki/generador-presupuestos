// Vista de Cotización: hoja NYKNIU con UN precio que ya trae cargada la
// comisión de los meses sin intereses (Ajustes → Cotización) y descuento por
// pago de contado.
//
// Orden de la hoja: encabezado con cliente y fechas, tabla de componentes
// («Costo con IVA»), totales, «Qué incluye», «Cómo pagar», «Tiempo de
// entrega», «Vigencia», «Garantía» y despedida. Exporta a PDF —paginado por
// límites de bloque y con pie por página— o a PNG.
import { api } from '../api';
import { Assembly, AssemblyItem, QuoteData } from '../types';
import { el, mxn, typeChip } from '../ui';
import { Download, icon } from '../icons';
import logoUrl from '../assets/nykniu-logo.png';
import {
  EMPRESA, ROTULOS, fechaLarga, fechaVencimiento, pct, piePagina, quoteTexts,
} from './quote_text';

export interface QuoteViewDeps {
  getSelectedAssembly: () => Assembly | null;
  getParams: () => { percent: string; target: string };
  /** Vuelve a leer la cotización seleccionada cuando cambia algo suyo (folio,
   *  cliente): ambos viven en el ensamble y la selección del flujo es una
   *  copia. */
  onChanged?: () => void | Promise<void>;
}

/** Etiquetas de tipo tal como aparecen en la cotización NYKNIU. */
const TYPE_LABELS: Record<string, string> = {
  cpu: 'Procesador',
  motherboard: 'Motherboard',
  ram: 'RAM',
  storage: 'Almacenamiento',
  psu: 'PSU',
  case: 'Gabinete',
  cooling: 'Enfriamiento',
  gpu: 'GPU',
  monitor: 'Monitor',
  keyboard: 'Teclado',
  mouse: 'Mouse',
  keyboard_mouse_kit: 'Kit teclado + mouse',
  expansion_card: 'Tarjeta de expansión',
  software: 'Software',
  other: 'Otro',
};

// El orden de renglones de la cotización sigue el flujo del ensamble.
const LINE_ORDER = [
  'cpu', 'motherboard', 'ram', 'storage', 'psu', 'case', 'cooling',
  'gpu', 'monitor', 'keyboard', 'mouse', 'expansion_card', 'software', 'other',
];

/** Descripción de una licencia de Windows (una edición concreta). Un
 *  «Office … Windows/Mac» no cuenta: no es el sistema operativo. */
const ES_WINDOWS = /\bWINDOWS\s*(?:1[0-9]|7|8|XP|VISTA)?\s*(?:PRO|HOME|EDUCACI|ENTERPRISE|PROFESSIONAL|LTSB|LTSC)/;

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
/** Lo que ahorra el modo compacto (ver `.q-compact` en styles.css). */
const GANANCIA_COMPACTO = 124;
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

export function createQuoteView(deps: QuoteViewDeps): HTMLElement {
  const view = el('section', { class: 'view quote-view' });
  let data: QuoteData | null = null;
  let error = '';
  const quoteNumber = () => selected()?.quote_number ?? null;

  const selected = () => {
    const a = deps.getSelectedAssembly();
    return a && a.confirmed_at ? a : null;
  };

  async function load() {
    error = '';
    const asm = selected();
    if (!asm) {
      data = null;
      render();
      return;
    }
    try {
      const { percent, target } = deps.getParams();
      // Una sola ida y vuelta: ganancias (precio base) + ajustes + precio
      // cargado con su plan de pagos.
      data = await api.quoteData(
        asm.id,
        percent,
        target.trim() === '' ? null : target.trim(),
      );
    } catch (e) {
      error = String(e);
      data = null;
    }
    render();
  }

  const esCero = (monto: string) => parseFloat(monto) === 0;

  // ------------------------------------------------------------------
  // Hoja de cotización (lo que se exporta)
  // ------------------------------------------------------------------
  function quoteSheet(d: QuoteData, asm: Assembly): HTMLElement {
    const { report: r, settings, precio } = d;
    const tx = quoteTexts(settings.trato);
    const hoy = new Date();
    const vence = fechaVencimiento(hoy);
    const equipoCompleto = (asm.slots.cpu?.length ?? 0) > 0;
    const hayUsado = Object.values(asm.slots).some((items) => items?.some((i) => i.used));

    // El reporte trae los renglones sin su tipo: se ubican en el ensamble
    // (component_id → slot y partida, para la marca de usado).
    const ubicar = (componentId: string): { slot: string; item?: AssemblyItem } => {
      for (const [slot, items] of Object.entries(asm.slots)) {
        const item = items?.find((i) => i.component_id === componentId);
        if (item) return { slot, item };
      }
      return { slot: 'other' };
    };
    const renglones = r.lines.map((l, i) => ({
      l,
      cargado: precio.lineas[i] ?? '0',
      ...ubicar(l.component_id),
    }));
    const byKind = new Map<string, typeof renglones>();
    for (const x of renglones) {
      if (!byKind.has(x.slot)) byKind.set(x.slot, []);
      byKind.get(x.slot)!.push(x);
    }

    // Tabla de componentes: precios ya cargados con la comisión.
    const tbody = el('tbody', {});
    let indice = 0;
    for (const k of LINE_ORDER) {
      for (const { l, cargado, item } of byKind.get(k) ?? []) {
        const usado = item?.used === true;
        tbody.append(
          el('tr', indice > 0 ? { class: CORTE } : {},
            el('td', { class: 'q-type' }, TYPE_LABELS[k] ?? k),
            el('td', { class: 'q-desc' },
              el('span', {}, l.description,
                ...(usado ? [' ', el('span', { class: 'q-used-mark' }, ROTULOS.usadoMark)] : [])),
              usado ? el('span', { class: 'q-used-note' }, ROTULOS.usadoNote) : null),
            el('td', { class: 'q-ud' }, String(l.quantity)),
            el('td', { class: esCero(cargado) ? 'q-cost q-included' : 'q-cost' },
              esCero(cargado) ? ROTULOS.incluido : mxn(cargado)),
          ),
        );
        indice++;
      }
    }
    // Fila fija del sistema operativo: solo en equipo completo, y se omite
    // si el ensamble ya trae un Windows como pieza de software.
    const windowsEnSoftware = renglones.some(({ l, slot }) =>
      slot === 'software' && ES_WINDOWS.test(l.description.toUpperCase()));
    if (equipoCompleto && !windowsEnSoftware) {
      tbody.append(
        el('tr', { class: CORTE },
          el('td', { class: 'q-type' }, ROTULOS.soTipo),
          el('td', { class: 'q-desc' }, ROTULOS.soDesc),
          el('td', { class: 'q-ud' }, '1'),
          el('td', { class: 'q-cost q-included' }, ROTULOS.incluido),
        ),
      );
    }
    const components = el('table', { class: 'q-table q-components' },
      el('thead', {},
        el('tr', {},
          el('th', { class: 'q-type' }, ROTULOS.colTipo),
          el('th', { class: 'q-desc' }, ROTULOS.colComponente),
          el('th', { class: 'q-ud' }, ROTULOS.colUd),
          el('th', { class: 'q-cost' }, ROTULOS.colCosto))),
      tbody);

    // Totales sobre el precio de la hoja. La columna ya incluye el IVA de
    // cada renglón, así Subtotal + IVA = Total coincide siempre.
    const total = precio.total_lista;
    const subtotal = Math.round((parseFloat(total) / 1.16) * 100) / 100;
    const iva = Math.round((parseFloat(total) - subtotal) * 100) / 100;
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
      el('p', { class: 'q-note' }, tx.notaIva(pct(precio.comision_pct))));

    const block = (title: string, ...body: (Node | string | null | undefined)[]) =>
      el('section', { class: `q-block ${CORTE}` },
        el('h3', { class: 'q-block-title' }, title),
        ...body);
    const list = (items: string[]) =>
      el('ul', { class: 'q-list' }, ...items.map((i) => el('li', {}, i)));

    // Cómo pagar: contado con su descuento y los plazos sin intereses.
    const payBody = el('tbody', {},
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
        el('td', { class: 'q-amt q-strong' }, mxn(precio.total_base))));
    for (const x of precio.pagos) {
      payBody.append(
        el('tr', { class: 'q-group-start' },
          el('td', { class: 'q-opt' }, tx.mesesSinIntereses(x.meses)),
          el('td', { class: 'q-pay' }, `${x.meses} × ${mxn(x.pago)}${x.ultimo_pago ? ' *' : ''}`),
          el('td', { class: 'q-amt' }, mxn(x.total))),
      );
    }
    // Los ajustes de centavos van con asterisco, como en la tabla.
    const ajustes = precio.pagos.filter((x) => x.ultimo_pago);
    const pagar = block(ROTULOS.pagar,
      el('p', {}, tx.pagar1),
      el('p', {}, tx.pagar2),
      el('p', {}, tx.pagar3),
      el('table', { class: 'q-table q-pay-table' },
        el('thead', {},
          el('tr', {},
            el('th', { class: 'q-opt' }, ROTULOS.opcion),
            el('th', { class: 'q-pay' }, ROTULOS.pagosDe),
            el('th', { class: 'q-amt' }, ROTULOS.totalAPagar))),
        payBody),
      el('p', { class: 'q-pay-note' },
        tx.sinIntereses,
        ...ajustes.map((x) => ` * ${tx.ultimoPago(x.meses, mxn(x.ultimo_pago ?? x.pago))}`)));

    return el('div', { class: 'quote-sheet', id: 'quote-sheet' },
      el('div', { class: 'q-topline' }),
      // Encabezado: marca, folio, cliente, fechas, quién atiende y datos fiscales.
      el('div', { class: 'q-header' },
        el('div', { class: 'q-head-left' },
          el('div', { class: 'q-brand' }, 'NYKNIU'),
          el('div', { class: 'q-title' }, `${ROTULOS.titulo} #${quoteNumber() ?? '——————'}`),
          el('div', { class: 'q-meta' },
            el('div', {}, el('b', {}, ROTULOS.para), asm.client_name ?? '—'),
            el('div', {},
              el('b', {}, ROTULOS.fecha), fechaLarga(hoy),
              ' · ', el('b', {}, ROTULOS.vence), fechaLarga(vence)),
            el('div', {}, el('b', {}, ROTULOS.atiende), asm.name, ` · ${EMPRESA.mail}`),
            el('div', {}, EMPRESA.contacto),
            el('div', {}, el('b', {}, tx.factura), `${settings.razon_social} · RFC ${settings.rfc}`))),
        el('img', { class: 'q-logo', src: logoUrl, alt: 'NYKNIU — Just Incredible' })),
      components,
      totals,
      equipoCompleto ? block(ROTULOS.incluye, list(tx.incluir)) : null,
      pagar,
      equipoCompleto ? block(ROTULOS.entrega, list(tx.entrega)) : null,
      block(ROTULOS.vigencia, ...tx.vigencia.map((t) => el('p', {}, t))),
      block(ROTULOS.garantia,
        el('p', {}, tx.garantia),
        hayUsado ? el('p', {}, tx.garantiaUsado) : null),
      el('div', { class: `q-signoff ${CORTE}` },
        el('p', {}, tx.despedida),
        el('p', {}, ROTULOS.atentamente),
        el('div', { class: 'q-signline' }, ROTULOS.firma)),
    );
  }

  /** Alto de una página en px de hoja (720 pt de alto para 540 pt de ancho). */
  const altoPagina = (sheet: HTMLElement) =>
    sheet.getBoundingClientRect().width * (720 / 540);

  /** Hoja corta que no cabe en una página con el espaciado normal pero sí
   *  con el compacto (menos aire entre bloques): se compacta para no mandar
   *  la firma sola a una segunda página. Requiere la hoja en el DOM. */
  function aplicarDisposicion(sheet: HTMLElement) {
    sheet.classList.remove('q-compact');
    const pagina = altoPagina(sheet);
    const alto = sheet.getBoundingClientRect().height;
    if (alto > pagina && alto <= pagina + GANANCIA_COMPACTO) {
      sheet.classList.add('q-compact');
    }
  }

  // ------------------------------------------------------------------
  // Exportación
  // ------------------------------------------------------------------
  async function captureSheet(): Promise<HTMLCanvasElement> {
    const sheet = document.getElementById('quote-sheet');
    if (!sheet) throw new Error('No hay cotización que exportar');
    const html2canvas = (await import('html2canvas-pro')).default;
    return html2canvas(sheet, { scale: 2, backgroundColor: '#ffffff' });
  }

  async function saveBlob(blob: Blob, defaultName: string) {
    const isTauri = '__TAURI_INTERNALS__' in window;
    if (isTauri) {
      const { save } = await import('@tauri-apps/plugin-dialog');
      const path = await save({ defaultPath: defaultName });
      if (!path) return;
      const b64 = await blobToBase64(blob);
      await api.saveExport(path, b64);
      flash(`Guardado en ${path}`);
    } else {
      const url = URL.createObjectURL(blob);
      const a = el('a', { href: url, download: defaultName });
      document.body.append(a);
      a.click();
      a.remove();
      URL.revokeObjectURL(url);
      flash(`Descargado ${defaultName}`);
    }
  }

  function flash(msg: string) {
    const n = el('p', { class: 'q-flash' }, msg);
    view.prepend(n);
    window.setTimeout(() => n.remove(), 4000);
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

  /** Arma cada página en un canvas (cuerpo + pie) y la añade al PDF. */
  async function exportPdf() {
    try {
      const sheet = document.getElementById('quote-sheet');
      if (!sheet || !data) throw new Error('No hay cotización que exportar');
      const rfc = data.settings.rfc;
      const canvas = await captureSheet();
      const { jsPDF } = await import('jspdf');
      const pdf = new jsPDF({ orientation: 'p', unit: 'pt', format: 'letter' });
      const pw = pdf.internal.pageSize.getWidth();
      const margin = 36;
      const w = pw - margin * 2;

      // Geometría: todo se mide en px de hoja; `escala` lo pasa al canvas
      // (x2) y `pt` a puntos del PDF (540 pt de ancho para la hoja completa).
      const anchoHoja = sheet.getBoundingClientRect().width;
      const escala = canvas.width / anchoHoja;
      const pt = w / anchoHoja;
      const pagina = altoPagina(sheet);
      const inicios = iniciosDePagina(sheet, pagina - AIRE_SUPERIOR - BANDA_PIE);
      const cortes = [...inicios, sheet.getBoundingClientRect().height];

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
          piePagina(rfc, n + 1, inicios.length),
          Math.round(28 * escala), Math.round((pagina - 25) * escala),
        );
        if (n > 0) pdf.addPage();
        pdf.addImage(page.toDataURL('image/jpeg', JPEG_Q), 'JPEG', margin, margin, w, pagina * pt);
      }
      const blob = pdf.output('blob');
      await saveBlob(blob, `Cotizacion-${quoteNumber() ?? 'borrador'}.pdf`);
    } catch (e) {
      flash(`Error al exportar PDF: ${e}`);
    }
  }

  async function exportPng() {
    try {
      const canvas = await captureSheet();
      const blob: Blob | null = await new Promise((res) => canvas.toBlob(res, 'image/png'));
      if (!blob) throw new Error('No se pudo generar la imagen');
      await saveBlob(blob, `Cotizacion-${quoteNumber() ?? 'borrador'}.png`);
    } catch (e) {
      flash(`Error al exportar PNG: ${e}`);
    }
  }

  // ------------------------------------------------------------------
  // Render
  // ------------------------------------------------------------------
  function render() {
    const asm = selected();
    if (!asm) {
      view.replaceChildren(
        el('div', { class: 'panel-muted' },
          'Confirma un ensamble en Ensamble (paso 1) para generar su cotización.'),
      );
      return;
    }
    if (error) {
      view.replaceChildren(el('p', { class: 'form-error' }, error));
      return;
    }
    if (!data) {
      view.replaceChildren(el('p', { class: 'muted' }, 'Generando cotización…'));
      return;
    }

    // Cliente de la hoja: sale en el encabezado («Para:») y hace falta para
    // exportar. Los personalizados ya lo traen del alta.
    const cliente = el('input', {
      class: 'input q-cliente',
      placeholder: 'Cliente para esta cotización',
      value: asm.client_name ?? '',
      title: 'Sale en el encabezado de la hoja («Para:»). Es necesario para exportar.',
    }) as HTMLInputElement;
    cliente.addEventListener('change', async () => {
      const actual = selected();
      if (!actual) return;
      const nombre = cliente.value.trim();
      if (nombre === (actual.client_name ?? '')) return;
      try {
        await api.setAssemblyClient(actual.id, nombre);
        await deps.onChanged?.();
        await load();
      } catch (e) {
        flash(String(e));
      }
    });

    const numberBtn = el('button', { class: 'btn btn-outline' },
      quoteNumber()
        ? `Número: ${quoteNumber()} (asignar otro)`
        : '# Asignar número de cotización');
    numberBtn.addEventListener('click', async () => {
      const asm = selected();
      if (!asm) return;
      try {
        await api.assignQuoteNumber(asm.id);
        // Primero se refresca la selección y luego se repinta: load() lee
        // el folio de getSelectedAssembly().
        await deps.onChanged?.();
        await load();
      } catch (e) {
        flash(String(e));
      }
    });

    // Sin cliente no hay hoja que entregar.
    const sinCliente = (asm.client_name ?? '').trim() === '';
    const titleExportar = sinCliente ? 'Captura el cliente para exportar' : undefined;
    const pdfBtn = el('button', { class: 'btn btn-primary', disabled: sinCliente, title: titleExportar },
      icon(Download), 'Exportar PDF') as HTMLButtonElement;
    pdfBtn.addEventListener('click', exportPdf);
    const pngBtn = el('button', { class: 'btn btn-outline', disabled: sinCliente, title: titleExportar },
      icon(Download), 'Exportar PNG') as HTMLButtonElement;
    pngBtn.addEventListener('click', exportPng);

    const precio = data.precio;
    const sheet = quoteSheet(data, asm);
    view.replaceChildren(
      el('div', { class: 'toolbar' },
        cliente, numberBtn, pdfBtn, pngBtn, typeChip(asm.quote_type)),
      el('p', { class: 'muted small' },
        `Precio base de contado: ${mxn(precio.total_base)} · en la cotización va cargado ` +
        `+${pct(precio.recargo_pct)} por la comisión de ${precio.plazo_referencia} meses.`),
      sheet,
    );
    // La hoja debe estar en el DOM para medirla.
    aplicarDisposicion(sheet);
  }

  load();
  return view;
}
