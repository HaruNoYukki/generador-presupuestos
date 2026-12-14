// Vista de Cotización del ensamble (paso 3 del flujo de cotización): arma la
// hoja con el módulo compartido (hoja.ts) y la deja exportar a PDF o PNG.
//
// La hoja lleva un solo precio con la comisión de los meses sin intereses ya
// cargada; en equipo completo añade «Qué incluye», «Tiempo de entrega» y la
// fila fija del sistema operativo.
import { api } from '../api';
import { Assembly, ComponentDto, QuoteData } from '../types';
import { kindLabel, ubicarRenglones } from '../meta';
import { el, mxn, typeChip, runBusy } from '../ui';
import { Download, icon } from '../icons';
import { aplicarDisposicion, construirHoja, exportarHojaPdf, exportarHojaPng, type RenglonHoja } from './hoja';
import { pct, TIPOS_PRODUCTO } from './quote_text';

export interface QuoteViewDeps {
  getSelectedAssembly: () => Assembly | null;
  getParams: () => { percent: string; target: string };
  /** Catálogo vigente: los extras de la hoja muestran el tipo de su producto. */
  components: () => ComponentDto[];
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

export function createQuoteView(deps: QuoteViewDeps): HTMLElement {
  const view = el('section', { class: 'view quote-view' });
  let data: QuoteData | null = null;
  let error = '';
  const quoteNumber = () => selected()?.quote_number ?? null;

  const selected = () => {
    const a = deps.getSelectedAssembly();
    return a && a.confirmed_at ? a : null;
  };

  /** Estado de la cotización según la lista (el backend es la autoridad:
   *  esto solo anticipa los botones deshabilitados). */
  async function estadoActual(id: string): Promise<{ vencida: boolean; archivada: boolean } | null> {
    try {
      const list = await api.listAssemblies(true);
      const a = list.find((x) => x.id === id);
      if (!a) return null;
      return { vencida: a.status === 'caducada' && !a.archived_at, archivada: !!a.archived_at };
    } catch {
      return null;
    }
  }

  let estado: { vencida: boolean; archivada: boolean } | null = null;

  async function load() {
    error = '';
    const asm = selected();
    if (!asm) {
      data = null;
      estado = null;
      render();
      return;
    }
    estado = await estadoActual(asm.id);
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

  function flash(msg: string) {
    const n = el('p', { class: 'q-flash' }, msg);
    view.prepend(n);
    window.setTimeout(() => n.remove(), 4000);
  }

  /** Hoja del ensamble: renglones por slot, marcas de usado y, en equipo
   *  completo, la fila fija del sistema operativo. */
  function quoteSheet(d: QuoteData, asm: Assembly): HTMLElement {
    const { report: r, settings, precio } = d;
    const equipoCompleto = (asm.slots.cpu?.length ?? 0) > 0;

    // El reporte trae los renglones sin su tipo: se ubican en el ensamble
    // (component_id → slot y partida, para la marca de usado).
    const ubicados = ubicarRenglones(asm, r.lines.map((l) => l.component_id));
    const renglones = r.lines.map((l, i) => ({
      l,
      cargado: precio.lineas[i] ?? '0',
      ...ubicados[i],
    }));
    const bySlot = new Map<string, typeof renglones>();
    for (const x of renglones) {
      if (!bySlot.has(x.slot)) bySlot.set(x.slot, []);
      bySlot.get(x.slot)!.push(x);
    }
    const renglonesHoja: RenglonHoja[] = [];
    for (const k of LINE_ORDER) {
      for (const { l, cargado, item } of bySlot.get(k) ?? []) {
        renglonesHoja.push({
          tipo: TYPE_LABELS[k] ?? k,
          descripcion: l.description,
          cantidad: l.quantity,
          cargado,
          usado: item?.used === true,
        });
      }
    }
    // Los extras van al final de la tabla (antes de la fila de Windows) y
    // cada uno luce el tipo de su producto; los «otro» se imprimen «Producto».
    const tipoExtra = (componentId: string): string => {
      const c = deps.components().find((x) => x.id === componentId);
      return c ? (TIPOS_PRODUCTO[c.kind] ?? kindLabel(c.kind)) : 'Extra';
    };
    for (const { l, cargado, item } of bySlot.get('extra') ?? []) {
      renglonesHoja.push({
        tipo: tipoExtra(l.component_id),
        descripcion: l.description,
        cantidad: l.quantity,
        cargado,
        usado: item?.used === true,
      });
    }
    // La fila fija de Windows se omite si el ensamble ya trae un Windows
    // como pieza de software o como extra.
    const windowsEnSoftware = renglones.some(({ l, slot }) =>
      (slot === 'software' || slot === 'extra') && ES_WINDOWS.test(l.description.toUpperCase()));

    return construirHoja({
      id: 'quote-sheet',
      folio: asm.quote_number,
      cliente: asm.client_name,
      atiende: asm.attended_by,
      renglones: renglonesHoja,
      precio,
      settings,
      // Los bloques de la descripción final ya resueltos por el backend.
      modulos: d.modulos,
      equipoCompleto,
      filaWindows: equipoCompleto && !windowsEnSoftware,
    });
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

    // Cliente y Atiende con rótulo (propuesta `?vista=cotizacion`): el
    // cliente sale como «Para:» y hace falta para exportar; atiende como
    // «Atiende:». Cada uno se guarda al cambiar, solo si cambió.
    const cliente = el('input', {
      class: 'input q-cliente',
      placeholder: asm.quote_type === 'preensamble' ? 'Cliente para esta hoja' : 'Cliente para esta cotización',
      value: asm.client_name ?? '',
      title: 'Se imprime como «Para:». Es necesario para exportar.',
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
    const atiendeInput = el('input', {
      class: 'input q-cliente',
      placeholder: 'Quién atiende',
      value: asm.attended_by ?? '',
      title: 'Se imprime como «Atiende:».',
    }) as HTMLInputElement;
    atiendeInput.addEventListener('change', async () => {
      const actual = selected();
      if (!actual) return;
      const valor = atiendeInput.value.trim();
      if (valor === (actual.attended_by ?? '')) return;
      try {
        await api.setAssemblyAttendedBy(actual.id, valor);
        await deps.onChanged?.();
        await load();
      } catch (e) {
        flash(String(e));
      }
    });
    // Decisión D: una personalizada vieja sin cliente ofrece usar su nombre
    // anterior como cliente. Al usarlo, el nombre pasa a Cliente y la
    // referencia queda vacía.
    const nombreAnterior: HTMLElement | null = asm.quote_type === 'personalizado'
      && (asm.client_name ?? '').trim() === ''
      && asm.name.trim() !== ''
      ? el('p', { class: 'muted small' },
          `Nombre anterior: «${asm.name}» · `,
          (() => {
            const btn = el('button', { class: 'btn btn-outline btn-xs' }, 'Usarlo como cliente');
            btn.addEventListener('click', () => runBusy(btn, async () => {
              try {
                await api.setAssemblyClient(asm.id, asm.name);
                await api.renameAssembly(asm.id, '');
                await deps.onChanged?.();
                await load();
              } catch (e) {
                flash(String(e));
              }
            }));
            return btn;
          })())
      : null;

    const numberBtn = el('button', { class: 'btn btn-outline' },
      quoteNumber()
        ? `Número: ${quoteNumber()} (asignar otro)`
        : '# Asignar número de cotización') as HTMLButtonElement;
    if (estado?.vencida || estado?.archivada) {
      numberBtn.disabled = true;
      numberBtn.title = estado.archivada
        ? 'Está archivada: restáurala para usarla'
        : 'Está vencida: genera una nueva desde aquí para venderla';
    }
    numberBtn.addEventListener('click', () => runBusy(numberBtn, async () => {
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
    }));

    // Sin cliente no hay hoja que entregar; una vencida no se exporta
    // (imprimiría una vigencia fresca sobre precios que ya no se honran).
    // Las archivadas SÍ se exportan.
    const sinCliente = (asm.client_name ?? '').trim() === '';
    const vencida = estado?.vencida ?? false;
    const titleExportar = vencida
      ? 'Está vencida: genera una nueva desde aquí para venderla'
      : sinCliente
        ? 'Captura el cliente para exportar'
        : undefined;
    const sheet = quoteSheet(data, asm);
    const rfc = data.settings.rfc;
    const exportar = async (formato: 'pdf' | 'png') => {
      try {
        const archivo = `Cotizacion-${quoteNumber() ?? 'borrador'}.${formato}`;
        const aviso = formato === 'pdf'
          ? await exportarHojaPdf(sheet, rfc, archivo)
          : await exportarHojaPng(sheet, archivo);
        if (aviso) flash(aviso);
      } catch (e) {
        flash(`Error al exportar ${formato.toUpperCase()}: ${e}`);
      }
    };
    const deshabilitar = sinCliente || vencida;
    const pdfBtn = el('button', { class: 'btn btn-primary', disabled: deshabilitar, title: titleExportar },
      icon(Download), 'Exportar PDF') as HTMLButtonElement;
    pdfBtn.addEventListener('click', () => runBusy(pdfBtn, () => exportar('pdf'), 'Generando…'));
    const pngBtn = el('button', { class: 'btn btn-outline', disabled: deshabilitar, title: titleExportar },
      icon(Download), 'Exportar PNG') as HTMLButtonElement;
    pngBtn.addEventListener('click', () => runBusy(pngBtn, () => exportar('png'), 'Generando…'));

    const precio = data.precio;
    const conMeses = precio.pagos.length > 0;
    view.replaceChildren(
      el('div', { class: 'toolbar' },
        cliente, atiendeInput, numberBtn, pdfBtn, pngBtn, typeChip(asm.quote_type)),
      ...(nombreAnterior ? [nombreAnterior] : []),
      el('p', { class: 'muted small' },
        conMeses
          ? (parseFloat(precio.ajuste_redondeo) > 0
            ? `Precio de contado: ${mxn(precio.total_contado)} (base Ganancias ${mxn(precio.total_base)} · redondeo a centena +${mxn(precio.ajuste_redondeo)}) · en la cotización: ${mxn(precio.total_lista)} (${precio.plazo_referencia} meses).`
            : `Precio de contado: ${mxn(precio.total_contado)} · en la cotización va cargado ` +
              `+${pct(precio.recargo_pct)} por la comisión de ${precio.plazo_referencia} meses.`)
          : `Precio en la cotización: ${mxn(precio.total_lista)} · sin meses ni descuento de contado.`),
      sheet,
    );
    // La hoja debe estar en el DOM para medirla.
    aplicarDisposicion(sheet);
  }

  load();
  return view;
}
