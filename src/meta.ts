// Metadatos de tipos y slots compartidos por las vistas.
import type { Assembly, AssemblyItem, Kind, SlotId } from './types';

export const KIND_LABELS: Record<Kind, string> = {
  cpu: 'Procesador',
  motherboard: 'Tarjeta madre',
  ram: 'Memoria RAM',
  storage: 'Almacenamiento',
  psu: 'Fuente de poder',
  case: 'Gabinete',
  cooler_air: 'Enfriamiento aire',
  cooler_liquid: 'Enfriamiento líquido',
  gpu: 'Tarjeta de video',
  monitor: 'Monitor',
  keyboard: 'Teclado',
  mouse: 'Mouse',
  keyboard_mouse_kit: 'Kit teclado + mouse',
  expansion_card: 'Tarjeta de expansión',
  software: 'Software',
  other: 'Otro',
};

export const PICKABLE_KINDS: Kind[] = [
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
];

export interface SlotMeta {
  id: SlotId;
  label: string;
  /** Obligatorio para que el ensamble sea válido. */
  required: boolean;
  /** Acepta más de una unidad. */
  multiple: boolean;
  /** Tipos de componente que puede recibir. */
  kinds: Kind[];
  /** Regla de existencia que rige la partida ('individual' = se vende, no se arma). */
  stock: 'ensamble' | 'individual';
  note?: string;
}

export const SLOTS: SlotMeta[] = [
  { id: 'cpu', label: 'Procesador', required: true, multiple: false, kinds: ['cpu'], stock: 'ensamble', note: 'Si no incluye disipador, el enfriamiento es obligatorio.' },
  { id: 'motherboard', label: 'Tarjeta madre', required: true, multiple: false, kinds: ['motherboard'], stock: 'ensamble' },
  { id: 'ram', label: 'Memoria RAM', required: true, multiple: true, kinds: ['ram'], stock: 'ensamble' },
  { id: 'storage', label: 'Almacenamiento', required: true, multiple: true, kinds: ['storage'], stock: 'ensamble', note: 'SSD o HDD, al menos uno.' },
  {
    id: 'psu',
    label: 'Fuente de poder',
    required: true,
    multiple: false,
    kinds: ['psu'],
    stock: 'ensamble',
    note: 'Obligatoria, salvo que el gabinete incluya una.',
  },
  { id: 'case', label: 'Gabinete', required: true, multiple: false, kinds: ['case'], stock: 'ensamble' },
  { id: 'cooling', label: 'Enfriamiento', required: false, multiple: true, kinds: ['cooler_air', 'cooler_liquid'], stock: 'ensamble', note: 'Obligatorio si el procesador no trae disipador.' },
  { id: 'gpu', label: 'Tarjeta de video', required: false, multiple: true, kinds: ['gpu'], stock: 'ensamble' },
  { id: 'monitor', label: 'Monitor', required: false, multiple: true, kinds: ['monitor'], stock: 'ensamble' },
  { id: 'keyboard', label: 'Teclado', required: false, multiple: true, kinds: ['keyboard', 'keyboard_mouse_kit'], stock: 'ensamble' },
  { id: 'mouse', label: 'Mouse', required: false, multiple: true, kinds: ['mouse', 'keyboard_mouse_kit'], stock: 'ensamble' },
  { id: 'expansion_card', label: 'Tarjeta de expansión', required: false, multiple: true, kinds: ['expansion_card'], stock: 'ensamble' },
  { id: 'software', label: 'Software', required: false, multiple: true, kinds: ['software'], stock: 'ensamble', note: 'Licencias y add-ons: Windows, Office…' },
  {
    id: 'extra',
    label: 'Extras',
    required: false,
    multiple: true,
    kinds: [...PICKABLE_KINDS, 'other'],
    stock: 'individual',
    note: 'cualquier producto del catálogo (accesorios, periféricos, consumibles…); va en la hoja y en la nota de venta',
  },
];

export function slotMeta(id: SlotId): SlotMeta {
  const s = SLOTS.find((s) => s.id === id);
  if (!s) throw new Error(`Slot desconocido: ${id}`);
  return s;
}

export function kindLabel(k: string): string {
  return KIND_LABELS[k as Kind] ?? k;
}

/** Slot y partida de cada renglón de un reporte del ensamble. El backend
 *  emite los renglones en el orden de las partidas (slots en el orden de
 *  SLOTS y, dentro de cada uno, orden de alta) y omite las que ya no están
 *  en el catálogo: por eso el cursor solo avanza. Así un mismo producto en
 *  dos slots (un monitor y el mismo monitor como extra) cae en su lugar. */
export function ubicarRenglones(
  asm: Pick<Assembly, 'slots'>,
  componentIds: string[],
): { slot: SlotId; item?: AssemblyItem }[] {
  const cola = SLOTS.flatMap((s) =>
    (asm.slots[s.id] ?? []).map((item) => ({ slot: s.id, item })));
  let cursor = 0;
  return componentIds.map((id) => {
    while (cursor < cola.length && cola[cursor].item.component_id !== id) cursor++;
    return cola[cursor++] ?? { slot: 'other' as SlotId };
  });
}
