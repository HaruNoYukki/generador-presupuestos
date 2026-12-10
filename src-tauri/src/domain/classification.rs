//! Clasificador de catálogo: el texto manda, el grupo acota y el subgrupo o
//! la solución de CVA solo desempatan. Puro: no depende de Tauri ni de la
//! base. Las reglas están en `classification_rules.rs`.

use super::classification_rules::{DEPARTMENT_SCOPES, RULES};
use super::component::ComponentKind;
use super::taxonomy::Subcategory;

/// Texto normalizado para comparar: mayúsculas, sin acentos, solo letras
/// y dígitos, un espacio entre palabras. Cualquier otro carácter separa
/// (`S-1700` → `S 1700`).
pub fn normalize_key(text: &str) -> String {
    let mut plano = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_uppercase) {
        if c.is_ascii_alphanumeric() {
            plano.push(c);
        } else if let Some(base) = letra_base(c) {
            plano.push_str(base);
        } else {
            plano.push(' ');
        }
    }
    plano
        .split(' ')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Letras de un carácter ya en mayúsculas; `None` si separa. La tabla sale
/// de la descomposición que aplica el prototipo (Latin-1 y Latin Extended-A,
/// más U y Y con tilde); lo que no está (`Æ`, `Ø`, `Đ`) separa, igual que allí.
fn letra_base(c: char) -> Option<&'static str> {
    Some(match c {
        'À' => "A",
        'Á' => "A",
        'Â' => "A",
        'Ã' => "A",
        'Ä' => "A",
        'Å' => "A",
        'Ç' => "C",
        'È' => "E",
        'É' => "E",
        'Ê' => "E",
        'Ë' => "E",
        'Ì' => "I",
        'Í' => "I",
        'Î' => "I",
        'Ï' => "I",
        'Ñ' => "N",
        'Ò' => "O",
        'Ó' => "O",
        'Ô' => "O",
        'Õ' => "O",
        'Ö' => "O",
        'Ù' => "U",
        'Ú' => "U",
        'Û' => "U",
        'Ü' => "U",
        'Ý' => "Y",
        'Ā' => "A",
        'Ă' => "A",
        'Ą' => "A",
        'Ć' => "C",
        'Ĉ' => "C",
        'Ċ' => "C",
        'Č' => "C",
        'Ď' => "D",
        'Ē' => "E",
        'Ĕ' => "E",
        'Ė' => "E",
        'Ę' => "E",
        'Ě' => "E",
        'Ĝ' => "G",
        'Ğ' => "G",
        'Ġ' => "G",
        'Ģ' => "G",
        'Ĥ' => "H",
        'Ĩ' => "I",
        'Ī' => "I",
        'Ĭ' => "I",
        'Į' => "I",
        'İ' => "I",
        'Ĵ' => "J",
        'Ķ' => "K",
        'Ĺ' => "L",
        'Ļ' => "L",
        'Ľ' => "L",
        'Ń' => "N",
        'Ņ' => "N",
        'Ň' => "N",
        'Ō' => "O",
        'Ŏ' => "O",
        'Ő' => "O",
        'Ŕ' => "R",
        'Ŗ' => "R",
        'Ř' => "R",
        'Ś' => "S",
        'Ŝ' => "S",
        'Ş' => "S",
        'Š' => "S",
        'Ţ' => "T",
        'Ť' => "T",
        'Ũ' => "U",
        'Ū' => "U",
        'Ŭ' => "U",
        'Ů' => "U",
        'Ű' => "U",
        'Ų' => "U",
        'Ŵ' => "W",
        'Ŷ' => "Y",
        'Ÿ' => "Y",
        'Ź' => "Z",
        'Ż' => "Z",
        'Ž' => "Z",
        'Ṽ' => "V",
        'Ỹ' => "Y",
        _ => return None,
    })
}

/// Una regla: ámbito, subcategoría destino y condiciones que deben
/// cumplirse todas.
#[derive(Debug, Clone, Copy)]
pub struct Rule {
    pub scope: &'static str,
    pub sub: Subcategory,
    /// El texto empieza por alguno de estos.
    pub pref: &'static [&'static str],
    /// Grupos de palabras: en cada grupo basta con que aparezca una.
    pub any: &'static [&'static [&'static str]],
    /// Ninguna puede aparecer.
    pub none: &'static [&'static str],
    /// Valores de CVA que solo trae la vía XML: deben coincidir exactamente.
    pub meta_sub: &'static [&'static str],
    pub meta_sol: &'static [&'static str],
}

impl Rule {
    /// Sin condiciones: se aplica si ninguna anterior del ámbito cumplió.
    pub fn is_default(&self) -> bool {
        self.pref.is_empty()
            && self.any.is_empty()
            && self.meta_sub.is_empty()
            && self.meta_sol.is_empty()
    }

    /// `t` es el texto normalizado con un espacio al inicio y al final.
    fn matches(&self, t: &str, subgrupo: Option<&str>, solucion: Option<&str>) -> bool {
        if !self.meta_sub.is_empty() && !subgrupo.is_some_and(|s| self.meta_sub.contains(&s)) {
            return false;
        }
        if !self.meta_sol.is_empty() && !solucion.is_some_and(|s| self.meta_sol.contains(&s)) {
            return false;
        }
        if !self.pref.is_empty()
            && !t
                .strip_prefix(' ')
                .is_some_and(|resto| self.pref.iter().any(|p| resto.starts_with(p)))
        {
            return false;
        }
        if self.any.iter().any(|g| !g.iter().any(|k| t.contains(k))) {
            return false;
        }
        !self.none.iter().any(|k| t.contains(k))
    }
}

/// Si el ámbito tiene al menos una regla.
pub fn scope_has_rules(scope: &str) -> bool {
    RULES.iter().any(|r| r.scope == scope)
}

/// Recorre los ámbitos en orden y, en cada uno, sus reglas en orden; gana
/// la primera que cumple. Con más de un ámbito no aplican las reglas por
/// defecto. `subgrupo` y `solucion` ya normalizados (solo la vía XML).
pub fn classify(
    scopes: &[&str],
    text: &str,
    subgrupo: Option<&str>,
    solucion: Option<&str>,
) -> Subcategory {
    let t = format!(" {} ", normalize_key(text));
    let unico = scopes.len() == 1;
    for scope in scopes {
        for rule in RULES.iter().filter(|r| r.scope == *scope) {
            if !unico && rule.is_default() {
                continue;
            }
            if rule.matches(&t, subgrupo, solucion) {
                return rule.sub;
            }
        }
    }
    Subcategory::Unclassified
}

/// CVA: el grupo es el ámbito. Si el grupo no tiene reglas, solo texto.
pub fn classify_cva(
    grupo: &str,
    descripcion: &str,
    subgrupo: Option<&str>,
    solucion: Option<&str>,
) -> Subcategory {
    let subgrupo = subgrupo.filter(|s| !s.is_empty()).map(normalize_key);
    let solucion = solucion.filter(|s| !s.is_empty()).map(normalize_key);
    let grupo = normalize_key(grupo);
    if scope_has_rules(&grupo) {
        classify(
            &[&grupo],
            descripcion,
            subgrupo.as_deref(),
            solucion.as_deref(),
        )
    } else {
        classify_text(descripcion)
    }
}

/// Listas con departamento (arroba y nombres heredados de CVA): la tabla
/// da los ámbitos y el destino si ninguna regla de texto aplica.
pub fn classify_by_department(departamento: &str, descripcion: &str) -> Subcategory {
    let clave = normalize_key(departamento);
    let Some((_, ambitos, destino)) = DEPARTMENT_SCOPES.iter().find(|(d, _, _)| *d == clave) else {
        return classify_text(descripcion);
    };
    match classify(ambitos, descripcion, None, None) {
        Subcategory::Unclassified => destino.unwrap_or(Subcategory::Unclassified),
        sub => sub,
    }
}

/// Sin grupo ni departamento: solo la descripción.
pub fn classify_text(descripcion: &str) -> Subcategory {
    classify(&["*"], descripcion, None, None)
}

/// Tipo de ensamble de una subcategoría; «otro» si no tiene.
pub fn kind_of(sub: Subcategory) -> ComponentKind {
    sub.kind().unwrap_or(ComponentKind::Other)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_key_strips_accents_and_separators() {
        assert_eq!(
            normalize_key("Computo Éxito S-1700 / 2.5"),
            "COMPUTO EXITO S 1700 2 5"
        );
    }

    #[test]
    fn first_matching_rule_of_the_scope_wins() {
        let casos = [
            (
                "TARJETA MADRE",
                "MB PRUEBA B760 S-1700 / 2X USB 3.2 / MICRO ATX",
                Subcategory::Motherboards,
            ),
            ("VIDEO", "GPU PRUEBA RTX 4060 8GB GDDR6", Subcategory::Gpus),
            (
                "PROCESADORES",
                "PROCESADOR INTEL CORE I5-12400 2.5GHZ S-1700",
                Subcategory::Cpus,
            ),
            (
                "PROCESADORES",
                "PROCESADOR INTEL XEON SILVER 4210 2.2GHZ",
                Subcategory::ServerCpus,
            ),
            (
                "GABINETES",
                "GABINETE PRUEBA ATX SIN FUENTE DE PODER",
                Subcategory::Cases,
            ),
            (
                "VENTILADORES",
                "KIT DE 3 VENTILADORES 120MM ARGB",
                Subcategory::CaseFans,
            ),
            (
                "VENTILADORES",
                "DISIPADOR DE AIRE PARA CPU 120MM",
                Subcategory::AirCoolers,
            ),
            (
                "VENTILADORES",
                "ENFRIAMIENTO LIQUIDO 240MM",
                Subcategory::LiquidCoolers,
            ),
            (
                "MEMORIAS",
                "MEMORIA DDR4 16GB 3200MHZ DIMM",
                Subcategory::Ram,
            ),
            ("MEMORIAS", "MEMORIA USB 64GB 3.0", Subcategory::UsbDrives),
            ("DISCOS DUROS", "SSD 1TB NVME M.2", Subcategory::InternalSsd),
            (
                "DISCOS DUROS",
                "DISCO DURO 2TB 7200RPM SATA",
                Subcategory::InternalHdd,
            ),
            (
                "DISCOS DUROS",
                "DISCO DURO EXTERNO 2TB USB 3.0",
                Subcategory::ExternalDrives,
            ),
            (
                "DISCOS DUROS",
                "DISCO DURO 2.4TB SAS 12GB/S PARA SERVIDOR",
                Subcategory::ServerDrives,
            ),
            (
                "ENERGIA",
                "FUENTE DE PODER 650W 80 PLUS BRONZE",
                Subcategory::Psus,
            ),
            ("ENERGIA", "NO-BREAK 1500VA LCD", Subcategory::Ups),
            (
                "MONITORES",
                "MONITOR LED 24 PULGADAS HDMI",
                Subcategory::Monitors,
            ),
            (
                "TECLADOS",
                "TECLADO MECANICO TKL RGB USB",
                Subcategory::Keyboards,
            ),
            ("MOUSE", "MOUSE OPTICO USB 1200DPI", Subcategory::Mice),
            (
                "TECLADO Y MOUSE",
                "KIT TECLADO Y MOUSE INALAMBRICO",
                Subcategory::KeyboardMouseKits,
            ),
            (
                "SOFTWARE",
                "LICENCIA WINDOWS 11 PRO",
                Subcategory::OperatingSystems,
            ),
            (
                "SOFTWARE",
                "ANTIVIRUS PRUEBA 1 DISPOSITIVO 1 ANO",
                Subcategory::SecurityLicenses,
            ),
            ("REDES", "SWITCH 24 PUERTOS GIGABIT", Subcategory::Switches),
            (
                "REDES",
                "TARJETA DE RED PCI EXPRESS GIGABIT INTEL",
                Subcategory::NetworkCards,
            ),
            (
                "REDES",
                "TARJETA DE RED USB INALAMBRICA 150 MBPS",
                Subcategory::NetworkAccessories,
            ),
            (
                "GRUPO QUE NO EXISTE",
                "CABLE HDMI 2.1 3M",
                Subcategory::Cables,
            ),
        ];
        for (grupo, descripcion, esperado) in casos {
            assert_eq!(
                classify_cva(grupo, descripcion, None, None),
                esperado,
                "{grupo}: {descripcion}"
            );
        }
    }

    #[test]
    fn subgrupo_and_solucion_only_break_ties() {
        // Con más de una subcategoría candidata, el subgrupo decide...
        assert_eq!(
            classify_cva("MEMORIAS", "PRUEBA 64GB", Some("MEMORIA FLASH USB"), None),
            Subcategory::UsbDrives
        );
        // ...y sin él manda la regla por defecto del ámbito.
        assert_eq!(
            classify_cva("MEMORIAS", "PRUEBA 64GB", None, None),
            Subcategory::Ram
        );
        // El subgrupo no contradice al texto.
        assert_eq!(
            classify_cva(
                "REDES",
                "TARJETA DE RED USB INALAMBRICA 150 MBPS",
                Some("TARJETAS DE RED"),
                None
            ),
            Subcategory::NetworkAccessories
        );
    }

    #[test]
    fn department_table_drives_list_products() {
        let casos = [
            ("MOUSE", "MOUSE OPTICO USB 1200DPI", Subcategory::Mice),
            ("TECLADOS", "TECLADO MECANICO TKL", Subcategory::Keyboards),
            ("GABINETES", "GABINETE ATX SIN FUENTE", Subcategory::Cases),
            ("ENERGIA", "FUENTE DE PODER 750W", Subcategory::Psus),
            (
                "COMPONENTES",
                "GABINETE ATX SIN FUENTE DE PODER",
                Subcategory::Cases,
            ),
            (
                "COMPONENTES",
                "FUENTE DE PODER 750W 80 PLUS GOLD",
                Subcategory::Psus,
            ),
            (
                "COMPONENTES",
                "TARJETA PCI EXPRESS USB 3.0 2 PUERTOS",
                Subcategory::ExpansionCards,
            ),
            ("MEMORIA RAM", "MEMORIA DDR4 16GB 3200MHZ", Subcategory::Ram),
            ("MEMORIA RAM", "MEMORIA SODIMM DDR4 8GB", Subcategory::Ram),
            (
                "MEMORIAS",
                "MICROSD 64GB CLASE 10",
                Subcategory::MemoryCards,
            ),
            (
                "TARJETA DE VIDEO",
                "GPU PRUEBA RTX 4060 8GB",
                Subcategory::Gpus,
            ),
            (
                "MOTHER BOARD",
                "MB PRUEBA B760 S-1700",
                Subcategory::Motherboards,
            ),
            (
                "PROCESADORES",
                "PROCESADOR AMD RYZEN 5 5500 S-AM4",
                Subcategory::Cpus,
            ),
            (
                "VENTILADORES",
                "KIT 3 VENTILADORES 120MM ARGB",
                Subcategory::CaseFans,
            ),
            (
                "ENFRIAMIENTO",
                "ENFRIAMIENTO LIQUIDO 240",
                Subcategory::LiquidCoolers,
            ),
            ("REDES", "SWITCH 24 PUERTOS GIGABIT", Subcategory::Switches),
            ("ACCESORIOS", "CABLE HDMI 2.1", Subcategory::Cables),
            ("SSD INTERNO", "SSD 480GB SATA", Subcategory::InternalSsd),
            ("DD INTERNO", "SSD 480GB SATA", Subcategory::InternalSsd),
            (
                "PERIFERICOS",
                "TECLADO NUMERICO USB",
                Subcategory::NumericKeypads,
            ),
            (
                "MONITORES",
                "MONITOR TACTIL 15 PULGADAS USB",
                Subcategory::TouchMonitors,
            ),
            (
                "LECTORES Y GRABADORES",
                "QUEMADOR DVD EXTERNO USB",
                Subcategory::OpticalDrives,
            ),
            (
                "COMPUTADORAS",
                "PC DE ESCRITORIO PRUEBA I5",
                Subcategory::DesktopPcs,
            ),
            (
                "SOFTWARE",
                "ANTIVIRUS PRUEBA 1 DISPOSITIVO 1 ANO",
                Subcategory::SecurityLicenses,
            ),
            (
                "CAPTURA MANUAL",
                "TECLADO MECANICO PRUEBA TKM-1",
                Subcategory::Keyboards,
            ),
            (
                "DEPARTAMENTO QUE NO ESTA EN LA TABLA",
                "CABLE HDMI 2.1 3M",
                Subcategory::Cables,
            ),
        ];
        for (departamento, descripcion, esperado) in casos {
            assert_eq!(
                classify_by_department(departamento, descripcion),
                esperado,
                "{departamento}: {descripcion}"
            );
        }
    }

    #[test]
    fn text_only_path() {
        let casos = [
            ("CABLE HDMI 2.1 3M", Subcategory::Cables),
            ("MOUSE PAD PRUEBA XL 900X400", Subcategory::MousePads),
            ("MEMORIA USB 32GB", Subcategory::UsbDrives),
            ("TECLADO MECANICO PRUEBA TKM-1", Subcategory::Keyboards),
            ("XYZ-123", Subcategory::Unclassified),
        ];
        for (descripcion, esperado) in casos {
            assert_eq!(classify_text(descripcion), esperado, "{descripcion}");
        }
    }

    #[test]
    fn kind_of_maps_the_assembly_kind() {
        assert_eq!(kind_of(Subcategory::ServerCpus), ComponentKind::Other);
        assert_eq!(
            kind_of(Subcategory::NetworkCards),
            ComponentKind::ExpansionCard
        );
        assert_eq!(kind_of(Subcategory::Cpus), ComponentKind::Cpu);
    }

    #[test]
    fn rules_reference_existing_subcategories_and_scopes() {
        for (departamento, ambitos, _) in DEPARTMENT_SCOPES {
            for ambito in *ambitos {
                assert!(
                    *ambito == "-" || scope_has_rules(ambito),
                    "{departamento}: el ámbito {ambito} no tiene reglas"
                );
            }
        }
        let sin_regla: Vec<Subcategory> = Subcategory::ALL
            .iter()
            .copied()
            .filter(|s| *s != Subcategory::Unclassified && !RULES.iter().any(|r| r.sub == *s))
            .collect();
        assert!(
            sin_regla.is_empty(),
            "subcategorías que ninguna regla asigna: {sin_regla:?}"
        );
    }

    /// Verificación cruzada contra el prototipo. Solo corre cuando se le pasa
    /// la carpeta con `clasificacion.tsv` (vive fuera del repositorio: trae
    /// descripciones reales de proveedor). Sin la variable, no hace nada.
    #[test]
    fn cross_check_with_prototype() {
        let Ok(dir) = std::env::var("CLASIFICADOR_CRUZ_DIR") else {
            return;
        };
        let text = std::fs::read_to_string(std::path::Path::new(&dir).join("clasificacion.tsv"))
            .expect("clasificacion.tsv");
        let mut filas = 0usize;
        let mut distintas = Vec::new();
        for (n, linea) in text.lines().enumerate() {
            let c: Vec<&str> = linea.split('\t').collect();
            assert_eq!(c.len(), 6, "fila {}", n + 1);
            let xml = classify_cva(c[0], c[3], Some(c[1]), Some(c[2])).code();
            let texto = classify_cva(c[0], c[3], None, None).code();
            filas += 1;
            if xml != c[4] || texto != c[5] {
                distintas.push(format!(
                    "fila {}: {} -> xml {} (esperado {}) / texto {} (esperado {})",
                    n + 1,
                    c[3].chars().take(60).collect::<String>(),
                    xml,
                    c[4],
                    texto,
                    c[5]
                ));
            }
        }
        assert!(filas > 8000, "filas leídas: {filas}");
        assert!(
            distintas.is_empty(),
            "{} diferencias:\n{}",
            distintas.len(),
            distintas
                .iter()
                .take(20)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n")
        );
    }
}
