// Vista de ajustes, una sección a la vez: listas de precios (importación),
// tipo de cambio, cotización (pagos a meses y datos de la hoja), catálogos
// de atributos y títulos con IA.
import { api } from '../api';
import { kindLabel } from '../meta';
import { uiPerfSnapshot } from '../perf';
import { seccionModulos } from './quote_modules_ui';
import { subcategoryLabel } from '../taxonomy';
import {
  AlcanceRedondeo, CatalogOverview, MergeReport, ModulosHojaDto, OutOfStockHit, PerfEntry, PrecioLista,
  QuoteSettings, QuoteSettingsDto, RateInfo, ReclassifyReport, TaxonomyEntry, Trato, XlsxImportSummary,
} from '../types';
import { aviso, closeModal, el, modal, mxn, runBusy } from '../ui';
import { pct } from './quote_text';
import { Check, Copy, Download, Info, Sparkles, TriangleExclamationPoint, Upload, icon } from '../icons';

// El último informe de importación vive fuera de la vista: la vista se
// recrea cada vez que se entra a Ajustes, y el informe debe seguir
// visible hasta la siguiente importación.
let lastXlsx: { summary: XlsxImportSummary; at: Date } | null = null;
let lastCva: { hits: OutOfStockHit[]; at: Date; resumen: string } | null = null;

/** Estado de una herramienta de mantenimiento entre vistas: el último
 *  informe y si viene de una simulación de esta sesión (solo entonces se
 *  puede aplicar; al aplicar se consume). */
interface Memoria<T> { reporte: T | null; simulado: boolean }
const fusion: Memoria<MergeReport> = { reporte: null, simulado: false };
const reclasificacion: Memoria<ReclassifyReport> = { reporte: null, simulado: false };
// El bloque plegado de mantenimiento recuerda si se dejó abierto.
let mantenimientoAbierto = false;

type SectionId = 'listas' | 'tipo_cambio' | 'cotizacion' | 'atributos' | 'titulos_ia' | 'rendimiento';
const SECTIONS: { id: SectionId; label: string }[] = [
  { id: 'listas', label: 'Listas de precios' },
  { id: 'tipo_cambio', label: 'Tipo de cambio' },
  { id: 'cotizacion', label: 'Cotización' },
  { id: 'atributos', label: 'Atributos' },
  { id: 'titulos_ia', label: 'Títulos con IA' },
  { id: 'rendimiento', label: 'Rendimiento' },
];
// Sección abierta: también fuera de la vista, para que sobreviva a cada
// render() y a salir y volver a Ajustes.
let activeSection: SectionId = 'listas';

/** Ayuda plegada: el detalle de cómo funciona cada opción queda a un clic
 * en vez de ocupar la tarjeta. */
function help(text: string): HTMLElement {
  return el('details', { class: 'help' },
    el('summary', {}, icon(Info, 12), ' ¿Cómo funciona?'),
    el('p', { class: 'muted small' }, text),
  );
}

/** Ajuste que se captura una vez: con valor guardado se muestra resumido
 * con «Cambiar»; sin valor (o tras pulsar Cambiar), el formulario. */
function setOnce(summary: string | null, form: HTMLElement): HTMLElement {
  if (!summary) return form;
  const change = el('button', { class: 'btn btn-outline btn-sm' }, 'Cambiar');
  const line = el('div', { class: 'set-once' }, el('span', {}, summary), change);
  form.hidden = true;
  change.addEventListener('click', () => {
    line.hidden = true;
    form.hidden = false;
  });
  return el('div', {}, line, form);
}

/** Informe post-import: componentes de ensambles vigentes sin existencia.
 * Solo la alerta queda a la vista; el detalle por componente (con listas
 * grandes puede ser larguísimo) queda plegado. */
function renderImportReport(hits: OutOfStockHit[]): HTMLElement {
  if (hits.length === 0) {
    return el('p', { class: 'ok-note small' },
      icon(Check, 12), ' Ningún preensamble ni personalizado vigente quedó sin existencias.');
  }
  const newly = hits.filter((h) => h.newly_out).length;
  const rows = hits.map((h) => {
    const asms = h.assemblies.map((a) =>
      el('li', {},
        el('span', { class: `chip-type ${a.quote_type}` },
          a.quote_type === 'preensamble' ? 'PRE' : 'PER'),
        ' ',
        a.quote_number ? `#${a.quote_number} · ` : '',
        a.name,
        el('span', { class: 'muted' }, ` (pide ${a.quantity})`),
      ));
    return el('div', { class: `report-row ${h.newly_out ? 'newly-out' : ''}` },
      el('div', { class: 'report-comp' },
        h.newly_out
          ? el('span', { class: 'chip chip-danger' }, 'SE ACABA DE AGOTAR')
          : el('span', { class: 'chip chip-warn' }, 'YA ESTABA CORTO'),
        el('span', { class: `chip chip-${h.kind}` }, kindLabel(h.kind)),
        el('span', { class: 'strong' }, h.description),
        el('span', { class: 'sub' },
          `${h.sku} · disponible ahora: ${h.stock_after}` +
          (h.supplier ? ` (proveedor fijado: ${h.supplier})` : '')),
      ),
      el('ul', { class: 'report-asms' }, ...asms),
    );
  });
  return el('details', { class: 'import-report warn' },
    el('summary', { class: 'form-error' },
      icon(TriangleExclamationPoint),
      ` ${hits.length} componente(s) sin existencia suficiente en ensambles vigentes` +
      (newly ? ` · ${newly} se acaban de agotar con esta lista` : '')),
    el('p', { class: 'muted small' },
      'Esos ensambles quedan con pendientes hasta cambiar el componente.'),
    ...rows,
  );
}

export function createSettingsView(onChanged: () => void | Promise<void>): HTMLElement {
  const view = el('section', { class: 'view settings-view' });

  async function render() {
    const info: RateInfo = await api.getRate();
    const feedCfg = await api.getCvaFeedConfig().catch(() => null);
    const [quoteCfg, modulosCfg] = await Promise.all([
      api.getQuoteSettings().catch(() => null),
      api.getQuoteModulos().catch(() => null),
    ]);
    const perfPanel = sectionRendimiento();
    const panels: Record<SectionId, HTMLElement> = {
      listas: sectionListas(info, feedCfg?.cliente ?? '', await api.catalogTaxonomy().catch(() => [] as TaxonomyEntry[])),
      tipo_cambio: sectionTipoCambio(info),
      cotizacion: quoteCfg
        ? sectionCotizacion(quoteCfg, modulosCfg)
        : el('div', { class: 'settings-panel' },
            el('p', { class: 'form-error' }, 'No se pudieron cargar los ajustes de la cotización.')),
      atributos: await sectionAtributos(),
      titulos_ia: sectionTitulosIA(info),
      rendimiento: perfPanel.node,
    };
    const tabs = SECTIONS.map((s) =>
      el('button', {
        class: 'subnav-item',
        onclick: () => {
          activeSection = s.id;
          paint();
          if (s.id === 'rendimiento') void perfPanel.refresh();
        },
      }, s.label));
    // Solo se ve la sección activa; las demás siguen construidas (con lo
    // que se haya tecleado) para volver a ellas sin recargar.
    function paint() {
      SECTIONS.forEach((s, i) => {
        tabs[i].classList.toggle('active', s.id === activeSection);
        panels[s.id].hidden = s.id !== activeSection;
      });
    }
    paint();
    if (activeSection === 'rendimiento') void perfPanel.refresh();
    view.replaceChildren(
      el('nav', { class: 'subnav' }, ...tabs),
      ...SECTIONS.map((s) => panels[s.id]),
    );
  }

  // ------------------------------------------------------------------
  // Listas de precios: Excel del proveedor, feed XML de CVA y JSON
  // ------------------------------------------------------------------
  /** Una herramienta de mantenimiento del catálogo: título, una línea de
   *  explicación, «Simular», zona de informe y «Aplicar» —deshabilitado
   *  hasta que haya una simulación en esta sesión—. Al aplicar se pide
   *  confirmación y se recarga la lista compartida, como el botón de
   *  importar Excel. */
  function herramienta<T>(opts: {
    titulo: string;
    explicacion: string;
    memoria: Memoria<T>;
    simular: () => Promise<T>;
    aplicar: () => Promise<T>;
    resumen: (r: T) => string;
    detalle: (r: T) => (Node | null)[];
  }): HTMLElement {
    const { memoria } = opts;
    const msg = el('p', { class: 'form-error' });
    const zona = el('div');
    const simularBtn = el('button', { class: 'btn btn-outline' }, 'Simular') as HTMLButtonElement;
    const aplicarBtn = el('button', { class: 'btn btn-primary' }, 'Aplicar') as HTMLButtonElement;
    let ocupado = false;

    function pintar() {
      const r = memoria.reporte;
      simularBtn.disabled = ocupado;
      aplicarBtn.disabled = ocupado || !memoria.simulado || r === null;
      // `el` salta los hijos nulos; `replaceChildren` no.
      zona.replaceChildren(...sinNulos([
        r === null
          ? null
          : el('p', { class: memoria.simulado ? 'muted small' : 'ok-note small' },
              (memoria.simulado ? 'Simulación, nada ha cambiado · ' : 'Aplicado · ') + opts.resumen(r)),
        ...(r === null ? [] : opts.detalle(r)),
      ]));
    }
    pintar();

    simularBtn.addEventListener('click', async () => {
      msg.textContent = '';
      ocupado = true;
      pintar();
      try {
        memoria.reporte = await opts.simular();
        memoria.simulado = true;
      } catch (e) {
        msg.textContent = String(e);
      } finally {
        ocupado = false;
        pintar();
      }
    });

    aplicarBtn.addEventListener('click', () => {
      const r = memoria.reporte;
      if (!r || !memoria.simulado || ocupado) return;
      const confirmar = el('button', { class: 'btn btn-primary' }, 'Aplicar');
      confirmar.addEventListener('click', async () => {
        closeModal();
        ocupado = true;
        msg.textContent = '';
        pintar();
        try {
          memoria.reporte = await opts.aplicar();
          // Consumida: para volver a aplicar hay que simular otra vez.
          memoria.simulado = false;
          await onChanged();
        } catch (e) {
          msg.textContent = String(e);
        } finally {
          ocupado = false;
          pintar();
        }
      });
      modal(`Aplicar: ${opts.titulo}`, el('div', { class: 'form' },
        el('p', {}, `${opts.resumen(r)}.`),
        el('p', { class: 'muted small' }, opts.explicacion),
        el('div', { class: 'form-actions' },
          el('button', { class: 'btn btn-outline', onclick: closeModal }, 'Cancelar'),
          confirmar),
      ));
    });

    return el('div', { class: 'report-row' },
      el('h3', {}, opts.titulo),
      el('p', { class: 'muted small' }, opts.explicacion),
      el('div', { class: 'toolbar' }, simularBtn, aplicarBtn),
      msg,
      zona,
    );
  }

  /** Tabla de un informe (el llamador recorta las filas que muestra) y el
   *  aviso de cuántas faltan. */
  function tablaMantenimiento(
    encabezados: string[],
    filas: (Node | string)[][],
    total: number,
  ): (Node | null)[] {
    return [
      el('div', { class: 'table-wrap' },
        el('table', { class: 'catalog-table' },
          el('thead', {}, el('tr', {}, ...encabezados.map((h) => el('th', {}, h)))),
          el('tbody', {},
            ...filas.map((f) => el('tr', {}, ...f.map((celda) => el('td', {}, celda))))))),
      total > filas.length
        ? el('p', { class: 'muted small' },
            `Se muestran ${filas.length} de ${total >= 500 ? 'al menos ' : ''}${total}.`)
        : null,
    ];
  }

  /** El respaldo solo existe al aplicar. */
  const respaldoDe = (r: { respaldo: string | null }) =>
    r.respaldo ? ` · respaldo: ${r.respaldo}` : '';
  const sinNulos = (nodos: (Node | null)[]): Node[] => nodos.filter((n): n is Node => n !== null);

  function sectionListas(info: RateInfo, cliente: string, taxonomy: TaxonomyEntry[]): HTMLElement {
    // Importar Excel: abre el libro, detecta el proveedor por sus
    // encabezados y hace UPSERT por SKU.
    const xlsxMsg = el('p', { class: 'form-error' });
    const xlsxBtn = el('button', { class: 'btn btn-primary' },
      icon(Upload), 'Importar Excel del proveedor (.xlsx)');
    xlsxBtn.addEventListener('click', () => runBusy(xlsxBtn, async () => {
      xlsxMsg.textContent = '';
      xlsxMsg.className = 'form-error';
      try {
        const isTauri = '__TAURI_INTERNALS__' in window;
        if (!isTauri) {
          throw new Error('Importar solo está disponible en la aplicación de escritorio.');
        }
        const { open } = await import('@tauri-apps/plugin-dialog');
        const path = await open({
          multiple: false,
          filters: [{ name: 'Lista de precios (CVA .xls/.xlsx, arroba .xlsx)', extensions: ['xlsx', 'xlsm', 'xls'] }],
        });
        if (!path || Array.isArray(path)) return;
        xlsxMsg.className = '';
        xlsxMsg.textContent = 'Importando lista…';
        const summary = await api.importCatalogXlsx(String(path));
        lastXlsx = { summary, at: new Date() };
        xlsxMsg.className = 'ok-note';
        xlsxMsg.textContent =
          `${summary.supplier}: ${summary.updated} productos actualizados por SKU, ` +
          `${summary.inserted} nuevos, ${summary.zeroed} agotados por no venir en la lista · total ${summary.total}.`;
        await onChanged();
        await render();
      } catch (e) {
        xlsxMsg.textContent = String(e);
      }
    }));

    const xlsxReport = lastXlsx
      ? el('div', {},
          el('p', { class: 'ok-note small' },
            `Última importación ${lastXlsx.at.toLocaleString('es-MX')}: ${lastXlsx.summary.supplier} · ` +
            `${lastXlsx.summary.updated} actualizados, ${lastXlsx.summary.inserted} nuevos, ` +
            `${lastXlsx.summary.zeroed} agotados.`),
          renderImportReport(lastXlsx.summary.out_of_stock),
        )
      : null;

    // Feed XML de CVA: número de cliente (la auth es por IP) + importación
    // de los grupos de ensamble. Solo el catálogo completo depende del
    // horario 19:01–08:59; por grupo responde todo el día.
    const ASSEMBLY_GROUPS = [
      'gabinetes', 'monitores', 'teclado y mouse', 'mouse', 'procesadores',
      'tarjeta madre', 'teclados', 'video', 'memorias', 'discos duros', 'energia',
      'software',
    ];
    const feedCliente = el('input', {
      class: 'input',
      inputmode: 'numeric',
      placeholder: 'Número de cliente (p. ej. 74247)',
      value: cliente,
    }) as HTMLInputElement;
    const feedMsg = el('p', { class: 'form-error' });
    const feedSave = el('button', { class: 'btn btn-outline' }, 'Guardar número de cliente');
    feedSave.addEventListener('click', async () => {
      feedMsg.textContent = '';
      try {
        await api.setCvaFeedConfig({ cliente: feedCliente.value.trim() });
        // Se repinta para que el número guardado quede resumido.
        await render();
      } catch (e) {
        feedMsg.textContent = String(e);
      }
    });

    // Importación por grupos de ensamble
    const groupChecks: { name: string; box: HTMLInputElement }[] = ASSEMBLY_GROUPS.map((g) => {
      const box = el('input', { type: 'checkbox', checked: true }) as HTMLInputElement;
      return { name: g, box };
    });
    // Grupos plegados, con el conteo de seleccionados a la vista.
    const groupsCount = el('span', { class: 'muted' });
    const paintGroupsCount = () => {
      const n = groupChecks.filter((g) => g.box.checked).length;
      groupsCount.textContent = ` (${n} de ${groupChecks.length})`;
    };
    const setAllGroups = (checked: boolean) => {
      for (const g of groupChecks) g.box.checked = checked;
      paintGroupsCount();
    };
    for (const g of groupChecks) g.box.addEventListener('change', paintGroupsCount);
    paintGroupsCount();
    const groupsBox = el('details', { class: 'group-details' },
      el('summary', {}, 'Grupos a importar', groupsCount),
      el('div', { class: 'group-checks' },
        ...groupChecks.map(({ name, box }) =>
          el('label', { class: 'filter-check' }, box, ` ${name}`))),
      el('div', { class: 'group-actions' },
        el('button', { class: 'btn btn-outline btn-xs', onclick: () => setAllGroups(true) }, 'Todos'),
        el('button', { class: 'btn btn-outline btn-xs', onclick: () => setAllGroups(false) }, 'Ninguno'),
      ),
      help('Dentro de memorias y energía, lo que no es de ensamble (USB, flash, UPS…) se importa como tipo «otro»: vendible en venta individual, nunca en ensambles. Las promociones aplican como precio efectivo y quedan registradas.'),
    );
    const marcaInput = el('input', {
      class: 'input',
      placeholder: 'Marca (opcional, p. ej. HP)',
    }) as HTMLInputElement;
    const cvaImportMsg = el('p', { class: 'form-error' });
    const cvaImportBtn = el('button', { class: 'btn btn-primary' },
      icon(Download), 'Importar de CVA (grupos seleccionados)');
    cvaImportBtn.addEventListener('click', async () => {
      cvaImportMsg.textContent = '';
      const grupos = groupChecks.filter((g) => g.box.checked).map((g) => g.name);
      if (grupos.length === 0) {
        cvaImportMsg.textContent = 'Selecciona al menos un grupo.';
        return;
      }
      const isTauri = '__TAURI_INTERNALS__' in window;
      if (!isTauri) {
        cvaImportMsg.textContent = 'Importar del feed CVA solo está disponible en la aplicación de escritorio.';
        return;
      }
      cvaImportBtn.disabled = true;
      cvaImportMsg.className = '';
      cvaImportMsg.textContent = 'Consultando el feed de CVA…';
      try {
        const summary = await api.importCatalogCva(grupos, marcaInput.value.trim() || null);
        const gruposTxt = summary.groups
          .map(([g, n]) => `${g}: ${n}`)
          .join(' · ');
        const resumen =
          `CVA: ${summary.updated} actualizados por SKU, ${summary.inserted} nuevos, ` +
          `${summary.zeroed} agotados` +
          (summary.skipped > 0 ? `, ${summary.skipped} omitidos por precio inválido` : '') +
          ` · total ${summary.total}.` +
          (gruposTxt ? ` Descargados por grupo — ${gruposTxt}.` : '');
        lastCva = { hits: summary.out_of_stock, at: new Date(), resumen };
        await onChanged();
        await render();
      } catch (e) {
        cvaImportMsg.textContent = String(e);
      } finally {
        cvaImportBtn.disabled = false;
      }
    });
    const cvaReport = lastCva
      ? el('div', {},
          el('p', { class: 'ok-note small' }, `${lastCva.at.toLocaleString('es-MX')} — ${lastCva.resumen}`),
          renderImportReport(lastCva.hits),
        )
      : null;

    // Importar catálogo: JSON (mismo formato que catalog_seed.json).
    // La base hace UPSERT por SKU: actualiza existentes e inserta nuevos.
    const importMsg = el('p', { class: 'form-error' });
    const importBtn = el('button', { class: 'btn btn-primary' },
      icon(Upload), 'Importar catálogo (JSON)');
    importBtn.addEventListener('click', () => runBusy(importBtn, async () => {
      importMsg.textContent = '';
      importMsg.className = 'form-error';
      try {
        const isTauri = '__TAURI_INTERNALS__' in window;
        if (!isTauri) {
          throw new Error('Importar catálogo solo está disponible en la aplicación de escritorio.');
        }
        const { open } = await import('@tauri-apps/plugin-dialog');
        const path = await open({
          multiple: false,
          filters: [{ name: 'Catálogo JSON', extensions: ['json'] }],
        });
        if (!path || Array.isArray(path)) return;
        const summary = await api.importCatalog(String(path));
        importMsg.className = 'ok-note';
        importMsg.textContent =
          `Catálogo importado: ${summary.updated} actualizados por SKU, ` +
          `${summary.inserted} nuevos · total ${summary.total} productos.`;
        await onChanged();
        await render();
      } catch (e) {
        importMsg.textContent = String(e);
      }
    }));

    return el('div', { class: 'settings-panel' },
      el('p', { class: 'muted small settings-status' },
        'Lista actual: ', el('strong', {}, info.source_file), ` · ${info.list_date}`),
      el('div', { class: 'card' },
        el('h3', {}, 'Excel del proveedor'),
        el('p', { class: 'muted small' }, 'Actualiza precios y existencias de arroba o CVA por SKU.'),
        xlsxBtn,
        xlsxMsg,
        xlsxReport,
        help('UPSERT por SKU: los existentes se actualizan conservando su identidad; los nuevos se agregan. Con arroba y CVA, los SKU ausentes quedan agotados (último precio visible). Las correcciones manuales no se pisan. Vendible = A-CEN + AVE-2 + CEDIS.'),
      ),
      el('div', { class: 'card' },
        el('h3', {}, 'Feed XML de CVA'),
        el('p', { class: 'muted small' },
          'Importación directa del catálogo de CVA · el catálogo completo solo responde de 19:01 a 08:59 h; por grupo o por SKU responde todo el día.'),
        setOnce(cliente ? `Cliente ${cliente}` : null,
          el('div', {},
            el('div', { class: 'form-row' }, el('label', {}, 'Número de cliente', feedCliente)),
            feedMsg,
            el('div', { class: 'form-actions' }, feedSave),
            help('La autenticación del feed es por IP: además del número de cliente, da de alta la IP de este equipo en el portal de CVA.'),
          )),
        groupsBox,
        el('div', { class: 'form-row' }, el('label', {}, 'Marca (opcional)', marcaInput)),
        cvaImportMsg,
        el('div', { class: 'form-actions' }, cvaImportBtn),
        cvaReport,
      ),
      // Uso raro: plegado para no competir con las listas de cada día.
      el('details', { class: 'card card-fold' },
        el('summary', {}, 'Avanzado: importar catálogo JSON'),
        el('p', { class: 'muted small' },
          'Mismo formato que catalog_seed.json. La base hace UPSERT por SKU.'),
        importBtn,
        importMsg,
      ),
      // Mantenimiento del catálogo ya guardado. Plegado: uso poco frecuente.
      (() => {
        const detalles = el('details', { class: 'card card-fold' },
          el('summary', {}, 'Avanzado: mantenimiento del catálogo'),
          el('p', { class: 'muted small' },
            'Cambios al catálogo ya guardado. «Simular» no modifica nada: muestra lo que haría «Aplicar».'),
          herramienta<MergeReport>({
            titulo: 'Fusionar SKU duplicados',
            explicacion: 'Los SKU de CVA con coma se unifican con su producto. Simular no cambia nada; al aplicar se hace una copia de respaldo.',
            memoria: fusion,
            simular: () => api.mergeDuplicateSkus(true),
            aplicar: () => api.mergeDuplicateSkus(false),
            resumen: (r) =>
              `${r.fusiones.length} ${r.fusiones.length === 1 ? 'fusión' : 'fusiones'} · ` +
              `${r.renombres.length} ${r.renombres.length === 1 ? 'SKU renombrado' : 'SKU renombrados'}` +
              (r.aplicado ? respaldoDe(r) : ''),
            // Sin fusiones solo queda el detalle de los renombres (si hay).
            detalle: (r) => r.fusiones.length === 0
              ? [el('p', { class: 'muted small' },
                  r.renombres.length === 0
                    ? 'Sin SKU duplicados: nada que fusionar.'
                    : 'Solo quedan SKU por renombrar, sin duplicado con el que fusionar: ' +
                      r.renombres.slice(0, 50).map((x) => `${x.sku_anterior} → ${x.sku}`).join(', ') +
                      (r.renombres.length > 50 ? '…' : '.') + ' El respaldo se hace igual.')]
              : tablaMantenimiento(
              ['SKU que queda', 'SKU duplicado', 'Ofertas movidas', 'Ofertas descartadas'],
              r.fusiones.slice(0, 50).map((g) => [
                // La descripción va en el título: no ensancha la columna.
                el('div', { title: g.descripcion },
                  el('span', { class: 'strong' }, g.sku),
                  g.correccion_descartada
                    ? el('p', { class: 'sub' },
                        el('span', { class: 'chip chip-danger', title: 'El SKU duplicado tenía una corrección manual de precio o existencia que no se conservó' },
                            'corrección descartada'))
                    : null),
                el('span', { title: g.descripcion }, g.sku_duplicado),
                g.ofertas_movidas.join(', ') || '—',
                g.ofertas_descartadas.join(', ') || '—',
              ]),
              r.fusiones.length,
            ),
          }),
          herramienta<ReclassifyReport>({
            titulo: 'Reclasificar catálogo',
            explicacion: 'Vuelve a clasificar los productos de lista con la taxonomía. Las correcciones manuales se respetan.',
            memoria: reclasificacion,
            simular: () => api.reclassifyCatalog(true),
            aplicar: () => api.reclassifyCatalog(false),
            resumen: (r) =>
              `${r.total} productos · ${r.cambian_tipo} cambian de tipo · ${r.cambian_subcategoria} de subcategoría` +
              ` · ${r.sin_clasificar} sin clasificar · ${r.con_correccion_manual} con corrección manual` +
              (r.aplicado ? respaldoDe(r) : ''),
            detalle: (r) => r.cambios.length === 0
              ? [el('p', { class: 'muted small' },
                  r.sin_clasificar > 0
                    ? `Sin cambios: el catálogo ya está clasificado con la taxonomía; ${r.sin_clasificar} quedan sin clasificar porque ni su grupo ni su texto dicen qué son.`
                    : 'Sin cambios: el catálogo ya está clasificado con la taxonomía.')]
              : tablaMantenimiento(
              ['SKU', 'Antes', 'Después'],
              r.cambios.slice(0, 50).map((c) => [
                el('div', {},
                  el('div', { class: 'strong' }, c.sku),
                  el('div', { class: 'sub' }, c.descripcion)),
                `${kindLabel(c.tipo_antes)} · ${subcategoryLabel(taxonomy, c.subcategoria_antes)}`,
                `${kindLabel(c.tipo_despues)} · ${subcategoryLabel(taxonomy, c.subcategoria_despues)}`,
              ]),
              Math.max(r.cambios.length, r.cambian_tipo, r.cambian_subcategoria),
            ),
          }),
          help('Importa antes la lista completa de CVA: la reclasificación sale del grupo que guarda cada importación. Lo que se importó con la versión anterior no trae grupo y se clasifica solo por su texto, así que puede quedar en otra subcategoría; la siguiente importación de CVA lo corrige.'),
        );
        detalles.open = mantenimientoAbierto;
        detalles.addEventListener('toggle', () => { mantenimientoAbierto = detalles.open; });
        return detalles;
      })(),
    );
  }

  // ------------------------------------------------------------------
  // Tipo de cambio USD → MXP
  // ------------------------------------------------------------------
  function sectionTipoCambio(info: RateInfo): HTMLElement {
    const input = el('input', {
      class: 'input',
      type: 'number',
      step: '0.01',
      min: '0.01',
      value: info.rate.pesos_per_dollar,
    }) as HTMLInputElement;

    const msg = el('p', { class: 'form-error' });
    const save = el('button', { class: 'btn btn-primary' }, 'Guardar T.C.');
    save.addEventListener('click', async () => {
      msg.textContent = '';
      try {
        await api.setRate(input.value);
        onChanged();
        await render();
      } catch (e) {
        msg.textContent = String(e);
      }
    });

    return el('div', { class: 'settings-panel' },
      el('div', { class: 'card' },
        el('h3', {}, 'Tipo de cambio USD → MXP'),
        el('p', { class: 'muted small' }, info.exchange_rule),
        el('div', { class: 'rate-rows' },
          row('T.C de la lista', `${info.list_rate.pesos_per_dollar} (lista ${info.list_date})`),
          row('T.C capturado', info.rate.pesos_per_dollar),
          row('T.C efectivo aplicado', `${info.effective_rate.pesos_per_dollar} por dólar`),
          row('Origen', info.is_overridden ? 'Capturado por el usuario' : 'Lista de precios'),
        ),
        el('div', { class: 'form-row' },
          el('label', {}, 'Capturar otro T.C', input),
        ),
        msg,
        el('div', { class: 'form-actions' }, save),
      ),
    );
  }

  // ------------------------------------------------------------------
  // Cotización: pagos a meses (comisión y plazos), módulos y datos de la hoja
  // ------------------------------------------------------------------
  function sectionCotizacion(cfg: QuoteSettingsDto, modulosCfg: ModulosHojaDto | null): HTMLElement {
    // Pagos a meses: la comisión mensual del proveedor y los plazos activos.
    const tasa = el('input', {
      class: 'input',
      type: 'number',
      inputmode: 'decimal',
      step: '0.01',
      min: '0',
      max: '20',
      value: cfg.tasa_mensual,
    }) as HTMLInputElement;
    // Plazos que ofrece la hoja: 3 y 6 encendidos de fábrica, 9, 12 y 18
    // listos para activarse.
    const mesesBoxes = cfg.meses_disponibles.map((n) => {
      const box = el('input', { type: 'checkbox', checked: cfg.meses.includes(n) }) as HTMLInputElement;
      return { n, box };
    });
    const mesesCount = el('span', { class: 'muted' });
    const paintMeses = () => {
      const activos = mesesBoxes.filter((m) => m.box.checked).length;
      mesesCount.textContent = activos === 0
        ? ' (apagados)'
        : ` (${activos} activo${activos === 1 ? '' : 's'})`;
    };
    paintMeses();

    // Interruptor de meses sin intereses (decisión A): sin plazos activos
    // = apagados; no hay una bandera aparte en los datos. Al apagar se
    // destildan los plazos y se deshabilitan — conservando su valor — la
    // comisión, el redondeo y su alcance; al encender se restauran los
    // plazos que había (o 3 y 6 si no había ninguno).
    let interruptorMeses = cfg.meses.length > 0;
    const plazosPrevios: number[] = [...cfg.meses];
    const swMeses = el('input', { type: 'checkbox', checked: interruptorMeses }) as HTMLInputElement;
    const pintarEstadoMeses = () => {
      for (const { n, box } of mesesBoxes) {
        box.disabled = !swMeses.checked;
        box.checked = swMeses.checked && plazosPrevios.includes(n);
      }
      tasa.disabled = !swMeses.checked;
      redondearCentena.disabled = !swMeses.checked;
      syncAlcanceDisabled();
      paintMeses();
    };
    swMeses.addEventListener('change', () => {
      if (!swMeses.checked) {
        // Recordar los plazos activos antes de apagar.
        plazosPrevios.length = 0;
        for (const { n, box } of mesesBoxes) if (box.checked) plazosPrevios.push(n);
      } else if (plazosPrevios.length === 0) {
        plazosPrevios.push(3, 6);
      }
      interruptorMeses = swMeses.checked;
      pintarEstadoMeses();
      repintarVista();
      modulosUI?.repintarVista();
    });

    // Datos que salen en la hoja.
    const razon = el('input', { class: 'input', value: cfg.razon_social }) as HTMLInputElement;
    const rfc = el('input', {
      class: 'input',
      value: cfg.rfc,
      maxlength: '13',
      placeholder: '12 o 13 letras y números',
    }) as HTMLInputElement;
    rfc.addEventListener('input', () => {
      rfc.value = rfc.value.toUpperCase();
    });
    const trato = el('select', { class: 'input' },
      el('option', { value: 'tu', selected: cfg.trato === 'tu' }, 'tú'),
      el('option', { value: 'usted', selected: cfg.trato === 'usted' }, 'usted'),
    ) as HTMLSelectElement;
    // Quién atiende por defecto en TODAS las cotizaciones: se copia al
    // crear cada una; vacío = la hoja lo deja en blanco hasta capturarlo.
    const atiende = el('input', {
      class: 'input',
      value: cfg.attended_by,
      placeholder: 'Nombre de quien atiende (opcional)',
    }) as HTMLInputElement;
    // Redondeo del precio final con MSI a la centena superior: para
    // cotizaciones de ensamble según el alcance elegido (las ventas
    // individuales no se redondean).
    const redondearCentena = el('input', {
      type: 'checkbox',
      checked: cfg.redondear_centena,
    }) as HTMLInputElement;
    const ALCANCES: { value: AlcanceRedondeo; label: string }[] = [
      { value: 'preensambles', label: 'Solo preensambles' },
      { value: 'personalizados', label: 'Solo personalizados' },
      { value: 'ambos', label: 'Ambos (preensambles y personalizados)' },
    ];
    const alcanceRadios = ALCANCES.map(({ value, label }) => {
      const input = el('input', {
        type: 'radio',
        name: 'quote-redondear-alcance',
        value,
        checked: cfg.redondear_alcance === value,
        disabled: !cfg.redondear_centena,
      }) as HTMLInputElement;
      return { value, label, input };
    });
    const alcanceActual = (): AlcanceRedondeo =>
      alcanceRadios.find((r) => r.input.checked)?.value ?? 'ambos';
    const alcanceWrap = el('div', { class: `form-row${cfg.redondear_centena ? '' : ' muted'}` },
      el('span', { class: 'muted small' }, 'Aplicar redondeo a:'),
      el('div', { class: 'group-checks' },
        ...alcanceRadios.map(({ label, input }) =>
          el('label', { class: 'filter-check' }, input, ` ${label}`)),
      ),
    );
    const syncAlcanceDisabled = () => {
      // El alcance sigue al redondeo y también al interruptor de meses.
      for (const r of alcanceRadios) r.input.disabled = !swMeses.checked || !redondearCentena.checked;
      alcanceWrap.classList.toggle('muted', !swMeses.checked || !redondearCentena.checked);
    };
    // Estado inicial según el interruptor (tasa, redondeo y alcance).
    pintarEstadoMeses();

    /** Ajustes tal como están capturados en el formulario. Sin el
     *  interruptor los plazos van vacíos (meses apagados); lo demás
     *  conserva su valor aunque esté deshabilitado. */
    const leer = (): QuoteSettings => ({
      tasa_mensual: tasa.value.trim(),
      meses: swMeses.checked
        ? mesesBoxes
            .filter((m) => m.box.checked)
            .map((m) => m.n)
            .sort((a, b) => a - b)
        : [],
      trato: trato.value as Trato,
      razon_social: razon.value,
      rfc: rfc.value,
      attended_by: atiende.value,
      redondear_centena: redondearCentena.checked,
      redondear_alcance: alcanceActual(),
    });

    // Vista previa sobre un precio base de ejemplo. Se recalcula al teclear
    // la comisión o al activar un plazo, antes de guardar; el cálculo vive
    // en el backend (misma regla que la hoja).
    // El alcance seleccionado va en la etiqueta de la fila del redondeo.
    const etiquetaAlcance = (): string => {
      const a = alcanceActual();
      if (a === 'preensambles') return 'solo preensambles';
      if (a === 'personalizados') return 'solo personalizados';
      return 'preensambles y personalizados';
    };
    const filasDeVista = (p: PrecioLista): HTMLElement[] => {
      // Sin meses activos: dos filas, la hoja va al precio base.
      if (p.pagos.length === 0) {
        return [
          row('Meses sin intereses', 'apagados'),
          row('Precio en la cotización', mxn(p.total_lista)),
        ];
      }
      return [
        row('Comisión cargada', `${pct(p.comision_pct)} (plazo de ${p.plazo_referencia} meses)`),
        row('Recargo sobre el precio base', `+${pct(p.recargo_pct)}`),
        row('Precio en la cotización', mxn(p.total_lista)),
        ...(parseFloat(p.ajuste_redondeo) > 0
          ? [row(`Redondeo a la centena (${etiquetaAlcance()})`, `+${mxn(p.ajuste_redondeo)} sobre el cargado exacto (base Ganancias ${mxn(p.total_base)})`)]
          : []),
        row('Descuento de contado', `${pct(p.comision_pct)} = -${mxn(p.descuento)} · se paga ${mxn(p.total_contado)}`),
        ...p.pagos.map((x) =>
          row(`${x.meses} meses sin intereses`,
            `${x.meses} × ${mxn(x.pago)}${x.ultimo_pago ? ` (último ${mxn(x.ultimo_pago)})` : ''} = ${mxn(x.total)}`)),
      ];
    };
    const vista = el('div', { class: 'rate-rows' }, ...filasDeVista(cfg.vista_previa));
    // Debounce corto, y solo pinta la última respuesta: una respuesta
    // atrasada no debe pisar lo que el usuario acaba de teclear.
    let vistaMarca = 0;
    let vistaTimer = 0;
    const repintarVista = () => {
      const marca = ++vistaMarca;
      window.clearTimeout(vistaTimer);
      vistaTimer = window.setTimeout(async () => {
        try {
          const p = await api.quotePreview(leer());
          if (marca === vistaMarca) vista.replaceChildren(...filasDeVista(p));
        } catch (e) {
          if (marca === vistaMarca) vista.replaceChildren(el('p', { class: 'form-error' }, String(e)));
        }
      }, 150);
    };
    for (const control of [tasa, razon, rfc, trato]) control.addEventListener('input', repintarVista);
    for (const { box } of mesesBoxes) {
      box.addEventListener('change', () => {
        // Los plazos elegidos se recuerdan para el interruptor.
        const n = mesesBoxes.find((m) => m.box === box)?.n;
        if (n !== undefined) {
          if (box.checked && !plazosPrevios.includes(n)) plazosPrevios.push(n);
          if (!box.checked) {
            const i = plazosPrevios.indexOf(n);
            if (i >= 0) plazosPrevios.splice(i, 1);
          }
        }
        paintMeses();
        repintarVista();
        modulosUI?.repintarVista();
      });
    }
    redondearCentena.addEventListener('change', () => {
      syncAlcanceDisabled();
      repintarVista();
    });
    for (const { input } of alcanceRadios) input.addEventListener('change', repintarVista);
    trato.addEventListener('change', () => modulosUI?.repintarVista());

    // Módulos de la descripción (tarjeta propia, en quote_modules_ui.ts).
    const modulosUI = modulosCfg
      ? seccionModulos(modulosCfg, {
          trato: () => trato.value as Trato,
          conMsi: () => swMeses.checked && mesesBoxes.some((m) => m.box.checked),
        })
      : null;

    const msg = el('p', { class: 'form-error' });
    const save = el('button', { class: 'btn btn-primary' }, 'Guardar');
    save.addEventListener('click', () => runBusy(save, async () => {
      msg.textContent = '';
      msg.className = 'form-error';
      try {
        // Un solo botón (decisión N): primero los módulos; si fallan, no se
        // guardan los pagos y el editor queda como está.
        const guardadosModulos = await api.setQuoteModulos(modulosUI!.leer());
        const guardado = await api.setQuoteSettings(leer());
        // Lo guardado manda: plazos ordenados, RFC en mayúsculas, sin espacios.
        razon.value = guardado.razon_social;
        rfc.value = guardado.rfc;
        atiende.value = guardado.attended_by;
        redondearCentena.checked = guardado.redondear_centena;
        for (const r of alcanceRadios) r.input.checked = r.value === guardado.redondear_alcance;
        syncAlcanceDisabled();
        // El interruptor refleja lo guardado (sin plazos = apagado) y el
        // editor de módulos se recarga con lo normalizado.
        swMeses.checked = guardado.meses.length > 0;
        pintarEstadoMeses();
        modulosUI?.repintarVista();
        void guardadosModulos;
        vista.replaceChildren(...filasDeVista(guardado.vista_previa));
        msg.className = 'ok-note';
        msg.textContent = 'Ajustes guardados. La hoja del paso 3 los usa desde ahora.';
      } catch (e) {
        msg.textContent = String(e);
      }
    }));

    const hoy = cfg.meses.length > 0
      ? `${Math.max(...cfg.meses)} × ${pct(cfg.tasa_mensual)} = ${pct(cfg.vista_previa.comision_pct)}`
      : 'sin meses sin intereses';

    return el('div', { class: 'settings-panel' },
      el('div', { class: 'card' },
        el('h3', {}, 'Pagos a meses'),
        el('p', { class: 'muted small' },
          'Comisión que cobra el proveedor de pagos por cada mes de diferimiento y plazos que ofrece la hoja.'),
        el('div', { class: 'form-row' },
          el('label', { class: 'filter-check' },
            swMeses,
            ' Ofrecer meses sin intereses'),
        ),
        el('p', { class: 'muted small' },
          'Apagado: la hoja va al precio de Ganancias, en un solo pago, sin descuento de contado.'),
        el('div', { class: 'form-row' },
          el('label', {}, 'Comisión mensual del proveedor (%)', tasa),
        ),
        el('details', { class: 'group-details', open: true },
          el('summary', {}, 'Meses sin intereses', mesesCount),
          el('div', { class: 'group-checks' },
            ...mesesBoxes.map(({ n, box }) =>
              el('label', { class: 'filter-check' }, box, ` ${n} meses`)),
          ),
        ),
        el('div', { class: 'form-row' },
          el('label', { class: 'filter-check' },
            redondearCentena,
            ' Redondear precio final con MSI a la centena superior (ej. $9,056 → $9,100)'),
        ),
        alcanceWrap,
        el('p', { class: 'muted small' }, 'Vista previa con un precio base de ', el('strong', {}, '$10,000.00'), ':'),
        vista,
        help(
          `El precio trae cargada la comisión del plazo más largo activo (hoy ${hoy}). ` +
          'Sin meses sin intereses no hay carga ni descuento: se paga en una sola exhibición. ' +
          'El redondeo a la centena solo aplica con meses activos.',
        ),
      ),
      ...(modulosUI ? [modulosUI.node] : modulosCfg === null
        ? [el('div', { class: 'card' },
            el('h3', {}, 'Módulos de la descripción'),
            el('p', { class: 'form-error' },
              'No se pudieron cargar los módulos de la descripción.'))]
        : []),
      el('div', { class: 'card' },
        el('h3', {}, 'Datos que salen en la cotización'),
        el('p', { class: 'muted small' },
          'Van en el encabezado y el pie de la hoja, y deciden el trato de todos sus textos.'),
        el('div', { class: 'form-row' }, el('label', {}, 'Razón social', razon)),
        el('div', { class: 'form-row' }, el('label', {}, 'RFC', rfc)),
        el('div', { class: 'form-row' }, el('label', {}, 'Trato al cliente', trato)),
        el('div', { class: 'form-row' },
          el('label', {},
            'Atiende por defecto (todas las cotizaciones)',
            el('span', { class: 'muted small' },
              ' Se copia a cada cotización al crearla; puedes cambiarlo en el paso Cotización.'),
            atiende)),
      ),
      msg,
      el('div', { class: 'form-actions' }, save),
    );
  }

  // ------------------------------------------------------------------
  // Atributos: catálogos de valores normalizados (marca, socket, DDR…)
  // ------------------------------------------------------------------
  async function sectionAtributos(): Promise<HTMLElement> {
    const CATALOGS: { key: string; label: string }[] = [
      { key: 'marca', label: 'Marca' },
      { key: 'socket', label: 'Socket' },
      { key: 'ddr', label: 'DDR' },
      { key: 'form_factor', label: 'Factor de forma' },
      { key: 'ram_form', label: 'Formato de memoria RAM' },
    ];
    let catalogoSel = 'marca';
    let valores: string[] = [];

    const catSel = el('select', { class: 'input' },
      ...CATALOGS.map((c) => el('option', { value: c.key }, c.label)),
    ) as HTMLSelectElement;
    const valoresCount = el('div', { class: 'muted small' });
    const valoresBox = el('div', { class: 'catalog-values' });
    const newValue = el('input', { class: 'input', placeholder: 'Escribe para buscar o agregar…' }) as HTMLInputElement;
    const catAdd = el('button', { class: 'btn btn-outline' }, 'Agregar valor');
    const catMsg = el('p', { class: 'form-error' });

    async function refreshCatalogList() {
      valores = catalogoSel === 'marca'
        ? (await api.catalogFilters().catch(() => ({ brands: [] }))).brands
        : await api.listSpecOptions(catalogoSel).catch(() => []);
      paintValues();
    }
    // «Nuevo valor» también filtra los chips: se ve si ya existe antes de
    // agregarlo, y un catálogo grande (marcas) no se vuelve un muro.
    function paintValues() {
      const q = newValue.value.trim().toUpperCase();
      const shown = q ? valores.filter((v) => v.toUpperCase().includes(q)) : valores;
      const exists = q !== '' && valores.some((v) => v.toUpperCase() === q);
      catAdd.disabled = q === '' || exists;
      catAdd.textContent = exists ? 'Ya existe' : 'Agregar valor';
      valoresCount.textContent = q
        ? `${shown.length} de ${valores.length} valores`
        : `${valores.length} valores`;
      valoresBox.replaceChildren(
        ...(shown.length
          ? shown.map((v) => el('span', { class: 'chip chip-supplier' }, v))
          : [el('span', { class: 'muted' }, q ? 'Sin coincidencias' : 'Sin valores')]),
      );
    }
    newValue.addEventListener('input', paintValues);
    catSel.addEventListener('change', async () => {
      catalogoSel = catSel.value;
      await refreshCatalogList();
    });

    catAdd.addEventListener('click', async () => {
      catMsg.textContent = '';
      const v = newValue.value.trim();
      if (!v) return;
      try {
        if (catalogoSel === 'marca') {
          await api.addBrand(v);
        } else {
          await api.addSpecOption(catalogoSel, v);
        }
        newValue.value = '';
        await refreshCatalogList();
        catMsg.className = 'ok-note';
        catMsg.textContent = `"${v}" agregado al catálogo ${CATALOGS.find(c => c.key === catalogoSel)?.label}.`;
        onChanged();
      } catch (e) {
        catMsg.textContent = String(e);
      }
    });

    await refreshCatalogList();

    return el('div', { class: 'settings-panel' },
      el('div', { class: 'card' },
        el('h3', {}, 'Catálogos del producto'),
        el('p', { class: 'muted small' }, 'Valores permitidos en los formularios de alta.'),
        el('div', { class: 'form-row' },
          el('label', {}, 'Catálogo', catSel),
        ),
        valoresCount,
        valoresBox,
        el('div', { class: 'form-row' },
          el('label', {}, 'Nuevo valor', newValue),
          catAdd,
        ),
        catMsg,
        help('Los imports de listas registran automáticamente cualquier valor nuevo; aquí se agregan a mano los que falten. Lo que escribas en «Nuevo valor» filtra la lista, para ver si ya existe.'),
      ),
    );
  }

  // ------------------------------------------------------------------
  // Títulos con IA (Z.ai): clave API + normalización por lotes
  // ------------------------------------------------------------------
  function sectionTitulosIA(info: RateInfo): HTMLElement {
    // La clave nunca llega al frontend: aquí solo se sabe SI hay clave
    // guardada; se reemplaza escribiendo otra y se borra con su botón.
    const zaiKey = el('input', {
      class: 'input',
      type: 'password',
      placeholder: info.zai_configured ? 'Clave guardada' : 'Pega tu clave',
      value: '',
    }) as HTMLInputElement;
    const zaiMsg = el('p', { class: 'form-error' });
    const zaiSave = el('button', { class: 'btn btn-outline' }, 'Guardar');
    zaiSave.addEventListener('click', async () => {
      zaiMsg.textContent = '';
      const valor = zaiKey.value.trim();
      if (!valor) return; // Borrar la clave es una acción aparte, no un guardado vacío.
      try {
        await api.setZaiKey(valor);
        zaiKey.value = '';
        // Se repinta para que el placeholder y «Borrar clave» reflejen el estado.
        await render();
      } catch (e) {
        zaiMsg.textContent = String(e);
      }
    });
    const zaiClear = el('button', { class: 'btn btn-outline' }, 'Borrar clave');
    zaiClear.addEventListener('click', async () => {
      zaiMsg.textContent = '';
      try {
        await api.setZaiKey('');
        zaiKey.value = '';
        await render();
      } catch (e) {
        zaiMsg.textContent = String(e);
      }
    });
    const zaiImprove = el('button', { class: 'btn btn-primary' },
      icon(Sparkles), 'Normalizar títulos con IA (lote de 100)');
    zaiImprove.addEventListener('click', () => runBusy(zaiImprove, async () => {
      zaiMsg.textContent = '';
      try {
        const { improved, remaining } = await api.aiNormalizeTitles(100);
        zaiMsg.className = 'ok-note';
        zaiMsg.textContent = improved > 0
          ? `${improved} títulos normalizados · quedan ${remaining} pendientes. Vuelve a ejecutar para el siguiente lote.`
          : remaining > 0
            ? `Sin cambios en este lote · quedan ${remaining} pendientes.`
            : 'Todos los títulos del catálogo ya están normalizados.';
        onChanged();
      } catch (e) {
        zaiMsg.textContent = String(e);
      }
    }));

    return el('div', { class: 'settings-panel' },
      el('div', { class: 'card' },
        el('h3', {}, 'Títulos con IA (Z.ai)'),
        el('p', { class: 'muted small' }, 'Normaliza los títulos del catálogo en lotes de 100.'),
        el('div', {},
          el('div', { class: 'form-row' }, el('label', {}, 'Clave API', zaiKey)),
          el('div', { class: 'form-actions' },
            zaiSave,
            ...(info.zai_configured ? [zaiClear] : []),
          ),
        ),
        zaiMsg,
        el('div', { class: 'form-actions' }, zaiImprove),
        help('Cada corrida procesa solo los pendientes; los ya normalizados y los editados a mano quedan excluidos. Vuelve a ejecutarlo para el siguiente lote.'),
      ),
    );
  }

  // ------------------------------------------------------------------
  // Rendimiento (decisión N): diagnóstico ligero de tiempos en memoria
  // ------------------------------------------------------------------
  function sectionRendimiento(): { node: HTMLElement; refresh: () => Promise<void> } {
    const body = el('div', { class: 'card' },
      el('h3', {}, 'Rendimiento'),
      el('p', { class: 'muted small' }, 'Cargando mediciones…'),
    );
    const node = el('div', { class: 'settings-panel' }, body);

    const fmtMb = (bytes: number) => `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
    const fmtHora = (iso: string) => {
      const d = new Date(iso);
      return `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}:${String(d.getSeconds()).padStart(2, '0')}`;
    };

    async function refresh() {
      const [overview, appEntries] = await Promise.all([
        api.catalogOverview().catch(() => null as CatalogOverview | null),
        api.perfSnapshot().catch(() => [] as PerfEntry[]),
      ]);
      const uiEntries = uiPerfSnapshot();

      const productosTxt = overview
        ? overview.total_components.toLocaleString('es-MX')
        : '—';
      const lastList = [...appEntries].reverse().find((e) => e.op === 'list_components');
      const listaTxt = lastList
        ? `${lastList.bytes != null ? fmtMb(lastList.bytes) : '—'} · ${lastList.ms} ms`
        : 'Sin mediciones aún';
      const lastReload = [...appEntries].reverse().find((e) => e.op === 'reload_catalog');
      const lastBoot = [...appEntries].reverse().find((e) => e.op === 'carga inicial del catálogo');
      const recargaTxt = lastReload
        ? `${lastReload.ms} ms`
        : lastBoot
          ? `${lastBoot.ms} ms (carga inicial)`
          : 'Sin recargas';

      type FilaPerf = PerfEntry & { origen: 'app' | 'interfaz' };
      const lentas: FilaPerf[] = [
        ...appEntries.map((e) => ({ ...e, origen: 'app' as const })),
        ...uiEntries.map((e) => ({ ...e, origen: 'interfaz' as const })),
      ]
        .filter((e) => e.ms >= 20)
        .sort((a, b) => b.at.localeCompare(a.at))
        .slice(0, 30);

      const copyBtn = el('button', { class: 'btn btn-outline' }, icon(Copy), 'Copiar') as HTMLButtonElement;
      copyBtn.addEventListener('click', async () => {
        const encabezado = [
          `Productos: ${productosTxt}`,
          `Lista de productos: ${listaTxt}`,
          `Última recarga del catálogo: ${recargaTxt}`,
          '',
          'Hora\tOrigen\tOperación\tDuración',
          ...lentas.map((e) =>
            `${fmtHora(e.at)}\t${e.origen}\t${e.op}\t${e.ms} ms${e.bytes != null ? ` (${fmtMb(e.bytes)})` : ''}`),
        ].join('\n');
        try {
          await navigator.clipboard.writeText(encabezado);
          aviso('Tabla de rendimiento copiada.', 'ok');
        } catch (e) {
          aviso(`No se pudo copiar: ${String(e)}`, 'error');
        }
      });

      const tabla = lentas.length === 0
        ? el('p', { class: 'muted small' }, 'Ninguna operación superó 20 ms en esta sesión.')
        : el('div', { class: 'table-wrap' },
            el('table', { class: 'catalog-table perf-table' },
              el('thead', {},
                el('tr', {},
                  el('th', {}, 'Hora'),
                  el('th', {}, 'Origen'),
                  el('th', {}, 'Operación'),
                  el('th', { class: 'num' }, 'Duración'),
                )),
              el('tbody', {},
                ...lentas.map((e) =>
                  el('tr', {},
                    el('td', { class: 'sub' }, fmtHora(e.at)),
                    el('td', {}, el('span', { class: 'chip' }, e.origen)),
                    el('td', {}, e.op),
                    el('td', { class: 'num strong' },
                      `${e.ms} ms${e.bytes != null ? ` · ${fmtMb(e.bytes)}` : ''}`),
                  ))),
            ));

      body.replaceChildren(
        el('h3', {}, 'Rendimiento'),
        el('div', { class: 'rate-rows' },
          row('Productos', productosTxt),
          row('Lista de productos', listaTxt),
          row('Última recarga del catálogo', recargaTxt),
        ),
        el('p', { class: 'muted small' },
          'Se reinicia al cerrar la app. Si algo se siente lento, copia esta tabla y mándala.'),
        el('div', { class: 'form-actions' }, copyBtn),
        tabla,
      );
    }

    return { node, refresh };
  }

  function row(label: string, value: string) {
    return el('div', { class: 'rate-row' },
      el('span', { class: 'muted' }, label),
      el('span', { class: 'strong' }, value),
    );
  }

  render();
  return view;
}
