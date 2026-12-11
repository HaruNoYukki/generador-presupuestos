// Ayudas de interfaz para la taxonomía del catálogo (categorías →
// subcategorías). La taxonomía vive en el backend y llega por
// `api.catalogTaxonomy()`; aquí solo se navega y se pinta.
import type { Kind, TaxonomyEntry } from './types';
import { el } from './ui';

export type SubcategoryRef = TaxonomyEntry['subcategories'][number];

/** Subcategoría de un código; `undefined` si la taxonomía no lo trae. */
export function findSubcategory(taxonomy: TaxonomyEntry[], code: string): SubcategoryRef | undefined {
  for (const cat of taxonomy) {
    const sub = cat.subcategories.find((s) => s.code === code);
    if (sub) return sub;
  }
  return undefined;
}

/** Etiqueta de una subcategoría. «Sin clasificar» si el código viene vacío,
 *  es `unclassified` o ya no existe en la taxonomía. */
export function subcategoryLabel(taxonomy: TaxonomyEntry[], code: string): string {
  return findSubcategory(taxonomy, code)?.label ?? 'Sin clasificar';
}

/** Código de la categoría de una subcategoría (vacío si no se conoce). */
export function categoryOf(taxonomy: TaxonomyEntry[], code: string): string {
  return taxonomy.find((cat) => cat.subcategories.some((s) => s.code === code))?.code ?? '';
}

/** La subcategoría propia de cada tipo de ensamble (la de
 *  `Subcategory::fallback_for` en Rust). */
export const OWN_SUBCATEGORY: Partial<Record<Kind, string>> = {
  cpu: 'cpus',
  motherboard: 'motherboards',
  ram: 'ram',
  storage: 'internal_ssd',
  psu: 'psus',
  case: 'cases',
  cooler_air: 'air_coolers',
  cooler_liquid: 'liquid_coolers',
  gpu: 'gpus',
  monitor: 'monitors',
  keyboard: 'keyboards',
  mouse: 'mice',
  keyboard_mouse_kit: 'keyboard_mouse_kits',
  expansion_card: 'expansion_cards',
  software: 'software_licenses',
  other: 'unclassified',
};

/** `<select>` de subcategorías con `optgroup` por categoría. Solo entran las
 *  que pasan `accept`; las categorías que se quedan sin ninguna se omiten. */
export function subcategorySelect(
  taxonomy: TaxonomyEntry[],
  first: { value: string; label: string },
  accept: (s: SubcategoryRef) => boolean = () => true,
): HTMLSelectElement {
  return el('select', { class: 'input' },
    el('option', { value: first.value }, first.label),
    ...taxonomy.map((cat) => {
      const subs = cat.subcategories.filter(accept);
      return subs.length
        ? el('optgroup', { label: cat.label },
            ...subs.map((s) => el('option', { value: s.code }, s.label)))
        : null;
    }),
  ) as HTMLSelectElement;
}

/** Filtros de categoría y subcategoría que se siguen uno al otro: al elegir
 *  categoría, la lista de subcategorías se reduce a las suyas; sin categoría
 *  elegida trae todas, agrupadas. `onChange` recibe los dos códigos
 *  ('' = todas). Los select se leen por los getters: el de subcategorías se
 *  reemplaza al cambiar de categoría. */
export function taxonomyFilters(
  taxonomy: TaxonomyEntry[],
  opts: {
    accept?: (s: SubcategoryRef) => boolean;
    allCategories: string;
    allSubcategories: string;
    onChange: (category: string, subcategory: string) => void;
  },
): { category: HTMLSelectElement; subcategory: HTMLSelectElement } {
  const accept = opts.accept ?? (() => true);
  let category = '';
  let subcategory = '';
  const categorySel = el('select', { class: 'input' },
    el('option', { value: '' }, opts.allCategories),
    ...taxonomy
      .filter((cat) => cat.subcategories.some(accept))
      .map((cat) => el('option', { value: cat.code }, cat.label)),
  ) as HTMLSelectElement;
  const subcategoryFor = (code: string) =>
    subcategorySelect(
      taxonomy.filter((cat) => code === '' || cat.code === code),
      { value: '', label: opts.allSubcategories },
      accept,
    );
  let subcategorySel = subcategoryFor('');
  const onSubcategory = () => {
    subcategory = subcategorySel.value;
    opts.onChange(category, subcategory);
  };
  subcategorySel.addEventListener('change', onSubcategory);
  categorySel.addEventListener('change', () => {
    category = categorySel.value;
    subcategory = '';
    const nuevo = subcategoryFor(category);
    subcategorySel.replaceWith(nuevo);
    subcategorySel = nuevo;
    nuevo.addEventListener('change', onSubcategory);
    opts.onChange(category, subcategory);
  });
  return {
    get category() { return categorySel; },
    get subcategory() { return subcategorySel; },
  };
}
