//! Consultas e importación al feed XML de CVA.
//!
//! La autenticación es por IP (dar de alta la IP del local en el portal de
//! CVA); la app solo necesita el NÚMERO DE CLIENTE. Solo el CATÁLOGO
//! COMPLETO (`grupo=%`) depende del horario 19:01–08:59: fuera de él
//! devuelve `<articulos></articulos>` vacío sin error. Por grupo y por
//! SKU el servicio responde todo el día, así que un resultado vacío en
//! esas consultas NO se atribuye al horario (se devuelve como lista
//! vacía y quien llama lo cuenta como «no encontrado»).
//!
//! Parámetros usados: `marca`, `grupo`, `clave`, `codigo` (nuestro SKU),
//! `sucursales=1` (existencias por sucursal), `promos=1` (promociones) y
//! `subgpo=1` (subgrupo, para separar p. ej. fuentes de poder de UPS).
//! Wildcard: `%`.

use quick_xml::events::Event;
use quick_xml::Reader;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::db;
use crate::domain::classification::{classify_cva, kind_of};
use crate::domain::money::Currency;
use crate::suppliers::{ParsedProduct, is_codeless, split_code};

/// URL base del feed (los parámetros se agregan por consulta).
pub const FEED_BASE_URL: &str =
    "https://www.grupocva.com/catalogo_clientes_xml/lista_precios.xml";

/// Clave de la tabla `settings` con el número de cliente.
pub const SETTING_CLIENTE: &str = "cva_feed_cliente";

/// Etiquetas del `<item>` que NO son sucursales (normalizadas: minúsculas,
/// sin guiones bajos). Todo entero que aparezca con otra etiqueta se trata
/// como existencia de sucursal (RETAIL_CDMX, VENTAS_*, …).
const SCALAR_TAGS: &[&str] = &[
    "clave", "esproducto esd", "codigo fabricante", "codigo_fabricante",
    "descripcion", "solucion", "grupo", "subgrupo", "marca", "garantia",
    "clase", "disponible", "precio", "moneda", "ficha tecnica",
    "ficha comercial", "imagen", "disponiblecd", "totaldescuento",
    "monedadescuento", "preciodescuento", "monedapreciodescuento",
    "clavepromocion", "descripcionpromocion", "vencimientopromocion",
    "disponibleenpromocion", "tipoproducto", "iddepartamento", "departamento",
];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FeedConfig {
    /// Número de cliente asignado por CVA (la auth real es por IP).
    #[serde(default)]
    pub cliente: String,
}

impl FeedConfig {
    pub fn is_configured(&self) -> bool {
        !self.cliente.trim().is_empty()
    }
}

/// Promoción tal como viene en el `<item>`.
#[derive(Debug, Clone, Default)]
pub struct CvaPromo {
    pub clave: Option<String>,
    pub descripcion: Option<String>,
    pub vencimiento: Option<String>,
    /// `PrecioDescuento`: el precio OFERTA (no el monto del descuento).
    pub precio_descuento: Option<String>,
    pub moneda: Option<String>,
    pub disponible: Option<i64>,
}

/// Un `<item>` del feed, ya parseado. Las etiquetas numéricas que no son
/// escalares conocidas se acumulan como sucursales.
#[derive(Debug, Clone, Default)]
pub struct CvaItem {
    pub clave: String,
    pub codigo_fabricante: String,
    pub descripcion: String,
    pub grupo: String,
    pub subgrupo: String,
    pub solucion: String,
    pub marca: String,
    pub precio: String,
    pub moneda: String,
    /// `<disponible>`: existencia general; puede venir negativa.
    pub disponible: i64,
    /// `<disponibleCD>`: existencia en el centro de distribución.
    pub disponible_cd: i64,
    pub promo: Option<CvaPromo>,
    /// (etiqueta original, cantidad) — p. ej. ("RETAIL_CDMX", 5).
    pub sucursales: Vec<(String, i64)>,
    /// SKU con el que se guarda; `None` = el que resulta del código. Lo fija
    /// `resolve_repeated` cuando un código tiene varias descripciones.
    pub sku_final: Option<String>,
}

impl CvaItem {
    /// Almacén canónico para `warehouses`: retail_cdmx, cdm_mexico,
    /// ventas_guadalajara…
    pub fn warehouse_key(tag: &str) -> String {
        match tag.to_ascii_uppercase().as_str() {
            "RETAIL_CDMX" => "retail_cdmx".into(),
            "CENTRO_DE_DISTRIBUCION_MEXICO" => "cdm_mexico".into(),
            other => other.to_lowercase(),
        }
    }

    fn branch_qty(&self, tag: &str) -> u32 {
        self.sucursales
            .iter()
            .find(|(t, _)| t.eq_ignore_ascii_case(tag))
            .map(|(_, q)| (*q).max(0) as u32)
            .unwrap_or(0)
    }

    /// Existencia para ENSAMBLES: disponible + Retail CDMX + Centro de
    /// Distribución México. Un almacén que viene negativo cuenta como 0.
    pub fn stock_ensamble(&self) -> u32 {
        self.disponible.max(0) as u32
            + self.branch_qty("RETAIL_CDMX")
            + self.branch_qty("CENTRO_DE_DISTRIBUCION_MEXICO")
    }

    /// Existencia para VENTA INDIVIDUAL: todos los almacenes — disponible,
    /// disponibleCD y las sucursales —, cada uno con su negativo recortado.
    pub fn stock_individual(&self) -> u32 {
        self.disponible.max(0) as u32
            + self.disponible_cd.max(0) as u32
            + self
                .sucursales
                .iter()
                .map(|(_, q)| (*q).max(0) as u32)
                .sum::<u32>()
    }

    /// Almacenes con existencia (solo cantidades > 0): las sucursales y los
    /// dos propios del feed, `disp` y `disp_cd`.
    pub fn offer_stocks(&self) -> std::collections::BTreeMap<String, u32> {
        let mut out: std::collections::BTreeMap<String, u32> = self
            .sucursales
            .iter()
            .filter(|(_, q)| *q > 0)
            .map(|(tag, q)| (Self::warehouse_key(tag), (*q).max(0) as u32))
            .collect();
        if self.disponible > 0 {
            out.insert("disp".into(), self.disponible as u32);
        }
        if self.disponible_cd > 0 {
            out.insert("disp_cd".into(), self.disponible_cd as u32);
        }
        out
    }

    /// Precio de la promo SOLO si `PrecioDescuento` es un número válido.
    /// El feed trae el texto «Sin Descuento» cuando no hay promoción (la
    /// etiqueta puede aparecer aunque el resto de campos esté vacío).
    pub fn promo_price(&self) -> Option<Decimal> {
        let raw = self.promo.as_ref()?.precio_descuento.as_deref()?.trim();
        if raw.is_empty() {
            return None;
        }
        Decimal::from_str_exact(raw)
            .ok()
            .filter(|d| *d >= Decimal::ZERO)
    }

    /// Fila de promoción para `offer_promos`: solo si hay precio numérico
    /// válido — sin él no hay promo real que registrar.
    pub fn promo_row(&self) -> Option<db::OfferPromoRow> {
        self.promo_price()?;
        let p = self.promo.as_ref()?;
        Some(db::OfferPromoRow {
            clave: p.clave.clone(),
            descripcion: p.descripcion.clone(),
            vencimiento: p.vencimiento.clone(),
            precio_descuento: p.precio_descuento.clone(),
            moneda: p.moneda.clone(),
            disponible: p.disponible,
        })
    }
}

/// Cotización para consultas puntuales (comando `cva_feed_query`).
#[derive(Debug, Clone, Serialize)]
pub struct FeedQuote {
    /// El SKU con el que se guardaría (sin la coma).
    pub sku: String,
    /// El código de fabricante tal como viene en el feed.
    pub codigo: String,
    /// Clave interna de CVA de la publicación.
    pub clave: String,
    pub description: String,
    pub group: String,
    pub brand: String,
    /// Precio efectivo: el de promoción cuando existe (decisión autorizada).
    pub price: String,
    pub currency: String,
    pub promo_price: Option<String>,
    pub promo_description: Option<String>,
    pub promo_vencimiento: Option<String>,
    pub branches: Vec<(String, i64)>,
}

pub fn get_config(conn: &rusqlite::Connection) -> Option<FeedConfig> {
    let cliente = db::get_setting(conn, SETTING_CLIENTE)?;
    Some(FeedConfig { cliente })
}

pub fn set_config(conn: &rusqlite::Connection, config: &FeedConfig) -> Result<(), String> {
    db::set_setting(conn, SETTING_CLIENTE, config.cliente.trim()).map_err(|e| e.to_string())
}

/// ¿Estamos dentro del horario de servicio (19:01–08:59, hora local)?
pub fn within_service_hours(now: chrono::DateTime<chrono::Local>) -> bool {
    use chrono::Timelike;
    let (h, m) = (now.hour(), now.minute());
    h > 19 || (h == 19 && m >= 1) || h < 8 || (h == 8 && m <= 59)
}

fn encode_param(value: &str) -> String {
    value
        .replace('%', "%25")
        .replace('&', "%26")
        .replace(' ', "%20")
}

/// Construye la URL del feed con los filtros dados (`None` = `%`).
pub fn build_url(
    cliente: &str,
    marca: Option<&str>,
    grupo: Option<&str>,
    clave: Option<&str>,
    codigo: Option<&str>,
) -> String {
    format!(
        "{}?cliente={}&marca={}&grupo={}&clave={}&codigo={}&sucursales=1&promos=1&subgpo=1",
        FEED_BASE_URL,
        encode_param(cliente),
        encode_param(marca.unwrap_or("%")),
        encode_param(grupo.unwrap_or("%")),
        encode_param(clave.unwrap_or("%")),
        encode_param(codigo.unwrap_or("%")),
    )
}

/// Descarga y parsea el feed para los filtros dados.
pub fn fetch_items(
    cliente: &str,
    marca: Option<&str>,
    grupo: Option<&str>,
    clave: Option<&str>,
    codigo: Option<&str>,
) -> Result<Vec<CvaItem>, String> {
    let url = build_url(cliente, marca, grupo, clave, codigo);
    let resp = ureq::get(&url)
        .timeout(std::time::Duration::from_secs(120))
        .call()
        .map_err(|e| format!("Error consultando CVA: {e}"))?;
    let body = resp
        .into_string()
        .map_err(|e| format!("Error leyendo la respuesta de CVA: {e}"))?;
    let items = parse_xml(&body)?;
    // Solo el CATÁLOGO COMPLETO depende del horario (19:01–08:59): fuera
    // de él el servicio devuelve la lista vacía sin error. Por grupo y por
    // SKU responde todo el día: un vacío se devuelve tal cual y quien
    // llama lo cuenta como «no encontrado».
    if items.is_empty() && grupo.is_none() && clave.is_none() && codigo.is_none()
        && !within_service_hours(chrono::Local::now())
    {
        use chrono::Timelike;
        let now = chrono::Local::now();
        return Err(format!(
            "CVA devolvió 0 artículos y son las {:02}:{:02} — fuera del horario 19:01–08:59 el catálogo completo siempre devuelve la lista vacía.",
            now.hour(),
            now.minute(),
        ));
    }
    Ok(items)
}

/// Descarga SIN candado de un plan de CVA: el bucle de grupos del import.
/// El resultado va a `AppState::apply_cva_download` para aplicarlo con
/// candado. Solo el catálogo completo depende del horario: por grupo el
/// servicio responde todo el día.
pub fn download_cva(
    plan: &crate::store::CvaImportPlan,
) -> Result<crate::store::CvaImportDownload, String> {
    // `collect` solo acumula: las publicaciones repetidas de un código se
    // resuelven sobre TODO lo bajado al aplicar, porque el mismo código
    // puede venir en más de un grupo.
    let mut items: Vec<CvaItem> = Vec::new();
    let mut groups: Vec<(String, usize)> = Vec::new();
    let full_import = plan.group_filters.is_empty();

    let mut collect = |grupo: Option<&str>| -> Result<(), String> {
        let bajados = fetch_items(&plan.cliente, plan.marca.as_deref(), grupo, None, None)?;
        let label = grupo
            .map(|g| g.trim_matches('%').to_string())
            .unwrap_or_else(|| "%".to_string());
        groups.push((label, bajados.len()));
        items.extend(bajados);
        Ok(())
    };

    if full_import {
        collect(None)?;
    } else {
        for g in &plan.group_filters {
            collect(Some(&format!("%{g}%")))?;
        }
    }

    Ok(crate::store::CvaImportDownload { items, groups })
}

/// Descarga SIN candado del refresh de una cotización: consulta el feed
/// SKU por SKU (el bucle de `refresh_assembly_feed`). El resultado va a
/// `AppState::apply_refresh` para aplicarlo con candado.
pub fn download_refresh(
    plan: &crate::store::CvaImportPlan,
) -> Result<crate::store::RefreshDownload, String> {
    let mut products: Vec<crate::suppliers::ParsedProduct> = Vec::new();
    let mut promos: BTreeMap<String, Option<crate::db::OfferPromoRow>> = BTreeMap::new();
    let mut items: Vec<crate::store::RefreshItem> = Vec::new();
    let mut skipped = 0usize;
    let mut not_found = 0usize;

    for referencia in &plan.skus {
        let sku = referencia.sku.as_str();
        // Se pregunta por el código sin coma ni clave: es lo que entiende
        // el servicio. La publicación se elige por la clave guardada.
        let feed = fetch_items(
            &plan.cliente,
            plan.marca.as_deref(),
            None,
            None,
            Some(query_code(sku)),
        )?;
        let Some(item) = pick_publication(&feed, referencia.clave.as_deref(), sku) else {
            not_found += 1;
            items.push(crate::store::RefreshItem {
                sku: sku.to_string(),
                found: false,
                description: String::new(),
                price: String::new(),
                currency: String::new(),
                stock_ensamble: 0,
                stock_individual: 0,
                promo_description: None,
            });
            continue;
        };
        match to_parsed_product(item) {
            Ok(mut parsed) => {
                // Se actualiza el PRODUCTO, no la publicación: conserva
                // su SKU (con la clave entre corchetes si la tiene) para
                // que el alta no cree un duplicado con el código pelado.
                parsed.sku = sku.to_string();
                promos.insert(sku.to_string(), item.promo_row());
                items.push(crate::store::RefreshItem {
                    sku: sku.to_string(),
                    found: true,
                    description: item.descripcion.clone(),
                    price: parsed.price_amount.to_string(),
                    currency: serde_json::to_value(parsed.price_currency)
                        .ok()
                        .and_then(|v| v.as_str().map(str::to_string))
                        .unwrap_or_default(),
                    stock_ensamble: parsed.stock_ensamble,
                    stock_individual: parsed.stock_individual,
                    promo_description: item.promo.as_ref().and_then(|p| p.descripcion.clone()),
                });
                products.push(parsed);
            }
            Err(_) => {
                skipped += 1;
                items.push(crate::store::RefreshItem {
                    sku: sku.to_string(),
                    found: false,
                    description: String::new(),
                    price: String::new(),
                    currency: String::new(),
                    stock_ensamble: 0,
                    stock_individual: 0,
                    promo_description: None,
                });
            }
        }
    }

    Ok(crate::store::RefreshDownload {
        products,
        promos,
        items,
        skipped,
        not_found,
    })
}

/// Parser tolerante del feed: acumula el texto de cada etiqueta hija de
/// `<item>`; las etiquetas numéricas no escalares son sucursales.
pub fn parse_xml(xml: &str) -> Result<Vec<CvaItem>, String> {
    const PROMO_TAGS: &[&str] = &[
        "TotalDescuento",
        "MonedaDescuento",
        "PrecioDescuento",
        "MonedaPrecioDescuento",
        "ClavePromocion",
        "DescripcionPromocion",
        "VencimientoPromocion",
        "DisponibleEnPromocion",
    ];

    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut items = Vec::new();
    let mut in_item = false;
    let mut current_tag: Option<String> = None;
    let mut promo_tag: Option<String> = None;
    let mut buf = String::new();
    let mut item = CvaItem::default();

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = e.name().as_ref().to_string();
                if name == "item" {
                    in_item = true;
                    item = CvaItem::default();
                    current_tag = None;
                    promo_tag = None;
                } else if in_item {
                    buf.clear();
                    if PROMO_TAGS.contains(&name.as_str()) {
                        promo_tag = Some(name);
                    } else {
                        current_tag = Some(name);
                    }
                }
            }
            Ok(Event::Text(t)) => {
                if in_item && (current_tag.is_some() || promo_tag.is_some()) {
                    buf.push_str(&t.xml_content(quick_xml::XmlVersion::Implicit1_0));
                }
            }
            Ok(Event::End(e)) => {
                let name = e.name().as_ref().to_string();
                if name == "item" {
                    items.push(std::mem::take(&mut item));
                    in_item = false;
                } else if in_item {
                    let text = buf.trim().to_string();
                    if let Some(pt) = promo_tag.take() {
                        assign_promo(&mut item, &pt, &text);
                    } else if let Some(ct) = current_tag.take() {
                        assign_scalar_or_branch(&mut item, &ct, &text);
                    }
                    buf.clear();
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(format!("XML de CVA inválido: {e}")),
            _ => {}
        }
    }
    Ok(items
        .into_iter()
        .filter(|i| !i.codigo_fabricante.is_empty())
        .collect())
}

fn assign_scalar(item: &mut CvaItem, tag: &str, text: &str) {
    match tag.to_ascii_lowercase().as_str() {
        "clave" => item.clave = text.to_string(),
        "codigo_fabricante" | "codigo fabricante" => item.codigo_fabricante = text.to_string(),
        "descripcion" => item.descripcion = text.to_string(),
        "grupo" => item.grupo = text.to_string(),
        "subgrupo" => item.subgrupo = text.to_string(),
        "solucion" => item.solucion = text.to_string(),
        "marca" => item.marca = text.to_string(),
        "precio" => item.precio = text.to_string(),
        "moneda" => item.moneda = text.to_string(),
        // Los dos almacenes propios del feed; un texto que no es entero cuenta como 0.
        "disponible" => item.disponible = text.trim().parse().unwrap_or(0),
        "disponiblecd" => item.disponible_cd = text.trim().parse().unwrap_or(0),
        _ => {}
    }
}

fn assign_scalar_or_branch(item: &mut CvaItem, tag: &str, text: &str) {
    let norm = tag.to_ascii_lowercase().replace('_', " ");
    if SCALAR_TAGS.contains(&norm.as_str()) {
        assign_scalar(item, &norm, &text);
    } else if let Ok(qty) = text.parse::<i64>() {
        item.sucursales.push((tag.to_string(), qty));
    }
}

fn assign_promo(item: &mut CvaItem, tag: &str, text: &str) {
    let promo = item.promo.get_or_insert_with(CvaPromo::default);
    let value = (!text.is_empty()).then(|| text.to_string());
    match tag {
        "ClavePromocion" => promo.clave = value,
        "DescripcionPromocion" => promo.descripcion = value,
        "VencimientoPromocion" => promo.vencimiento = value,
        "PrecioDescuento" => promo.precio_descuento = value,
        "MonedaPrecioDescuento" => promo.moneda = value,
        "DisponibleEnPromocion" => promo.disponible = text.parse::<i64>().ok(),
        _ => {}
    }
}

/// Marca canónica: recorta todo lo que va entre paréntesis («ASUS (OEM)» →
/// «ASUS») y colapsa espacios (decisión autorizada; sin tabla de alias).
pub fn canonicalize_brand(brand: &str) -> String {
    let mut out = String::new();
    let mut depth = 0usize;
    for ch in brand.trim().chars() {
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            c if depth == 0 => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn normalize(text: &str) -> String {
    crate::suppliers::normalize(text)
}

/// Descripción normalizada para agrupar publicaciones: mayúsculas, sin
/// acentos y con un solo espacio entre palabras.
fn descripcion_clave(descripcion: &str) -> String {
    normalize(descripcion)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Moneda del precio efectivo: la de la promo cuando manda, si no la del
/// artículo (misma regla que `to_parsed_product`).
fn moneda_efectiva(item: &CvaItem) -> Currency {
    if item.promo_price().is_some() {
        if let Some(m) = item
            .promo
            .as_ref()
            .and_then(|p| p.moneda.as_deref())
            .filter(|m| !m.trim().is_empty())
        {
            return parse_moneda(m);
        }
    }
    parse_moneda(&item.moneda)
}

/// Precio con el que se compara una publicación: el efectivo (el de la
/// promo si hay). Sin precio válido queda al final.
fn precio_efectivo(item: &CvaItem) -> Option<Decimal> {
    item.promo_price()
        .or_else(|| Decimal::from_str_exact(item.precio.trim()).ok())
}

/// Orden de preferencia entre publicaciones del mismo grupo: si el grupo
/// mezcla monedas gana la publicada en pesos, luego la más barata y, en
/// empate, la de clave menor.
fn orden_de_precio(item: &CvaItem, mezcla_monedas: bool) -> (bool, Option<Decimal>, String) {
    (
        mezcla_monedas && moneda_efectiva(item) != Currency::Mxp,
        precio_efectivo(item),
        item.clave.trim().to_string(),
    )
}

/// Publicaciones repetidas de un mismo código (variantes «-CTO», «LOCAL»):
/// deja una por descripción y devuelve las conservadas, en su orden
/// original, junto con el total de omitidas.
///
/// 1. Los artículos sin código no se importan y se cuentan.
/// 2. Se agrupa por SKU (sin distinguir mayúsculas) y por descripción
///    normalizada. Cada grupo con varias publicaciones deja la más barata
///    entre las que tienen existencia para venta individual; si ninguna
///    tiene, la más barata. Empate: la clave menor. Monedas distintas: gana
///    la publicada en pesos.
/// 3. Un SKU con dos o más descripciones es un producto por descripción, y
///    cada uno lleva la clave de su publicación en el SKU.
///
/// La clave identifica a la publicación: el mismo artículo puede llegar dos
/// veces cuando los filtros de grupo se solapan, y eso no cuenta como
/// repetición absorbida.
pub fn resolve_repeated(items: Vec<CvaItem>) -> (Vec<CvaItem>, usize) {
    let mut omitidas = 0usize;
    let mut vistos: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut vivos: Vec<CvaItem> = Vec::with_capacity(items.len());
    // (SKU en mayúsculas, descripción normalizada) → posiciones en `vivos`.
    let mut grupos: std::collections::BTreeMap<(String, String), Vec<usize>> =
        std::collections::BTreeMap::new();
    for item in items {
        let clave_publicacion = item.clave.trim().to_string();
        if !clave_publicacion.is_empty() && !vistos.insert(clave_publicacion) {
            continue;
        }
        let sku = split_code(&item.codigo_fabricante).sku;
        if is_codeless(&sku) {
            omitidas += 1;
            continue;
        }
        grupos
            .entry((sku.to_uppercase(), descripcion_clave(&item.descripcion)))
            .or_default()
            .push(vivos.len());
        vivos.push(item);
    }

    // Cuántas descripciones trae cada SKU: decide si lleva la clave.
    let mut descripciones_por_sku: std::collections::BTreeMap<String, usize> =
        std::collections::BTreeMap::new();
    for (sku, _) in grupos.keys() {
        *descripciones_por_sku.entry(sku.clone()).or_default() += 1;
    }

    let mut conservar: Vec<usize> = Vec::with_capacity(grupos.len());
    for indices in grupos.into_values() {
        let ganadora = match indices.as_slice() {
            [unica] => *unica,
            varias => {
                // Con existencia para venta individual manda la más barata de
                // esas; si ninguna tiene, la más barata de todas.
                let con_existencia: Vec<usize> = varias
                    .iter()
                    .copied()
                    .filter(|&i| vivos[i].stock_individual() > 0)
                    .collect();
                let candidatas: &[usize] = if con_existencia.is_empty() {
                    varias
                } else {
                    &con_existencia
                };
                let mezcla_monedas = candidatas
                    .iter()
                    .map(|&i| moneda_efectiva(&vivos[i]) == Currency::Mxp)
                    .collect::<std::collections::HashSet<bool>>()
                    .len()
                    > 1;
                *candidatas
                    .iter()
                    .min_by_key(|&&i| orden_de_precio(&vivos[i], mezcla_monedas))
                    .expect("el grupo no está vacío")
            }
        };
        conservar.push(ganadora);
    }
    omitidas += vivos.len() - conservar.len();

    conservar.sort_unstable();
    let mut out = Vec::with_capacity(conservar.len());
    for i in conservar {
        let mut item = std::mem::take(&mut vivos[i]);
        let sku = split_code(&item.codigo_fabricante).sku;
        if descripciones_por_sku.get(&sku.to_uppercase()).copied().unwrap_or(0) > 1 {
            item.sku_final = Some(format!("{} [{}]", sku, item.clave.trim()));
        }
        out.push(item);
    }
    (out, omitidas)
}

/// La publicación del feed que corresponde a un producto guardado: por su
/// clave (sin distinguir mayúsculas) y, si el producto no trae clave —dato
/// anterior a la taxonomía—, por el SKU igual al que resulta del código.
/// Con clave que ya no viene, `None`: no se sustituye por otra publicación.
pub fn pick_publication<'a>(
    items: &'a [CvaItem],
    clave: Option<&str>,
    sku: &str,
) -> Option<&'a CvaItem> {
    match clave.map(str::trim).filter(|c| !c.is_empty()) {
        Some(clave) => items
            .iter()
            .find(|i| i.clave.trim().eq_ignore_ascii_case(clave)),
        None => {
            let sku = split_code(sku).sku;
            items
                .iter()
                .find(|i| split_code(&i.codigo_fabricante).sku == sku)
        }
    }
}

/// Lo que se manda al feed como `codigo`: el texto hasta la primera coma o
/// hasta el sufijo « [» de la clave.
pub fn query_code(sku: &str) -> &str {
    let corte = sku.find(',').unwrap_or(sku.len());
    let corte = sku.find(" [").unwrap_or(sku.len()).min(corte);
    sku[..corte].trim()
}

/// Moneda del feed → Currency. "Dolares" → USD, "Pesos" → MXP.
pub fn parse_moneda(moneda: &str) -> Currency {
    let m = normalize(moneda);
    if m.contains("DOLAR") || m.contains("USD") {
        Currency::Usd
    } else {
        Currency::Mxp
    }
}

/// Convierte un `<item>` en un producto del pipeline de importación.
/// Clasifica por el grupo de CVA, con el subgrupo y la solución como
/// desempate. Precio efectivo = promo si hay; la marca se canoniza.
pub fn to_parsed_product(item: &CvaItem) -> Result<ParsedProduct, String> {
    // Precio efectivo = promo SOLO si PrecioDescuento es un número válido;
    // el feed trae el texto «Sin Descuento» cuando no hay promoción.
    let promo_amount = item.promo_price();
    let price_amount = match promo_amount {
        Some(p) => p,
        None => Decimal::from_str_exact(item.precio.trim())
            .map_err(|_| format!("Precio inválido para {}: '{}'", item.codigo_fabricante, item.precio.trim()))?,
    };
    let currency = parse_moneda(
        if promo_amount.is_some() {
            item.promo
                .as_ref()
                .and_then(|p| p.moneda.as_deref())
                .filter(|m| !m.trim().is_empty())
        } else {
            None
        }
        .unwrap_or(item.moneda.as_str()),
    );

    // Identidad del SKU: lo que va antes de la primera coma (o el SKU final
    // que fijó `resolve_repeated`). La clasificación ve el SKU limpio: el
    // sufijo de la coma ocultaría las reglas por terminación (WOF, BOX).
    let partido = split_code(&item.codigo_fabricante);
    let sku = item.sku_final.clone().unwrap_or_else(|| partido.sku.clone());
    let subcategory = classify_cva(&item.grupo, &item.descripcion, Some(&item.subgrupo), Some(&item.solucion));
    let specs = crate::suppliers::extract_specs(subcategory, &item.descripcion, &partido.sku);

    let brand = {
        let b = canonicalize_brand(&item.marca);
        if b.is_empty() {
            "SIN MARCA".to_string()
        } else {
            b
        }
    };

    Ok(ParsedProduct {
        sku,
        barcode: partido.barcode,
        description: item.descripcion.trim().to_string(),
        brand,
        // El departamento guardado es el grupo de CVA: es el dato que trae.
        department: item.grupo.trim().to_string(),
        price_amount,
        price_currency: currency,
        on_promotion: promo_amount.is_some(),
        kind: kind_of(subcategory),
        subcategory,
        specs,
        supplier: "cva".to_string(),
        offer_stocks: item.offer_stocks(),
        stock_ensamble: item.stock_ensamble(),
        stock_individual: item.stock_individual(),
        // Sin existencia para ensamble pero sí para venta: solo sirve suelto.
        cd_only: item.stock_ensamble() == 0 && item.stock_individual() > 0,
        // La clave de CVA identifica a la publicación exacta.
        supplier_key: Some(item.clave.clone()),
    })
}

/// Consulta puntual de un SKU contra el feed. Se pregunta por el código sin
/// coma ni clave, que es lo que entiende el servicio.
pub fn query(conn: &rusqlite::Connection, sku: &str) -> Result<Vec<FeedQuote>, String> {
    let config = get_config(conn).unwrap_or_default();
    if !config.is_configured() {
        return Err(
            "Configura tu número de cliente de CVA en Ajustes (y da de alta tu IP en su portal)."
                .into(),
        );
    }
    let items = fetch_items(&config.cliente, None, None, None, Some(query_code(sku)))?;
    Ok(items
        .iter()
        .map(|i| FeedQuote {
            sku: split_code(&i.codigo_fabricante).sku,
            codigo: i.codigo_fabricante.clone(),
            clave: i.clave.clone(),
            description: i.descripcion.clone(),
            group: i.grupo.clone(),
            brand: i.marca.clone(),
            price: i
                .promo
                .as_ref()
                .and_then(|p| p.precio_descuento.clone())
                .unwrap_or_else(|| i.precio.clone()),
            currency: i.moneda.clone(),
            promo_price: i.promo.as_ref().and_then(|p| p.precio_descuento.clone()),
            promo_description: i.promo.as_ref().and_then(|p| p.descripcion.clone()),
            promo_vencimiento: i.promo.as_ref().and_then(|p| p.vencimiento.clone()),
            branches: i.sucursales.clone(),
        })
        .collect())
}

/// Fixture XML sintético con los dos ejemplos reales del feed que dio
/// el usuario (procesador con promo + fuente con subgrupo) más una memoria
/// RAM, una memoria USB (no-ensamble → «otro»), una bocina que solo tiene
/// existencia en una sucursal de estado y un micrófono con `disponibleCD`
/// negativo. Solo para pruebas.
#[cfg(test)]
pub(crate) const SAMPLE_FEED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
    <articulos>
        <item>
            <clave>CP-1283</clave>
            <EsProductoESD>false</EsProductoESD>
            <codigo_fabricante>100-100000457BOX</codigo_fabricante>
            <descripcion>PROCESADOR AMD RYZEN 5 5500 S-AM4 5A GEN / 3.6 - 4.2 GHZ / CACHE 16MB / 6 NUCLEOS / SIN GRAFICOS / CON DISIPADOR / GAMER MEDIO</descripcion>
            <solucion>COMPONENTES ( OEM )</solucion>
            <grupo>PROCESADORES</grupo>
            <marca>AMD</marca>
            <garantia>1 ANIO</garantia>
            <clase>AC</clase>
            <disponible>5</disponible>
            <precio>133.73</precio>
            <moneda>Dolares</moneda>
            <ficha_tecnica></ficha_tecnica>
            <ficha_comercial></ficha_comercial>
            <imagen>http://www.grupocva.com/detalle_articulo/10312566.jpg</imagen>
            <disponibleCD>2</disponibleCD>
            <TotalDescuento></TotalDescuento>
            <MonedaDescuento>Dolares</MonedaDescuento>
            <PrecioDescuento>72.63</PrecioDescuento>
            <MonedaPrecioDescuento>Dolares</MonedaPrecioDescuento>
            <ClavePromocion>759764</ClavePromocion>
            <DescripcionPromocion>PRECIO ESPECIAL EN PROCESADOR AMD RYZEN 5 5500 AM4</DescripcionPromocion>
            <VencimientoPromocion>Por Cantidad</VencimientoPromocion>
            <DisponibleEnPromocion>101</DisponibleEnPromocion>
            <TipoProducto>NORMAL</TipoProducto>
            <IdDepartamento>823</IdDepartamento>
            <Departamento>C</Departamento>
            <CENTRO_DE_DISTRIBUCION_MEXICO>856</CENTRO_DE_DISTRIBUCION_MEXICO>
            <CENTRO_DE_DISTRIBUCION_MONTERREY>0</CENTRO_DE_DISTRIBUCION_MONTERREY>
            <RETAIL_CDMX>0</RETAIL_CDMX>
            <VENTAS_GUADALAJARA>7</VENTAS_GUADALAJARA>
        </item>
        <item>
            <clave>CSP-518</clave>
            <codigo_fabricante>GP-P450B</codigo_fabricante>
            <descripcion>FUENTE DE PODER GIGABYTE 450W /80 PLUS BRONZE/NEGRO/ATX/NO MODULAR</descripcion>
            <solucion>COMPONENTES ( OEM )</solucion>
            <grupo>ENERGIA</grupo>
            <subgrupo>FUENTES DE PODER</subgrupo>
            <marca>GIGABYTE (OEM)</marca>
            <garantia>1 ANIO</garantia>
            <clase>AC</clase>
            <disponible>-3</disponible>
            <precio>29.34</precio>
            <moneda>Dolares</moneda>
            <disponibleCD>0</disponibleCD>
            <PrecioDescuento>29.34</PrecioDescuento>
            <ClavePromocion>720684</ClavePromocion>
            <DescripcionPromocion>LIMITADA A UNIDADES</DescripcionPromocion>
            <VencimientoPromocion>Por Cantidad</VencimientoPromocion>
            <DisponibleEnPromocion>2</DisponibleEnPromocion>
            <TipoProducto>NORMAL</TipoProducto>
            <IdDepartamento>823</IdDepartamento>
            <Departamento>C</Departamento>
            <RETAIL_CDMX>4</RETAIL_CDMX>
        </item>
        <item>
            <clave>MEM-DD4</clave>
            <codigo_fabricante>MEM-DDR4-8</codigo_fabricante>
            <descripcion>MEMORIA RAM KINGSTON 8GB DDR4 3200 MHZ</descripcion>
            <grupo>MEMORIAS</grupo>
            <subgrupo>MEMORIA RAM</subgrupo>
            <marca>KINGSTON</marca>
            <disponible>0</disponible>
            <disponibleCD>0</disponibleCD>
            <precio>18.50</precio>
            <moneda>Dolares</moneda>
            <PrecioDescuento>Sin Descuento</PrecioDescuento>
            <MonedaPrecioDescuento>Dolares</MonedaPrecioDescuento>
            <ClavePromocion>999999</ClavePromocion>
            <DescripcionPromocion>PROMO SIN PRECIO DEFINIDO</DescripcionPromocion>
            <VencimientoPromocion>Por Cantidad</VencimientoPromocion>
            <DisponibleEnPromocion>0</DisponibleEnPromocion>
            <RETAIL_CDMX>15</RETAIL_CDMX>
        </item>
        <item>
            <clave>MEM-USB</clave>
            <codigo_fabricante>USB-128</codigo_fabricante>
            <descripcion>MEMORIA USB KINGSTON 128GB DATA TRAVELER</descripcion>
            <grupo>MEMORIAS</grupo>
            <subgrupo>MEMORIAS USB</subgrupo>
            <marca>KINGSTON</marca>
            <disponible>0</disponible>
            <disponibleCD>0</disponibleCD>
            <precio>10.00</precio>
            <moneda>Dolares</moneda>
            <RETAIL_CDMX>50</RETAIL_CDMX>
        </item>
        <item>
            <clave>BOC-777</clave>
            <codigo_fabricante>SPK-ESTADO</codigo_fabricante>
            <descripcion>BOCINA PORTATIL DE PRUEBA BLUETOOTH</descripcion>
            <grupo>BOCINAS</grupo>
            <marca>TEST</marca>
            <disponible>0</disponible>
            <disponibleCD>0</disponibleCD>
            <precio>25.00</precio>
            <moneda>Dolares</moneda>
            <VENTAS_GUADALAJARA>6</VENTAS_GUADALAJARA>
        </item>
        <item>
            <clave>MIC-778</clave>
            <codigo_fabricante>MIC-USB-PRUEBA</codigo_fabricante>
            <descripcion>MICROFONO DE PRUEBA USB</descripcion>
            <grupo>PERIFERICOS</grupo>
            <marca>TEST</marca>
            <disponible>2</disponible>
            <disponibleCD>-7</disponibleCD>
            <precio>15.00</precio>
            <moneda>Dolares</moneda>
            <RETAIL_CDMX>3</RETAIL_CDMX>
        </item>
    </articulos>"#;

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Timelike;
    use crate::domain::component::{ComponentKind, Specs};
    use crate::domain::taxonomy::Subcategory;

    #[test]
    fn parses_items_promos_and_branches() {
        let items = parse_xml(SAMPLE_FEED).unwrap();
        assert_eq!(items.len(), 6);

        let cpu = &items[0];
        assert_eq!(cpu.codigo_fabricante, "100-100000457BOX");
        assert_eq!(cpu.grupo, "PROCESADORES");
        assert_eq!(cpu.precio, "133.73");
        let promo = cpu.promo.as_ref().unwrap();
        assert_eq!(promo.precio_descuento.as_deref(), Some("72.63"));
        assert_eq!(promo.disponible, Some(101));
        assert_eq!(promo.vencimiento.as_deref(), Some("Por Cantidad"));
        // Los dos almacenes propios del feed se leen como escalares, no como
        // sucursales; el resto de etiquetas numéricas escalares tampoco.
        assert_eq!((cpu.disponible, cpu.disponible_cd), (5, 2));
        assert!(!cpu.sucursales.iter().any(|(t, _)| {
            t == "IdDepartamento"
                || t == "DisponibleEnPromocion"
                || t == "disponible"
                || t == "disponibleCD"
        }));
        assert_eq!(cpu.sucursales.len(), 4, "CDM, MTY, Retail CDMX y Guadalajara");
    }

    #[test]
    fn classification_and_conversion() {
        let items = parse_xml(SAMPLE_FEED).unwrap();

        let cpu = to_parsed_product(&items[0]).unwrap();
        assert_eq!(cpu.kind, ComponentKind::Cpu);
        assert_eq!(cpu.subcategory, Subcategory::Cpus);
        assert_eq!(cpu.specs.socket.as_deref(), Some("AM4"));
        assert_eq!(cpu.specs.includes_cooler, Some(true), "«CON DISIPADOR»");
        assert_eq!(cpu.brand, "AMD");
        // Precio efectivo = promo (decisión 2).
        assert_eq!(cpu.price_amount, Decimal::from_str_exact("72.63").unwrap());
        assert!(cpu.on_promotion);
        assert_eq!(cpu.stock_ensamble, 861);
        assert_eq!(cpu.stock_individual, 870);
        assert_eq!(cpu.offer_stocks.get("cdm_mexico"), Some(&856));
        assert_eq!(cpu.offer_stocks.get("ventas_guadalajara"), Some(&7));
        assert_eq!(cpu.offer_stocks.get("disp"), Some(&5));
        assert_eq!(cpu.offer_stocks.get("disp_cd"), Some(&2));
        assert_eq!(cpu.department, "PROCESADORES");

        let psu = to_parsed_product(&items[1]).unwrap();
        assert_eq!(psu.kind, ComponentKind::Psu);
        assert_eq!(psu.subcategory, Subcategory::Psus);
        // Marca canónica: sin «(OEM)» (decisión 3).
        assert_eq!(psu.brand, "GIGABYTE");
        assert_eq!(psu.specs.wattage, Some(450), "watts extraídos de la descripción");
        assert_eq!(psu.offer_stocks.get("retail_cdmx"), Some(&4));

        // Memoria USB: es almacenamiento, no pieza de ensamble.
        let usb = to_parsed_product(&items[3]).unwrap();
        assert_eq!(usb.subcategory, Subcategory::UsbDrives);
        assert_eq!(usb.kind, ComponentKind::Other);

        // «Sin Descuento» en PrecioDescuento NO es promo: manda el precio
        // de lista y no se registra fila de promoción.
        let ram = to_parsed_product(&items[2]).unwrap();
        assert_eq!(ram.kind, ComponentKind::Ram);
        assert_eq!((ram.specs.ddr.as_deref(), ram.specs.capacity_gb, ram.specs.ram_form.as_deref()), (Some("DDR4"), Some(8), Some("DIMM")));
        assert_eq!(ram.price_amount, Decimal::from_str_exact("18.50").unwrap());
        assert!(!ram.on_promotion);
        assert!(items[3].promo_row().is_none());
    }

    /// Existencia de CVA, una sola regla: ensamble = disponible + CD México +
    /// Retail CDMX; venta individual = todos los almacenes.
    #[test]
    fn assembly_stock_sums_disponible_cd_mexico_and_retail_cdmx() {
        let items = parse_xml(SAMPLE_FEED).unwrap();
        // disponible 5 + retail 0 + CDM 856.
        assert_eq!(items[0].stock_ensamble(), 861);
        // disponible 5 + disponibleCD 2 + CDM 856 + Guadalajara 7.
        assert_eq!(items[0].stock_individual(), 870);
        // disponible −3 (cuenta 0) + retail 4 + CDM 0.
        assert_eq!(items[1].stock_ensamble(), 4);
        assert_eq!(items[1].stock_individual(), 4);
        // Monterrey está en 0: no suma.
        assert_eq!(items[0].branch_qty("CENTRO_DE_DISTRIBUCION_MONTERREY"), 0);
        // La conversión lleva las mismas cifras.
        assert_eq!(to_parsed_product(&items[0]).unwrap().stock_ensamble, 861);
        assert_eq!(to_parsed_product(&items[0]).unwrap().stock_individual, 870);

        // Un artículo armado a mano sigue la misma regla.
        let mut manual = item("CL-1", "COD-1", "CABLE DE PRUEBA", "10", 3);
        manual.sucursales.push(("CENTRO_DE_DISTRIBUCION_MEXICO".into(), 2));
        manual.disponible = 4;
        manual.disponible_cd = 1;
        assert_eq!(manual.stock_ensamble(), 3 + 2 + 4);
        assert_eq!(manual.stock_individual(), 3 + 2 + 4 + 1);
    }

    /// Un almacén que viene negativo cuenta como cero, en cada suma.
    #[test]
    fn negative_feed_stock_is_clamped_to_zero() {
        let items = parse_xml(SAMPLE_FEED).unwrap();
        // disponibleCD −7 no resta ni en venta individual.
        assert_eq!(items[5].stock_ensamble(), 2 + 3);
        assert_eq!(items[5].stock_individual(), 2 + 3);
        // disponible −3 no resta al ensamble.
        assert_eq!(items[1].stock_ensamble(), 4);
        // Un texto que no es entero cuenta como 0.
        let xml = r#"<articulos><item>
            <clave>X-1</clave><codigo_fabricante>X-1</codigo_fabricante>
            <descripcion>CABLE</descripcion><grupo>CABLES</grupo><marca>TEST</marca>
            <disponible>muchos</disponible><disponibleCD></disponibleCD>
            <precio>10</precio><moneda>Pesos</moneda><RETAIL_CDMX>2</RETAIL_CDMX>
        </item></articulos>"#;
        let items = parse_xml(xml).unwrap();
        assert_eq!((items[0].disponible, items[0].disponible_cd), (0, 0));
        assert_eq!(items[0].stock_ensamble(), 2);

        // Todo negativo: cero, no un entero sin signo gigante.
        let mut todo_neg = item("CL-N", "COD-N", "CABLE", "10", -5);
        todo_neg.disponible = -9;
        todo_neg.disponible_cd = -1;
        assert_eq!((todo_neg.stock_ensamble(), todo_neg.stock_individual()), (0, 0));
    }

    /// El desglose que se guarda incluye `disp` y `disp_cd` cuando son
    /// mayores que 0; los negativos y los ceros no se guardan.
    #[test]
    fn xml_offer_stocks_include_disp_and_disp_cd() {
        let items = parse_xml(SAMPLE_FEED).unwrap();
        let cpu = items[0].offer_stocks();
        assert_eq!(cpu.get("disp"), Some(&5));
        assert_eq!(cpu.get("disp_cd"), Some(&2));
        assert_eq!(cpu.get("cdm_mexico"), Some(&856));
        assert_eq!(cpu.get("retail_cdmx"), None, "está en 0 y no se guarda");
        assert_eq!(cpu.get("cdm_monterrey"), None);
        assert_eq!(cpu.len(), 4);

        // Negativos y ceros fuera.
        let psu = items[1].offer_stocks();
        assert_eq!(psu.get("disp"), None, "disponible −3 no se guarda");
        assert_eq!(psu.get("disp_cd"), None);
        assert_eq!(psu.get("retail_cdmx"), Some(&4));
        let mic = items[5].offer_stocks();
        assert_eq!(mic.get("disp"), Some(&2));
        assert_eq!(mic.get("disp_cd"), None, "disponibleCD −7 no se guarda");
    }

    /// «Solo CD» pasa a significar «sin existencia para ensamble»: un
    /// artículo que solo tiene en una sucursal de estado no sirve en
    /// ensambles y queda marcado.
    #[test]
    fn solo_cd_when_nothing_for_assembly_but_something_for_sale() {
        let items = parse_xml(SAMPLE_FEED).unwrap();
        let bocina = to_parsed_product(&items[4]).unwrap();
        assert_eq!(bocina.stock_ensamble, 0);
        assert_eq!(bocina.stock_individual, 6);
        assert!(bocina.cd_only, "solo tiene en una sucursal de estado");
        // Con existencia para ensamble no se marca.
        assert!(!to_parsed_product(&items[0]).unwrap().cd_only);
        // Sin existencia en ningún lado tampoco: no es «solo CD», está agotado.
        let agotado = to_parsed_product(&item("CL-S", "COD-S", "CABLE", "10", 0)).unwrap();
        assert!(!agotado.cd_only);
        // Solo disponible o solo CD México cuentan para ensamble.
        let mut solo_disp = item("CL-D", "COD-D", "CABLE", "10", 0);
        solo_disp.disponible = 1;
        assert!(!to_parsed_product(&solo_disp).unwrap().cd_only);
        let mut solo_cd_mexico = item("CL-M", "COD-M", "CABLE", "10", 0);
        solo_cd_mexico.sucursales = vec![("CENTRO_DE_DISTRIBUCION_MEXICO".into(), 1)];
        assert!(!to_parsed_product(&solo_cd_mexico).unwrap().cd_only);
        // Disp CD sí es «solo CD»: suma a la venta, no al ensamble.
        let mut solo_disp_cd = item("CL-C", "COD-C", "CABLE", "10", 0);
        solo_disp_cd.disponible_cd = 3;
        let solo_disp_cd = to_parsed_product(&solo_disp_cd).unwrap();
        assert_eq!((solo_disp_cd.stock_ensamble, solo_disp_cd.stock_individual), (0, 3));
        assert!(solo_disp_cd.cd_only);
    }

    /// Un artículo del feed clasifica por su grupo; el subgrupo y la
    /// solución de CVA solo desempatan cuando el texto no decide.
    #[test]
    fn feed_items_classify_by_group_subgrupo_and_solucion() {
        let clasifica = |grupo: &str, descripcion: &str, subgrupo: &str, solucion: &str| {
            let mut i = item("CL-1", "COD-1", descripcion, "100", 1);
            i.grupo = grupo.into();
            i.subgrupo = subgrupo.into();
            i.solucion = solucion.into();
            let p = to_parsed_product(&i).unwrap();
            (p.kind, p.subcategory)
        };
        for (grupo, descripcion, subgrupo, solucion, esperado) in [
            ("MEMORIAS", "PRUEBA 64GB", "MEMORIA FLASH USB", "", Subcategory::UsbDrives),
            ("MEMORIAS", "PRUEBA 64GB", "", "", Subcategory::Ram),
            ("MEMORIAS", "PRUEBA 64GB", "", "SERVIDORES", Subcategory::ServerMemory),
            ("REDES", "TARJETA DE RED USB INALAMBRICA 150 MBPS", "TARJETAS DE RED", "", Subcategory::NetworkAccessories),
            ("REDES", "TARJETA DE RED PCI EXPRESS GIGABIT INTEL", "", "", Subcategory::NetworkCards),
            ("MONITORES", "MONITOR LED 24 PULGADAS HDMI", "", "", Subcategory::Monitors),
            ("MONITORES", "MONITOR PRUEBA 15 PULGADAS", "", "PUNTO DE VENTA POS", Subcategory::PosMonitors),
            ("MONITORES", "MONITOR PRUEBA 15 PULGADAS", "", "GAMING", Subcategory::GamingMonitors),
        ] {
            assert_eq!(
                clasifica(grupo, descripcion, subgrupo, solucion),
                (kind_of(esperado), esperado),
                "{grupo} / {descripcion} / {subgrupo} / {solucion}"
            );
        }
        // El texto manda sobre el subgrupo: una tarjeta de red inalámbrica
        // por USB es accesorio de red aunque venga como «tarjeta de red».
        assert_eq!(clasifica("REDES", "TARJETA DE RED USB INALAMBRICA 150 MBPS", "TARJETAS DE RED", "").1, Subcategory::NetworkAccessories);
    }

    /// En la vía XML el departamento guardado es el grupo de CVA tal cual.
    #[test]
    fn feed_department_is_the_cva_group() {
        let items = parse_xml(SAMPLE_FEED).unwrap();
        for i in &items {
            let p = to_parsed_product(i).unwrap();
            assert_eq!(p.department, i.grupo.trim(), "{}", i.clave);
        }
        assert_eq!(to_parsed_product(&items[1]).unwrap().department, "ENERGIA");
        assert_eq!(to_parsed_product(&items[2]).unwrap().department, "MEMORIAS");
    }

    #[test]
    fn brand_rule_and_helpers() {
        assert_eq!(canonicalize_brand("ASUS (OEM)"), "ASUS");
        assert_eq!(canonicalize_brand("  GIGABYTE  ( OEM ) "), "GIGABYTE");
        assert_eq!(canonicalize_brand("AMD"), "AMD");
        assert_eq!(canonicalize_brand(""), "");

        assert!(within_service_hours(chrono::Local::now().with_hour(20).unwrap()));
        assert!(!within_service_hours(chrono::Local::now().with_hour(13).unwrap()));

        assert_eq!(parse_moneda("Dolares"), Currency::Usd);
        assert_eq!(parse_moneda("Pesos"), Currency::Mxp);
    }

    #[test]
    fn url_building() {
        let url = build_url(
            "74247",
            Some("HP"),
            Some("%impresora%"),
            None,
            Some("LS22F350FHLXZX"),
        );
        assert!(url.starts_with(FEED_BASE_URL));
        assert!(url.contains("cliente=74247"));
        assert!(url.contains("marca=HP"));
        assert!(url.contains("grupo=%25impresora%25"));
        assert!(url.contains("clave=%25"));
        assert!(url.contains("codigo=LS22F350FHLXZX"));
        assert!(url.ends_with("&sucursales=1&promos=1&subgpo=1"));
    }

    #[test]
    fn empty_feed_parses_to_zero_items() {
        let empty = "<?xml version=\"1.0\" encoding=\"UTF-8\"?><articulos></articulos>";
        assert!(parse_xml(empty).unwrap().is_empty());
        let _ = Specs::default();
    }

    /// Artículo armado a mano, en pesos y con existencia en una sola sucursal.
    fn item(clave: &str, codigo: &str, descripcion: &str, precio: &str, existencia: i64) -> CvaItem {
        CvaItem {
            clave: clave.into(),
            codigo_fabricante: codigo.into(),
            descripcion: descripcion.into(),
            grupo: "ACCESORIOS DE COMPUTO".into(),
            marca: "TEST".into(),
            precio: precio.into(),
            moneda: "Pesos".into(),
            sucursales: vec![("RETAIL_CDMX".into(), existencia)],
            ..Default::default()
        }
    }

    fn skus(items: &[CvaItem]) -> Vec<String> {
        items
            .iter()
            .map(|i| to_parsed_product(i).unwrap().sku)
            .collect()
    }

    /// Dos publicaciones del mismo código con la misma descripción (la
    /// variante va en la clave): queda una, la más barata ENTRE LAS QUE
    /// TIENEN existencia, aunque haya otra más barata sin existencia.
    #[test]
    fn repeated_code_same_description_keeps_cheapest_in_stock() {
        let (vivos, omitidas) = resolve_repeated(vec![
            item("CL-1", "COD-1", "CABLE HDMI 2.1 3M", "1000", 0),
            item("CL-1-CTO", "COD-1", "CABLE HDMI 2.1 3M", "1050", 3),
        ]);
        assert_eq!(omitidas, 1);
        assert_eq!(skus(&vivos), ["COD-1"]);
        assert_eq!(vivos[0].clave, "CL-1-CTO", "gana la más barata con existencia");
        assert_eq!(vivos[0].sku_final, None, "una sola descripción: el SKU no lleva clave");
        assert_eq!(to_parsed_product(&vivos[0]).unwrap().supplier_key.as_deref(), Some("CL-1-CTO"));

        // Da igual el orden de llegada.
        let (vivos, omitidas) = resolve_repeated(vec![
            item("CL-1-CTO", "COD-1", "CABLE HDMI 2.1 3M", "1050", 3),
            item("CL-1", "COD-1", "CABLE HDMI 2.1 3M", "1000", 0),
        ]);
        assert_eq!((skus(&vivos), omitidas), (vec!["COD-1".to_string()], 1));
        assert_eq!(vivos[0].clave, "CL-1-CTO");
    }

    /// Sin ninguna con existencia, la más barata; con existencia, la más
    /// barata de esas; empate de precio, la clave menor.
    #[test]
    fn repeated_code_without_stock_keeps_cheapest() {
        let (vivos, omitidas) = resolve_repeated(vec![
            item("CL-A", "COD-1", "CABLE DE PRUEBA", "1200", 0),
            item("CL-B", "COD-1", "CABLE DE PRUEBA", "950", 0),
            item("CL-C", "COD-1", "CABLE DE PRUEBA", "1100", 0),
        ]);
        assert_eq!(omitidas, 2);
        assert_eq!(vivos.len(), 1);
        assert_eq!(vivos[0].clave, "CL-B", "ninguna tiene: la más barata");
        assert_eq!(to_parsed_product(&vivos[0]).unwrap().price_amount, Decimal::from(950));

        let (vivos, _) = resolve_repeated(vec![
            item("CL-A", "COD-1", "CABLE DE PRUEBA", "1000", 0),
            item("CL-B", "COD-1", "CABLE DE PRUEBA", "1100", 5),
            item("CL-C", "COD-1", "CABLE DE PRUEBA", "1050", 2),
        ]);
        assert_eq!(vivos[0].clave, "CL-C", "la más barata de las que tienen existencia");

        let (vivos, _) = resolve_repeated(vec![
            item("CL-B", "COD-1", "CABLE DE PRUEBA", "1000", 1),
            item("CL-A", "COD-1", "CABLE DE PRUEBA", "1000", 4),
        ]);
        assert_eq!(vivos[0].clave, "CL-A", "empate: la clave menor");

        // El precio que compara es el efectivo: con promo manda la promo.
        let mut con_promo = item("CL-P", "COD-1", "CABLE DE PRUEBA", "2000", 1);
        con_promo.promo = Some(CvaPromo {
            precio_descuento: Some("900".into()),
            moneda: Some("Pesos".into()),
            ..Default::default()
        });
        let (vivos, _) = resolve_repeated(vec![
            con_promo,
            item("CL-L", "COD-1", "CABLE DE PRUEBA", "950", 1),
        ]);
        assert_eq!(vivos[0].clave, "CL-P", "la promo la deja en 900, por debajo de 950");
    }

    /// Un código repetido que mezcla monedas: gana la publicada en pesos
    /// aunque convertida sea más cara (decisión D-07).
    #[test]
    fn repeated_code_with_mixed_currencies_prefers_pesos() {
        let mut usd = item("CL-USD", "COD-M", "CABLE DE PRUEBA", "100", 0);
        usd.moneda = "Dolares".into();
        let (vivos, omitidas) = resolve_repeated(vec![
            usd,
            item("CL-MXP", "COD-M", "CABLE DE PRUEBA", "1800", 0),
        ]);
        assert_eq!(omitidas, 1);
        assert_eq!(vivos[0].clave, "CL-MXP");
        assert_eq!(parse_moneda(&vivos[0].moneda), Currency::Mxp);
    }

    /// Un SKU con dos o más descripciones es un producto por descripción y
    /// cada uno lleva la clave de su publicación en el SKU. Descripciones que
    /// solo difieren en mayúsculas, acentos o espacios son la misma.
    #[test]
    fn repeated_code_with_two_descriptions_gets_the_clave_in_the_sku() {
        let (vivos, omitidas) = resolve_repeated(vec![
            item("AC-1", "COD-2", "MEMORIA USB DE PRUEBA 64GB", "200", 1),
            item("AC-3", "COD-2", "  memoria usb de prueba 64gb ", "180", 2),
            item("AC-2", "COD-2", "MEMORIA USB DE PRUEBA 128GB", "350", 0),
        ]);
        assert_eq!(omitidas, 1, "la tercera publicación de la primera descripción se absorbe");
        assert_eq!(skus(&vivos), ["COD-2 [AC-3]", "COD-2 [AC-2]"]);
        assert_eq!(vivos[0].sku_final.as_deref(), Some("COD-2 [AC-3]"), "la más barata con existencia");
        assert_eq!(to_parsed_product(&vivos[0]).unwrap().supplier_key.as_deref(), Some("AC-3"));

        // Con una sola descripción el SKU no lleva clave, aunque haya varias publicaciones.
        let (vivos, _) = resolve_repeated(vec![
            item("AC-9", "COD-3", "CABLE DE PRUEBA", "10", 1),
            item("AC-8", "COD-3", "CABLE DE PRUEBA", "12", 1),
        ]);
        assert_eq!(skus(&vivos), ["COD-3"]);

        // El mismo inicio de código cuenta como el mismo SKU.
        let (vivos, _) = resolve_repeated(vec![
            item("CN-1", "MOD-X,MOD-X/MX", "IMPRESORA DE PRUEBA", "5000", 1),
            item("CN-2", "MOD-X", "IMPRESORA DE PRUEBA WIFI", "5300", 1),
        ]);
        assert_eq!(skus(&vivos), ["MOD-X [CN-1]", "MOD-X [CN-2]"]);
    }

    /// Los artículos sin código no se importan y se cuentan. El mismo
    /// artículo traído dos veces (filtros de grupo que se solapan) no cuenta
    /// como repetición absorbida.
    #[test]
    fn resolve_repeated_skips_codeless_articles() {
        let (vivos, omitidas) = resolve_repeated(vec![
            item("S-1", "N/A", "POLIZA DE PRUEBA", "100", 1),
            item("CL-1", "COD-1", "CABLE DE PRUEBA", "10", 1),
            item("S-2", "NA", "SERVICIO DE PRUEBA", "100", 1),
            item("S-3", " n/a ", "OTRO SERVICIO", "100", 1),
            item("S-4", "", "SIN CODIGO", "100", 1),
            item("CL-2", "COD-2", "CABLE DISTINTO", "12", 1),
        ]);
        assert_eq!(omitidas, 4, "cuatro artículos sin código");
        assert_eq!(skus(&vivos), ["COD-1", "COD-2"], "conserva el orden original");

        let (vivos, omitidas) = resolve_repeated(vec![
            item("CL-1", "COD-1", "CABLE DE PRUEBA", "10", 1),
            item("CL-1", "COD-1", "CABLE DE PRUEBA", "10", 1),
        ]);
        assert_eq!((vivos.len(), omitidas), (1, 0), "es el mismo artículo, no una repetición");

        // Sin clave no se puede saber que es el mismo: se resuelve como repetición.
        let (vivos, omitidas) = resolve_repeated(vec![
            item("", "COD-1", "CABLE DE PRUEBA", "10", 1),
            item("", "COD-1", "CABLE DE PRUEBA", "10", 1),
        ]);
        assert_eq!((vivos.len(), omitidas), (1, 1));
        let (vacios, omitidas) = resolve_repeated(Vec::new());
        assert!(vacios.is_empty());
        assert_eq!(omitidas, 0);
    }

    /// La publicación de un producto guardado se elige por su clave; sin
    /// clave (dato antiguo), por el SKU que resulta del código. Una clave que
    /// ya no viene no se sustituye por otra publicación.
    #[test]
    fn pick_publication_prefers_the_clave() {
        let feed = [
            item("AC-1", "COD-2", "DESC A", "10", 1),
            item("AC-2", "COD-2", "DESC B", "12", 1),
            item("AC-3", "OTRO-1,7501234567890", "CON COMA", "10", 1),
            item("AC-4", "OTRO-2", "SIN COMA", "10", 1),
        ];
        let clave = |pubs: Option<&CvaItem>| pubs.map(|i| i.clave.clone());
        // Por la clave, sin distinguir mayúsculas, aunque haya dos del mismo código.
        assert_eq!(clave(pick_publication(&feed, Some("ac-2"), "COD-2 [AC-2]")).as_deref(), Some("AC-2"));
        assert_eq!(clave(pick_publication(&feed, Some("AC-1"), "COD-2 [AC-1]")).as_deref(), Some("AC-1"));
        // La clave ya no existe: no encontrada, no se sustituye por la otra.
        assert!(pick_publication(&feed, Some("AC-9"), "COD-2 [AC-9]").is_none());
        // Sin clave: el SKU que resulta del código, con o sin coma.
        assert_eq!(clave(pick_publication(&feed, None, "OTRO-1")).as_deref(), Some("AC-3"));
        assert_eq!(clave(pick_publication(&feed, None, "OTRO-1,7501234567890")).as_deref(), Some("AC-3"));
        assert_eq!(clave(pick_publication(&feed, Some("  "), "OTRO-2")).as_deref(), Some("AC-4"));
        assert!(pick_publication(&feed, None, "FANTASMA").is_none());
        assert!(pick_publication(&[], None, "COD-2").is_none());
    }

    /// Lo que se manda al feed como `codigo`: sin la coma ni la clave.
    #[test]
    fn query_code_strips_the_comma_and_the_clave() {
        assert_eq!(query_code("ABC-1,7501234567890"), "ABC-1");
        assert_eq!(query_code("ABC-1 , 7501234567890"), "ABC-1");
        assert_eq!(query_code("COD-2 [AC-1]"), "COD-2");
        assert_eq!(query_code("ABC-1"), "ABC-1");
        assert_eq!(query_code("  ABC-1  "), "ABC-1");
        assert_eq!(query_code(""), "");
        // Con las dos cosas manda la que venga primero.
        assert_eq!(query_code("ABC-1,0123 [X]"), "ABC-1");
        assert_eq!(query_code("ABC [X],0123"), "ABC");
        // La coma de una clave no cuenta: « [» corta antes.
        assert_eq!(query_code("ABC-1 [K,2]"), "ABC-1");
    }

    /// Código con coma en el feed: el SKU es lo que va antes, el código de
    /// barras el trozo de 12 a 14 dígitos, la clave queda en la oferta y la
    /// clasificación ve el SKU limpio (la terminación WOF sigue aplicando).
    #[test]
    fn comma_codes_split_into_sku_barcode_and_key() {
        let xml = r#"<articulos>
            <item>
                <clave>CAB-1</clave>
                <codigo_fabricante>HD-21,7501234567890</codigo_fabricante>
                <descripcion>CABLE HDMI 2.1 3M</descripcion>
                <grupo>CABLES</grupo>
                <marca>TEST</marca>
                <precio>150</precio>
                <moneda>Pesos</moneda>
                <RETAIL_CDMX>9</RETAIL_CDMX>
            </item>
            <item>
                <clave>FAN-1</clave>
                <codigo_fabricante>FAN-12X,02121881</codigo_fabricante>
                <descripcion>VENTILADOR 120MM</descripcion>
                <grupo>VENTILADORES</grupo>
                <marca>TEST</marca>
                <precio>90</precio>
                <moneda>Pesos</moneda>
                <RETAIL_CDMX>4</RETAIL_CDMX>
            </item>
            <item>
                <clave>CPU-1</clave>
                <codigo_fabricante>100-000001WOF,7501234567890</codigo_fabricante>
                <descripcion>PROCESADOR DE PRUEBA 6 NUCLEOS S-AM4</descripcion>
                <grupo>PROCESADORES</grupo>
                <marca>TEST</marca>
                <precio>120</precio>
                <moneda>Dolares</moneda>
                <RETAIL_CDMX>2</RETAIL_CDMX>
            </item>
            <item>
                <clave>SIN-1</clave>
                <codigo_fabricante>N/A</codigo_fabricante>
                <descripcion>SERVICIO DE INSTALACION</descripcion>
                <grupo>SERVICIOS</grupo>
                <marca>TEST</marca>
                <precio>300</precio>
                <moneda>Pesos</moneda>
            </item>
        </articulos>"#;
        let (vivos, omitidas) = resolve_repeated(parse_xml(xml).unwrap());
        assert_eq!(omitidas, 1, "el artículo sin código no se importa");
        assert_eq!(skus(&vivos), ["HD-21", "FAN-12X", "100-000001WOF"], "conserva el orden de llegada");

        let parsed: Vec<ParsedProduct> = vivos
            .iter()
            .map(|i| to_parsed_product(i).unwrap())
            .collect();
        let por_sku = |sku: &str| parsed.iter().find(|p| p.sku == sku).cloned();
        let cable = por_sku("HD-21").unwrap();
        assert_eq!(cable.barcode.as_deref(), Some("7501234567890"));
        assert_eq!(cable.supplier_key.as_deref(), Some("CAB-1"));
        assert_eq!(cable.subcategory, Subcategory::Cables);
        assert_eq!(cable.kind, ComponentKind::Other, "los cables no son pieza de ensamble");
        // La clave viaja hasta la oferta del componente.
        assert_eq!(
            cable.into_component().offers[0].supplier_key.as_deref(),
            Some("CAB-1")
        );

        let fan = por_sku("FAN-12X").unwrap();
        assert_eq!(fan.barcode, None, "8 dígitos forman parte del modelo");
        assert_eq!(fan.supplier_key.as_deref(), Some("FAN-1"));

        let cpu = por_sku("100-000001WOF").unwrap();
        assert_eq!(cpu.barcode.as_deref(), Some("7501234567890"));
        assert_eq!(cpu.kind, ComponentKind::Cpu);
        assert_eq!(
            cpu.specs.includes_cooler,
            Some(false),
            "la terminación WOF se ve en el SKU limpio, no tras la coma"
        );
    }
}
