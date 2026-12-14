// Textos de la hoja de cotización: cada párrafo en versión «tú» y «usted»,
// más fechas y porcentajes con el formato del documento. Todo lo que la
// hoja imprime sale de aquí: lo que no está, no se imprime.
import type { Trato } from '../types';

/** Datos de la empresa fijos en código. La razón social y el RFC se capturan
 *  en Ajustes; estos no cambian. */
export const EMPRESA = {
  mail: 'ventas@nykniu.com',
  contacto: 'Messenger e Instagram: Nykniu',
  ciudad: 'Iztapalapa, Ciudad de México',
} as const;

/** Días naturales de vigencia que imprime la hoja, desde la emisión. */
export const VIGENCIA_DIAS = 15;

/** Dos hojas con el mismo formato: la de un equipo armado (con sus bloques
 *  y su garantía de 2 años) y la de una venta individual de productos. */
export type VarianteHoja = 'ensamble' | 'productos';

/** Rótulos de la hoja que no dependen del trato. */
export const ROTULOS = {
  titulo: 'Cotización',
  para: 'Para: ',
  fecha: 'Fecha: ',
  vence: 'Vence: ',
  atiende: 'Atiende: ',
  colTipo: 'Tipo',
  colComponente: 'Componente',
  colUd: 'Ud.',
  colCosto: 'Costo con IVA',
  subtotal: 'Subtotal sin IVA',
  iva: 'IVA (16%)',
  total: 'Total con IVA',
  incluye: 'Qué incluye',
  pagar: 'Cómo pagar',
  entrega: 'Tiempo de entrega',
  vigencia: 'Vigencia',
  garantia: 'Garantía',
  atentamente: 'Atentamente',
  firma: 'Nykniu',
  // Tabla de pagos
  opcion: 'Opción',
  pagosDe: 'Pagos de',
  totalAPagar: 'Total a pagar',
  deContado: 'De contado',
  totalContado: 'Total a pagar de contado',
  unPago: '1 pago',
  // Marca de usado y fila fija del sistema operativo
  usadoMark: '[USADO / REACONDICIONADO]',
  usadoNote: '6 meses de garantía en esta pieza',
  incluido: 'Incluido',
  soTipo: 'Sistema operativo',
  soDesc: 'Windows 11 Pro (licencia original, instalado y activado)',
} as const;

/** Etiquetas de tipo para la venta de productos (la columna «Tipo» y la
 *  nota de venta). «Otro» se muestra como «Producto». */
export const TIPOS_PRODUCTO: Record<string, string> = {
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
  other: 'Producto',
};

export interface QuoteTexts {
  factura: string;
  /** Con meses: la nota de siempre con el descuento; sin meses: solo IVA. */
  notaIva: (conMsi: boolean, descuento: string) => string;
  incluir: string[];
  pagar1: string;
  pagar2: string;
  pagar3: string;
  descuentoContado: (descuento: string) => string;
  mesesSinIntereses: (meses: number) => string;
  sinIntereses: string;
  ultimoPago: (meses: number, monto: string) => string;
  entrega: string[];
  vigencia: string[];
  garantia: string;
  garantiaUsado: string;
  despedida: string;
}

/** Todos los textos de la hoja en el trato elegido. La garantía cambia con
 *  la variante: 2 años sobre el ensamble o 365 días sobre los productos. */
export function quoteTexts(trato: Trato, variante: VarianteHoja = 'ensamble'): QuoteTexts {
  const t = trato === 'usted';
  return {
    factura: t ? 'Facturamos a su nombre: ' : 'Facturamos a tu nombre: ',
    notaIva: (conMsi, descuento) =>
      conMsi
        ? `Los precios de la lista ya incluyen IVA. Pagando de contado ${t ? 'aplica' : 'aplicas'} un descuento del ${descuento}.`
        : 'Los precios ya incluyen IVA.',
    incluir: [
      'Ensamble y acomodo de cables',
      'Instalación y actualización de Windows 11 Pro',
      'Pruebas de estrés y temperatura antes de enviar',
      'Empaque con protección para envío',
      'Envío gratis a todo México con número de guía para rastrearlo',
      t ? 'Factura a su nombre' : 'Factura a tu nombre',
      'Garantía de 2 años por escrito',
    ],
    pagar1: t
      ? 'El pago es completo al ordenar: con él compramos sus piezas y reservamos el precio.'
      : 'El pago es completo al ordenar: con él compramos tus piezas y reservamos el precio.',
    pagar2: 'Transferencia, efectivo en OXXO o tarjeta por enlace de pago.',
    pagar3: t
      ? 'Con tarjeta también puede pagar a meses:'
      : 'Con tarjeta también puedes pagar a meses:',
    descuentoContado: (descuento) => `Descuento por pago de contado (${descuento})`,
    mesesSinIntereses: (meses) => `${meses} meses sin intereses con tarjeta`,
    sinIntereses: t
      ? 'A meses el total es el mismo: no paga intereses.'
      : 'A meses el total es el mismo: no pagas intereses.',
    ultimoPago: (meses, monto) => `El último pago de ${meses} meses es de ${monto}.`,
    entrega: t
      ? [
          'Armado: 2 días hábiles a partir de su pago.',
          'Envío: 5 días hábiles más, con número de guía para rastrearlo.',
          'Le enviamos fotos de la compra de sus piezas y del armado.',
        ]
      : [
          'Armado: 2 días hábiles a partir de tu pago.',
          'Envío: 5 días hábiles más, con número de guía para rastrearlo.',
          'Te enviamos fotos de la compra de tus piezas y del armado.',
        ],
    vigencia: [
      'Los precios se mantienen fijos durante los 15 días naturales de vigencia.',
      'Las piezas están sujetas a la existencia de nuestros proveedores.',
    ],
    garantia:
      variante === 'productos'
        ? t
          ? 'Sus productos están cubiertos por 365 días naturales de garantía por Nykniu, además de la garantía del fabricante de cada uno. No cubre daños físicos, software no original, malware ni ransomware. Para un reclamo se necesita la nota o factura y se hace una revisión previa.'
          : 'Tus productos están cubiertos por 365 días naturales de garantía por Nykniu, además de la garantía del fabricante de cada uno. No cubre daños físicos, software no original, malware ni ransomware. Para un reclamo se necesita la nota o factura y se hace una revisión previa.'
        : t
          ? 'Su equipo está cubierto por 2 años (730 días naturales) de garantía por Nykniu sobre el ensamble, además de la garantía del fabricante de cada componente. No cubre daños físicos, software no original, malware ni ransomware. Para un reclamo se necesita la nota o factura y se hace una revisión previa.'
          : 'Tu equipo está cubierto por 2 años (730 días naturales) de garantía por Nykniu sobre el ensamble, además de la garantía del fabricante de cada componente. No cubre daños físicos, software no original, malware ni ransomware. Para un reclamo se necesita la nota o factura y se hace una revisión previa.',
    garantiaUsado:
      variante === 'productos'
        ? 'Las piezas marcadas como usadas o reacondicionadas tienen 6 meses de garantía sobre esa pieza; el resto conserva sus 365 días.'
        : 'Las piezas marcadas como usadas o reacondicionadas tienen 6 meses de garantía sobre esa pieza; el resto del equipo conserva sus 2 años.',
    despedida: t
      ? 'Gracias por su preferencia. Si tiene alguna duda sobre esta cotización, escríbanos por Messenger o Instagram.'
      : 'Gracias por tu preferencia. Si tienes alguna duda sobre esta cotización, escríbenos por Messenger o Instagram.',
  };
}

/** Pie de página del PDF: identidad fiscal y numeración. */
export function piePagina(rfc: string, pagina: number, total: number): string {
  return (
    `Nykniu · ${EMPRESA.ciudad} · ${EMPRESA.mail} · RFC ${rfc}` +
    ` · Página ${pagina} de ${total}`
  );
}

/** `30 de noviembre de 2026`. */
export function fechaLarga(d: Date): string {
  return d.toLocaleDateString('es-MX', { day: 'numeric', month: 'long', year: 'numeric' });
}

/** Vencimiento de la hoja: emisión + 15 días naturales. */
export function fechaVencimiento(emision: Date): Date {
  const vence = new Date(emision);
  vence.setDate(vence.getDate() + VIGENCIA_DIAS);
  return vence;
}

/** Porcentaje sin ceros sobrantes: «6%», «6.38%». Acepta el Decimal que
 *  manda el backend (texto). */
export function pct(valor: string | number): string {
  const n = typeof valor === 'number' ? valor : Number(valor);
  return `${n.toLocaleString('es-MX', { maximumFractionDigits: 2 })}%`;
}
