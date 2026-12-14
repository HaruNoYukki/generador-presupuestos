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

/** Dos hojas con el mismo formato: la de un equipo armado y la de una venta
 *  individual de productos. */
export type VarianteHoja = 'ensamble' | 'productos';

export interface QuoteTexts {
  factura: string;
  /** Con meses: la nota de siempre con el descuento; sin meses: solo IVA. */
  notaIva: (conMsi: boolean, descuento: string) => string;
  descuentoContado: (descuento: string) => string;
  mesesSinIntereses: (meses: number) => string;
  ultimoPago: (meses: number, monto: string) => string;
  despedida: string;
}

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

/** Los textos de la hoja que no vienen de los módulos: encabezado, tabla de
 *  pagos y despedida, en el trato elegido. La descripción final sale de los
 *  módulos (`BloqueHoja[]`, Ajustes → Cotización). */
export function quoteTexts(trato: Trato): QuoteTexts {
  const t = trato === 'usted';
  return {
    factura: t ? 'Facturamos a su nombre: ' : 'Facturamos a tu nombre: ',
    notaIva: (conMsi, descuento) =>
      conMsi
        ? `Los precios de la lista ya incluyen IVA. Pagando de contado ${t ? 'aplica' : 'aplicas'} un descuento del ${descuento}.`
        : 'Los precios ya incluyen IVA.',
    descuentoContado: (descuento) => `Descuento por pago de contado (${descuento})`,
    mesesSinIntereses: (meses) => `${meses} meses sin intereses con tarjeta`,
    ultimoPago: (meses, monto) => `El último pago de ${meses} meses es de ${monto}.`,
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
