//! Cotización: ajustes que dan forma a la hoja y reglas de precio con
//! meses sin intereses (precio cargado + descuento de contado).
//!
//! Regla de negocio: la hoja muestra UN precio que ya trae cargada la
//! comisión del proveedor de pagos para el plazo más largo activo
//! (`c = tasa mensual × plazo`). A meses se paga ese precio en partes
//! iguales, sin intereses; de contado se descuenta ese mismo `c` y queda el
//! precio base (el que sale de Ganancias: costo + ganancia + IVA).
//!
//! Para que el descuento regrese EXACTO al precio base, el precio se carga
//! DIVIDIENDO: `total = base / (1 − c)`. Sumar y restar el mismo porcentaje
//! no es reversible: +6% y −6% deja 0.36% por debajo del precio base.

use rust_decimal::Decimal;
use rust_decimal::RoundingStrategy;
use serde::{Deserialize, Serialize};

/// Trato al cliente en los textos de la hoja.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trato {
    Tu,
    Usted,
}

impl Default for Trato {
    fn default() -> Self {
        Trato::Tu
    }
}

/// A qué tipo de cotización de ensamble se aplica el redondeo a la centena
/// superior cuando está activo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlcanceRedondeo {
    Preensambles,
    Personalizados,
    Ambos,
}

impl Default for AlcanceRedondeo {
    fn default() -> Self {
        AlcanceRedondeo::Ambos
    }
}

/// Plazos que la interfaz ofrece para meses sin intereses. Los activos
/// (`QuoteSettings::meses`) son un subconjunto: 3 y 6 vienen encendidos y
/// 9, 12 y 18 apagados, listos para activarse.
pub const MESES_DISPONIBLES: [u32; 5] = [3, 6, 9, 12, 18];

/// Datos fiscales de fábrica: la hoja funciona desde la primera corrida.
const DEFAULT_RAZON_SOCIAL: &str =
    "Distribuidora, Comercializadora y Fabricante de Hardware y Software Nykniu";
const DEFAULT_RFC: &str = "DCF260701TR0";

// Llaves de la tabla `settings` (una por campo).
pub const KEY_TASA: &str = "quote_tasa_mensual";
pub const KEY_MESES: &str = "quote_meses";
pub const KEY_TRATO: &str = "quote_trato";
pub const KEY_RAZON_SOCIAL: &str = "empresa_razon_social";
pub const KEY_RFC: &str = "empresa_rfc";
pub const KEY_ATIENDE: &str = "empresa_atiende";
pub const KEY_REDONDEAR_CENTENA: &str = "quote_redondear_centena";
pub const KEY_REDONDEAR_ALCANCE: &str = "quote_redondear_alcance";

/// Ajustes de la cotización (tabla `settings`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuoteSettings {
    /// Comisión mensual del proveedor de pagos, en porcentaje (1.0 = 1%).
    pub tasa_mensual: Decimal,
    /// Plazos activos de meses sin intereses, de menor a mayor y sin repetir.
    pub meses: Vec<u32>,
    pub trato: Trato,
    pub razon_social: String,
    pub rfc: String,
    /// Quién atiende por defecto en las cotizaciones individuales (vacío =
    /// sin valor; se captura en la hoja).
    #[serde(default)]
    pub attended_by: String,
    /// Redondea el precio final cargado (con MSI) hacia arriba a la centena
    /// superior (ej. 9,056 → 9,100; 8,010 → 8,100).
    #[serde(default)]
    pub redondear_centena: bool,
    /// Tipo de cotización de ensamble al que aplica el redondeo a la centena
    /// superior (`preensambles`, `personalizados` o `ambos`).
    #[serde(default)]
    pub redondear_alcance: AlcanceRedondeo,
}

impl Default for QuoteSettings {
    fn default() -> Self {
        Self {
            tasa_mensual: Decimal::ONE,
            meses: vec![3, 6],
            trato: Trato::Tu,
            razon_social: DEFAULT_RAZON_SOCIAL.to_string(),
            rfc: DEFAULT_RFC.to_string(),
            attended_by: String::new(),
            redondear_centena: false,
            redondear_alcance: AlcanceRedondeo::Ambos,
        }
    }
}

/// Redondeo comercial a 2 decimales (mitad hacia fuera de cero), el mismo
/// de `cost.rs` y `profit.rs`.
fn round2(d: Decimal) -> Decimal {
    d.round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero)
}

/// Redondea hacia arriba a la centena superior (múltiplo de 100):
/// 9056 → 9100.00, 8010 → 8100.00, 8000.01 → 8100.00, 8000.00 → 8000.00.
/// Montos menores o iguales a cero devuelven 0.00.
pub fn ceil_centena(d: Decimal) -> Decimal {
    if d <= Decimal::ZERO {
        return round2(Decimal::ZERO);
    }
    let cien = Decimal::from(100_u32);
    round2((d / cien).ceil() * cien)
}

/// Plazos tal como se guardan: `3,6`.
pub fn fmt_meses(meses: &[u32]) -> String {
    meses
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

/// Lee los plazos guardados; lo ilegible se ignora. Sale ordenado y sin
/// repetir.
pub fn parse_meses(s: &str) -> Vec<u32> {
    let mut meses: Vec<u32> = s
        .split(',')
        .filter_map(|p| p.trim().parse::<u32>().ok())
        .filter(|&n| n > 0)
        .collect();
    meses.sort_unstable();
    meses.dedup();
    meses
}

impl QuoteSettings {
    /// Ajustes guardados en `settings`: cada llave ausente o ilegible cae en
    /// su valor de fábrica.
    pub fn load(get: impl Fn(&str) -> Option<String>) -> Self {
        let d = Self::default();
        Self {
            tasa_mensual: get(KEY_TASA)
                .and_then(|v| Decimal::from_str_exact(v.trim()).ok())
                // El 0 se conserva: sin comisión mensual es un dato válido.
                .filter(|t| *t >= Decimal::ZERO)
                .unwrap_or(d.tasa_mensual),
            meses: match get(KEY_MESES) {
                // Existe y está vacía: meses sin intereses APAGADOS a
                // propósito (decisión A); no se confunde con la fábrica.
                Some(v) if v.trim().is_empty() => Vec::new(),
                // Existe con datos: se leen; si no trae ningún número
                // (dato corrupto), regresan los de fábrica.
                Some(v) => {
                    let m = parse_meses(&v);
                    if m.is_empty() { d.meses } else { m }
                }
                // Nunca se guardó: los de fábrica.
                None => d.meses,
            },
            trato: get(KEY_TRATO)
                .and_then(|v| {
                    serde_json::from_value(serde_json::Value::String(v.trim().to_string())).ok()
                })
                .unwrap_or(d.trato),
            razon_social: get(KEY_RAZON_SOCIAL)
                .map(|v| v.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or(d.razon_social),
            rfc: get(KEY_RFC)
                .map(|v| v.trim().to_uppercase())
                .filter(|s| !s.is_empty())
                .unwrap_or(d.rfc),
            attended_by: get(KEY_ATIENDE)
                .map(|v| v.trim().to_string())
                .unwrap_or(d.attended_by),
            redondear_centena: get(KEY_REDONDEAR_CENTENA)
                .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "true" | "1" | "si"))
                .unwrap_or(d.redondear_centena),
            redondear_alcance: get(KEY_REDONDEAR_ALCANCE)
                .and_then(|v| {
                    serde_json::from_value(serde_json::Value::String(
                        v.trim().to_ascii_lowercase(),
                    ))
                    .ok()
                })
                .unwrap_or(d.redondear_alcance),
        }
    }

    /// Pares (llave, valor) para guardar. `validate` debe haber pasado.
    pub fn to_settings(&self) -> [(&'static str, String); 8] {
        [
            (KEY_TASA, self.tasa_mensual.to_string()),
            (KEY_MESES, fmt_meses(&self.meses)),
            (
                KEY_TRATO,
                serde_json::to_value(self.trato)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_string))
                    .unwrap_or_default(),
            ),
            (KEY_RAZON_SOCIAL, self.razon_social.trim().to_string()),
            (KEY_RFC, self.rfc.trim().to_uppercase()),
            (KEY_ATIENDE, self.attended_by.trim().to_string()),
            (
                KEY_REDONDEAR_CENTENA,
                if self.redondear_centena { "true" } else { "false" }.to_string(),
            ),
            (
                KEY_REDONDEAR_ALCANCE,
                serde_json::to_value(self.redondear_alcance)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_string))
                    .unwrap_or_else(|| "ambos".to_string()),
            ),
        ]
    }

    /// Indica si el redondeo a la centena superior aplica a una cotización
    /// de ensamble del tipo dado.
    pub fn aplica_redondeo(&self, quote_type: super::assembly::QuoteType) -> bool {
        if !self.redondear_centena {
            return false;
        }
        match self.redondear_alcance {
            AlcanceRedondeo::Ambos => true,
            AlcanceRedondeo::Preensambles => quote_type == super::assembly::QuoteType::Preensamble,
            AlcanceRedondeo::Personalizados => {
                quote_type == super::assembly::QuoteType::Personalizado
            }
        }
    }

    /// Plazos ordenados y sin repetir, y texto sin espacios sobrantes.
    pub fn normalized(&self) -> Self {
        Self {
            meses: self.plazos(),
            razon_social: self.razon_social.trim().to_string(),
            rfc: self.rfc.trim().to_uppercase(),
            attended_by: self.attended_by.trim().to_string(),
            ..self.clone()
        }
    }

    /// Reglas de captura de Ajustes.
    pub fn validate(&self) -> Result<(), String> {
        if self.tasa_mensual < Decimal::ZERO || self.tasa_mensual > Decimal::from(20_u32) {
            return Err("La comisión mensual debe estar entre 0 y 20%.".into());
        }
        if self.tasa_mensual.round_dp(2) != self.tasa_mensual {
            return Err("La comisión mensual admite hasta 2 decimales.".into());
        }
        let meses = self.plazos();
        // La lista vacía es válida: significa meses sin intereses apagados.
        if meses.iter().any(|&n| !(1..=48).contains(&n)) {
            return Err("Los plazos deben ir de 1 a 48 meses.".into());
        }
        // La comisión cargada (mensual × plazo más largo) no puede llegar al
        // precio completo.
        if let Some(c) = self.comision_pct() {
            if c >= Decimal::from(100_u32) {
                return Err(
                    "La comisión cargada (mensual × plazo más largo) debe ser menor al 100%."
                        .into(),
                );
            }
        }
        if self.razon_social.trim().is_empty() {
            return Err("Captura la razón social.".into());
        }
        let rfc = self.rfc.trim().to_uppercase();
        if !(12..=13).contains(&rfc.chars().count())
            || !rfc.chars().all(|c| c.is_ascii_alphanumeric())
        {
            return Err("El RFC debe tener 12 o 13 letras y números.".into());
        }
        Ok(())
    }

    /// Plazos activos tal como se usan: ordenados, sin repetir y sin ceros.
    fn plazos(&self) -> Vec<u32> {
        parse_meses(&fmt_meses(&self.meses))
    }

    /// Plazo que fija la comisión cargada: el más largo activo. `None` =
    /// sin meses sin intereses (la hoja va al precio base).
    pub fn plazo_referencia(&self) -> Option<u32> {
        self.plazos().pop()
    }

    /// Comisión que se carga al precio (y se descuenta de contado), en
    /// porcentaje: tasa mensual × plazo de referencia.
    pub fn comision_pct(&self) -> Option<Decimal> {
        self.plazo_referencia()
            .map(|n| self.tasa_mensual * Decimal::from(n))
    }
}

/// Pagos iguales de un plazo sin intereses.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PagoMsi {
    pub meses: u32,
    /// Pago mensual (los primeros `meses − 1`).
    pub pago: Decimal,
    /// Solo si difiere del pago mensual: absorbe el residuo de centavos.
    pub ultimo_pago: Option<Decimal>,
    /// Suma de los pagos: siempre el total de la hoja.
    pub total: Decimal,
}

/// Precio de la hoja con la comisión cargada y su plan de pagos.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PrecioLista {
    /// Comisión cargada, en porcentaje; es también el descuento de contado.
    pub comision_pct: Decimal,
    /// Recargo implícito sobre el precio base, en porcentaje: c / (1 − c).
    pub recargo_pct: Decimal,
    /// Plazo que fija la comisión cargada. `None` = sin meses sin
    /// intereses: la hoja va al precio base, en un solo pago.
    pub plazo_referencia: Option<u32>,
    /// Precio cargado de cada renglón, en el mismo orden que los base.
    pub lineas: Vec<Decimal>,
    /// Precio de contado de cada renglón (suma exacta = `total_contado`).
    pub lineas_contado: Vec<Decimal>,
    /// Suma de los renglones base de Ganancias (antes de redondeo).
    pub total_base: Decimal,
    /// Total a pagar de contado (igual a `total_base` sin redondeo; con
    /// redondeo es `total_lista - descuento` al porcentaje exacto).
    pub total_contado: Decimal,
    /// Subtotal del total de contado (sin IVA), calculado en el dominio.
    pub subtotal_contado: Decimal,
    /// IVA del total de contado, calculado en el dominio.
    pub iva_contado: Decimal,
    /// Suma de los renglones cargados: el precio que va en la hoja.
    pub total_lista: Decimal,
    /// Subtotal del total de la hoja (sin IVA), calculado en el dominio.
    pub subtotal_lista: Decimal,
    /// IVA del total de la hoja, calculado en el dominio.
    pub iva_lista: Decimal,
    /// Ajuste añadido por el redondeo a la centena superior (0.00 si está
    /// apagado o si ya era múltiplo exacto de 100).
    pub ajuste_redondeo: Decimal,
    /// Descuento por pago de contado: `total_lista - total_contado`.
    pub descuento: Decimal,
    /// Un plan por plazo activo, de menor a mayor.
    pub pagos: Vec<PagoMsi>,
}

/// Carga cada renglón con la comisión y arma el plan de pagos.
///
/// Cada renglón se redondea a centavos por separado y el total de la hoja es
/// la suma de esos renglones: así la columna «Costo con IVA» siempre suma el
/// total. El descuento es la diferencia con el precio base, así el total de
/// contado regresa al centavo a lo que sale de Ganancias.
/// Escala cada renglón por `factor_num / factor_den` redondeando a centavos
/// y absorbe el residuo en el ÚLTIMO renglón con precio > 0, para que la
/// suma cierre exactamente en `objetivo`. Los renglones en 0.00 (piezas
/// «Incluido») se quedan en 0.00.
fn escalar_lineas(
    origen: &[Decimal],
    factor_num: Decimal,
    factor_den: Decimal,
    objetivo: Decimal,
) -> Vec<Decimal> {
    let mut out: Vec<Decimal> = origen
        .iter()
        .map(|&v| {
            if v > Decimal::ZERO {
                round2(v * factor_num / factor_den)
            } else {
                Decimal::ZERO
            }
        })
        .collect();
    let suma: Decimal = out.iter().copied().sum();
    let residuo = round2(objetivo - suma);
    if residuo != Decimal::ZERO {
        if let Some(pos) = origen.iter().rposition(|&v| v > Decimal::ZERO) {
            out[pos] = round2(out[pos] + residuo);
        }
    }
    out
}

/// Carga cada renglón con la comisión y arma el plan de pagos.
///
/// Cada renglón se redondea a centavos por separado y el total de la hoja es
/// la suma de esos renglones: así la columna «Costo con IVA» siempre suma el
/// total. Con `redondear_centena` activo, el total cargado sube al múltiplo
/// de 100 superior (prorrateado entre renglones) y el descuento de contado
/// mantiene el porcentaje exacto sobre ese total; sin redondeo, el descuento
/// regresa EXACTO al precio base porque el precio se carga DIVIDIENDO
/// (`total = base / (1 − c)`): sumar y restar el mismo porcentaje no es
/// reversible (+6% y −6% deja 0.36% por debajo).
pub fn precio_lista(
    lineas_base: &[Decimal],
    settings: &QuoteSettings,
) -> Result<PrecioLista, String> {
    precio_lista_con_redondeo(lineas_base, settings, settings.redondear_centena)
}

/// Variante con la bandera de redondeo EXPLÍCITA: el llamador decide según
/// el tipo de cotización (`aplica_redondeo`) o la fuerza fuera (ventas
/// individuales no se redondean a la centena).
pub fn precio_lista_con_redondeo(
    lineas_base: &[Decimal],
    settings: &QuoteSettings,
    redondear: bool,
) -> Result<PrecioLista, String> {
    let cien = Decimal::from(100_u32);
    // Plazos ordenados y sin repetir: los que realmente salen en la hoja.
    let meses = settings.plazos();
    // Sin plazos activos no hay meses sin intereses: comisión 0 y la hoja
    // va al precio base (decisión B). El redondeo es «del precio final con
    // MSI»: sin meses tampoco aplica.
    let plazo = settings.plazo_referencia();
    let comision = settings.comision_pct().unwrap_or(Decimal::ZERO);
    if comision >= cien {
        return Err("La comisión cargada debe ser menor al 100%.".into());
    }
    let sin_comision = cien - comision;
    let redondeo_efectivo = redondear && !meses.is_empty();

    // Dividir para cargar: descontando el mismo porcentaje se regresa al
    // precio base. Se multiplica antes de dividir para no perder dígitos.
    let lineas_brutas: Vec<Decimal> = lineas_base
        .iter()
        .map(|l| round2(l * cien / sin_comision))
        .collect();
    let total_base = lineas_base.iter().copied().sum();
    let total_bruto = lineas_brutas.iter().copied().sum();

    // Con redondeo a la centena el total sube al múltiplo de 100 superior y
    // el ajuste se prorratea entre los renglones; el descuento de contado
    // conserva el porcentaje exacto sobre el total redondeado.
    let (lineas, total_lista, ajuste_redondeo, descuento, total_contado, lineas_contado) =
        if redondeo_efectivo && total_bruto > Decimal::ZERO {
            let total_lista = ceil_centena(total_bruto);
            let ajuste_redondeo = round2(total_lista - total_bruto);
            let lineas = if ajuste_redondeo == Decimal::ZERO {
                lineas_brutas
            } else {
                escalar_lineas(&lineas_brutas, total_lista, total_bruto, total_lista)
            };
            let descuento = round2(total_lista * comision / cien);
            let total_contado = round2(total_lista - descuento);
            let lineas_contado = if comision == Decimal::ZERO {
                lineas.clone()
            } else {
                escalar_lineas(&lineas, sin_comision, cien, total_contado)
            };
            (lineas, total_lista, ajuste_redondeo, descuento, total_contado, lineas_contado)
        } else {
            // Sin redondeo: el descuento regresa exacto al precio base.
            let descuento = round2(total_bruto - total_base);
            (lineas_brutas, total_bruto, Decimal::ZERO, descuento, total_base, lineas_base.to_vec())
        };

    let pagos = meses
        .iter()
        .map(|&n| {
            let pago = round2(total_lista / Decimal::from(n));
            let ultimo = total_lista - pago * Decimal::from(n - 1);
            PagoMsi {
                meses: n,
                pago,
                ultimo_pago: if ultimo == pago { None } else { Some(ultimo) },
                total: total_lista,
            }
        })
        .collect();

    // El desglose de IVA lo calcula el dominio; la hoja solo lo muestra.
    let desglose_lista = super::profit::desglose_iva(total_lista);
    let desglose_contado = super::profit::desglose_iva(total_contado);
    Ok(PrecioLista {
        comision_pct: comision,
        recargo_pct: comision / sin_comision * cien,
        plazo_referencia: plazo,
        lineas,
        lineas_contado,
        total_base,
        total_contado,
        subtotal_contado: desglose_contado.subtotal,
        iva_contado: desglose_contado.iva,
        total_lista,
        subtotal_lista: desglose_lista.subtotal,
        iva_lista: desglose_lista.iva,
        ajuste_redondeo,
        descuento,
        pagos,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    fn d(valores: &[&str]) -> Vec<Decimal> {
        valores.iter().map(|s| s.parse().unwrap()).collect()
    }

    #[test]
    fn ejemplo_del_documento() {
        let p = precio_lista(&[dec!(16472.10)], &QuoteSettings::default()).unwrap();
        assert_eq!(p.comision_pct, dec!(6));
        assert_eq!(round2(p.recargo_pct), dec!(6.38));
        assert_eq!(p.plazo_referencia, Some(6));
        assert_eq!(p.total_base, dec!(16472.10));
        assert_eq!(p.total_lista, dec!(17523.51));
        assert_eq!(p.descuento, dec!(1051.41));

        let tres = &p.pagos[0];
        assert_eq!(
            (tres.meses, tres.pago, tres.ultimo_pago),
            (3, dec!(5841.17), None)
        );
        let seis = &p.pagos[1];
        assert_eq!(
            (seis.meses, seis.pago, seis.ultimo_pago),
            (6, dec!(2920.59), Some(dec!(2920.56)))
        );
    }

    #[test]
    fn cada_renglon_se_carga_por_separado() {
        // El equipo de la maqueta: la suma de los renglones cargados da el
        // mismo total que cargar el precio base de una sola vez.
        let base = d(&[
            "2850.00", "2190.00", "1150.00", "1299.00", "1180.10", "979.90", "520.00", "6303.10",
        ]);
        let p = precio_lista(&base, &QuoteSettings::default()).unwrap();
        assert_eq!(
            p.lineas,
            d(&[
                "3031.91", "2329.79", "1223.40", "1381.91", "1255.43", "1042.45", "553.19",
                "6705.43"
            ])
        );
        assert_eq!(p.total_base, dec!(16472.10));
        assert_eq!(p.total_lista, dec!(17523.51));
        assert_eq!(p.descuento, dec!(1051.41));
    }

    #[test]
    fn los_pagos_suman_el_total_y_el_descuento_regresa_a_la_base() {
        let casos = [
            vec![dec!(100.00)],
            vec![dec!(99.99)],
            vec![dec!(0.01)],
            vec![dec!(12345.67), dec!(0.99)],
            d(&["3200.00"]),
            d(&["10000.00"]),
        ];
        let plazos = [
            vec![3, 6],
            vec![9],
            MESES_DISPONIBLES.to_vec(),
            vec![7, 2, 18, 2],
            vec![1],
        ];
        for base in &casos {
            for meses in &plazos {
                let s = QuoteSettings {
                    meses: meses.clone(),
                    ..QuoteSettings::default()
                };
                let p = precio_lista(base, &s).unwrap();
                assert_eq!(p.total_base, base.iter().copied().sum::<Decimal>());
                assert_eq!(p.total_lista - p.descuento, p.total_base);
                for pago in &p.pagos {
                    let ultimo = pago.ultimo_pago.unwrap_or(pago.pago);
                    assert_eq!(
                        pago.pago * Decimal::from(pago.meses - 1) + ultimo,
                        p.total_lista,
                        "plazo de {} meses con base {:?}",
                        pago.meses,
                        base
                    );
                }
                // Un plan por plazo, de menor a mayor y sin repetir.
                let esperados = parse_meses(&fmt_meses(meses));
                let obtenidos: Vec<u32> = p.pagos.iter().map(|x| x.meses).collect();
                assert_eq!(obtenidos, esperados);
            }
        }
    }

    #[test]
    fn el_recargo_es_la_comision_sobre_uno_menos_la_comision() {
        // 3% → +3.09% · 6% → +6.38% · 9% → +9.89% · 12% → +13.64% · 18% → +21.95%
        for (meses, recargo) in [
            (3, "3.09"),
            (6, "6.38"),
            (9, "9.89"),
            (12, "13.64"),
            (18, "21.95"),
        ] {
            let s = QuoteSettings {
                meses: vec![meses],
                ..QuoteSettings::default()
            };
            let p = precio_lista(&[dec!(100.00)], &s).unwrap();
            assert_eq!(p.comision_pct, Decimal::from(meses));
            assert_eq!(round2(p.recargo_pct), recargo.parse::<Decimal>().unwrap());
        }
    }

    #[test]
    fn el_plazo_mas_largo_activo_define_la_comision() {
        let s = QuoteSettings {
            meses: vec![3, 18],
            ..QuoteSettings::default()
        };
        assert_eq!(s.plazo_referencia(), Some(18));
        assert_eq!(
            precio_lista(&[dec!(100.00)], &s).unwrap().comision_pct,
            dec!(18)
        );
    }

    #[test]
    fn sumar_y_descontar_el_mismo_porcentaje_no_regresa_a_la_base() {
        let base = dec!(16472.10);
        // El camino equivocado: +6% y −6% deja 59.30 por debajo del precio base.
        let sumado = round2(base * dec!(1.06));
        assert_eq!(round2(sumado * dec!(0.94)), dec!(16412.80));
        // El camino de la regla: dividir para cargar y descontar el 6%.
        let p = precio_lista(&[base], &QuoteSettings::default()).unwrap();
        assert_eq!(p.total_lista - round2(p.total_lista * dec!(0.06)), base);
    }

    #[test]
    fn el_redondeo_es_mitad_hacia_fuera_de_cero() {
        // Con redondeo bancario estos darían 0.12, 0.14 y −0.12.
        assert_eq!(round2(dec!(0.125)), dec!(0.13));
        assert_eq!(round2(dec!(0.145)), dec!(0.15));
        assert_eq!(round2(dec!(-0.125)), dec!(-0.13));
    }

    #[test]
    fn ceil_centena_casos_borde() {
        assert_eq!(ceil_centena(dec!(9056)), dec!(9100.00));
        assert_eq!(ceil_centena(dec!(8010)), dec!(8100.00));
        assert_eq!(ceil_centena(dec!(8000.01)), dec!(8100.00));
        // Un múltiplo exacto de 100 no sube.
        assert_eq!(ceil_centena(dec!(8000.00)), dec!(8000.00));
        assert_eq!(ceil_centena(dec!(10638.30)), dec!(10700.00));
        assert_eq!(ceil_centena(dec!(0.01)), dec!(100.00));
        assert_eq!(ceil_centena(dec!(0.00)), dec!(0.00));
        assert_eq!(ceil_centena(dec!(-50)), dec!(0.00));
    }

    #[test]
    fn redondeo_centena_ejemplos_exactos() {
        // $8,512.64 de Ganancias al 6% → carga $9,056.00 → centena $9,100.00.
        let con_redondeo = QuoteSettings {
            redondear_centena: true,
            ..QuoteSettings::default()
        };
        let p = precio_lista(&[dec!(8512.64)], &con_redondeo).unwrap();
        assert_eq!(p.total_lista, dec!(9100.00));
        assert_eq!(p.ajuste_redondeo, dec!(44.00));
        // El descuento conserva el porcentaje exacto sobre el total redondeado.
        assert_eq!(p.descuento, dec!(546.00));
        assert_eq!(p.total_contado, dec!(8554.00));
        assert_eq!(p.subtotal_lista + p.iva_lista, p.total_lista);
        assert_eq!(p.subtotal_contado + p.iva_contado, p.total_contado);

        // $7,529.40 al 6% → carga $8,010.00 → centena $8,100.00.
        let p = precio_lista(&[dec!(7529.40)], &con_redondeo).unwrap();
        assert_eq!(p.total_lista, dec!(8100.00));
        assert_eq!(p.ajuste_redondeo, dec!(90.00));
        assert_eq!(p.descuento, dec!(486.00));
        assert_eq!(p.total_contado, dec!(7614.00));

        // Vista previa de Ajustes: $10,000 al 6% → carga $10,638.30 → $10,700.
        let p = precio_lista(&[dec!(10000.00)], &con_redondeo).unwrap();
        assert_eq!(p.total_lista, dec!(10700.00));
        assert_eq!(p.ajuste_redondeo, dec!(61.70));
        assert_eq!(p.descuento, dec!(642.00));
        assert_eq!(p.total_contado, dec!(10058.00));
    }

    #[test]
    fn redondeo_centena_prorratea_y_respeta_renglones_en_cero() {
        let con_redondeo = QuoteSettings {
            redondear_centena: true,
            ..QuoteSettings::default()
        };
        // Tres renglones y una pieza «Incluido» en 0.00.
        let base = d(&["4000.00", "0.00", "2512.64", "2000.00"]);
        let p = precio_lista(&base, &con_redondeo).unwrap();
        let idx_cero = 1;
        assert_eq!(p.lineas[idx_cero], Decimal::ZERO, "el «Incluido» sigue en 0");
        assert_eq!(p.lineas_contado[idx_cero], Decimal::ZERO);
        // El ajuste se prorratea: los renglones cierran el total redondeado.
        let suma_cargada: Decimal = p.lineas.iter().copied().sum();
        assert_eq!(suma_cargada, p.total_lista);
        let suma_contado: Decimal = p.lineas_contado.iter().copied().sum();
        assert_eq!(suma_contado, p.total_contado);
        // Cada plan de pagos suma el total de la hoja.
        for pago in &p.pagos {
            let ultimo = pago.ultimo_pago.unwrap_or(pago.pago);
            assert_eq!(pago.pago * Decimal::from(pago.meses - 1) + ultimo, p.total_lista);
        }
    }

    #[test]
    fn redondeo_centena_invariantes_multiples_casos() {
        let cien = dec!(100);
        // Bases: centavos, múltiplo exacto tras cargar (9400 → 10,000 bruto)
        // y un monto cualquiera; plazos variados y también tasa 0%.
        let bases = [
            vec![dec!(8512.64)],
            vec![dec!(9400.00)],
            vec![dec!(1234.56), dec!(0.99), dec!(799.01)],
        ];
        let plazos = [vec![3, 6], vec![12], vec![18]];
        for base in &bases {
            for meses in &plazos {
                let s = QuoteSettings {
                    meses: meses.clone(),
                    redondear_centena: true,
                    ..QuoteSettings::default()
                };
                let p = precio_lista(base, &s).unwrap();
                assert_eq!(
                    p.total_lista % cien,
                    Decimal::ZERO,
                    "total múltiplo de 100 con base {base:?}"
                );
                assert_eq!(p.lineas.iter().copied().sum::<Decimal>(), p.total_lista);
                assert_eq!(p.lineas_contado.iter().copied().sum::<Decimal>(), p.total_contado);
                assert_eq!(p.descuento, round2(p.total_lista * p.comision_pct / cien));
                assert_eq!(p.total_lista - p.descuento, p.total_contado);
                assert_eq!(p.subtotal_lista + p.iva_lista, p.total_lista);
                assert_eq!(p.subtotal_contado + p.iva_contado, p.total_contado);
                for pago in &p.pagos {
                    let ultimo = pago.ultimo_pago.unwrap_or(pago.pago);
                    assert_eq!(pago.pago * Decimal::from(pago.meses - 1) + ultimo, p.total_lista);
                }
            }
        }
        // Con tasa 0% no hay descuento: contado y a meses son el mismo total.
        let sin_comision = QuoteSettings {
            tasa_mensual: Decimal::ZERO,
            meses: vec![6],
            redondear_centena: true,
            ..QuoteSettings::default()
        };
        let p = precio_lista(&[dec!(9400.00)], &sin_comision).unwrap();
        assert_eq!(p.total_lista, dec!(9400.00), "9,400 ya es múltiplo: sin ajuste");
        assert_eq!(p.ajuste_redondeo, Decimal::ZERO);
        assert_eq!(p.descuento, Decimal::ZERO);
        assert_eq!(p.total_contado, p.total_lista);
        assert_eq!(p.lineas_contado, p.lineas);
    }

    /// La matriz completa: cada alcance contra cada tipo de cotización, con
    /// el interruptor encendido y apagado.
    #[test]
    fn aplica_redondeo_respeta_tipo_y_encendido() {
        use crate::domain::assembly::QuoteType;
        let base = QuoteSettings {
            redondear_centena: true,
            ..QuoteSettings::default()
        };
        let casos = [
            (AlcanceRedondeo::Preensambles, QuoteType::Preensamble, true),
            (AlcanceRedondeo::Preensambles, QuoteType::Personalizado, false),
            (AlcanceRedondeo::Personalizados, QuoteType::Preensamble, false),
            (AlcanceRedondeo::Personalizados, QuoteType::Personalizado, true),
            (AlcanceRedondeo::Ambos, QuoteType::Preensamble, true),
            (AlcanceRedondeo::Ambos, QuoteType::Personalizado, true),
        ];
        for (alcance, tipo, esperado) in casos {
            let s = QuoteSettings {
                redondear_alcance: alcance,
                ..base.clone()
            };
            assert_eq!(
                s.aplica_redondeo(tipo),
                esperado,
                "alcance {alcance:?} con tipo {tipo:?}"
            );
        }
        // Apagado: nunca redondea sin importar el alcance.
        for alcance in [
            AlcanceRedondeo::Preensambles,
            AlcanceRedondeo::Personalizados,
            AlcanceRedondeo::Ambos,
        ] {
            let s = QuoteSettings {
                redondear_centena: false,
                redondear_alcance: alcance,
                ..QuoteSettings::default()
            };
            assert!(!s.aplica_redondeo(QuoteType::Preensamble));
            assert!(!s.aplica_redondeo(QuoteType::Personalizado));
        }
    }

    /// La bandera explícita manda sobre el ajuste guardado: con el
    /// interruptor encendido, `redondear = false` da el cargado exacto.
    #[test]
    fn precio_lista_con_redondeo_respeta_bandera_explicita() {
        let encendido = QuoteSettings {
            redondear_centena: true,
            ..QuoteSettings::default()
        };
        let p = precio_lista_con_redondeo(&[dec!(8512.64)], &encendido, false).unwrap();
        assert_eq!(p.total_lista, dec!(9056.00), "cargado exacto, sin centena");
        assert_eq!(p.ajuste_redondeo, dec!(0.00));
        assert_eq!(p.total_contado, dec!(8512.64), "el contado es el precio base");

        let p = precio_lista_con_redondeo(&[dec!(8512.64)], &encendido, true).unwrap();
        assert_eq!(p.total_lista, dec!(9100.00), "con la bandera en true, centena");
    }

    #[test]
    fn validaciones_de_captura() {
        assert!(QuoteSettings::default().validate().is_ok());

        // Sin plazos la captura es válida: significa meses apagados.
        let sin_plazos = QuoteSettings {
            meses: vec![],
            ..QuoteSettings::default()
        };
        assert!(sin_plazos.validate().is_ok());

        let cara = QuoteSettings {
            tasa_mensual: dec!(20.01),
            ..QuoteSettings::default()
        };
        assert!(cara.validate().is_err());

        let demasiado_precisa = QuoteSettings {
            tasa_mensual: dec!(1.005),
            ..QuoteSettings::default()
        };
        assert!(demasiado_precisa.validate().is_err());

        let rfc_corto = QuoteSettings {
            rfc: "DCF260".into(),
            ..QuoteSettings::default()
        };
        assert!(rfc_corto.validate().is_err());
    }

    /// Sin plazos activos no hay meses sin intereses: comisión 0 y la hoja
    /// va al precio base renglón por renglón (decisión B).
    #[test]
    fn sin_meses_la_hoja_va_al_precio_base() {
        let s = QuoteSettings {
            tasa_mensual: dec!(1.7),
            meses: vec![],
            ..QuoteSettings::default()
        };
        let base = d(&["100.00", "50.50"]);
        let p = precio_lista(&base, &s).unwrap();
        assert_eq!(p.comision_pct, Decimal::ZERO);
        assert_eq!(p.recargo_pct, Decimal::ZERO);
        assert_eq!(p.lineas, base, "renglones iguales a la base");
        assert_eq!(p.lineas_contado, base);
        assert_eq!(p.total_base, dec!(150.50));
        assert_eq!(p.total_lista, dec!(150.50));
        assert_eq!(p.total_contado, dec!(150.50));
        assert_eq!(p.descuento, Decimal::ZERO);
        assert!(p.pagos.is_empty());
        assert_eq!(p.plazo_referencia, None);
    }

    /// El redondeo a la centena es «del precio final con MSI»: sin meses
    /// tampoco aplica aunque el interruptor esté encendido.
    #[test]
    fn sin_meses_el_redondeo_no_aplica() {
        let s = QuoteSettings {
            tasa_mensual: dec!(1.7),
            meses: vec![],
            redondear_centena: true,
            ..QuoteSettings::default()
        };
        let p = precio_lista(&[dec!(9056.00)], &s).unwrap();
        assert_eq!(p.total_lista, dec!(9056.00));
        assert_eq!(p.ajuste_redondeo, Decimal::ZERO);
    }

    /// La comisión mensual 0 % es un dato válido: se guarda, se lee y no
    /// hay recarga (antes el `load` la descartaba y regresaba al 1 %).
    #[test]
    fn comision_cero_se_conserva_al_guardar_y_al_cargar() {
        let s = QuoteSettings {
            tasa_mensual: Decimal::ZERO,
            meses: vec![3],
            ..QuoteSettings::default()
        };
        let pares: Vec<(String, String)> = s
            .to_settings()
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect();
        let guardada = pares.iter().find(|(k, _)| k == KEY_TASA).unwrap();
        assert_eq!(guardada.1, "0");
        let leidos = QuoteSettings::load(|k| {
            pares.iter().find(|(kk, _)| kk == k).map(|(_, v)| v.clone())
        });
        assert_eq!(leidos.tasa_mensual, Decimal::ZERO);
        assert_eq!(leidos.comision_pct(), Some(Decimal::ZERO));
    }

    /// La llave `quote_meses` distingue tres casos: ausente = fábrica,
    /// vacía = apagados a propósito, corrupta = fábrica.
    #[test]
    fn meses_vacios_se_guardan_como_apagados() {
        let s = QuoteSettings {
            meses: vec![],
            ..QuoteSettings::default()
        };
        let pares: Vec<(String, String)> = s
            .to_settings()
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect();
        let guardada = pares.iter().find(|(k, _)| k == KEY_MESES).unwrap();
        assert_eq!(guardada.1, "", "apagados se guardan como cadena vacía");

        assert_eq!(
            QuoteSettings::load(|_| None).meses,
            vec![3, 6],
            "sin llave: fábrica"
        );
        let apagados = QuoteSettings::load(|k| (k == KEY_MESES).then(|| "".to_string()));
        assert_eq!(apagados.meses, Vec::<u32>::new(), "llave vacía: apagados");
        let corrupta = QuoteSettings::load(|k| (k == KEY_MESES).then(|| "abc".to_string()));
        assert_eq!(corrupta.meses, vec![3, 6], "sin números: fábrica");
    }

    /// La comisión cargada (mensual × plazo más largo) no puede llegar o
    /// pasar del 100 %.
    #[test]
    fn comision_cargada_de_cien_o_mas_se_rechaza_al_capturar() {
        let de_mas = QuoteSettings {
            tasa_mensual: dec!(20),
            meses: vec![18],
            ..QuoteSettings::default()
        };
        assert_eq!(
            de_mas.validate().unwrap_err(),
            "La comisión cargada (mensual × plazo más largo) debe ser menor al 100%."
        );

        let ok = QuoteSettings {
            tasa_mensual: dec!(1.7),
            meses: vec![6],
            ..QuoteSettings::default()
        };
        assert!(ok.validate().is_ok());
    }

    #[test]
    fn ajustes_guardan_y_cargan() {
        // Sin nada guardado: valores de fábrica.
        assert_eq!(QuoteSettings::load(|_| None), QuoteSettings::default());

        // Guardados: se leen tal cual; plazos repetidos y fuera de orden se
        // ordenan, el RFC se guarda en mayúsculas y el texto sin espacios.
        // El alcance del redondeo viaja como texto y regresa al enum.
        for alcance in [
            AlcanceRedondeo::Preensambles,
            AlcanceRedondeo::Personalizados,
            AlcanceRedondeo::Ambos,
        ] {
            let guardados = QuoteSettings {
                tasa_mensual: dec!(1.5),
                meses: vec![18, 3, 3],
                trato: Trato::Usted,
                razon_social: "RAZON PRUEBA SA DE CV".into(),
                rfc: "pwc120228q54".into(),
                attended_by: "  Ana Torres ".into(),
                redondear_centena: true,
                redondear_alcance: alcance,
            };
            let pares: Vec<(String, String)> = guardados
                .normalized()
                .to_settings()
                .iter()
                .map(|(k, v)| (k.to_string(), v.clone()))
                .collect();
            let leidos = QuoteSettings::load(|k| {
                pares.iter().find(|(kk, _)| kk == k).map(|(_, v)| v.clone())
            });
            assert_eq!(leidos, guardados.normalized(), "alcance {alcance:?}");
            assert_eq!(leidos.redondear_alcance, alcance);
            if alcance == AlcanceRedondeo::Preensambles {
                // Las demás normalizaciones, sobre la primera vuelta.
                assert_eq!(leidos.meses, vec![3, 18]);
                assert_eq!(leidos.rfc, "PWC120228Q54");
                assert_eq!(leidos.attended_by, "Ana Torres");
            }
        }

        // Una llave ilegible cae en el valor de fábrica de ese campo; el
        // alcance ilegible o ausente cae en `ambos`.
        let mezcla = QuoteSettings::load(|k| match k {
            KEY_TASA => Some("no-es-numero".into()),
            KEY_MESES => Some("3,6".into()),
            KEY_REDONDEAR_CENTENA => Some("quizas".into()),
            KEY_REDONDEAR_ALCANCE => Some("solo-los-caros".into()),
            _ => None,
        });
        assert_eq!(mezcla, QuoteSettings::default());
        assert_eq!(
            mezcla.redondear_alcance,
            AlcanceRedondeo::Ambos,
            "alcance inválido cae en ambos"
        );
        let sin_alcance = QuoteSettings::load(|k| match k {
            KEY_REDONDEAR_CENTENA => Some("true".into()),
            _ => None,
        });
        assert!(sin_alcance.redondear_centena);
        assert_eq!(sin_alcance.redondear_alcance, AlcanceRedondeo::Ambos);
    }
}
