// Vista de Nota de venta individual (paso 3 del flujo de ventas): números de
// serie opcionales, el importe de la nota (de contado o a meses) y la nota
// exportable, ligada al folio de la cotización individual.
import { api } from '../api';
import { ComponentDto, DesgloseIva, DirectQuote, QuoteData } from '../types';
import { el, mxn, runBusy } from '../ui';
import { Check, Download, icon } from '../icons';
import logoUrl from '../assets/nykniu-logo.png';
import { guardarBlob } from './hoja';
import { TIPOS_PRODUCTO } from './quote_text';

export interface DirectNoteDeps {
  getSelected: () => DirectQuote | null;
  components: () => ComponentDto[];
  /** Parámetros de ganancia compartidos: la nota debe totalizar lo mismo
   *  que la hoja del paso 2. */
  getParams: () => { percent: string; target: string };
  /** Recarga la selección: al emitir, la cotización recuerda su nota y el
   *  selector del Carrito la cambia de grupo. */
  onChanged?: () => Promise<void> | void;
}

/** Unidades expandidas del carrito, con su N/S capturable. */
interface UnitRow {
  key: string;
  componentId: string;
  sku: string;
  description: string;
  kind: string;
  price: string;
  serial: string;
}

const round2 = (n: number) => Math.round(n * 100) / 100;

/** Leyendas de la NOTA DE VENTA (formato NV, textual). */
const LEYENDAS_NV = [
  'Agradecemos su preferencia y confianza. Esperamos seguir siendo su elección de confianza para sus necesidades futuras.',
  'Nos enorgullece informarte que todos nuestros componentes son completamente nuevos y vienen respaldados por una garantía de un año. Además, queremos asegurarte que tu satisfacción está garantizada, ya que ofrecemos un período de garantía de 365 días naturales para las solicitudes de venta de productos. Es importante tener en cuenta que nuestras garantías se aplican exclusivamente a defectos de fabricación y/o servicio, y no cubren daños físicos, problemas causados por software no original, malware, ransomware, entre otros.',
  'Para realizar una reclamación de garantía, es fundamental contar con la nota o factura de compra y conservar el empaque original del producto. Asimismo, requerimos llevar a cabo una revisión previa antes de iniciar el proceso de garantía, asegurando que se cumplan los términos y condiciones correspondientes.',
  'Tu confianza en nuestros productos y servicios es de suma importancia para nosotros, y nos esforzamos por garantizar tu satisfacción en cada paso del camino. Si tienes alguna pregunta o necesitas asistencia adicional con respecto a nuestras garantías, no dudes en ponerte en contacto con nuestro equipo de atención al cliente. Estaremos encantados de ayudarte en todo lo que necesites.',
];

export function createDirectNoteView(deps: DirectNoteDeps): HTMLElement {
  const view = el('section', { class: 'view direct-note-view' });
  let data: QuoteData | null = null;
  let units: UnitRow[] = [];
  /** Desglose exacto del total con IVA del importe vigente: lo calcula el
   *  dominio (PrecioLista) y se refresca al alternar contado/meses. */
  let desgloseIva: DesgloseIva = { subtotal: '0.00', iva: '0.00', total: '0.00' };
  let saleNumber: string | null = null;
  /** Importe de la nota: el precio de contado o el cargado a meses. */
  let importe: 'contado' | 'meses' = 'contado';
  let flashMsg = '';

  const selected = () => deps.getSelected();

  /** Expande cada renglón en una fila por unidad; el precio unitario reparte
   *  el precio del renglón y la última unidad absorbe el residuo de centavos
   *  (la suma cierra igual que la cotización). */
  function buildUnits() {
    if (!data) return;
    const d = data;
    const rows: UnitRow[] = [];
    d.report.lines.forEach((l, indice) => {
      const q = l.quantity;
      // El precio del renglón: el de contado o el cargado a meses, según el
      // interruptor. El último pago/unidad absorbe el residuo de centavos.
      const precioRenglon = importe === 'contado'
        ? d.precio.lineas_contado[indice] ?? l.price
        : d.precio.lineas[indice] ?? l.price;
      const unit = round2(parseFloat(precioRenglon) / q);
      for (let i = 0; i < q; i++) {
        const price = i === q - 1
          ? round2(parseFloat(precioRenglon) - unit * (q - 1))
          : unit;
        // La llave SIN el importe: al cambiar de contado a meses los N/S
        // capturados se conservan.
        const key = `${l.component_id}#${i}`;
        const prev = units.find((u) => u.key === key);
        rows.push({
          key,
          componentId: l.component_id,
          sku: l.sku,
          description: l.description,
          kind: deps.components().find((c) => c.id === l.component_id)?.kind ?? 'other',
          price: price.toFixed(2),
          serial: prev?.serial ?? '',
        });
      }
    });
    units = rows;
  }

  /** Desglose del importe vigente leído directo del dominio (sin IPC):
   *  contado usa el desglose del total de contado; meses, el de la hoja. */
  function desgloseActual(): DesgloseIva {
    if (!data) return { subtotal: '0.00', iva: '0.00', total: '0.00' };
    return importe === 'contado'
      ? { subtotal: data.precio.subtotal_contado, iva: data.precio.iva_contado, total: data.precio.total_contado }
      : { subtotal: data.precio.subtotal_lista, iva: data.precio.iva_lista, total: data.precio.total_lista };
  }

  async function load() {
    flashMsg = '';
    const quote = selected();
    if (!quote || quote.items.length === 0) {
      data = null;
      units = [];
      render();
      return;
    }
    try {
      // Los mismos parámetros de ganancia que la hoja del paso 2: de
      // contado la nota totaliza lo que sale en Ganancias.
      const { percent, target } = deps.getParams();
      data = await api.directQuoteData(
        quote.id,
        percent,
        target.trim() === '' ? null : target.trim(),
      );
      buildUnits();
      // Sin meses activos solo existe el importe de contado.
      if (data.precio.pagos.length === 0) importe = 'contado';
      // El desglose del total lo calcula el dominio; la nota solo lo muestra.
      desgloseIva = desgloseActual();
    } catch (e) {
      flashMsg = String(e);
      data = null;
      units = [];
      desgloseIva = { subtotal: '0.00', iva: '0.00', total: '0.00' };
    }
    render();
  }

  function tipo(kind: string): string {
    return TIPOS_PRODUCTO[kind] ?? 'Producto';
  }

  // ------------------------------------------------------------------
  // Hoja de la nota de venta (formato NV)
  // ------------------------------------------------------------------
  function noteSheet(): HTMLElement {
    const total = units.reduce((n, u) => n + parseFloat(u.price), 0);
    const totalR = round2(total);
    // Subtotal e IVA los calculó el dominio (decimal exacto): solo se muestran.
    const { subtotal, iva } = desgloseIva;
    const body = units.map((u) =>
      el('tr', {},
        el('td', { class: 'q-type' }, tipo(u.kind)),
        el('td', { class: 'q-desc' }, el('span', { class: 'q-desc-text' }, u.description)),
        el('td', { class: 'q-ns' }, u.serial || ' '),
        el('td', { class: 'q-cost num' }, mxn(u.price))),
    );
    return el('div', { class: 'quote-sheet sale-sheet', id: 'direct-note-sheet' },
      el('div', { class: 'q-topline' }),
      el('div', { class: 'q-header' },
        el('div', { class: 'q-head-left' },
          el('div', { class: 'q-brand' }, 'NYKNIU'),
          el('div', { class: 'q-title' }, 'NOTA DE VENTA'),
          el('div', { class: 'q-number' }, `#${saleNumber ?? '——————'}`),
          el('a', { class: 'q-mail', href: 'mailto:ventas@nykniu.com' }, 'ventas@nykniu.com'),
        ),
        el('img', { class: 'q-logo', src: logoUrl, alt: 'NYKNIU — Just Incredible' }),
      ),
      el('table', { class: 'q-table' },
        el('thead', {}, el('tr', {},
          el('th', { class: 'q-type' }, 'Tipo'), el('th', { class: 'q-desc' }, 'Componente'),
          el('th', { class: 'q-ns' }, 'N/S'), el('th', { class: 'q-cost num' }, 'Costo'))),
        el('tbody', {}, ...body),
      ),
      el('table', { class: 'q-table q-totals' },
        el('tbody', {},
          el('tr', {},
            el('td', { class: 'q-type q-totlabel' }, 'Subtotal'),
            el('td', { class: 'q-totvalue num' }, mxn(String(subtotal)))),
          el('tr', {},
            el('td', { class: 'q-type q-totlabel' }, 'IVA'),
            el('td', { class: 'q-totvalue num' }, mxn(String(iva)))),
          el('tr', {},
            el('td', { class: 'q-type q-totlabel q-total-label' }, 'Total'),
            el('td', { class: 'q-totvalue num q-total-value' }, mxn(String(totalR)))),
        ),
      ),
      el('div', { class: 'q-legal' }, ...LEYENDAS_NV.map((t) => el('p', {}, t))),
      el('div', { class: 'q-signoff' },
        el('p', {}, 'Atentamente'),
        el('div', { class: 'q-signline' }, 'Nykniu')),
    );
  }

  // ------------------------------------------------------------------
  // Exportación (la nota es una imagen sin pie: franjas simples)
  // ------------------------------------------------------------------
  async function captureSheet(): Promise<HTMLCanvasElement> {
    const sheet = document.getElementById('direct-note-sheet');
    if (!sheet) throw new Error('No hay nota que exportar');
    const html2canvas = (await import('html2canvas-pro')).default;
    return html2canvas(sheet, { scale: 2, backgroundColor: '#ffffff' });
  }

  async function exportPdf() {
    try {
      const canvas = await captureSheet();
      const { jsPDF } = await import('jspdf');
      const pdf = new jsPDF({ orientation: 'p', unit: 'pt', format: 'letter' });
      const pw = pdf.internal.pageSize.getWidth();
      const ph = pdf.internal.pageSize.getHeight();
      const margin = 36;
      const w = pw - margin * 2;
      const h = (canvas.height / canvas.width) * w;
      // JPEG 0.97 a escala 2 (jsPDF incrusta los JPEG tal cual): PDFs chicos.
      const JPEG_Q = 0.97;
      if (h <= ph - margin * 2) {
        pdf.addImage(canvas.toDataURL('image/jpeg', JPEG_Q), 'JPEG', margin, margin, w, h);
      } else {
        const pageHpx = Math.floor(((ph - margin * 2) * canvas.width) / w);
        let y = 0;
        let first = true;
        while (y < canvas.height) {
          const sliceH = Math.min(pageHpx, canvas.height - y);
          const slice = document.createElement('canvas');
          slice.width = canvas.width;
          slice.height = sliceH;
          slice.getContext('2d')!.drawImage(canvas, 0, y, canvas.width, sliceH, 0, 0, canvas.width, sliceH);
          if (!first) pdf.addPage();
          pdf.addImage(slice.toDataURL('image/jpeg', JPEG_Q), 'JPEG', margin, margin, w, (sliceH / canvas.width) * w);
          first = false;
          y += sliceH;
        }
      }
      const aviso = await guardarBlob(pdf.output('blob'), `NotaVenta-${saleNumber ?? 'borrador'}.pdf`);
      if (aviso) flashMsg = aviso;
      render();
    } catch (e) {
      flashMsg = `Error al exportar PDF: ${e}`;
      render();
    }
  }

  async function exportPng() {
    try {
      const canvas = await captureSheet();
      const blob: Blob | null = await new Promise((res) => canvas.toBlob(res, 'image/png'));
      if (!blob) throw new Error('No se pudo generar la imagen');
      const aviso = await guardarBlob(blob, `NotaVenta-${saleNumber ?? 'borrador'}.png`);
      if (aviso) flashMsg = aviso;
      render();
    } catch (e) {
      flashMsg = `Error al exportar PNG: ${e}`;
      render();
    }
  }

  // ------------------------------------------------------------------
  // Emisión
  // ------------------------------------------------------------------
  async function issue() {
    const quote = selected();
    if (!quote) return;
    if (units.length === 0) {
      flashMsg = 'El carrito está vacío.';
      render();
      return;
    }
    if (!saleNumber) {
      flashMsg = 'Asigna el número de nota de venta antes de emitirla.';
      render();
      return;
    }
    try {
      await api.recordSaleNote({
        number: saleNumber,
        quote_number: quote.quote_number ?? null,
        assembly_id: null,
        direct_quote_id: quote.id,
        lines: units.map((u) => ({
          component_id: u.componentId,
          sku: u.sku,
          description: u.description,
          kind: tipo(u.kind),
          serial: u.serial,
          price: u.price,
        })),
      });
      flashMsg = `Nota de venta individual ${saleNumber} emitida y guardada (cotización: ${quote.quote_number ? `#${quote.quote_number}` : 'sin folio'}).`;
      await deps.onChanged?.();
      await load();
    } catch (e) {
      flashMsg = String(e);
      render();
    }
  }

  // ------------------------------------------------------------------
  // Render
  // ------------------------------------------------------------------
  function render() {
    const quote = selected();
    if (!quote) {
      view.replaceChildren(
        el('div', { class: 'panel-muted' },
          'Elige una cotización en Carrito (paso 1) para generar su nota de venta.'),
      );
      return;
    }
    if (quote.items.length === 0) {
      view.replaceChildren(el('div', { class: 'panel-muted' },
        'El carrito está vacío: agrega productos en Carrito (paso 1).'));
      return;
    }
    if (!data) {
      view.replaceChildren(el('p', { class: 'form-error' }, flashMsg || 'Calculando…'));
      return;
    }

    // Importe de la nota: el total de contado de la hoja (con el descuento
    // exacto; con redondeo difiere del precio base) o el cargado a meses.
    // Sin meses activos no hay «A meses».
    const conMeses = data.precio.pagos.length > 0;
    const totalContado = data.precio.total_contado;
    const totalLista = data.precio.total_lista;
    const importeBox = el('div', { class: 'toolbar' },
      el('span', { class: 'muted' }, 'Importe de la nota:'),
      el('label', { class: 'filter-check' },
        el('input', { type: 'radio', name: 'importe-nota', checked: importe === 'contado' }),
        ` De contado — ${mxn(totalContado)}`),
      ...(conMeses
        ? [el('label', { class: 'filter-check' },
            el('input', { type: 'radio', name: 'importe-nota', checked: importe === 'meses' }),
            ` A meses (como en la hoja) — ${mxn(totalLista)}`)]
        : []),
    );
    const radios = importeBox.querySelectorAll('input[type=radio]');
    radios[0]?.addEventListener('change', () => { importe = 'contado'; buildUnits(); desgloseIva = desgloseActual(); render(); });
    radios[1]?.addEventListener('change', () => { importe = 'meses'; buildUnits(); desgloseIva = desgloseActual(); render(); });

    const numberBtn = el('button', { class: 'btn btn-outline' },
      saleNumber ? `Número: ${saleNumber} (asignar otro)` : '# Asignar número de nota de venta');
    numberBtn.addEventListener('click', () => runBusy(numberBtn, async () => {
      try {
        saleNumber = await api.nextSaleNoteNumber();
        render();
      } catch (e) {
        flashMsg = String(e);
        render();
      }
    }));

    const issueBtn = el('button', { class: 'btn btn-primary' }, icon(Check), 'Emitir nota de venta') as HTMLButtonElement;
    issueBtn.addEventListener('click', () => runBusy(issueBtn, issue));
    const pdfBtn = el('button', { class: 'btn btn-primary' }, icon(Download), 'Exportar PDF') as HTMLButtonElement;
    pdfBtn.addEventListener('click', () => runBusy(pdfBtn, exportPdf, 'Generando…'));
    const pngBtn = el('button', { class: 'btn btn-outline' }, icon(Download), 'Exportar PNG') as HTMLButtonElement;
    pngBtn.addEventListener('click', () => runBusy(pngBtn, exportPng, 'Generando…'));

    // Números de serie opcionales, como en la venta individual de siempre.
    const serialTable = units.length === 0 ? el('span') : el('table', { class: 'catalog-table serial-table' },
      el('thead', {}, el('tr', {},
        el('th', {}, 'Producto'), el('th', {}, 'N/S (opcional)'), el('th', { class: 'num' }, 'Costo'))),
      el('tbody', {},
        ...units.map((u) => {
          const input = el('input', {
            class: 'input serial-input', placeholder: 'Número de serie (si aplica)',
            value: u.serial,
          }) as HTMLInputElement;
          input.addEventListener('input', () => {
            u.serial = input.value.trim();
          });
          return el('tr', {},
            el('td', {},
              el('div', { class: 'desc' }, u.description),
              el('div', { class: 'sub' }, u.sku)),
            el('td', {}, input),
            el('td', { class: 'num strong' }, mxn(u.price)));
        }),
      ),
    );

    view.replaceChildren(
      flashMsg ? el('p', { class: 'q-flash' }, flashMsg) : el('span'),
      el('div', { class: 'toolbar' },
        numberBtn, issueBtn, pdfBtn, pngBtn,
        el('span', { class: 'muted' },
          quote.note_number
            ? `Última nota emitida: #${quote.note_number} · ligada a la cotización ${quote.quote_number ? `#${quote.quote_number}` : 'sin folio'}.`
            : 'Sin nota emitida.')),
      importeBox,
      el('h2', { class: 'view-title' }, 'Números de serie (opcional)'),
      serialTable,
      el('h2', { class: 'view-title' }, 'Vista previa de la nota'),
      noteSheet(),
    );
  }

  load();
  return view;
}
