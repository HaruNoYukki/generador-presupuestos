//! Módulos de la descripción final de la hoja: los bloques que van después
//! de los precios. Cada uno se apaga, se edita y sale según la variante
//! (equipo armado o productos sueltos), el trato (tú/usted) y si hay meses
//! sin intereses activos.
//!
//! Los textos de fábrica reproducen EXACTAMENTE los párrafos que la hoja
//! armaba fija (`src/views/quote_text.ts`), con marcas:
//! - `{garantia}` y `{garantia_corta}` toman el plazo de la promoción.
//! - `{solo-msi}` al inicio de línea: solo se imprime con meses activos.
//! - `{tabla}` marca dónde va la tabla de pagos (solo en «Cómo pagar»).
use std::collections::BTreeMap;
use serde::{Deserialize, Serialize};
use super::quote::Trato;

/// Llave de `settings` donde se guardan, como JSON.
pub const KEY_MODULOS: &str = "quote_modulos";
/// Módulos que no se pueden quitar, en su orden de fábrica.
pub const IDS_FIJOS: [&str; 5] = ["incluye", "pagar", "entrega", "vigencia", "garantia"];
pub const MAX_MODULOS_NUEVOS: usize = 10;

/// Las dos hojas que existían: la del equipo armado y la de productos sueltos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VarianteHoja {
    Ensamble,
    Productos,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlcanceModulo {
    Ambos,
    Equipos,
    Productos,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModuloHoja {
    pub id: String,
    pub titulo: String,
    pub activo: bool,
    pub alcance: AlcanceModulo,
    /// `true`: cada línea se imprime como viñeta.
    pub lista: bool,
    /// Textos por variante y trato; un párrafo por línea. Claves:
    /// `ensamble.tu`, `ensamble.usted`, `ensamble.usado`, `productos.tu`,
    /// `productos.usted`, `productos.usado`, `tu`, `usted`.
    #[serde(default)]
    pub textos: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModulosHoja {
    /// Promoción vigente de 2 años de garantía en equipos armados.
    #[serde(default = "default_true")]
    pub garantia_dos_anos: bool,
    pub modulos: Vec<ModuloHoja>,
}

fn default_true() -> bool {
    true
}

/// Lo que recibe la hoja: un bloque ya resuelto (sin marcas).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BloqueHoja {
    pub id: String,
    pub titulo: String,
    pub lista: bool,
    /// El bloque lleva la tabla de pagos (solo «Cómo pagar»).
    pub con_tabla: bool,
    /// Líneas antes de la tabla (todas, si no lleva).
    pub introduccion: Vec<String>,
    /// Líneas después de la tabla.
    pub cierre: Vec<String>,
}

/// Un módulo fijo con sus textos de fábrica (los mismos de la hoja fija).
fn modulo_fabrica(id: &str) -> Option<ModuloHoja> {
    let texto = |claves: &[(&str, &str)]| -> BTreeMap<String, String> {
        claves
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    };
    let m = |titulo: &str, alcance: AlcanceModulo, lista: bool, textos: BTreeMap<String, String>| {
        ModuloHoja {
            id: id.to_string(),
            titulo: titulo.to_string(),
            activo: true,
            alcance,
            lista,
            textos,
        }
    };
    match id {
        "incluye" => Some(m(
            "Qué incluye",
            AlcanceModulo::Equipos,
            true,
            texto(&[
                (
                    "ensamble.tu",
                    "Ensamble y acomodo de cables\n\
                     Instalación y actualización de Windows 11 Pro\n\
                     Pruebas de estrés y temperatura antes de enviar\n\
                     Empaque con protección para envío\n\
                     Envío gratis a todo México con número de guía para rastrearlo\n\
                     Factura a tu nombre\n\
                     {garantia_corta} de garantía por escrito",
                ),
                (
                    "ensamble.usted",
                    "Ensamble y acomodo de cables\n\
                     Instalación y actualización de Windows 11 Pro\n\
                     Pruebas de estrés y temperatura antes de enviar\n\
                     Empaque con protección para envío\n\
                     Envío gratis a todo México con número de guía para rastrearlo\n\
                     Factura a su nombre\n\
                     {garantia_corta} de garantía por escrito",
                ),
            ]),
        )),
        "pagar" => Some(m(
            "Cómo pagar",
            AlcanceModulo::Ambos,
            false,
            texto(&[
                (
                    "tu",
                    "El pago es completo al ordenar: con él compramos tus piezas y reservamos el precio.\n\
                     Transferencia, efectivo en OXXO o tarjeta por enlace de pago.\n\
                     {solo-msi}Con tarjeta también puedes pagar a meses:\n\
                     {tabla}\n\
                     {solo-msi}A meses el total es el mismo: no pagas intereses.",
                ),
                (
                    "usted",
                    "El pago es completo al ordenar: con él compramos sus piezas y reservamos el precio.\n\
                     Transferencia, efectivo en OXXO o tarjeta por enlace de pago.\n\
                     {solo-msi}Con tarjeta también puede pagar a meses:\n\
                     {tabla}\n\
                     {solo-msi}A meses el total es el mismo: no paga intereses.",
                ),
            ]),
        )),
        "entrega" => Some(m(
            "Tiempo de entrega",
            AlcanceModulo::Equipos,
            true,
            texto(&[
                (
                    "ensamble.tu",
                    "Armado: 2 días hábiles a partir de tu pago.\n\
                     Envío: 5 días hábiles más, con número de guía para rastrearlo.\n\
                     Te enviamos fotos de la compra de tus piezas y del armado.",
                ),
                (
                    "ensamble.usted",
                    "Armado: 2 días hábiles a partir de su pago.\n\
                     Envío: 5 días hábiles más, con número de guía para rastrearlo.\n\
                     Le enviamos fotos de la compra de sus piezas y del armado.",
                ),
            ]),
        )),
        "vigencia" => Some(m(
            "Vigencia",
            AlcanceModulo::Ambos,
            false,
            texto(&[
                (
                    "tu",
                    "Los precios se mantienen fijos durante los 15 días naturales de vigencia.\n\
                     Las piezas están sujetas a la existencia de nuestros proveedores.",
                ),
                (
                    "usted",
                    "Los precios se mantienen fijos durante los 15 días naturales de vigencia.\n\
                     Las piezas están sujetas a la existencia de nuestros proveedores.",
                ),
            ]),
        )),
        "garantia" => Some(m(
            "Garantía",
            AlcanceModulo::Ambos,
            false,
            texto(&[
                (
                    "ensamble.tu",
                    "Tu equipo está cubierto por {garantia} de garantía por Nykniu sobre el ensamble, \
                     además de la garantía del fabricante de cada componente. No cubre daños físicos, \
                     software no original, malware ni ransomware. Para un reclamo se necesita la nota \
                     o factura y se hace una revisión previa.",
                ),
                (
                    "ensamble.usted",
                    "Su equipo está cubierto por {garantia} de garantía por Nykniu sobre el ensamble, \
                     además de la garantía del fabricante de cada componente. No cubre daños físicos, \
                     software no original, malware ni ransomware. Para un reclamo se necesita la nota \
                     o factura y se hace una revisión previa.",
                ),
                (
                    "ensamble.usado",
                    "Las piezas marcadas como usadas o reacondicionadas tienen 6 meses de garantía \
                     sobre esa pieza; el resto del equipo conserva sus {garantia_corta}.",
                ),
                (
                    "productos.tu",
                    "Tus productos están cubiertos por 365 días naturales de garantía por Nykniu, \
                     además de la garantía del fabricante de cada uno. No cubre daños físicos, \
                     software no original, malware ni ransomware. Para un reclamo se necesita la nota \
                     o factura y se hace una revisión previa.",
                ),
                (
                    "productos.usted",
                    "Sus productos están cubiertos por 365 días naturales de garantía por Nykniu, \
                     además de la garantía del fabricante de cada uno. No cubre daños físicos, \
                     software no original, malware ni ransomware. Para un reclamo se necesita la nota \
                     o factura y se hace una revisión previa.",
                ),
                (
                    "productos.usado",
                    "Las piezas marcadas como usadas o reacondicionadas tienen 6 meses de garantía \
                     sobre esa pieza; el resto conserva sus 365 días.",
                ),
            ]),
        )),
        _ => None,
    }
}

impl ModulosHoja {
    /// Los cinco módulos de fábrica con la promoción de 2 años encendida.
    pub fn por_defecto() -> Self {
        Self {
            garantia_dos_anos: true,
            modulos: IDS_FIJOS
                .iter()
                .map(|id| modulo_fabrica(id).expect("id fijo conocido"))
                .collect(),
        }
    }

    /// Lee la llave `KEY_MODULOS`; si falta o no se puede leer, devuelve
    /// `por_defecto()`.
    pub fn load(get: impl Fn(&str) -> Option<String>) -> Self {
        get(KEY_MODULOS)
            .and_then(|v| serde_json::from_str::<ModulosHoja>(&v).ok())
            .map(|m| m.normalizada())
            .unwrap_or_else(Self::por_defecto)
    }

    /// El JSON que se guarda en `settings`.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| Self::por_defecto().to_json())
    }

    /// Recorta espacios; si falta algún fijo lo agrega con sus textos de
    /// fábrica; a los fijos les restituye su alcance y su formato (decisión
    /// G); los fijos van primero y en su orden, los demás después (H).
    pub fn normalizada(&self) -> Self {
        let mut modulos: Vec<ModuloHoja> = IDS_FIJOS
            .iter()
            .map(|id| {
                let fabrica = modulo_fabrica(id).expect("id fijo conocido");
                match self.modulos.iter().find(|m| m.id == *id) {
                    Some(m) => {
                        let mut m = m.clone();
                        m.titulo = m.titulo.trim().to_string();
                        // Alcance y formato de los fijos: atados a la hoja.
                        m.alcance = fabrica.alcance;
                        m.lista = fabrica.lista;
                        m
                    }
                    None => fabrica,
                }
            })
            .collect();
        for m in &self.modulos {
            if IDS_FIJOS.contains(&m.id.as_str()) {
                continue;
            }
            let mut m = m.clone();
            m.titulo = m.titulo.trim().to_string();
            modulos.push(m);
        }
        Self {
            garantia_dos_anos: self.garantia_dos_anos,
            modulos,
        }
    }

    /// Reglas de captura de los módulos (mensajes para Ajustes).
    pub fn validar(&self) -> Result<(), String> {
        let mut propios = 0usize;
        for m in &self.modulos {
            if m.titulo.trim().is_empty() {
                return Err("Escribe el título del módulo.".into());
            }
            if m.titulo.chars().count() > 60 {
                return Err("El título del módulo admite hasta 60 caracteres.".into());
            }
            let es_fijo = IDS_FIJOS.contains(&m.id.as_str());
            let mut hay_texto = false;
            for texto in m.textos.values() {
                let lineas: Vec<&str> = texto.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
                if texto.chars().count() > 2_000
                    || lineas.len() > 30
                    || lineas.iter().any(|l| l.chars().count() > 400)
                {
                    return Err("Un módulo admite hasta 30 líneas de 400 caracteres.".into());
                }
                if !es_fijo && lineas.iter().any(|l| l.contains("{tabla}")) {
                    return Err("La tabla de pagos ({tabla}) solo puede ir en «Cómo pagar».".into());
                }
                if !lineas.is_empty() {
                    hay_texto = true;
                }
            }
            // A los fijos se les puede quitar todo el texto: la hoja los
            // imprime vacíos. A los propios no: sobran.
            if !es_fijo {
                propios += 1;
                if !hay_texto {
                    return Err(format!(
                        "El módulo «{}» no tiene texto: escribe al menos uno o quítalo.",
                        m.titulo
                    ));
                }
            }
        }
        if propios > MAX_MODULOS_NUEVOS {
            return Err("No se pueden agregar más de 10 módulos.".into());
        }
        let mut vistos: std::collections::HashSet<&str> = std::collections::HashSet::new();
        for m in &self.modulos {
            let valido = !m.id.is_empty()
                && m.id.chars().count() <= 40
                && m.id
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
            if !valido {
                return Err(
                    "El identificador del módulo debe tener entre 1 y 40 letras minúsculas, números o guiones."
                        .into(),
                );
            }
            if !vistos.insert(m.id.as_str()) {
                return Err("Hay dos módulos con el mismo identificador.".into());
            }
        }
        Ok(())
    }

    /// Resuelve qué se imprime: bloques ya sin marcas, en orden.
    ///
    /// Para cada módulo activo y dentro del alcance de la variante: el texto
    /// se busca en `"{variante}.{trato}"` y luego en `"{trato}"`; `{tabla}`
    /// parte el texto (la primera gana); las líneas `{solo-msi}` solo salen
    /// con meses activos; `{garantia}` y `{garantia_corta}` toman el plazo de
    /// la promoción según la variante; el texto `"{variante}.usado"` (si
    /// existe) se agrega al final de `cierre` solo cuando hay piezas usadas.
    pub fn bloques(
        &self,
        variante: VarianteHoja,
        trato: Trato,
        con_msi: bool,
        hay_usado: bool,
    ) -> Vec<BloqueHoja> {
        let variante_key = match variante {
            VarianteHoja::Ensamble => "ensamble",
            VarianteHoja::Productos => "productos",
        };
        let trato_key = match trato {
            Trato::Tu => "tu",
            Trato::Usted => "usted",
        };
        let (garantia, garantia_corta) = match variante {
            VarianteHoja::Ensamble => {
                if self.garantia_dos_anos {
                    ("2 años (730 días naturales)", "2 años")
                } else {
                    ("1 año (365 días naturales)", "1 año")
                }
            }
            VarianteHoja::Productos => ("365 días naturales", "365 días"),
        };
        let en_alcance = |alcance: AlcanceModulo| match alcance {
            AlcanceModulo::Ambos => true,
            AlcanceModulo::Equipos => variante == VarianteHoja::Ensamble,
            AlcanceModulo::Productos => variante == VarianteHoja::Productos,
        };
        let sustituir = |linea: &str| {
            linea
                .replace("{garantia_corta}", garantia_corta)
                .replace("{garantia}", garantia)
        };
        // Convierte un texto en líneas limpias: recortadas, sin vacías, sin
        // `{solo-msi}` cuando no hay meses (reglas 3 y 5).
        let lineas_limpias = |texto: &str| -> Vec<Option<String>> {
            texto
                .lines()
                .map(|l| {
                    let l = l.trim();
                    if l.is_empty() {
                        return None;
                    }
                    if let Some(resto) = l.strip_prefix("{solo-msi}") {
                        if !con_msi {
                            return None;
                        }
                        return Some(sustituir(resto));
                    }
                    Some(sustituir(l))
                })
                .collect()
        };

        let mut out: Vec<BloqueHoja> = Vec::new();
        for m in &self.modulos {
            if !m.activo || !en_alcance(m.alcance) {
                continue;
            }
            // Regla 2: `"{variante}.{trato}"` y luego `"{trato}"`.
            let texto = m
                .textos
                .get(&format!("{variante_key}.{trato_key}"))
                .or_else(|| m.textos.get(trato_key));
            let Some(texto) = texto else { continue };

            let mut introduccion: Vec<String> = Vec::new();
            let mut cierre: Vec<String> = Vec::new();
            let mut con_tabla = false;
            for linea in lineas_limpias(texto) {
                let Some(linea) = linea else { continue };
                // Regla 4: la primera `{tabla}` parte el texto; las demás
                // se descartan.
                if linea == "{tabla}" {
                    if !con_tabla {
                        con_tabla = true;
                    }
                    continue;
                }
                if con_tabla {
                    cierre.push(linea);
                } else {
                    introduccion.push(linea);
                }
            }
            // Regla 7: el aviso de piezas usadas, al final del cierre.
            if hay_usado {
                if let Some(usado) = m.textos.get(&format!("{variante_key}.usado")) {
                    for linea in lineas_limpias(usado).into_iter().flatten() {
                        cierre.push(linea);
                    }
                }
            }
            out.push(BloqueHoja {
                id: m.id.clone(),
                titulo: m.titulo.clone(),
                lista: m.lista,
                con_tabla,
                introduccion,
                cierre,
            });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn textos_defecto() -> ModulosHoja {
        ModulosHoja::por_defecto()
    }

    fn bloque<'a>(bloques: &'a [BloqueHoja], id: &str) -> &'a BloqueHoja {
        bloques
            .iter()
            .find(|b| b.id == id)
            .unwrap_or_else(|| panic!("falta el bloque {id}"))
    }

    /// Con los módulos de fábrica y todo encendido, los bloques reproducen
    /// EXACTAMENTE los párrafos que `construirHoja` arma hoy, para los
    /// cuatro casos de variante y trato.
    #[test]
    fn por_defecto_reproduce_los_textos_de_hoja() {
        let m = textos_defecto();

        // Equipos armados, tú.
        let b = m.bloques(VarianteHoja::Ensamble, Trato::Tu, true, false);
        assert_eq!(b.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), ["incluye", "pagar", "entrega", "vigencia", "garantia"]);
        assert_eq!(bloque(&b, "incluye").lista, true);
        assert_eq!(bloque(&b, "incluye").introduccion, vec![
            "Ensamble y acomodo de cables".to_string(),
            "Instalación y actualización de Windows 11 Pro".to_string(),
            "Pruebas de estrés y temperatura antes de enviar".to_string(),
            "Empaque con protección para envío".to_string(),
            "Envío gratis a todo México con número de guía para rastrearlo".to_string(),
            "Factura a tu nombre".to_string(),
            "2 años de garantía por escrito".to_string(),
        ]);
        assert_eq!(bloque(&b, "incluye").cierre, Vec::<String>::new());
        let pagar = bloque(&b, "pagar");
        assert!(pagar.con_tabla);
        assert_eq!(pagar.introduccion, vec![
            "El pago es completo al ordenar: con él compramos tus piezas y reservamos el precio.".to_string(),
            "Transferencia, efectivo en OXXO o tarjeta por enlace de pago.".to_string(),
            "Con tarjeta también puedes pagar a meses:".to_string(),
        ]);
        assert_eq!(pagar.cierre, vec!["A meses el total es el mismo: no pagas intereses.".to_string()]);
        assert_eq!(bloque(&b, "entrega").introduccion, vec![
            "Armado: 2 días hábiles a partir de tu pago.".to_string(),
            "Envío: 5 días hábiles más, con número de guía para rastrearlo.".to_string(),
            "Te enviamos fotos de la compra de tus piezas y del armado.".to_string(),
        ]);
        assert_eq!(bloque(&b, "vigencia").introduccion, vec![
            "Los precios se mantienen fijos durante los 15 días naturales de vigencia.".to_string(),
            "Las piezas están sujetas a la existencia de nuestros proveedores.".to_string(),
        ]);
        assert_eq!(bloque(&b, "garantia").introduccion, vec![
            "Tu equipo está cubierto por 2 años (730 días naturales) de garantía por Nykniu sobre el ensamble, además de la garantía del fabricante de cada componente. No cubre daños físicos, software no original, malware ni ransomware. Para un reclamo se necesita la nota o factura y se hace una revisión previa.".to_string(),
        ]);

        // Equipos armados, usted.
        let b = m.bloques(VarianteHoja::Ensamble, Trato::Usted, true, false);
        assert_eq!(bloque(&b, "incluye").introduccion[5], "Factura a su nombre");
        assert_eq!(bloque(&b, "pagar").introduccion[0], "El pago es completo al ordenar: con él compramos sus piezas y reservamos el precio.");
        assert_eq!(bloque(&b, "pagar").introduccion[2], "Con tarjeta también puede pagar a meses:");
        assert_eq!(bloque(&b, "pagar").cierre[0], "A meses el total es el mismo: no paga intereses.");
        assert_eq!(bloque(&b, "entrega").introduccion[0], "Armado: 2 días hábiles a partir de su pago.");
        assert!(bloque(&b, "garantia").introduccion[0].starts_with("Su equipo está cubierto por 2 años (730 días naturales)"));

        // Productos sueltos, tú: solo pagar, vigencia y garantía.
        let b = m.bloques(VarianteHoja::Productos, Trato::Tu, true, false);
        assert_eq!(b.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), ["pagar", "vigencia", "garantia"]);
        assert_eq!(bloque(&b, "garantia").introduccion, vec![
            "Tus productos están cubiertos por 365 días naturales de garantía por Nykniu, además de la garantía del fabricante de cada uno. No cubre daños físicos, software no original, malware ni ransomware. Para un reclamo se necesita la nota o factura y se hace una revisión previa.".to_string(),
        ]);

        // Productos sueltos, usted.
        let b = m.bloques(VarianteHoja::Productos, Trato::Usted, true, false);
        assert!(bloque(&b, "garantia").introduccion[0].starts_with("Sus productos están cubiertos"));
    }

    /// El interruptor de la promoción cambia la garantía de los equipos
    /// armados en la lista, en el bloque y en el aviso de usadas; los
    /// productos sueltos no cambian.
    #[test]
    fn promocion_de_dos_anos_cambia_garantia_lista_y_usadas() {
        let mut m = textos_defecto();
        m.garantia_dos_anos = false;

        let b = m.bloques(VarianteHoja::Ensamble, Trato::Tu, true, true);
        assert_eq!(bloque(&b, "incluye").introduccion[6], "1 año de garantía por escrito");
        assert!(bloque(&b, "garantia").introduccion[0].contains("1 año (365 días naturales)"));
        assert_eq!(bloque(&b, "garantia").cierre[0], "Las piezas marcadas como usadas o reacondicionadas tienen 6 meses de garantía sobre esa pieza; el resto del equipo conserva sus 1 año.".to_string());

        // Encendida: los tres dicen 2 años.
        let b = textos_defecto().bloques(VarianteHoja::Ensamble, Trato::Tu, true, true);
        assert_eq!(bloque(&b, "incluye").introduccion[6], "2 años de garantía por escrito");
        assert!(bloque(&b, "garantia").introduccion[0].contains("2 años (730 días naturales)"));
        assert_eq!(bloque(&b, "garantia").cierre[0], "Las piezas marcadas como usadas o reacondicionadas tienen 6 meses de garantía sobre esa pieza; el resto del equipo conserva sus 2 años.".to_string());

        // En productos sueltos la promoción no cambia nada.
        let con = textos_defecto().bloques(VarianteHoja::Productos, Trato::Tu, true, false);
        let sin = {
            let mut m = textos_defecto();
            m.garantia_dos_anos = false;
            m.bloques(VarianteHoja::Productos, Trato::Tu, true, false)
        };
        assert_eq!(con, sin);
    }

    /// Sin meses, «Cómo pagar» pierde la introducción de meses y la nota de
    /// intereses, y conserva la marca de tabla.
    #[test]
    fn solo_msi_desaparece_sin_meses() {
        let b = textos_defecto().bloques(VarianteHoja::Ensamble, Trato::Tu, false, false);
        let pagar = bloque(&b, "pagar");
        assert_eq!(pagar.introduccion, vec![
            "El pago es completo al ordenar: con él compramos tus piezas y reservamos el precio.".to_string(),
            "Transferencia, efectivo en OXXO o tarjeta por enlace de pago.".to_string(),
        ]);
        assert!(pagar.con_tabla, "la tabla sigue marcada");
        assert!(pagar.cierre.is_empty(), "la nota de meses desaparece");
    }

    /// Un módulo apagado no se imprime; los de alcance «Equipos» no salen en
    /// productos sueltos.
    #[test]
    fn modulo_apagado_o_fuera_de_alcance_no_se_imprime() {
        let mut m = textos_defecto();
        m.modulos.iter_mut().find(|x| x.id == "entrega").unwrap().activo = false;
        let b = m.bloques(VarianteHoja::Ensamble, Trato::Tu, true, false);
        assert!(b.iter().all(|x| x.id != "entrega"), "apagado no sale");

        let b = textos_defecto().bloques(VarianteHoja::Productos, Trato::Tu, true, false);
        assert!(b.iter().all(|x| x.id != "incluye" && x.id != "entrega"));
    }

    /// En «Cómo pagar», lo anterior a `{tabla}` va en introduccion, lo
    /// posterior en cierre y `con_tabla` es verdadero.
    #[test]
    fn la_tabla_parte_el_texto() {
        let mut m = textos_defecto();
        let pagar = m.modulos.iter_mut().find(|x| x.id == "pagar").unwrap();
        pagar.textos.insert(
            "tu".into(),
            "ANTES DE LA TABLA.\n{tabla}\nDESPUÉS DE LA TABLA.".into(),
        );
        let b = m.bloques(VarianteHoja::Ensamble, Trato::Tu, true, false);
        let pagar = bloque(&b, "pagar");
        assert!(pagar.con_tabla);
        assert_eq!(pagar.introduccion, vec!["ANTES DE LA TABLA.".to_string()]);
        assert_eq!(pagar.cierre, vec!["DESPUÉS DE LA TABLA.".to_string()]);
    }

    /// El texto `ensamble.usado` solo aparece cuando `hay_usado` es verdadero.
    #[test]
    fn aviso_de_usadas_solo_con_piezas_usadas() {
        let sin = textos_defecto().bloques(VarianteHoja::Ensamble, Trato::Tu, true, false);
        assert!(bloque(&sin, "garantia").cierre.is_empty());
        let con = textos_defecto().bloques(VarianteHoja::Ensamble, Trato::Tu, true, true);
        assert_eq!(bloque(&con, "garantia").cierre.len(), 1);
        assert!(bloque(&con, "garantia").cierre[0].starts_with("Las piezas marcadas como usadas"));
    }

    /// Las reglas de captura rechazan módulos incompletos con su mensaje.
    #[test]
    fn validacion_rechaza_modulos_incompletos() {
        // Título vacío.
        let mut m = textos_defecto();
        m.modulos.iter_mut().find(|x| x.id == "vigencia").unwrap().titulo = "   ".into();
        assert_eq!(m.validar().unwrap_err(), "Escribe el título del módulo.");

        // Módulo propio sin texto.
        let mut m = textos_defecto();
        m.modulos.push(ModuloHoja {
            id: "extra".into(),
            titulo: "Extras".into(),
            activo: true,
            alcance: AlcanceModulo::Ambos,
            lista: false,
            textos: BTreeMap::new(),
        });
        assert_eq!(
            m.validar().unwrap_err(),
            "El módulo «Extras» no tiene texto: escribe al menos uno o quítalo."
        );

        // `{tabla}` fuera de «Cómo pagar».
        let mut m = textos_defecto();
        m.modulos.push(ModuloHoja {
            id: "extra".into(),
            titulo: "Extras".into(),
            activo: true,
            alcance: AlcanceModulo::Ambos,
            lista: false,
            textos: BTreeMap::from([("tu".into(), "línea\n{tabla}".into())]),
        });
        assert_eq!(
            m.validar().unwrap_err(),
            "La tabla de pagos ({tabla}) solo puede ir en «Cómo pagar»."
        );

        // Línea de más de 400 caracteres.
        let mut m = textos_defecto();
        let larga = "x".repeat(401);
        m.modulos.iter_mut().find(|x| x.id == "vigencia").unwrap()
            .textos.insert("tu".into(), larga);
        assert_eq!(m.validar().unwrap_err(), "Un módulo admite hasta 30 líneas de 400 caracteres.");

        // Identificador repetido.
        let mut m = textos_defecto();
        let clon = m.modulos[0].clone();
        m.modulos.push(clon);
        assert_eq!(
            m.validar().unwrap_err(),
            "Hay dos módulos con el mismo identificador."
        );
    }

    /// `normalizada` restituye los fijos que faltan (o su alcance cambiado) y
    /// conserva los módulos propios al final.
    #[test]
    fn normalizada_recompone_los_fijos_que_faltan() {
        let mut m = textos_defecto();
        // Se «borra» Vigencia y se cambia el alcance de un fijo.
        m.modulos.retain(|x| x.id != "vigencia");
        m.modulos.iter_mut().find(|x| x.id == "garantia").unwrap().alcance = AlcanceModulo::Productos;
        m.modulos.push(ModuloHoja {
            id: "propio-1".into(),
            titulo: "Propio".into(),
            activo: true,
            alcance: AlcanceModulo::Ambos,
            lista: false,
            textos: BTreeMap::from([("tu".into(), "Texto propio.".into())]),
        });

        let n = m.normalizada();
        let ids: Vec<&str> = n.modulos.iter().map(|x| x.id.as_str()).collect();
        assert_eq!(&ids[..5], &IDS_FIJOS, "los fijos van primero en su orden");
        assert_eq!(ids.last().copied(), Some("propio-1"), "los propios al final");

        let vigencia = n.modulos.iter().find(|x| x.id == "vigencia").expect("restituido");
        assert_eq!(vigencia.titulo, "Vigencia");
        assert_eq!(vigencia.alcance, AlcanceModulo::Ambos);
        assert!(vigencia.activo);
        assert!(vigencia.textos.contains_key("tu"));

        let garantia = n.modulos.iter().find(|x| x.id == "garantia").unwrap();
        assert_eq!(garantia.alcance, AlcanceModulo::Ambos, "alcance del fijo restituido");
    }
}
