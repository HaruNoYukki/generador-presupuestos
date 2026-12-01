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
        }
    }
}

/// Redondeo comercial a 2 decimales (mitad hacia fuera de cero), el mismo
/// de `cost.rs` y `profit.rs`.
fn round2(d: Decimal) -> Decimal {
    d.round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero)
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
                .filter(|t| *t > Decimal::ZERO)
                .unwrap_or(d.tasa_mensual),
            meses: get(KEY_MESES)
                .map(|v| parse_meses(&v))
                .filter(|m| !m.is_empty())
                .unwrap_or(d.meses),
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
        }
    }

    /// Pares (llave, valor) para guardar. `validate` debe haber pasado.
    pub fn to_settings(&self) -> [(&'static str, String); 6] {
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
        ]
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
        if meses.is_empty() {
            return Err("Activa al menos un plazo de meses sin intereses.".into());
        }
        if meses.iter().any(|&n| !(1..=48).contains(&n)) {
            return Err("Los plazos deben ir de 1 a 48 meses.".into());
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

    /// Plazo que fija la comisión cargada: el más largo activo.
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
    /// Plazo que fija la comisión cargada.
    pub plazo_referencia: u32,
    /// Precio cargado de cada renglón, en el mismo orden que los base.
    pub lineas: Vec<Decimal>,
    /// Suma de los renglones base: el precio de contado.
    pub total_base: Decimal,
    /// Suma de los renglones cargados: el precio que va en la hoja.
    pub total_lista: Decimal,
    /// Subtotal del total de la hoja (sin IVA), calculado en el dominio.
    pub subtotal_lista: Decimal,
    /// IVA del total de la hoja, calculado en el dominio.
    pub iva_lista: Decimal,
    /// Descuento por pago de contado: total de la hoja − precio de contado.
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
pub fn precio_lista(
    lineas_base: &[Decimal],
    settings: &QuoteSettings,
) -> Result<PrecioLista, String> {
    let cien = Decimal::from(100_u32);
    // Plazos ordenados y sin repetir: los que realmente salen en la hoja.
    let meses = settings.plazos();
    let plazo = settings
        .plazo_referencia()
        .ok_or_else(|| "Activa al menos un plazo de meses sin intereses.".to_string())?;
    let comision = settings
        .comision_pct()
        .expect("con plazo de referencia hay comisión");
    if comision >= cien {
        return Err("La comisión cargada debe ser menor al 100%.".into());
    }
    let sin_comision = cien - comision;

    // Dividir para cargar: descontando el mismo porcentaje se regresa al
    // precio base. Se multiplica antes de dividir para no perder dígitos.
    let lineas: Vec<Decimal> = lineas_base
        .iter()
        .map(|l| round2(l * cien / sin_comision))
        .collect();
    let total_base = lineas_base.iter().copied().sum();
    let total_lista = lineas.iter().copied().sum();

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

    // El desglose del total lo calcula el dominio; la hoja solo lo muestra.
    let desglose = super::profit::desglose_iva(total_lista);
    Ok(PrecioLista {
        comision_pct: comision,
        recargo_pct: comision / sin_comision * cien,
        plazo_referencia: plazo,
        lineas,
        total_base,
        total_lista,
        subtotal_lista: desglose.subtotal,
        iva_lista: desglose.iva,
        descuento: total_lista - total_base,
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
        assert_eq!(p.plazo_referencia, 6);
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
    fn validaciones_de_captura() {
        assert!(QuoteSettings::default().validate().is_ok());

        let sin_plazos = QuoteSettings {
            meses: vec![],
            ..QuoteSettings::default()
        };
        assert_eq!(
            sin_plazos.validate().unwrap_err(),
            "Activa al menos un plazo de meses sin intereses."
        );
        assert!(precio_lista(&[dec!(100.00)], &sin_plazos).is_err());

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

    #[test]
    fn ajustes_guardan_y_cargan() {
        // Sin nada guardado: valores de fábrica.
        assert_eq!(QuoteSettings::load(|_| None), QuoteSettings::default());

        // Guardados: se leen tal cual; plazos repetidos y fuera de orden se
        // ordenan, el RFC se guarda en mayúsculas y el texto sin espacios.
        let guardados = QuoteSettings {
            tasa_mensual: dec!(1.5),
            meses: vec![18, 3, 3],
            trato: Trato::Usted,
            razon_social: "RAZON PRUEBA SA DE CV".into(),
            rfc: "pwc120228q54".into(),
            attended_by: "  Ana Torres ".into(),
        };
        let pares: Vec<(String, String)> = guardados
            .normalized()
            .to_settings()
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect();
        let leidos =
            QuoteSettings::load(|k| pares.iter().find(|(kk, _)| kk == k).map(|(_, v)| v.clone()));
        assert_eq!(leidos, guardados.normalized());
        assert_eq!(leidos.meses, vec![3, 18]);
        assert_eq!(leidos.rfc, "PWC120228Q54");
        assert_eq!(leidos.attended_by, "Ana Torres");

        // Una llave ilegible cae en el valor de fábrica de ese campo.
        let mezcla = QuoteSettings::load(|k| match k {
            KEY_TASA => Some("no-es-numero".into()),
            KEY_MESES => Some("3,6".into()),
            _ => None,
        });
        assert_eq!(mezcla, QuoteSettings::default());
    }
}
