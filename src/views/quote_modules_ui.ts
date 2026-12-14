// Tarjeta «Módulos de la descripción» de Ajustes → Cotización: la promoción
// de 2 años, la lista de módulos (fijos + propios), su editor y la vista
// previa de «Así queda al final de la hoja». La guarda es un solo botón en
// settings.ts: primero los módulos y después los pagos.
import { api } from '../api';
import { AlcanceModulo, BloqueHoja, ModuloHoja, ModulosHoja, ModulosHojaDto } from '../types';
import { el } from '../ui';
import { Plus, RotateCcw, Trash, icon } from '../icons';

const IDS_FIJOS = ['incluye', 'pagar', 'entrega', 'vigencia', 'garantia'];

const ETIQUETAS_ALCANCE: Record<AlcanceModulo, string> = {
  ambos: 'Todas las cotizaciones',
  equipos: 'Solo equipos armados',
  productos: 'Solo productos sueltos',
};

/** Combinaciones «Texto para» que admite cada módulo. */
function clavesDeTexto(m: ModuloHoja): { clave: string; etiqueta: string }[] {
  if (!IDS_FIJOS.includes(m.id)) {
    return [
      { clave: 'tu', etiqueta: 'Tú' },
      { clave: 'usted', etiqueta: 'Usted' },
    ];
  }
  switch (m.id) {
    case 'garantia':
      return [
        { clave: 'ensamble.tu', etiqueta: 'Equipos, tú' },
        { clave: 'ensamble.usted', etiqueta: 'Equipos, usted' },
        { clave: 'ensamble.usado', etiqueta: 'Aviso de piezas usadas (equipos)' },
        { clave: 'productos.tu', etiqueta: 'Productos, tú' },
        { clave: 'productos.usted', etiqueta: 'Productos, usted' },
        { clave: 'productos.usado', etiqueta: 'Aviso de piezas usadas (productos)' },
      ];
    case 'incluye':
    case 'entrega':
      return [
        { clave: 'ensamble.tu', etiqueta: 'Equipos, tú' },
        { clave: 'ensamble.usted', etiqueta: 'Equipos, usted' },
      ];
    default:
      return [
        { clave: 'tu', etiqueta: 'Tú' },
        { clave: 'usted', etiqueta: 'Usted' },
      ];
  }
}

/** Ayuda del editor según el módulo. */
function ayudaDe(m: ModuloHoja, promocion: boolean): string {
  if (m.id === 'garantia') {
    return `{garantia} toma el plazo de la promoción: ahora "${promocion ? '2 años (730 días naturales)' : '1 año (365 días naturales)'}".`;
  }
  if (m.id === 'pagar') {
    return 'Una línea {tabla} marca dónde va la tabla de pagos. Las líneas que empiezan con {solo-msi} solo salen con meses sin intereses activos.';
  }
  return 'Un párrafo por línea.';
}

export function seccionModulos(
  cfg: ModulosHojaDto,
  ctx: { trato: () => 'tu' | 'usted'; conMsi: () => boolean },
): { node: HTMLElement; leer: () => ModulosHoja; repintarVista: () => void } {
  // Copia de trabajo: la guarda la hace el botón único de Ajustes.
  let actual: ModulosHoja = JSON.parse(JSON.stringify({ garantia_dos_anos: cfg.garantia_dos_anos, modulos: cfg.modulos }));
  let editandoId: string | null = null;
  // La combinación «Texto para» elegida en el editor, por módulo.
  const claveTexto: Record<string, string> = {};

  const msg = el('p', { class: 'form-error' });
  const lista = el('div', { class: 'mod-list' });
  const editor = el('div', { class: 'mod-editor' });
  const previewBox = el('div', { class: 'sheet-preview' });

  // ------------------------------------------------------------------
  // Promoción
  // ------------------------------------------------------------------
  const promocion = el('input', { type: 'checkbox', checked: actual.garantia_dos_anos }) as HTMLInputElement;
  promocion.addEventListener('change', () => {
    actual.garantia_dos_anos = promocion.checked;
    pintarEditor();
    repintarVista();
  });

  // ------------------------------------------------------------------
  // Lista de módulos
  // ------------------------------------------------------------------
  function pintarLista() {
    lista.replaceChildren(
      ...actual.modulos.map((m) => {
        const esFijo = IDS_FIJOS.includes(m.id);
        const sw = el('input', { type: 'checkbox', checked: m.activo, title: m.activo ? 'Activo' : 'Apagado' }) as HTMLInputElement;
        sw.addEventListener('change', () => {
          m.activo = sw.checked;
          repintarVista();
        });
        const editar = el('button', { class: 'btn btn-outline btn-xs' }, 'Editar');
        editar.addEventListener('click', () => {
          editandoId = m.id;
          pintarLista();
          pintarEditor();
        });
        const quitar = esFijo
          ? el('span', { class: 'muted small' }, 'fijo')
          : (() => {
              const btn = el('button', { class: 'btn btn-danger btn-xs', title: 'Quitar este módulo' }, icon(Trash, 12), ' Quitar');
              btn.addEventListener('click', () => {
                actual.modulos = actual.modulos.filter((x) => x.id !== m.id);
                if (editandoId === m.id) editandoId = null;
                pintarLista();
                pintarEditor();
                repintarVista();
              });
              return btn;
            })();
        return el('div', { class: `mod-row${editandoId === m.id ? ' editing' : ''}${m.activo ? '' : ' off'}` },
          sw,
          el('span', { class: 'mod-titulo' }, m.titulo || '(sin título)'),
          el('span', { class: 'muted small' }, ETIQUETAS_ALCANCE[m.alcance]),
          editar,
          quitar,
        );
      }),
    );
  }

  const agregarBtn = el('button', { class: 'btn btn-outline' }, icon(Plus), ' Agregar módulo');
  agregarBtn.addEventListener('click', () => {
    const id = `modulo-${Date.now().toString(36)}`;
    actual.modulos.push({
      id,
      titulo: 'Nuevo módulo',
      activo: true,
      alcance: 'ambos',
      lista: false,
      textos: {},
    });
    editandoId = id;
    pintarLista();
    pintarEditor();
  });

  // ------------------------------------------------------------------
  // Editor del módulo elegido
  // ------------------------------------------------------------------
  function pintarEditor() {
    const m = actual.modulos.find((x) => x.id === editandoId);
    if (!m) {
      editor.replaceChildren(el('p', { class: 'muted small' },
        'Elige «Editar» en un módulo de la lista, o agrega uno propio.'));
      return;
    }
    const esFijo = IDS_FIJOS.includes(m.id);

    const titulo = el('input', { class: 'input', value: m.titulo, maxlength: '60' }) as HTMLInputElement;
    titulo.addEventListener('input', () => {
      m.titulo = titulo.value;
      pintarLista();
      repintarVista();
    });

    // «Sale en» y «Formato»: solo los propios los cambian.
    const ALCANCES: { value: AlcanceModulo; label: string }[] = [
      { value: 'ambos', label: 'Todas las cotizaciones' },
      { value: 'equipos', label: 'Solo equipos armados' },
      { value: 'productos', label: 'Solo productos sueltos' },
    ];
    const alcanceRadios = ALCANCES.map(({ value, label }) => {
      const input = el('input', {
        type: 'radio', name: `mod-alcance-${m.id}`, value, checked: m.alcance === value,
        disabled: esFijo,
      }) as HTMLInputElement;
      input.addEventListener('change', () => {
        if (input.checked) m.alcance = value;
        repintarVista();
      });
      return el('label', { class: 'filter-check' }, input, ` ${label}`);
    });
    const formatoRadios = [
      { value: 'p', label: 'Párrafos' },
      { value: 'ul', label: 'Viñetas' },
    ].map(({ value, label }) => {
      const input = el('input', {
        type: 'radio', name: `mod-formato-${m.id}`, value, checked: m.lista === (value === 'ul'),
        disabled: esFijo,
      }) as HTMLInputElement;
      input.addEventListener('change', () => {
        if (input.checked) m.lista = value === 'ul';
        repintarVista();
      });
      return el('label', { class: 'filter-check' }, input, ` ${label}`);
    });

    // «Texto para»: las combinaciones que el módulo admite.
    const combos = clavesDeTexto(m);
    if (!claveTexto[m.id] || !combos.some((c) => c.clave === claveTexto[m.id])) {
      const trato = ctx.trato();
      // Al abrir se selecciona la del trato actual.
      claveTexto[m.id] = combos.find((c) => c.clave === trato)?.clave ?? combos[0].clave;
    }
    const textoPara = el('select', { class: 'input' },
      ...combos.map((c) => el('option', { value: c.clave, selected: c.clave === claveTexto[m.id] }, c.etiqueta)),
    ) as HTMLSelectElement;

    const texto = el('textarea', {
      class: 'input mod-texto',
      rows: '6',
      placeholder: 'Un párrafo por línea',
    }) as HTMLTextAreaElement;
    texto.value = m.textos[claveTexto[m.id]] ?? '';
    const guardarTexto = () => {
      m.textos[claveTexto[m.id]] = texto.value;
      repintarVista();
    };
    texto.addEventListener('input', guardarTexto);

    textoPara.addEventListener('change', () => {
      claveTexto[m.id] = textoPara.value;
      texto.value = m.textos[claveTexto[m.id]] ?? '';
    });

    // «Restaurar texto original»: solo en los fijos.
    const restaurar = esFijo
      ? (() => {
          const btn = el('button', { class: 'btn btn-outline btn-xs' }, icon(RotateCcw, 12), ' Restaurar texto original');
          btn.addEventListener('click', () => {
            const original = cfg.originales.modulos.find((x) => x.id === m.id);
            if (original) m.textos = { ...original.textos };
            texto.value = m.textos[claveTexto[m.id]] ?? '';
            msg.textContent = '';
            repintarVista();
          });
          return btn;
        })()
      : el('span');

    editor.replaceChildren(
      el('div', { class: 'form-row' }, el('label', {}, 'Título', titulo)),
      el('div', { class: 'form-row' },
        el('span', { class: 'muted small' }, 'Sale en:'),
        el('div', { class: 'group-checks' }, ...alcanceRadios)),
      el('div', { class: 'form-row' },
        el('span', { class: 'muted small' }, 'Formato:'),
        el('div', { class: 'group-checks' }, ...formatoRadios)),
      el('div', { class: 'form-row' }, el('label', {}, 'Texto para', textoPara)),
      texto,
      el('p', { class: 'muted small' }, ayudaDe(m, actual.garantia_dos_anos)),
      el('div', { class: 'form-actions' }, restaurar),
      msg,
    );
  }

  // ------------------------------------------------------------------
  // Vista previa: «Así queda al final de la hoja»
  // ------------------------------------------------------------------
  const varianteSel = el('select', { class: 'input' },
    el('option', { value: 'ensamble' }, 'Equipos armados'),
    el('option', { value: 'productos' }, 'Productos sueltos'),
  ) as HTMLSelectElement;
  let vistaMarca = 0;
  let vistaTimer = 0;

  function pintarPreview(bloques: BloqueHoja[]) {
    previewBox.replaceChildren(
      ...bloques.map((b) => {
        const cuerpo: (Node | string)[] = [];
        if (b.lista) {
          cuerpo.push(el('ul', { class: 'q-list' }, ...b.introduccion.map((i) => el('li', {}, i))));
        } else {
          for (const linea of b.introduccion) cuerpo.push(el('p', {}, linea));
        }
        if (b.con_tabla) cuerpo.push(el('p', { class: 'muted' }, '(aquí va la tabla de pagos)'));
        for (const linea of b.cierre) cuerpo.push(el('p', {}, linea));
        return el('div', { class: 'q-block' },
          el('h3', { class: 'q-block-title' }, b.titulo),
          ...cuerpo);
      }),
    );
  }

  function repintarVista() {
    const marca = ++vistaMarca;
    window.clearTimeout(vistaTimer);
    vistaTimer = window.setTimeout(async () => {
      try {
        const bloques = await api.quoteModulosVista(
          leer(),
          varianteSel.value as 'ensamble' | 'productos',
          ctx.trato(),
          ctx.conMsi(),
        );
        if (marca === vistaMarca) pintarPreview(bloques);
      } catch (e) {
        if (marca === vistaMarca) {
          previewBox.replaceChildren(el('p', { class: 'form-error' }, String(e)));
        }
      }
    }, 200);
  }
  varianteSel.addEventListener('change', repintarVista);

  /** La copia de trabajo: la guarda el botón único de Ajustes. */
  const leer = (): ModulosHoja => JSON.parse(JSON.stringify(actual));

  pintarLista();
  pintarEditor();
  repintarVista();

  const node = el('div', { class: 'card' },
    el('h3', {}, 'Módulos de la descripción'),
    el('p', { class: 'muted small' },
      'Los bloques que salen después de los precios: se apagan, se editan y salen según la cotización.'),
    el('div', { class: 'form-row' },
      el('label', { class: 'filter-check' },
        promocion,
        ' Promoción vigente: 2 años de garantía en equipos armados'),
    ),
    el('p', { class: 'muted small' },
      'Apagada, la hoja imprime «1 año (365 días naturales)». Los productos sueltos siempre dicen 365 días.'),
    lista,
    el('div', { class: 'form-actions' }, agregarBtn),
    editor,
    el('div', { class: 'form-row' },
      el('label', {}, 'Así queda al final de la hoja', varianteSel)),
    previewBox,
  );

  return { node, leer, repintarVista };
}
