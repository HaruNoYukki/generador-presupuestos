//! Importación de listas de precios desde Excel, por proveedor.
//!
//! Estructura para soportar otros proveedores: cada uno implementa
//! [`SupplierAdapter`] (detección por firma de encabezados + remates de
//! formato) y se registra en [`adapters`]. La lectura del libro, el
//! mapeo de columnas por nombre y la clasificación de productos son
//! compartidos, así que un adaptador nuevo solo describe sus peculiaridades.
//!
//! Formato actual (adaptador NYKNIU): fila 1 vacía, fila 2 con fecha y
//! "T.C 18.52", fila 3 de encabezados, datos desde la fila 4.

use std::collections::HashMap;
use std::path::Path;

use calamine::{open_workbook, Data, Reader, Xlsx};
use rust_decimal::Decimal;
use uuid::Uuid;

use crate::domain::component::{
    Component, ComponentKind, ComponentSource, Condition, Specs, Stock, StorageKind,
};
use crate::domain::classification::{kind_of, normalize_key};
use std::collections::BTreeMap;
use crate::domain::money::{Currency, Money};
use crate::domain::taxonomy::Subcategory;

/// Mismo namespace que el script de Python para ids estables por SKU+desc.
const UUID_NS: Uuid = Uuid::from_bytes([
    0x6b, 0xa7, 0xb8, 0x11, 0x9d, 0xad, 0x11, 0xd1, 0x80, 0xb4, 0x00, 0xc0, 0x4f, 0xd4, 0x30,
    0xc8,
]);

#[derive(Debug, Clone)]
pub struct ParsedProduct {
    pub sku: String,
    pub barcode: Option<String>,
    pub description: String,
    pub brand: String,
    pub department: String,
    pub price_amount: Decimal,
    pub price_currency: Currency,
    pub on_promotion: bool,
    pub specs: Specs,
    /// Desglose por almacén para persistir en offer_stock.
    pub offer_stocks: BTreeMap<String, u32>,
    /// Proveedor de la oferta ('arroba' | 'cva' | 'manual').
    pub supplier: String,
    /// Existencia elegible para ENSAMBLES según el proveedor.
    pub stock_ensamble: u32,
    /// Existencia para VENTA INDIVIDUAL según el proveedor.
    pub stock_individual: u32,
    /// Solo disponible en CD (CVA): no usable en ensambles.
    pub cd_only: bool,
    /// Tipo explícito del importador (feed CVA); si viene, manda sobre la
    /// clasificación por departamento/descripción.
    pub kind_override: Option<ComponentKind>,
    /// Clave propia del proveedor (CVA: su clave interna); viaja a la oferta.
    pub supplier_key: Option<String>,
}

impl ParsedProduct {
    pub fn into_component(self) -> Component {
        // Departamento para clasificar: el del proveedor si clasifica,
        // si no se infiere de la descripción.
        let kind_department = if classify_kind(&self.department, &self.description, &self.sku)
            != ComponentKind::Other
            || self.department != "GENERAL"
        {
            self.department.clone()
        } else {
            sniff_department(&self.description)
        };
        let kind = self
            .kind_override
            .unwrap_or_else(|| classify_kind(&kind_department, &self.description, &self.sku));
        let supplier = self.supplier.clone();
        let stock_ensamble = self.stock_ensamble;
        let stock_individual = self.stock_individual;
        let cd_only = self.cd_only;
        let offer_stocks = self.offer_stocks.clone();
        Component {
            id: Uuid::new_v5(&UUID_NS, format!("{}|{}", self.sku, self.description).as_bytes()),
            sku: self.sku,
            barcode: self.barcode,
            description: self.description,
            brand: self.brand,
            department: self.department,
            kind,
            subcategory: Subcategory::fallback_for(kind, &self.specs),
            condition: Condition::Nuevo,
            price: Money::new(self.price_amount, self.price_currency),
            on_promotion: self.on_promotion,
            offer_stocks,
            source: ComponentSource::Lista,
            specs: self.specs.clone(),
            supplier: supplier.clone(),
            stock_ensamble_total: stock_ensamble,
            stock_individual_total: stock_individual,
            cd_only_best: cd_only,
            offers: vec![crate::domain::component::Offer {
                supplier,
                price: Money::new(self.price_amount, self.price_currency),
                on_promotion: self.on_promotion,
                stock_label: String::new(),
                stocks: self.offer_stocks.clone(),
                stock_ensamble,
                stock_individual,
                cd_only,
                price_overridden: false,
                stock_overridden: false,
                list_price: None,
                list_stock: None,
                supplier_key: self.supplier_key.clone(),
            }],
            overrides: Default::default(),
            list_kind: kind,
            list_specs: self.specs,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ParsedCatalog {
    pub supplier: String,
    pub source_file: String,
    pub list_date: Option<String>,
    pub exchange_rate: Option<Decimal>,
    pub products: Vec<ParsedProduct>,
}

// ---------------------------------------------------------------------
// Adaptadores de proveedor
// ---------------------------------------------------------------------

pub trait SupplierAdapter {
    fn id(&self) -> &'static str;
    fn name(&self) -> &'static str;
    /// ¿Este libro corresponde al proveedor? `headers` son los encabezados
    /// normalizados de la fila detectada y `has_rate_row` indica si hay una
    /// fila superior con tipo de cambio.
    fn detect(&self, headers: &[String], has_rate_row: bool) -> bool;
    /// Moneda por defecto cuando la lista no trae columna de moneda.
    fn default_currency(&self) -> Currency {
        Currency::Mxp
    }
    /// Departamento por defecto cuando no hay columna de departamento.
    fn default_department(&self) -> String {
        "GENERAL".into()
    }
    /// Marca por defecto cuando no hay columna de marca.
    fn default_brand(&self) -> String {
        "SIN MARCA".into()
    }
}

/// Proveedor actual: lista completa con departamentos, moneda, promoción,
/// los cinco almacenes y fila de tipo de cambio.
pub struct NykniuAdapter;

impl SupplierAdapter for NykniuAdapter {
    fn id(&self) -> &'static str {
        // El proveedor actual es 'arroba' (formato de lista NYKNIU).
        "arroba"
    }
    fn name(&self) -> &'static str {
        "NYKNIU (formato de lista actual)"
    }
    fn detect(&self, headers: &[String], has_rate_row: bool) -> bool {
        has_rate_row
            && contains(headers, "DEPARTAMENTO")
            && contains(headers, "MONEDA")
            && contains(headers, "COSTO")
            && contains(headers, "PROMOC")
    }
}

/// CVA: lista en .xls con Clave/Marca/Grupo/Descripción/Precio/Moneda/
/// Promos/Disp/Disp CD/UPC. El Excel no trae sucursales: con la regla única
/// de CVA queda ensamble = Disp y venta individual = Disp + Disp CD.
pub struct CvaAdapter;

impl SupplierAdapter for CvaAdapter {
    fn id(&self) -> &'static str {
        "cva"
    }
    fn name(&self) -> &'static str {
        "CVA (lista con Disp y Disp CD)"
    }
    fn detect(&self, headers: &[String], _has_rate_row: bool) -> bool {
        contains(headers, "CLAVE") && contains(headers, "GRUPO") && contains(headers, "DISP CD")
    }
    fn default_department(&self) -> String {
        "GENERAL".into()
    }
    fn default_brand(&self) -> String {
        "SIN MARCA".into()
    }
}

/// Fallback para otros proveedores: bastan SKU + descripción + costo. Los
/// campos ausentes toman valores por defecto y la clasificación de tipo se
/// hace por palabras clave de la descripción.
pub struct GenericAdapter;

impl SupplierAdapter for GenericAdapter {
    fn id(&self) -> &'static str {
        "generico"
    }
    fn name(&self) -> &'static str {
        "Genérico (otros proveedores)"
    }
    fn detect(&self, headers: &[String], _has_rate_row: bool) -> bool {
        contains(headers, "SKU") || contains(headers, "ARTICULO") || contains(headers, "CODIGO")
            || contains(headers, "DESCRIP")
    }
}

/// Registro de adaptadores: el orden importa (el más específico primero).
pub fn adapters() -> Vec<Box<dyn SupplierAdapter>> {
    vec![Box::new(NykniuAdapter), Box::new(CvaAdapter), Box::new(GenericAdapter)]
}

// ---------------------------------------------------------------------
// Lectura y mapeo del libro
// ---------------------------------------------------------------------

pub fn normalize(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.to_uppercase().chars() {
        match ch {
            'Á' | 'À' | 'Ä' => out.push('A'),
            'É' | 'È' | 'Ë' => out.push('E'),
            'Í' | 'Ì' | 'Ï' => out.push('I'),
            'Ó' | 'Ò' | 'Ö' => out.push('O'),
            'Ú' | 'Ù' | 'Ü' => out.push('U'),
            'Ñ' => out.push('N'),
            other => out.push(other),
        }
    }
    out.trim().to_string()
}

/// Código de fabricante partido: el SKU es lo que va antes de la primera
/// coma; el código de barras, el primer trozo posterior de 12 a 14 dígitos.
pub struct SplitCode {
    pub sku: String,
    pub barcode: Option<String>,
}

/// Identidad del SKU de CVA; las dos vías (Excel y feed) pasan por aquí.
/// Sin coma, el SKU es el código completo y no hay código de barras. Lo que
/// sigue a la coma solo es código de barras si son exactamente dígitos del 0
/// al 9 y miden de 12 a 14: un trozo más corto forma parte del modelo.
pub fn split_code(raw: &str) -> SplitCode {
    let mut partes = raw.split(',');
    let sku = partes.next().unwrap_or("").trim().to_string();
    let barcode = partes
        .map(str::trim)
        .find(|trozo| (12..=14).contains(&trozo.len()) && trozo.bytes().all(|b| b.is_ascii_digit()))
        .map(str::to_string);
    SplitCode { sku, barcode }
}

/// Un artículo sin código utilizable (vacío, «N/A», «NA») no se importa.
pub fn is_codeless(sku: &str) -> bool {
    matches!(sku.trim().to_ascii_uppercase().as_str(), "" | "N/A" | "NA")
}

fn contains(headers: &[String], needle: &str) -> bool {
    let n = normalize(needle);
    headers.iter().any(|h| h.contains(&n))
}

/// Convierte una celda a texto (los códigos de barras llegan como flotante).
fn cell_text(d: &Data) -> String {
    match d {
        Data::Empty => String::new(),
        Data::String(s) => s.trim().to_string(),
        Data::Float(f) => {
            if f.fract() == 0.0 && f.abs() < 1e15 {
                format!("{}", *f as i64)
            } else {
                format!("{f}")
            }
        }
        Data::Int(i) => format!("{i}"),
        Data::Bool(b) => format!("{b}"),
        Data::DateTime(dt) => excel_serial_to_date(dt.as_f64()).unwrap_or_default(),
        Data::Error(_) => String::new(),
        Data::DateTimeIso(s) => s.trim().to_string(),
        Data::DurationIso(s) => s.trim().to_string(),
    }
}

/// Serial de Excel (días desde 1899-12-30) a fecha ISO.
fn excel_serial_to_date(serial: f64) -> Option<String> {
    use chrono::Datelike;
    if !(0.0..1e6).contains(&serial) {
        return None;
    }
    let days = serial.floor() as i64;
    let base = chrono::NaiveDate::from_ymd_opt(1899, 12, 30)?;
    let d = base + chrono::Duration::days(days);
    Some(format!("{:04}-{:02}-{:02}", d.year(), d.month(), d.day()))
}

fn cell_decimal(d: &Data) -> Option<Decimal> {
    match d {
        Data::Float(f) => Decimal::try_from(*f).ok(),
        Data::Int(i) => Decimal::try_from(*i).ok(),
        Data::String(s) => rust_decimal::Decimal::from_str_exact(s.trim()).ok(),
        _ => None,
    }
}

struct ColumnMap {
    sku: usize,
    barcode: Option<usize>,
    description: usize,
    department: Option<usize>,
    currency: Option<usize>,
    brand: Option<usize>,
    promotion: Option<usize>,
    cost: usize,
    stocks: HashMap<&'static str, usize>,
}

/// Encuentra la fila de encabezados y mapea las columnas por nombre
/// (insensible a acentos, mayúsculas y orden de columnas).
fn locate_headers(rows: &[Vec<Data>]) -> Option<(usize, ColumnMap)> {
    fn pos(headers: &[String], needle: &str) -> Option<usize> {
        let n = normalize(needle);
        headers.iter().position(|h| h.contains(&n))
    }
    for (idx, row) in rows.iter().enumerate().take(20) {
        let headers: Vec<String> = row.iter().map(|c| normalize(&cell_text(c))).collect();
        // SKU: Clave (CVA) / Número de artículo o SKU (otros). CLAVE primero
        // evita confundir "Descripción del artículo" con la columna de SKU.
        let sku = pos(&headers, "CLAVE")
            .or_else(|| pos(&headers, "SKU"))
            .or_else(|| pos(&headers, "ARTICULO"));
        let desc = pos(&headers, "DESCRIP");
        let cost = headers.iter().position(|h| {
            h == "COSTO"
                || h.starts_with("COSTO ")
                || h.contains("COSTO UNIT")
                || h == "PRECIO"
                || h.starts_with("PRECIO ")
        });
        if sku.is_none() || desc.is_none() || cost.is_none() {
            continue;
        }
        let barcode = pos(&headers, "BARRAS").or_else(|| pos(&headers, "UPC"));
        let department = pos(&headers, "DEPART").or_else(|| pos(&headers, "GRUPO"));
        let currency = pos(&headers, "MONEDA");
        let brand = pos(&headers, "MARCA");
        let promotion = pos(&headers, "PROMO");
        let mut stocks = HashMap::new();
        for (key, label) in [
            ("a_cen", "A-CEN"),
            ("ave_2", "AVE-2"),
            ("cedis", "CEDIS"),
            ("cmal", "CMAL"),
            ("gdl", "GDL"),
        ] {
            if let Some(p) = pos(&headers, label) {
                stocks.insert(key, p);
            }
        }
        return Some((
            idx,
            ColumnMap {
                sku: sku.unwrap(),
                barcode,
                description: desc.unwrap(),
                department,
                currency,
                brand,
                promotion,
                cost: cost.unwrap(),
                stocks,
            },
        ));
    }
    None
}

/// Extrae el tipo de cambio ("T.C 18.52") y la fecha de la lista de las
/// filas previas a los encabezados.
fn extract_meta_above(rows: &[Vec<Data>], header_idx: usize) -> (Option<Decimal>, Option<String>) {
    let mut rate = None;
    let mut date = None;
    for row in rows.iter().take(header_idx) {
        for cell in row {
            match cell {
                Data::DateTime(dt) => {
                    if date.is_none() {
                        if let Some(d) = excel_serial_to_date(dt.as_f64()) {
                            date = Some(d);
                        }
                    }
                }
                _ => {
                    let text = normalize(&cell_text(cell));
                    if rate.is_none() && (text.contains("T.C") || text.contains("TC ")) {
                        // T.C 18.52 / TC 19 / T.C=19.5
                        let digits: String = text
                            .chars()
                            .skip_while(|c| !c.is_ascii_digit())
                            .take_while(|c| c.is_ascii_digit() || *c == '.')
                            .collect();
                        if let Ok(v) = rust_decimal::Decimal::from_str_exact(&digits) {
                            rate = Some(v);
                        }
                    }
                }
            }
        }
    }
    (rate, date)
}

// ---------------------------------------------------------------------
// Clasificación de productos (misma lógica que scripts/extract_catalog.py)
// ---------------------------------------------------------------------

fn regex_first(text: &str, pattern: &str) -> Option<String> {
    // Regex mínima por patrones fijos usados aquí (sin crate de regex).
    simple_match(text, pattern)
}

/// Implementación liviana de los tres patrones que usamos.
fn simple_match(text: &str, pattern: &str) -> Option<String> {
    match pattern {
        "socket" => {
            for key in ["AM5", "AM4", "LGA1700", "LGA1851", "LGA1200"] {
                if text.contains(key) {
                    return Some(key.to_string());
                }
            }
            // LGA con 3-4 dígitos genéricos
            for token in text.split_whitespace() {
                if token.starts_with("LGA") {
                    let digits: String = token.chars().skip(3).take_while(|c| c.is_ascii_digit()).collect();
                    if digits.len() >= 3 {
                        return Some(format!("LGA{digits}"));
                    }
                }
            }
            None
        }
        "ddr" => {
            for key in ["DDR5", "DDR4", "DDR3"] {
                if text.contains(key) {
                    return Some(key.to_string());
                }
            }
            None
        }
        "wattage" => {
            // (\d{3,4})W con espacio opcional antes de la W
            let chars: Vec<char> = text.chars().collect();
            for i in 0..chars.len() {
                if chars[i] == 'W' {
                    let start = chars[..i]
                        .iter()
                        .rposition(|c| !c.is_ascii_digit() && *c != ' ')
                        .map(|p| p + 1)
                        .unwrap_or(0);
                    let digits: String = chars[start..i].iter().collect();
                    let digits = digits.trim().to_string();
                    if (3..=4).contains(&digits.len()) && digits.chars().all(|c| c.is_ascii_digit())
                    {
                        return Some(digits);
                    }
                }
            }
            None
        }
        _ => None,
    }
}

fn capacity_from_desc(desc: &str) -> Option<(String, i64)> {
    let upper = desc.to_uppercase();
    for unit in ["TB", "GB"] {
        let chars: Vec<char> = upper.chars().collect();
        for i in 0..chars.len() {
            if chars[i..].starts_with(&[unit.chars().next().unwrap(), unit.chars().nth(1).unwrap()])
            {
                // dígitos (con punto decimal opcional) antes de la unidad
                let start = chars[..i]
                    .iter()
                    .rposition(|c| !c.is_ascii_digit() && *c != '.')
                    .map(|p| p + 1)
                    .unwrap_or(0);
                let digits: String = chars[start..i].iter().collect();
                if !digits.is_empty()
                    && digits
                        .chars()
                        .all(|c| c.is_ascii_digit() || c == '.')
                {
                    let raw = format!("{digits}{unit}");
                    let gb: f64 = digits.parse().unwrap_or(0.0);
                    let gb = if unit == "TB" { (gb * 1000.0) as i64 } else { gb as i64 };
                    return Some((raw, gb));
                }
            }
        }
    }
    None
}

// ---------------------------------------------------------------------
// Especificaciones por subcategoría y por texto
// ---------------------------------------------------------------------

/// Especificaciones a partir de la subcategoría y del texto. Solo las
/// subcategorías con tipo de ensamble tienen especificaciones propias.
#[allow(dead_code)] // lo llaman los importadores desde que se cablean (tarea 8 del plan)
pub fn extract_specs(sub: Subcategory, descripcion: &str, sku: &str) -> Specs {
    let d = descripcion.to_uppercase();
    let sku_up = sku.to_uppercase();
    let mut specs = Specs::default();

    match kind_of(sub) {
        ComponentKind::Cpu => {
            specs.socket = socket_from(descripcion).or_else(|| socket_from_generation(descripcion));
            if d.contains("SIN DISIPADOR") || d.contains("NO INCLUYE DISIPADOR") {
                specs.includes_cooler = Some(false);
            } else if sku_up.ends_with("WOF") {
                specs.includes_cooler = Some(false);
            } else if d.contains("CON DISIPADOR") || d.contains("INCLUYE DISIPADOR") || sku_up.ends_with("BOX") {
                specs.includes_cooler = Some(true);
            }
        }
        ComponentKind::Motherboard => {
            specs.socket = socket_from(descripcion).or_else(|| socket_from_chipset(descripcion));
            specs.form_factor = if d.contains("MINI ITX") {
                Some("MINI ITX".into())
            } else if d.contains("MICRO ATX") || d.contains("MATX") {
                Some("MICRO ATX".into())
            } else if d.contains(" ATX") {
                Some("ATX".into())
            } else {
                None
            };
        }
        ComponentKind::Ram => {
            if let Some(s) = regex_first(&d, "ddr") {
                specs.ddr = Some(s);
            }
            if let Some((raw, gb)) = capacity_from_desc(&d) {
                specs.capacity_gb = Some(gb.min(i64::from(u16::MAX)) as u16);
                if specs.capacity_raw.is_none() {
                    specs.capacity_raw = Some(raw);
                }
            }
            specs.ram_form = Some(if d.contains("SODIMM") { "SODIMM".into() } else { "DIMM".into() });
        }
        ComponentKind::Gpu => {
            if let Some((raw, _)) = capacity_from_desc(&d) {
                specs.capacity_raw = Some(raw);
            }
            specs.vram = capacity_from_desc(&d).map(|(raw, _)| raw);
        }
        ComponentKind::Monitor => {
            // pulgadas: \d\d(\.\d)? seguido de IN o P
            let chars: Vec<char> = d.chars().collect();
            for i in 0..chars.len().saturating_sub(1) {
                if chars[i].is_ascii_digit()
                    && chars[i + 1].is_ascii_digit()
                    && (chars.get(i + 2) == Some(&'I') && chars.get(i + 3) == Some(&'N')
                        || chars.get(i + 2) == Some(&'P'))
                {
                    specs.inches = Some(chars[i..=i + 1].iter().collect());
                    break;
                }
            }
        }
        ComponentKind::Psu => {
            if let Some(w) = regex_first(&d, "wattage") {
                specs.wattage = w.parse().ok();
            }
        }
        // El tipo de disco y que sea interno salen de la subcategoría, no
        // del departamento: un SSD en «DISCO DURO» sigue siendo SSD.
        ComponentKind::Storage => {
            specs.storage_kind = Some(if sub == Subcategory::InternalHdd { StorageKind::Hdd } else { StorageKind::Ssd });
            specs.internal = Some(true);
        }
        ComponentKind::Case => {
            if d.contains("SIN FUENTE") {
                specs.includes_psu = Some(false);
            } else if d.contains("CON FUENTE") || d.contains("INCLUYE FUENTE") || d.contains("FUENTE INCLUIDA") {
                specs.includes_psu = Some(true);
                // Los watts que siguen a la palabra FUENTE.
                if let Some(pos) = d.find("FUENTE") {
                    if let Some(w) = regex_first(&d[pos..], "wattage") {
                        specs.psu_watts = w.parse().ok();
                    }
                }
            } else {
                specs.includes_psu = Some(false);
            }
        }
        ComponentKind::ExpansionCard => {
            if sub == Subcategory::NetworkCards {
                specs.card_type = Some("red".into());
            }
        }
        _ => {}
    }
    specs
}

/// Socket dicho en el texto, en su valor canónico. En orden: la forma
/// explícita (`LGA1700`, `AM4`), la de CVA (`S-1700`, `S-AM4`) y cualquier
/// otro `LGA` de 3 a 4 dígitos. Vacío si el texto no lo dice.
fn socket_from(descripcion: &str) -> Option<String> {
    let d = descripcion.to_uppercase();
    for key in ["LGA1151", "LGA1200", "LGA1700", "LGA1851", "AM4", "AM5"] {
        if d.contains(key) {
            return Some(key.to_string());
        }
    }
    // La forma de CVA va sobre el texto normalizado, con espacio de borde.
    let t = format!(" {} ", normalize_key(descripcion));
    for (forma, socket) in [
        ("S 1151", "LGA1151"),
        ("S 1200", "LGA1200"),
        ("S 1700", "LGA1700"),
        ("S 1851", "LGA1851"),
        ("S AM4", "AM4"),
        ("S AM5", "AM5"),
    ] {
        if t.contains(&format!(" {forma} ")) {
            return Some(socket.to_string());
        }
    }
    for token in d.split_whitespace() {
        if !token.starts_with("LGA") {
            continue;
        }
        let digits: String = token.chars().skip(3).take_while(|c| c.is_ascii_digit()).collect();
        if (3..=4).contains(&digits.len()) {
            return Some(format!("LGA{digits}"));
        }
    }
    None
}

/// Chipsets comunes → socket. `B840` no va: existe para Intel y para AMD.
const CHIPSET_SOCKETS: &[(&str, &str)] = &[
    ("B760", "LGA1700"),
    ("H610", "LGA1700"),
    ("H670", "LGA1700"),
    ("Z690", "LGA1700"),
    ("Z790", "LGA1700"),
    ("Q670", "LGA1700"),
    ("W680", "LGA1700"),
    ("B860", "LGA1851"),
    ("H810", "LGA1851"),
    ("Q870", "LGA1851"),
    ("W880", "LGA1851"),
    ("Z890", "LGA1851"),
    ("B460", "LGA1200"),
    ("H410", "LGA1200"),
    ("H470", "LGA1200"),
    ("Q470", "LGA1200"),
    ("W480", "LGA1200"),
    ("Z490", "LGA1200"),
    ("B365", "LGA1151"),
    ("B360", "LGA1151"),
    ("C246", "LGA1151"),
    ("H310", "LGA1151"),
    ("H370", "LGA1151"),
    ("Z390", "LGA1151"),
    ("Z370", "LGA1151"),
    ("A320", "AM4"),
    ("A520", "AM4"),
    ("B450", "AM4"),
    ("B550", "AM4"),
    ("X470", "AM4"),
    ("X570", "AM4"),
    ("A620", "AM5"),
    ("B650", "AM5"),
    ("B850", "AM5"),
    ("X670", "AM5"),
    ("X870", "AM5"),
];

/// Socket por chipset, solo para tarjetas madre. El token empieza por el
/// chipset y lo que sigue son solo letras (`B760M`, `X670E`); un guion
/// corta el token, así que `B760M-A` también cuenta.
fn socket_from_chipset(descripcion: &str) -> Option<String> {
    for token in normalize_key(descripcion).split(' ') {
        for (chipset, socket) in CHIPSET_SOCKETS {
            if let Some(resto) = token.strip_prefix(chipset) {
                if resto.chars().all(|c| c.is_ascii_uppercase()) {
                    return Some((*socket).to_string());
                }
            }
        }
    }
    None
}

/// Un token normalizado (`12400F`) partido en sus dígitos y las letras que
/// los siguen; vacío si no son solo dígitos y letras.
fn modelo_y_sufijo(token: &str) -> Option<(&str, &str)> {
    let corte = token.bytes().position(|b| !b.is_ascii_digit()).unwrap_or(token.len());
    let (numero, sufijo) = token.split_at(corte);
    if numero.is_empty() || !sufijo.bytes().all(|b| b.is_ascii_uppercase()) {
        return None;
    }
    Some((numero, sufijo))
}

/// Socket de un «CORE I3/I5/I7/I9-<modelo>» de escritorio: el sufijo del
/// modelo es vacío, `K`, `KF`, `F` o `T`. Los modelos de portátil traen
/// `H`, `U`, `G7`... y no se infieren. Tampoco los de primera generación
/// (`I5-650`), que son de 3 dígitos y usaban otro socket.
fn socket_core_i(tokens: &[&str]) -> Option<&'static str> {
    let [_, serie, ..] = tokens else { return None };
    let modelo = match ["I3", "I5", "I7", "I9"].iter().find_map(|s| serie.strip_prefix(s)) {
        // «CORE I5-12400»: el modelo viene aparte...
        Some("") => *tokens.get(2)?,
        // ...o pegado a la serie («CORE I512400F»).
        Some(pegado) => pegado,
        None => return None,
    };
    let (numero, sufijo) = modelo_y_sufijo(modelo)?;
    if !matches!(sufijo, "" | "K" | "KF" | "F" | "T") {
        return None;
    }
    // `numero` son solo dígitos ASCII: cortar por bytes no parte ningún carácter.
    let primeros = match numero.len() {
        4 => &numero[..1],
        5 => &numero[..2],
        _ => return None,
    };
    Some(match (numero.len(), primeros) {
        (4, "6" | "7" | "8" | "9") => "LGA1151",
        (5, "10" | "11") => "LGA1200",
        (5, "12" | "13" | "14") => "LGA1700",
        _ => return None,
    })
}

/// Socket de un «CORE ULTRA 5/7/9 2xxK» (Arrow Lake-S, escritorio). Los
/// modelos de portátil traen `H`, `HX` o `V` y no se infieren.
fn socket_core_ultra(tokens: &[&str]) -> Option<&'static str> {
    let [_, linea, serie, modelo, ..] = tokens else { return None };
    if *linea != "ULTRA" || !matches!(*serie, "5" | "7" | "9") {
        return None;
    }
    match modelo_y_sufijo(modelo)? {
        (n, "K" | "KF") if n.len() == 3 && n.starts_with('2') => Some("LGA1851"),
        _ => None,
    }
}

/// Socket por generación, solo para procesadores Intel de escritorio. De
/// AMD no se infiere nada.
fn socket_from_generation(descripcion: &str) -> Option<String> {
    let normalizado = normalize_key(descripcion);
    let tokens: Vec<&str> = normalizado.split(' ').filter(|t| !t.is_empty()).collect();
    for (i, token) in tokens.iter().enumerate() {
        if *token != "CORE" {
            continue;
        }
        let resto = &tokens[i..];
        if let Some(socket) = socket_core_i(resto).or_else(|| socket_core_ultra(resto)) {
            return Some(socket.to_string());
        }
    }
    None
}

/// Departamento inferido desde la descripción (para proveedores sin esa
/// columna): palabras clave del catálogo actual.
fn sniff_department(desc: &str) -> String {
    let d = normalize(desc);
    if d.contains("PROCESADOR") {
        "PROCESADORES".into()
    } else if d.contains("MOTHERBOARD") || d.contains("MOTHER BOARD") || (d.contains("MB ") && d.contains("ATX")) {
        "MOTHER BOARD".into()
    } else if d.contains("MEMORIA RAM") || d.contains("MEMORIA DIMM") || d.contains("MEMORIA SODIMM") {
        "MEMORIA RAM".into()
    } else if d.contains("TARJETA DE VIDEO") || d.contains("VGA ") {
        "TARJETA DE VIDEO".into()
    } else if d.contains("MONITOR") {
        "MONITORES".into()
    } else if d.contains("SSD") {
        "SSD INTERNO".into()
    } else if d.contains("DISCO DURO") || d.contains("HDD") {
        "DD INTERNO".into()
    } else if d.contains("ENFRIAMIENTO") || d.contains("VENTILADOR") || d.contains("COOLER") {
        "ENFRIAMIENTO".into()
    } else if d.contains("FUENTE DE PODER") {
        "COMPONENTES".into()
    } else if d.contains("GABINETE") {
        "COMPONENTES".into()
    } else if d.contains("TECLADO") && d.contains("MOUSE") {
        "PERIFERICOS".into()
    } else if d.contains("TECLADO") {
        "PERIFERICOS".into()
    } else if d.contains("MOUSE") {
        "PERIFERICOS".into()
    } else if d.contains("SOFTWARE") {
        // Licencias y add-ons (Windows, Office…). Va al final: el hardware
        // cuya descripción solo MENCIONA la palabra sigue siendo hardware.
        "SOFTWARE".into()
    } else {
        "GENERAL".into()
    }
}

/// Clasificación (kind + specs) idéntica a la del script de Python.
pub fn classify_kind(department: &str, desc: &str, sku: &str) -> ComponentKind {
    let (kind, _) = classify_full(department, desc, sku);
    kind
}

pub fn classify_full(department: &str, desc: &str, sku: &str) -> (ComponentKind, Specs) {
    let d = desc.to_uppercase();
    let sku_up = sku.to_uppercase();
    let mut specs = Specs::default();

    match department {
        "PROCESADORES" => {
            if let Some(s) = regex_first(&d, "socket") {
                specs.socket = Some(s);
            }
            if d.contains("SIN DISIPADOR") || d.contains("NO INCLUYE DISIPADOR") {
                specs.includes_cooler = Some(false);
            } else if sku_up.ends_with("WOF") {
                specs.includes_cooler = Some(false);
            } else if d.contains("CON DISIPADOR") || d.contains("INCLUYE DISIPADOR") || sku_up.ends_with("BOX") {
                specs.includes_cooler = Some(true);
            }
            (ComponentKind::Cpu, specs)
        }
        "MOTHER BOARD" => {
            if let Some(s) = regex_first(&d, "socket") {
                specs.socket = Some(s);
            }
            specs.form_factor = if d.contains("MINI ITX") {
                Some("MINI ITX".into())
            } else if d.contains("MICRO ATX") || d.contains("MATX") {
                Some("MICRO ATX".into())
            } else if d.contains(" ATX") {
                Some("ATX".into())
            } else {
                None
            };
            (ComponentKind::Motherboard, specs)
        }
        "MEMORIA RAM" => {
            if let Some(s) = regex_first(&d, "ddr") {
                specs.ddr = Some(s);
            }
            if let Some((raw, gb)) = capacity_from_desc(&d) {
                specs.capacity_gb = Some(gb.min(i64::from(u16::MAX)) as u16);
                if specs.capacity_raw.is_none() {
                    specs.capacity_raw = Some(raw);
                }
            }
            specs.ram_form = Some(if d.contains("SODIMM") { "SODIMM".into() } else { "DIMM".into() });
            (ComponentKind::Ram, specs)
        }
        "TARJETA DE VIDEO" => {
            if let Some((raw, _)) = capacity_from_desc(&d) {
                specs.capacity_raw = Some(raw);
            }
            specs.vram = capacity_from_desc(&d).map(|(raw, _)| raw);
            (ComponentKind::Gpu, specs)
        }
        "MONITORES" => {
            // pulgadas: \d\d(\.\d)? seguido de IN o P
            let chars: Vec<char> = d.chars().collect();
            for i in 0..chars.len().saturating_sub(1) {
                if chars[i].is_ascii_digit()
                    && chars[i + 1].is_ascii_digit()
                    && (chars.get(i + 2) == Some(&'I') && chars.get(i + 3) == Some(&'N')
                        || chars.get(i + 2) == Some(&'P'))
                {
                    specs.inches = Some(chars[i..=i + 1].iter().collect());
                    break;
                }
            }
            (ComponentKind::Monitor, specs)
        }
        "SSD INTERNO" => {
            specs.storage_kind = Some(StorageKind::Ssd);
            specs.internal = Some(true);
            (ComponentKind::Storage, specs)
        }
        "DD INTERNO" | "DISCO DURO" => {
            specs.storage_kind = Some(StorageKind::Hdd);
            specs.internal = Some(true);
            (ComponentKind::Storage, specs)
        }
        "ENFRIAMIENTO" => {
            if d.contains("LIQUIDO") || d.contains("LIQUIDA") || d.contains(" AIO") {
                (ComponentKind::CoolerLiquid, specs)
            } else if d.contains("BASE ENFRIADORA") || d.contains("LAPTOP") {
                (ComponentKind::Other, specs)
            } else {
                (ComponentKind::CoolerAir, specs)
            }
        }
        "PERIFERICOS" => {
            let has_mouse = d.contains("MOUSE");
            let has_kb = d.contains("TECLADO");
            if has_mouse && has_kb {
                (ComponentKind::KeyboardMouseKit, specs)
            } else if has_mouse {
                (ComponentKind::Mouse, specs)
            } else if has_kb {
                (ComponentKind::Keyboard, specs)
            } else {
                (ComponentKind::Other, specs)
            }
        }
        "REDES" => {
            specs.card_type = Some("red".into());
            (ComponentKind::ExpansionCard, specs)
        }
        "COMPONENTES" => {
            if d.contains("FUENTE DE PODER") {
                if let Some(w) = regex_first(&d, "wattage") {
                    specs.wattage = w.parse().ok();
                }
                (ComponentKind::Psu, specs)
            } else if d.contains("GABINETE") || d.contains("CASE") {
                if d.contains("SIN FUENTE") {
                    specs.includes_psu = Some(false);
                } else if d.contains("CON FUENTE") {
                    specs.includes_psu = Some(true);
                    let needle = "FUENTE";
                    if let Some(pos) = d.find(needle) {
                        if let Some(w) = regex_first(&d[pos..], "wattage") {
                            specs.psu_watts = w.parse().ok();
                        }
                    }
                } else {
                    specs.includes_psu = Some(false);
                }
                (ComponentKind::Case, specs)
            } else {
                (ComponentKind::Other, specs)
            }
        }
        "ACCESORIOS" => {
            if d.contains("TARJETA DE RED") && (d.contains("PCI") || d.contains("PCIE")) {
                specs.card_type = Some("red".into());
                (ComponentKind::ExpansionCard, specs)
            } else {
                (ComponentKind::Other, specs)
            }
        }
        // Licencias y add-ons: el departamento se llama «SOFTWARE» (o lo
        // contiene). Va después de los departamentos exactos de hardware.
        dept if dept.to_uppercase().contains("SOFTWARE") => (ComponentKind::Software, specs),
        _ => (ComponentKind::Other, specs),
    }
}

// ---------------------------------------------------------------------
// Importación
// ---------------------------------------------------------------------

/// Lee un xlsx, detecta el proveedor y devuelve el catálogo parseado.
/// Abre .xls (BIFF, CVA) o .xlsx/.xlsm según la extensión.
fn open_any(path: &Path) -> Result<Vec<Vec<Data>>, String> {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "xls" => {
            let mut wb: calamine::Xls<_> =
                open_workbook(path).map_err(|e| format!("No se pudo abrir el .xls: {e}"))?;
            let sheet = wb
                .sheet_names()
                .first()
                .cloned()
                .ok_or_else(|| "El Excel no tiene hojas".to_string())?;
            let range = wb
                .worksheet_range(&sheet)
                .map_err(|e| format!("No se pudo leer la hoja '{sheet}': {e}"))?;
            Ok(range.rows().map(|r| r.to_vec()).collect())
        }
        _ => {
            let mut wb: Xlsx<_> =
                open_workbook(path).map_err(|e| format!("No se pudo abrir el Excel: {e}"))?;
            let sheet = wb
                .sheet_names()
                .first()
                .cloned()
                .ok_or_else(|| "El Excel no tiene hojas".to_string())?;
            let range = wb
                .worksheet_range(&sheet)
                .map_err(|e| format!("No se pudo leer la hoja '{sheet}': {e}"))?;
            Ok(range.rows().map(|r| r.to_vec()).collect())
        }
    }
}

pub fn import_xlsx(path: &Path) -> Result<ParsedCatalog, String> {
    let source_file = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let rows: Vec<Vec<Data>> = open_any(path)?;
    if rows.is_empty() {
        return Err("El Excel está vacío".into());
    }

    let (header_idx, map) =
        locate_headers(&rows)
        .ok_or_else(|| String::from("No se encontraron encabezados (SKU/Descripción/Costo)"))?;
    let headers: Vec<String> = rows[header_idx].iter().map(|c| normalize(&cell_text(c))).collect();
    let (rate, list_date) = extract_meta_above(&rows, header_idx);
    let has_rate_row = rate.is_some();

    let registry = adapters();
    let adapter = registry
        .iter()
        .find(|a| a.detect(&headers, has_rate_row))
        .ok_or_else(|| {
            String::from("Formato de lista no reconocido por ningún proveedor registrado")
        })?;
    let supplier = format!("{} [{id}]", adapter.name(), id = adapter.id());

    let mut products = Vec::new();
    for row in rows.iter().skip(header_idx + 1) {
        let get = |col: Option<usize>| col.map(|i| cell_text(&row[i])).unwrap_or_default();
        let mut sku = get(Some(map.sku));
        let description = get(Some(map.description));
        let mut barcode = map
            .barcode
            .map(|i| get(Some(i)))
            .filter(|s| !s.is_empty());
        // CVA: el SKU real es el "Codigo de Fabricante" (la Clave es su
        // código interno) y manda la regla de identidad: lo que va antes de
        // la primera coma. El código de barras es el de la columna UPC y, si
        // no trae, el que vaya tras la coma.
        let es_cva = adapter.id() == "cva";
        if es_cva {
            if let Some(pos) = headers.iter().position(|h| h.contains("CODIGO DE FABRICANTE")) {
                let partido = split_code(&get(Some(pos)));
                sku = partido.sku;
                if barcode.is_none() {
                    barcode = partido.barcode;
                }
            }
        }
        // El SKU es índice obligatorio: filas sin él, fuera. Un artículo de
        // CVA sin código utilizable («N/A») tampoco se importa.
        if sku.is_empty() || description.is_empty() || (es_cva && is_codeless(&sku)) {
            continue;
        }
        let cost = cell_decimal(&row[map.cost]).unwrap_or(Decimal::ZERO);
        let currency = map
            .currency
            .map(|i| match normalize(&cell_text(&row[i])).as_str() {
                "USD" | "DOLARES" | "DOLAR" | "US" => Currency::Usd,
                _ => Currency::Mxp,
            })
            .unwrap_or_else(|| adapter.default_currency());
        let mut stock = Stock::default();
        for (key, col) in &map.stocks {
            let qty = cell_decimal(&row[*col]).unwrap_or(Decimal::ZERO);
            let qty = u32::try_from(qty.max(Decimal::ZERO).round()).unwrap_or(0);
            match *key {
                "a_cen" => stock.a_cen = qty,
                "ave_2" => stock.ave_2 = qty,
                "cedis" => stock.cedis = qty,
                "cmal" => stock.cmal = qty,
                "gdl" => stock.gdl = qty,
                _ => {}
            }
        }
        let department = map
            .department
            .map(|i| cell_text(&row[i]))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                let sniffed = sniff_department(&description);
                if sniffed == "GENERAL" {
                    adapter.default_department()
                } else {
                    sniffed
                }
            });
        // CVA: existencias por flujo desde Disp y Disp CD.
        let mut stock_ensamble = stock.sellable();
        let mut stock_individual = stock.sellable();
        let mut cd_only = false;
        if adapter.id() == "cva" {
            let disp = headers
                .iter()
                .position(|h| h.contains("DISP"))
                .and_then(|i| cell_decimal(&row[i]).map(|d| u32::try_from(d.max(Decimal::ZERO).round()).unwrap_or(0)))
                .unwrap_or(0);
            let disp_cd = headers
                .iter()
                .position(|h| h.contains("DISP CD"))
                .and_then(|i| cell_decimal(&row[i]).map(|d| u32::try_from(d.max(Decimal::ZERO).round()).unwrap_or(0)))
                .unwrap_or(0);
            stock_ensamble = disp;
            stock_individual = disp + disp_cd;
            cd_only = disp == 0 && disp_cd > 0;
        }
        let (_kind, mut specs) = classify_full(&department, &description, &sku);
        // Capacidades generales (SSD/HDD y RAM ya las cubren sus ramas)
        if specs.capacity_raw.is_none() {
            if let Some((raw, gb)) = capacity_from_desc(&d_upper(&description)) {
                specs.capacity_raw = Some(raw);
                if specs.capacity_gb.is_none() {
                    specs.capacity_gb = Some(gb.min(i64::from(u16::MAX)) as u16);
                }
            }
        }
        products.push(ParsedProduct {
            sku,
            barcode,
            description,
            brand: map
                .brand
                .map(|i| get(Some(i)))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| adapter.default_brand()),
            department,
            price_amount: cost,
            price_currency: currency,
            on_promotion: map
                .promotion
                .map(|i| matches!(normalize(&cell_text(&row[i])).as_str(), "SI" | "S" | "YES" | "1" | "TRUE" | "P"))
                .unwrap_or(false),
            specs,
            supplier: adapter.id().to_string(),
            // Regla por proveedor: 'arroba' vende por CEN+AVE-2+CEDIS (ambos
            // flujos). 'cva' guarda Disp y Disp CD: con la regla única de CVA
            // (ensamble = Disp + Retail CDMX + CD México) queda ensamble = Disp
            // y venta = Disp + Disp CD; sin existencia para ensamble se marca
            // solo-CD para no usarlo en ensambles.
            // Otros proveedores: sin stock conocido (0).
            offer_stocks: if adapter.id() == "cva" {
                let mut m = BTreeMap::new();
                if stock_ensamble > 0 {
                    m.insert("disp".into(), stock_ensamble);
                }
                if stock_individual > stock_ensamble {
                    m.insert("disp_cd".into(), stock_individual - stock_ensamble);
                }
                m
            } else {
                let mut m = BTreeMap::new();
                for (w, q) in [
                    ("a_cen", stock.a_cen),
                    ("ave_2", stock.ave_2),
                    ("cedis", stock.cedis),
                    ("cmal", stock.cmal),
                    ("gdl", stock.gdl),
                ] {
                    if q > 0 {
                        m.insert(w.into(), q);
                    }
                }
                m
            },
            stock_ensamble,
            stock_individual,
            cd_only,
            kind_override: None,
            supplier_key: None,
        });
    }

    if products.is_empty() {
        return Err(String::from("El Excel no contiene productos legibles"));
    }

    Ok(ParsedCatalog {
        supplier,
        source_file,
        list_date,
        exchange_rate: rate,
        products,
    })
}

fn d_upper(s: &str) -> String {
    s.to_uppercase()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// Escribe un fixture embebido a un archivo temporal y lo importa.
    fn import_fixture(bytes: &[u8]) -> Result<ParsedCatalog, String> {
        let mut path = std::env::temp_dir();
        // XLSX empieza con "PK" (zip); el .xls de CVA es OLE2 (D0 CF).
        let ext = if bytes.starts_with(b"PK") { "xlsx" } else { "xls" };
        path.push(format!("lista-{}.{ext}", Uuid::new_v4()));
        {
            let mut f = std::fs::File::create(&path).unwrap();
            f.write_all(bytes).unwrap();
        }
        let result = import_xlsx(&path);
        std::fs::remove_file(&path).ok();
        result
    }

    const NYKNIU: &[u8] = include_bytes!("../tests/fixtures/lista_nykniu.xlsx");
    const GENERICO: &[u8] = include_bytes!("../tests/fixtures/lista_generico.xlsx");
    const CVA: &[u8] = include_bytes!("../tests/fixtures/lista_cva_sample.xls");
    const CVA_XLSX: &[u8] = include_bytes!("../tests/fixtures/lista_cva.xlsx");
    /// Códigos de fabricante con coma (identidad del SKU) y una fila sin código.
    const CVA_COMAS: &[u8] = include_bytes!("../tests/fixtures/lista_cva_comas.xlsx");

    /// El portal de CVA también publica .xlsx: el mismo adaptador debe
    /// reconocerlo por sus encabezados sin importar el formato del libro.
    #[test]
    fn cva_adapter_parses_xlsx_upload() {
        let cat = import_fixture(CVA_XLSX).expect("parsear CVA en xlsx");
        assert!(cat.supplier.contains("cva"), "supplier={}", cat.supplier);
        assert_eq!(cat.products.len(), 4);

        // Reglas de flujo: ensamble usa Disp; venta individual Disp+Disp CD
        let solo_cd = cat.products.iter().find(|p| p.sku == "COOL-FAB-1").unwrap();
        assert_eq!(solo_cd.stock_ensamble, 0);
        assert_eq!(solo_cd.stock_individual, 2);
        assert!(solo_cd.cd_only, "solo-CD marcado para el proveedor CVA");

        let normal = cat.products.iter().find(|p| p.sku == "KB-FAB-1").unwrap();
        assert_eq!(normal.stock_ensamble, 15);
        assert_eq!(normal.stock_individual, 18);
        assert!(!normal.cd_only);
        assert!(normal.on_promotion, "Promos 'P' = promoción");

        // Monedas de texto CVA
        let usd = cat.products.iter().find(|p| p.sku == "HDMI-FAB-1").unwrap();
        assert_eq!(usd.price_currency, Currency::Usd);
        let mxn = cat.products.iter().find(|p| p.sku == "KB-FAB-1").unwrap();
        assert_eq!(mxn.price_currency, Currency::Mxp);

        // UPC como código de barras
        let barcode = cat.products.iter().find(|p| p.sku == "HDMI-FAB-1").unwrap();
        assert_eq!(barcode.barcode.as_deref(), Some("750349871001"));
    }

    /// El lector BIFF (.xls) con el fixture sintético de CVA (los datos
    /// reales del proveedor no se publican en el repositorio).
    #[test]
    fn cva_adapter_parses_disp_and_cd() {
        let cat = import_fixture(CVA).expect("parsear lista CVA en .xls");
        assert!(cat.supplier.contains("cva"), "supplier={}", cat.supplier);
        assert_eq!(cat.exchange_rate, None, "CVA no trae T.C");
        assert_eq!(cat.products.len(), 4);

        // Reglas de flujo: ensamble usa Disp; venta individual Disp+Disp CD
        let solo_cd = cat.products.iter().find(|p| p.sku == "COOL-FAB-1").unwrap();
        assert_eq!(solo_cd.stock_ensamble, 0);
        assert_eq!(solo_cd.stock_individual, 2);
        assert!(solo_cd.cd_only, "solo-CD marcado para el proveedor CVA");

        let normal = cat.products.iter().find(|p| p.sku == "KB-FAB-1").unwrap();
        assert_eq!(normal.stock_ensamble, 15);
        assert_eq!(normal.stock_individual, 18);
        assert!(!normal.cd_only);
        assert!(normal.on_promotion, "Promos 'P' = promoción");

        // Monedas de texto CVA
        let usd = cat.products.iter().find(|p| p.sku == "HDMI-FAB-1").unwrap();
        assert_eq!(usd.price_currency, Currency::Usd);
        let mxn = cat.products.iter().find(|p| p.sku == "KB-FAB-1").unwrap();
        assert_eq!(mxn.price_currency, Currency::Mxp);

        // UPC como código de barras
        let barcode = cat.products.iter().find(|p| p.sku == "HDMI-FAB-1").unwrap();
        assert_eq!(barcode.barcode.as_deref(), Some("750349871001"));
    }

    #[test]
    fn nykniu_adapter_parses_format_and_specs() {
        let cat = import_fixture(NYKNIU).expect("parsear lista NYKNIU");
        assert!(cat.supplier.contains("arroba"));
        assert_eq!(cat.exchange_rate, Some(rust_decimal_macros::dec!(18.75)));
        assert_eq!(cat.list_date.as_deref(), Some("2026-10-20"));
        assert_eq!(cat.products.len(), 4);

        let cpu = cat.products.iter().find(|p| p.sku == "100-100001582WOF").unwrap();
        let kind = classify_kind(&cpu.department, &cpu.description, &cpu.sku);
        assert!(matches!(kind, ComponentKind::Cpu));
        assert_eq!(cpu.specs.includes_cooler, Some(false));
        assert_eq!(cpu.price_currency, Currency::Usd);

        let case = cat.products.iter().find(|p| p.sku == "EV-1015").unwrap();
        let (kind, specs) = classify_full(&case.department, &case.description, &case.sku);
        assert!(matches!(kind, ComponentKind::Case));
        assert_eq!(specs.includes_psu, Some(true));
        assert_eq!(specs.psu_watts, Some(700));
        assert_eq!(case.offer_stocks.get("cedis"), Some(&2));
        assert_eq!(case.offer_stocks.get("cmal"), Some(&9));
        assert!(case.on_promotion);

        let cooler = cat.products.iter().find(|p| p.sku == "ENF-LQ-240").unwrap();
        let kind = classify_kind(&cooler.department, &cooler.description, &cooler.sku);
        assert!(matches!(kind, ComponentKind::CoolerLiquid));
    }

    #[test]
    fn generic_adapter_sniffs_kind_from_description() {
        let cat = import_fixture(GENERICO).expect("parsear lista genérica");
        assert!(cat.supplier.contains("generico"));
        assert_eq!(cat.exchange_rate, None, "el proveedor genérico no trae T.C");
        assert_eq!(cat.products.len(), 3);

        let psu = cat.products.iter().find(|p| p.sku == "GEN-PSU-750").unwrap();
        let kind = classify_kind(&psu.department, &psu.description, &psu.sku);
        assert!(matches!(kind, ComponentKind::Psu));
        assert_eq!(psu.specs.wattage, Some(750));
        assert_eq!(psu.price_currency, Currency::Mxp, "moneda por defecto");

        let sodimm = cat.products.iter().find(|p| p.sku == "GEN-RAM-8").unwrap();
        let (kind, specs) = classify_full(&sodimm.department, &sodimm.description, &sodimm.sku);
        assert!(matches!(kind, ComponentKind::Ram));
        assert_eq!(specs.ram_form.as_deref(), Some("SODIMM"));
        assert_eq!(specs.capacity_gb, Some(8));
    }

    /// Los artículos de un departamento de software (licencias, add-ons)
    /// clasifican como tipo «software» y sin specs; el hardware cuya
    /// descripción solo MENCIONA la palabra sigue clasificando como hardware.
    #[test]
    fn software_department_classifies_as_software() {
        let (kind, specs) = classify_full("SOFTWARE", "MICROSOFT WINDOWS 11 PRO LICENCIA", "X");
        assert!(matches!(kind, ComponentKind::Software), "vino {kind:?}");
        assert_eq!(specs, Specs::default());

        let (kind, _) = classify_full("MONITORES", "MONITOR LED 24 CON SOFTWARE DE CALIBRACION", "X");
        assert!(matches!(kind, ComponentKind::Monitor), "vino {kind:?}");

        // Sin columna de departamento: la descripción se husmea igual.
        assert_eq!(sniff_department("MICROSOFT WINDOWS 11 PRO LICENCIA SOFTWARE"), "SOFTWARE");
        assert_eq!(sniff_department("MONITOR LED 24 CON SOFTWARE DE CALIBRACION"), "MONITORES");
    }

    /// Identidad del SKU de CVA: lo que va antes de la primera coma. El
    /// código de barras es el primer trozo posterior de 12 a 14 dígitos.
    #[test]
    fn split_code_keeps_the_text_before_the_first_comma() {
        // Con coma y código de barras de 13 dígitos.
        let partido = split_code("ABC-1,7501234567890");
        assert_eq!(partido.sku, "ABC-1");
        assert_eq!(partido.barcode.as_deref(), Some("7501234567890"));
        // Lo que sigue no es un UPC: se guarda el SKU y nada más.
        let partido = split_code("MODELO-X,ALTERNO-1");
        assert_eq!(partido.sku, "MODELO-X");
        assert_eq!(partido.barcode, None);
        // 8 dígitos forman parte del modelo: no es código de barras.
        let partido = split_code("MOD-8,02121881");
        assert_eq!(partido.sku, "MOD-8");
        assert_eq!(partido.barcode, None);
        // El primer trozo de 12 a 14 dígitos; los demás se ignoran.
        let partido = split_code("P/2,0123456789012,ALT");
        assert_eq!(partido.sku, "P/2");
        assert_eq!(partido.barcode.as_deref(), Some("0123456789012"));
        // Sin coma, el SKU es el código completo.
        let partido = split_code("100-100000457BOX");
        assert_eq!(partido.sku, "100-100000457BOX");
        assert_eq!(partido.barcode, None);

        // Recorta espacios en los extremos de cada trozo.
        let partido = split_code("  ABC-1 , 7501234567890 ");
        assert_eq!(partido.sku, "ABC-1");
        assert_eq!(partido.barcode.as_deref(), Some("7501234567890"));

        // Solo dígitos del 0 al 9, de 12 a 14.
        for (codigo, esperado) in [
            ("A,75012345678901", Some("75012345678901")), // 14
            ("A,750123456789", Some("750123456789")),     // 12
            ("A,750123456789012", None),                   // 15
            ("A,75012345678A", None),                      // letra
            ("A,7501234567８9", None),                     // dígito no ASCII
            ("A,ABC-7501234567890", None),                 // no son solo dígitos
        ] {
            assert_eq!(split_code(codigo).barcode.as_deref(), esperado, "{codigo}");
        }
        assert_eq!(split_code("").sku, "");
        assert_eq!(split_code(",7501234567890").sku, "", "el SKU puede quedar vacío");
    }

    /// Un artículo sin código utilizable no se importa.
    #[test]
    fn codeless_codes_are_detected() {
        for codigo in ["", "   ", "N/A", "n/a", " NA ", "NA"] {
            assert!(is_codeless(codigo), "{codigo:?} debe detectarse como sin código");
        }
        for codigo in ["ABC-1", "N/A-1", "NA-2", "XNA", "0", "-"] {
            assert!(!is_codeless(codigo), "{codigo:?} es un código utilizable");
        }
        assert!(is_codeless(&split_code("N/A").sku));
        assert!(is_codeless(&split_code(" ,7501234567890").sku), "sin SKU antes de la coma");
        assert!(!is_codeless(&split_code("ABC-1,7501234567890").sku));
    }

    /// El Excel de CVA pasa por la misma regla de identidad del SKU. El
    /// fixture trae una fila por caso: código de barras propio en el código,
    /// columna UPC que manda, trozo que es parte del modelo, tres trozos,
    /// una fila sin código («N/A») y un código sin coma.
    #[test]
    fn cva_excel_splits_comma_codes() {
        let cat = import_fixture(CVA_COMAS).expect("parsear CVA con comas");
        assert_eq!(cat.products.len(), 5, "la fila sin código queda fuera");
        let producto = |sku: &str| {
            cat.products
                .iter()
                .find(|p| p.sku == sku)
                .unwrap_or_else(|| panic!("falta {sku}"))
        };

        // El código de barras sale del código cuando la columna UPC viene vacía.
        assert_eq!(producto("CAB-FAB-1").barcode.as_deref(), Some("7501234567890"));
        // La columna UPC manda sobre el trozo del código (que aquí no es un UPC).
        assert_eq!(producto("ADAP-FAB-1").barcode.as_deref(), Some("7501234567893"));
        // Un trozo de 8 dígitos forma parte del modelo: no es código de barras.
        assert_eq!(producto("FAN-FAB-1").barcode, None);
        // El primer trozo de 12 a 14 dígitos; los demás se ignoran.
        assert_eq!(producto("KIT-FAB-1").barcode.as_deref(), Some("0123456789012"));
        // Sin coma no cambia nada.
        assert_eq!(producto("MON-FAB-1").barcode.as_deref(), Some("7501234567895"));
        assert!(
            cat.products.iter().all(|p| !p.sku.contains(',')),
            "ningún SKU queda con coma: {:?}",
            cat.products.iter().map(|p| p.sku.as_str()).collect::<Vec<_>>()
        );
        // Las existencias del Excel no cambian: ensamble usa Disp.
        assert_eq!(producto("CAB-FAB-1").stock_ensamble, 9);
        assert_eq!(producto("ADAP-FAB-1").stock_individual, 5);
    }

    /// Especificaciones de una subcategoría sin SKU (la terminación del SKU
    /// solo importa para el disipador incluido).
    fn specs_de(sub: Subcategory, descripcion: &str) -> Specs {
        extract_specs(sub, descripcion, "")
    }

    /// Lo que el texto dice del socket, en su valor canónico: la forma
    /// explícita, la de CVA y cualquier otro LGA de 3 a 4 dígitos.
    #[test]
    fn socket_reads_the_cva_form() {
        for (descripcion, esperado) in [
            ("PROCESADOR PRUEBA S-1700", Some("LGA1700")),
            ("PROCESADOR PRUEBA S-AM4", Some("AM4")),
            ("MB PRUEBA S-1851", Some("LGA1851")),
            ("MB PRUEBA (S-1151)", Some("LGA1151")),
            ("PROCESADOR PRUEBA LGA1200 2.5GHZ", Some("LGA1200")),
            ("MB PRUEBA SOCKET AM5", Some("AM5")),
            ("MB PRUEBA SOCKET LGA2011-3", Some("LGA2011")),
            ("PROCESADOR PRUEBA LGA3647", Some("LGA3647")),
            // No se dice nada: vacío. Ni un número suelto ni un guion sin forma.
            ("PROCESADOR PRUEBA 2.5GHZ", None),
            ("PROCESADOR PRUEBA S1700", None),
            ("PROCESADOR PRUEBA S-17000", None),
        ] {
            assert_eq!(socket_from(descripcion).as_deref(), esperado, "{descripcion}");
        }
    }

    /// Si el texto no dice el socket, una tarjeta madre lo infiere por su
    /// chipset. Fuera de tarjetas madre no se infiere.
    #[test]
    fn socket_from_chipset_on_motherboards() {
        let socket = |d: &str| specs_de(Subcategory::Motherboards, d).socket;
        assert_eq!(socket("MB PRUEBA B760M / MICRO ATX").as_deref(), Some("LGA1700"));
        assert_eq!(socket("MB PRUEBA X670E").as_deref(), Some("AM5"));
        assert_eq!(socket("MB PRUEBA H410M").as_deref(), Some("LGA1200"));
        assert!(socket("MB PRUEBA B840").is_none(), "B840 existe para Intel y para AMD");

        // El guion corta el token: «B760M-A» cuenta como B760.
        assert_eq!(socket("MB PRUEBA B760M-A AX6").as_deref(), Some("LGA1700"));
        // Lo que sigue al chipset son solo letras.
        assert!(socket("MB PRUEBA B7602").is_none());
        // Un chipset que no está en la tabla no se adivina.
        assert!(socket("MB PRUEBA H110M").is_none());
        // Lo que dice el texto manda sobre el chipset.
        assert_eq!(socket("MB PRUEBA B760M S-1200").as_deref(), Some("LGA1200"));

        // Solo en tarjetas madre.
        assert!(specs_de(Subcategory::Cpus, "PROCESADOR PRUEBA B760M").socket.is_none());
        assert!(specs_de(Subcategory::Cases, "GABINETE PRUEBA B760M").socket.is_none());
    }

    /// Si el texto no dice el socket, un procesador Intel de escritorio lo
    /// infiere por su generación. Portátiles, AMD y lo demás quedan vacíos.
    #[test]
    fn socket_from_intel_desktop_generation_only() {
        let socket = |d: &str| specs_de(Subcategory::Cpus, d).socket;
        assert_eq!(socket("PROCESADOR INTEL CORE I5-12400 2.5GHZ").as_deref(), Some("LGA1700"));
        assert_eq!(socket("INTEL CORE I9-10900K").as_deref(), Some("LGA1200"));
        assert_eq!(socket("INTEL CORE ULTRA 7 265K").as_deref(), Some("LGA1851"));
        assert!(socket("INTEL CORE I5-1135G7").is_none(), "portátil: no se adivina");
        assert!(socket("AMD RYZEN 5 5500").is_none(), "de AMD no se infiere nada");

        // Generaciones y sufijos de escritorio.
        assert_eq!(socket("PROCESADOR INTEL CORE I5-9400F").as_deref(), Some("LGA1151"));
        assert_eq!(socket("PROCESADOR INTEL CORE I5-6600").as_deref(), Some("LGA1151"));
        assert_eq!(socket("PROCESADOR INTEL CORE I7-11700T").as_deref(), Some("LGA1200"));
        assert_eq!(socket("PROCESADOR INTEL CORE I7-14700KF").as_deref(), Some("LGA1700"));
        assert_eq!(socket("PROCESADOR INTEL CORE ULTRA 5 245KF").as_deref(), Some("LGA1851"));

        // Portátiles y generaciones viejas, cuyo socket era otro.
        assert!(socket("PROCESADOR INTEL CORE I5-1235U").is_none());
        assert!(socket("PROCESADOR INTEL CORE I7-13700H").is_none());
        assert!(socket("PROCESADOR INTEL CORE ULTRA 7 155H").is_none());
        assert!(socket("PROCESADOR INTEL CORE I5-650").is_none(), "primera generación");
        assert!(socket("PROCESADOR INTEL CORE I7-2600K").is_none(), "segunda generación");
        assert_eq!(socket("PROCESADOR INTEL CORE I5-12400").as_deref(), Some("LGA1700"), "sufijo vacío");

        // Lo que dice el texto manda sobre la generación.
        assert_eq!(socket("PROCESADOR INTEL CORE I5-12400 S-1200").as_deref(), Some("LGA1200"));

        // Solo en procesadores.
        assert!(specs_de(Subcategory::Motherboards, "MB PRUEBA CORE I5-12400").socket.is_none());
        assert!(specs_de(Subcategory::Cases, "GABINETE CORE I5-12400").socket.is_none());
    }

    /// El tipo de disco y que sea interno salen de la subcategoría.
    #[test]
    fn storage_kind_follows_the_subcategory() {
        let hdd = specs_de(Subcategory::InternalHdd, "DISCO DURO 2TB 7200RPM");
        assert_eq!((hdd.storage_kind, hdd.internal), (Some(StorageKind::Hdd), Some(true)));

        let ssd = specs_de(Subcategory::InternalSsd, "SSD 480GB SATA");
        assert_eq!((ssd.storage_kind, ssd.internal), (Some(StorageKind::Ssd), Some(true)));

        let usb = specs_de(Subcategory::UsbDrives, "MEMORIA USB 64GB 3.0");
        assert_eq!((usb.storage_kind, usb.internal), (None, None));
    }

    /// La fuente del gabinete se lee del texto.
    #[test]
    fn case_with_and_without_psu() {
        let sin = specs_de(Subcategory::Cases, "GABINETE ATX SIN FUENTE DE PODER");
        assert_eq!((sin.includes_psu, sin.psu_watts), (Some(false), None));
        let con = specs_de(Subcategory::Cases, "GABINETE ATX CON FUENTE DE PODER DE 500W");
        assert_eq!((con.includes_psu, con.psu_watts), (Some(true), Some(500)));
        let mudo = specs_de(Subcategory::Cases, "GABINETE ATX");
        assert_eq!((mudo.includes_psu, mudo.psu_watts), (Some(false), None));

        for descripcion in ["GABINETE ATX INCLUYE FUENTE 700W", "GABINETE ATX FUENTE INCLUIDA DE 700 W"] {
            let g = specs_de(Subcategory::Cases, descripcion);
            assert_eq!((g.includes_psu, g.psu_watts), (Some(true), Some(700)), "{descripcion}");
        }
        // Dice que la incluye pero no cuántos watts.
        let sin_watts = specs_de(Subcategory::Cases, "GABINETE ATX CON FUENTE");
        assert_eq!((sin_watts.includes_psu, sin_watts.psu_watts), (Some(true), None));
    }

    /// Lo que ya se leía hoy se sigue leyendo igual, con la función nueva.
    #[test]
    fn specs_keep_their_current_behavior() {
        // Procesador: socket y disipador incluido.
        let caja = extract_specs(Subcategory::Cpus, "PROCESADOR INTEL CORE I5-12400 S-1700 CON DISIPADOR", "PRUEBA-1");
        assert_eq!(caja.socket.as_deref(), Some("LGA1700"));
        assert_eq!(caja.includes_cooler, Some(true));
        assert_eq!(extract_specs(Subcategory::Cpus, "PROCESADOR PRUEBA 2.5GHZ", "PRUEBA-12400-BOX").includes_cooler, Some(true));
        assert_eq!(extract_specs(Subcategory::Cpus, "PROCESADOR PRUEBA 2.5GHZ", "prueba-12400-wof").includes_cooler, Some(false));
        assert_eq!(specs_de(Subcategory::Cpus, "PROCESADOR PRUEBA SIN DISIPADOR").includes_cooler, Some(false));
        assert_eq!(specs_de(Subcategory::Cpus, "PROCESADOR PRUEBA NO INCLUYE DISIPADOR").includes_cooler, Some(false));
        assert_eq!(specs_de(Subcategory::Cpus, "PROCESADOR PRUEBA").includes_cooler, None);

        // Memoria: DDR, capacidad y forma.
        let ram = specs_de(Subcategory::Ram, "MEMORIA DDR4 16GB 3200MHZ DIMM");
        assert_eq!(
            (ram.ddr.as_deref(), ram.capacity_gb, ram.capacity_raw.as_deref(), ram.ram_form.as_deref()),
            (Some("DDR4"), Some(16), Some("16GB"), Some("DIMM"))
        );
        let sodimm = specs_de(Subcategory::Ram, "MEMORIA SODIMM DDR5 8GB");
        assert_eq!(
            (sodimm.ddr.as_deref(), sodimm.capacity_gb, sodimm.ram_form.as_deref()),
            (Some("DDR5"), Some(8), Some("SODIMM"))
        );

        // Monitor: pulgadas.
        assert_eq!(specs_de(Subcategory::Monitors, "MONITOR LED 24IN 5MS HDMI").inches.as_deref(), Some("24"));

        // Fuente: vatiaje.
        assert_eq!(specs_de(Subcategory::Psus, "FUENTE DE PODER 650W 80 PLUS BRONZE").wattage, Some(650));

        // Tarjeta de video: VRAM.
        let gpu = specs_de(Subcategory::Gpus, "GPU PRUEBA RTX 4060 8GB GDDR6");
        assert_eq!((gpu.vram.as_deref(), gpu.capacity_raw.as_deref()), (Some("8GB"), Some("8GB")));
    }

    /// Lo que ya se leía hoy de la tarjeta madre y la tarjeta de expansión.
    #[test]
    fn motherboard_and_card_specs_keep_their_current_behavior() {
        // RF-08, CA-1.
        let mb = specs_de(Subcategory::Motherboards, "MB PRUEBA B760 S-1700 / MICRO ATX");
        assert_eq!(mb.socket.as_deref(), Some("LGA1700"));
        assert_eq!(mb.form_factor.as_deref(), Some("MICRO ATX"));
        assert_eq!(specs_de(Subcategory::Motherboards, "MB PRUEBA MINI ITX").form_factor.as_deref(), Some("MINI ITX"));
        assert_eq!(specs_de(Subcategory::Motherboards, "MB PRUEBA ATX").form_factor.as_deref(), Some("ATX"));
        assert_eq!(specs_de(Subcategory::Motherboards, "MB PRUEBA MATX").form_factor.as_deref(), Some("MICRO ATX"));
        assert_eq!(specs_de(Subcategory::Motherboards, "MB PRUEBA").form_factor, None);

        // Solo la tarjeta de red es «red»; otra tarjeta de expansión no.
        assert_eq!(specs_de(Subcategory::NetworkCards, "TARJETA DE RED PCI EXPRESS GIGABIT").card_type.as_deref(), Some("red"));
        assert_eq!(specs_de(Subcategory::ExpansionCards, "TARJETA PCI EXPRESS USB 3.0 2 PUERTOS").card_type, None);
    }
}
