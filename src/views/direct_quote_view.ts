// Vista de Cotización individual (paso 2 del flujo de ventas): la misma
// hoja NYKNIU que la de ensamble (hoja.ts) pero de productos: sin bloques de
// armado ni fila de Windows, y con la garantía de 365 días.
import { api } from '../api';
import { ComponentDto, DirectQuote, QuoteData } from '../types';
import { el, mxn, runBusy } from '../ui';
import { Download, icon } from '../icons';
import { aplicarDisposicion, construirHoja, exportarHojaPdf, exportarHojaPng, type RenglonHoja } from './hoja';
import { pct, TIPOS_PRODUCTO } from './quote_text';

export interface DirectQuoteViewDeps {
  getSelected: () => DirectQuote | null;
  /** Catálogo vigente: da el tipo de cada producto para la columna «Tipo». */
  components: () => ComponentDto[];
  getParams: () => { percent: string; target: string };
  /** Recarga la selección (folio y cliente viven en la cotización y la
   *  barra de pasos los muestra). */
  onChanged?: () => Promise<void> | void;
}

export function createDirectQuoteView(deps: DirectQuoteViewDeps): HTMLElement {
  const view = el('section', { class: 'view direct-quote-view' });
  let data: QuoteData | null = null;
  let error = '';

  const selected = () => deps.getSelected();

  async function load() {
    error = '';
    const quote = selected();
    if (!quote || quote.items.length === 0) {
      data = null;
      render();
      return;
    }
    try {
      const { percent, target } = deps.getParams();
      data = await api.directQuoteData(
        quote.id,
        percent,
        target.trim() === '' ? null : target.trim(),
      );
    } catch (e) {
      error = String(e);
      data = null;
    }
    render();
  }

  function flash(msg: string) {
    const n = el('p', { class: 'q-flash' }, msg);
    view.prepend(n);
    window.setTimeout(() => n.remove(), 4000);
  }

  /** Tipo de un producto para la columna «Tipo», desde el catálogo vigente.
   *  Un producto eliminado del catálogo se muestra como «Producto». */
  function tipoDe(componentId: string): string {
    const c = deps.components().find((x) => x.id === componentId);
    return TIPOS_PRODUCTO[c?.kind ?? ''] ?? 'Producto';
  }

  function quoteSheet(d: QuoteData, quote: DirectQuote): HTMLElement {
    const usados = new Set(quote.items.filter((i) => i.used).map((i) => i.component_id));
    const renglonesHoja: RenglonHoja[] = d.report.lines.map((l, i) => ({
      tipo: tipoDe(l.component_id),
      descripcion: l.description,
      cantidad: l.quantity,
      cargado: d.precio.lineas[i] ?? '0',
      usado: usados.has(l.component_id),
    }));
    return construirHoja({
      id: 'direct-quote-sheet',
      folio: quote.quote_number,
      cliente: quote.client_name,
      atiende: quote.attended_by,
      renglones: renglonesHoja,
      precio: d.precio,
      settings: d.settings,
      // Los bloques de la descripción final ya resueltos por el backend.
      modulos: d.modulos,
      equipoCompleto: false,
      filaWindows: false,
    });
  }

  // ------------------------------------------------------------------
  // Render
  // ------------------------------------------------------------------
  function render() {
    const quote = selected();
    if (!quote) {
      view.replaceChildren(
        el('div', { class: 'panel-muted' },
          'Elige una cotización en Carrito (paso 1) para generar su hoja.'),
      );
      return;
    }
    if (error) {
      view.replaceChildren(el('p', { class: 'form-error' }, error));
      return;
    }
    if (quote.items.length === 0) {
      view.replaceChildren(el('div', { class: 'panel-muted' },
        'El carrito está vacío: agrega productos en Carrito (paso 1).'));
      return;
    }
    if (!data) {
      view.replaceChildren(el('p', { class: 'muted' }, 'Generando cotización…'));
      return;
    }

    // Cliente y Atiende con rótulo (propuesta): el cliente sale como
    // «Para:» y hace falta para exportar; atiende como «Atiende:».
    const cliente = el('input', {
      class: 'input q-cliente',
      placeholder: 'Cliente para esta cotización',
      value: quote.client_name ?? '',
      title: 'Se imprime como «Para:». Es necesario para exportar.',
    }) as HTMLInputElement;
    cliente.addEventListener('change', async () => {
      if (!selected()) return;
      try {
        await api.setDirectQuoteClient(selected()!.id, cliente.value);
        await deps.onChanged?.();
        await load();
      } catch (e) {
        flash(String(e));
      }
    });
    const atiende = el('input', {
      class: 'input q-cliente',
      placeholder: 'Quién atiende',
      value: quote.attended_by ?? '',
      title: 'Se imprime como «Atiende:».',
    }) as HTMLInputElement;
    atiende.addEventListener('change', async () => {
      if (!selected()) return;
      const valor = atiende.value.trim();
      if (valor === (quote.attended_by ?? '')) return;
      try {
        await api.setDirectQuoteAttendedBy(selected()!.id, valor);
        await deps.onChanged?.();
        await load();
      } catch (e) {
        flash(String(e));
      }
    });

    const numberBtn = el('button', { class: 'btn btn-outline' },
      quote.quote_number
        ? `Número: ${quote.quote_number} (asignar otro)`
        : '# Asignar número de cotización') as HTMLButtonElement;
    if (quote.archived_at) {
      numberBtn.disabled = true;
      numberBtn.title = 'Está archivada: restáurala para usarla';
    }
    numberBtn.addEventListener('click', () => runBusy(numberBtn, async () => {
      const actual = selected();
      if (!actual) return;
      try {
        await api.assignDirectQuoteNumber(actual.id);
        await deps.onChanged?.();
        await load();
      } catch (e) {
        flash(String(e));
      }
    }));

    // Sin cliente no hay hoja que entregar.
    const sinCliente = (quote.client_name ?? '').trim() === '';
    const titleExportar = sinCliente ? 'Captura el cliente para exportar' : undefined;
    const sheet = quoteSheet(data, quote);
    const rfc = data.settings.rfc;
    const folio = quote.quote_number ?? 'borrador';
    const exportar = async (formato: 'pdf' | 'png') => {
      try {
        const archivo = `Cotizacion-${folio}.${formato}`;
        const aviso = formato === 'pdf'
          ? await exportarHojaPdf(sheet, rfc, archivo)
          : await exportarHojaPng(sheet, archivo);
        if (aviso) flash(aviso);
      } catch (e) {
        flash(`Error al exportar ${formato.toUpperCase()}: ${e}`);
      }
    };
    const pdfBtn = el('button', { class: 'btn btn-primary', disabled: sinCliente, title: titleExportar },
      icon(Download), 'Exportar PDF') as HTMLButtonElement;
    pdfBtn.addEventListener('click', () => runBusy(pdfBtn, () => exportar('pdf'), 'Generando…'));
    const pngBtn = el('button', { class: 'btn btn-outline', disabled: sinCliente, title: titleExportar },
      icon(Download), 'Exportar PNG') as HTMLButtonElement;
    pngBtn.addEventListener('click', () => runBusy(pngBtn, () => exportar('png'), 'Generando…'));

    const precio = data.precio;
    const conMeses = precio.pagos.length > 0;
    view.replaceChildren(
      el('div', { class: 'toolbar' },
        cliente, atiende, numberBtn, pdfBtn, pngBtn),
      el('p', { class: 'muted small' },
        (conMeses
          ? (parseFloat(precio.ajuste_redondeo) > 0
            ? `Precio de contado: ${mxn(precio.total_contado)} (base Ganancias ${mxn(precio.total_base)} · redondeo a centena +${mxn(precio.ajuste_redondeo)}) · en la cotización: ${mxn(precio.total_lista)} (${precio.plazo_referencia} meses).`
            : `Precio de contado: ${mxn(precio.total_contado)} · en la cotización va cargado ` +
              `+${pct(precio.recargo_pct)} por la comisión de ${precio.plazo_referencia} meses.`)
          : `Precio en la cotización: ${mxn(precio.total_lista)} · sin meses ni descuento de contado.`) +
        (quote.note_number ? ` · Nota de venta emitida: #${quote.note_number}.` : '')),
      sheet,
    );
    // La hoja debe estar en el DOM para medirla.
    aplicarDisposicion(sheet);
  }

  load();
  return view;
}
