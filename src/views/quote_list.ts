// Lista de cotizaciones con pestañas Vigentes · Vencidas · Archivadas
// (decisión N), buscador por folio/cliente/referencia (M) y acciones por
// renglón. El mismo componente para los dos flujos; la vista lo crea UNA
// vez y llama repintar(...) tras cada carga (7).
import { el } from '../ui';
import { ChevronRight, X, icon } from '../icons';

export type EstadoCotizacion = 'vigente' | 'fabricacion' | 'caducada' | 'archivada';
export type PestañaLista = 'vigentes' | 'vencidas' | 'archivadas';

export interface QuoteRow {
  id: string;
  folio: string | null;
  tipo: 'preensamble' | 'personalizado' | 'individual';
  titulo: string;            // cliente o referencia
  subtitulo: string | null;  // «Ref. «PC diseño i7» · Atiende: Haru»
  estado: EstadoCotizacion;
  detalle: string;           // «Vigente · vence el 25 de dic»
  acciones?: { texto: string; alHacerClic: () => void; peligro?: boolean }[];
}

export interface QuoteListOptions {
  rows: QuoteRow[];          // TODAS, archivadas incluidas
  selectedId: string | null;
  tabs: Array<PestañaLista>;
  onSelect: (id: string) => void;
  onNueva: () => void;
  /** Solo cuando «vencidas» está en tabs: botón «Archivar todas (n)». */
  onArchivarVencidas?: (n: number) => void;
}

const ETIQUETA_TAB: Record<PestañaLista, string> = {
  vigentes: 'Vigentes',
  vencidas: 'Vencidas',
  archivadas: 'Archivadas',
};

/** De la fila al estado de pestaña donde vive. */
function pestañaDe(row: QuoteRow): PestañaLista {
  if (row.estado === 'archivada') return 'archivadas';
  if (row.estado === 'caducada') return 'vencidas';
  return 'vigentes';
}

/** Búsqueda sin mayúsculas ni acentos (decisión M): «jose» encuentra «José». */
function normalizar(texto: string): string {
  return texto.normalize('NFD').replace(/[\u0300-\u036f]/g, '').toUpperCase();
}

export function createQuoteList(opts: QuoteListOptions): {
  node: HTMLElement;
  /** Repinta con filas nuevas conservando pestaña, búsqueda y foco. */
  repintar(rows: QuoteRow[], selectedId: string | null): void;
} {
  let rows = opts.rows;
  let selectedId = opts.selectedId;
  let tab: PestañaLista = 'vigentes';
  let busqueda = '';

  const tabsBar = el('div', { class: 'ql-tabs' });
  const busquedaWrap = el('div', { class: 'ql-search' });
  const avisoZone = el('div', { class: 'ql-aviso' });
  const listaZone = el('div', { class: 'ql-list', role: 'listbox', tabindex: '0', 'aria-label': 'Cotizaciones' });
  const pieZone = el('div', { class: 'ql-pie' });
  const nuevaBtn = el('button', { class: 'btn btn-primary' }, 'Nueva cotización');
  nuevaBtn.addEventListener('click', () => opts.onNueva());
  const archivarTodasBtn = el('button', { class: 'btn btn-outline' });

  const input = el('input', {
    class: 'input search',
    placeholder: 'Buscar por folio, cliente o referencia…',
  }) as HTMLInputElement;
  input.addEventListener('input', () => {
    busqueda = input.value;
    pintarLista();
  });
  const limpiar = el('button', { class: 'icon-btn', title: 'Limpiar búsqueda' }, icon(X));
  limpiar.addEventListener('click', () => {
    busqueda = '';
    input.value = '';
    pintarLista();
    input.focus();
  });
  busquedaWrap.replaceChildren(input, limpiar);

  const node = el('div', { class: 'quote-list' },
    tabsBar,
    busquedaWrap,
    avisoZone,
    listaZone,
    pieZone,
    el('div', { class: 'form-actions' }, archivarTodasBtn, nuevaBtn),
  );

  function pintarTabs() {
    tabsBar.replaceChildren(
      ...opts.tabs.map((t) => {
        const n = rows.filter((r) => pestañaDe(r) === t).length;
        const btn = el('button', { class: `ql-tab${t === tab ? ' active' : ''}` },
          ETIQUETA_TAB[t], el('span', { class: 'ql-count' }, String(n)));
        btn.addEventListener('click', () => {
          tab = t;
          pintar();
        });
        return btn;
      }),
    );
  }

  function avisoDeTab(): (Node | string)[] | null {
    if (tab === 'vencidas' && opts.tabs.includes('vencidas')) {
      return [
        'Las cotizaciones vencidas ya no se pueden vender. Genera una nueva a partir de una vieja, o archívala para quitarla de esta lista.',
        el('br'),
        'Archivar no borra nada: puedes restaurarla cuando quieras.',
      ];
    }
    if (tab === 'archivadas' && opts.tabs.includes('archivadas')) {
      return [
        'Las cotizaciones archivadas se conservan por si un cliente regresa. Se restauran con un clic y siguen pudiendo exportarse.',
      ];
    }
    return null;
  }

  const CHIP_TIPO: Record<QuoteRow['tipo'], string> = {
    preensamble: 'plantilla',
    personalizado: 'personalizado',
    individual: 'individual',
  };

  function filasVisibles(): QuoteRow[] {
    const q = normalizar(busqueda.trim());
    return rows
      .filter((r) => pestañaDe(r) === tab)
      .filter((r) =>
        !q ||
        normalizar(r.folio ?? '').includes(q) ||
        normalizar(r.titulo).includes(q) ||
        normalizar(r.subtitulo ?? '').includes(q))
      // Más recientes primero: las filas ya llegan ordenadas.
      ;
  }

  function vacioDeTab(): string {
    const q = busqueda.trim();
    if (q !== '') return `Nada coincide con «${q}» en esta pestaña.`;
    if (tab === 'vigentes') return 'No hay cotizaciones vigentes. Crea una con «Nueva cotización».';
    if (tab === 'vencidas') return 'No hay cotizaciones vencidas.';
    return 'No hay cotizaciones archivadas.';
  }

  function pintarLista() {
    const visibles = filasVisibles();
    avisoZone.replaceChildren(
      ...(() => {
        const aviso = avisoDeTab();
        return aviso ? [el('p', { class: 'ql-aviso-texto muted small' }, ...aviso)] : [];
      })(),
    );
    if (visibles.length === 0) {
      listaZone.replaceChildren(el('p', { class: 'panel-muted' }, vacioDeTab()));
      pintarPie();
      return;
    }
    listaZone.replaceChildren(...visibles.map((r, i) => {
      const row = el('div', {
        class: `ql-row${r.id === selectedId ? ' selected' : ''}`,
        role: 'option',
        'aria-selected': r.id === selectedId ? 'true' : 'false',
        'data-id': r.id,
        'data-index': String(i),
      },
        el('div', { class: 'ql-folio' }, r.folio ?? '—'),
        el('div', { class: 'ql-main' },
          el('div', { class: 'ql-titulo' },
            el('span', { class: `chip chip-${r.tipo === 'preensamble' ? 'preensamble' : r.tipo === 'individual' ? 'chip-individual' : 'personalizado'}` }, CHIP_TIPO[r.tipo]),
            ` ${r.titulo}`),
          r.subtitulo ? el('div', { class: 'ql-sub muted small' }, r.subtitulo) : null),
        el('div', { class: 'ql-side' },
          el('div', { class: 'ql-detalle muted small' }, r.detalle),
          r.acciones?.length
            ? el('div', { class: 'ql-acciones' }, ...r.acciones.map((a) => {
                const btn = el('button', {
                  class: `btn btn-xs ${a.peligro ? 'btn-danger' : 'btn-outline'}`,
                }, a.texto);
                btn.addEventListener('click', (e) => {
                  e.stopPropagation();
                  a.alHacerClic();
                });
                return btn;
              }))
            : null),
      );
      row.addEventListener('click', () => opts.onSelect(r.id));
      return row;
    }));
    pintarPie();
  }

  /** Al pie, las otras dos pestañas como renglones plegados con su conteo. */
  function pintarPie() {
    const otras = opts.tabs.filter((t) => t !== tab);
    pieZone.replaceChildren(
      ...otras.map((t) => {
        const n = rows.filter((r) => pestañaDe(r) === t).length;
        const btn = el('button', { class: 'ql-folded' },
          icon(ChevronRight, 12),
          ` ${ETIQUETA_TAB[t]} (${n})`);
        btn.addEventListener('click', () => {
          tab = t;
          pintar();
        });
        return btn;
      }),
    );
  }

  function pintarArchivarTodas() {
    if (!opts.onArchivarVencidas || !opts.tabs.includes('vencidas')) {
      archivarTodasBtn.remove();
      return;
    }
    const n = rows.filter((r) => r.tipo === 'personalizado' && r.estado === 'caducada').length;
    archivarTodasBtn.textContent = n > 0 ? `Archivar todas (${n})` : 'Archivar todas';
    archivarTodasBtn.disabled = n === 0;
    archivarTodasBtn.onclick = () => opts.onArchivarVencidas?.(n);
  }

  function pintar() {
    pintarTabs();
    pintarLista();
    pintarArchivarTodas();
  }

  // Navegación por teclado: flechas mueven la selección, Enter o espacio eligen.
  listaZone.addEventListener('keydown', (e) => {
    const visibles = filasVisibles();
    if (visibles.length === 0) return;
    const idxActual = visibles.findIndex((r) => r.id === selectedId);
    const mover = (delta: number) => {
      const next = idxActual < 0 ? 0 : Math.min(Math.max(idxActual + delta, 0), visibles.length - 1);
      selectedId = visibles[next].id;
      pintarLista();
      listaZone.querySelector(`[data-index="${next}"]`)?.scrollIntoView({ block: 'nearest' });
    };
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      mover(1);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      mover(-1);
    } else if ((e.key === 'Enter' || e.key === ' ') && selectedId) {
      e.preventDefault();
      opts.onSelect(selectedId);
    }
  });

  pintar();

  return {
    node,
    repintar(nuevas: QuoteRow[], nuevoId: string | null) {
      rows = nuevas;
      selectedId = nuevoId;
      // La pestaña y la búsqueda se conservan entre repintados.
      pintar();
    },
  };
}
