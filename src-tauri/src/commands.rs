//! Comandos Tauri: frontera del monolito hacia la interfaz gráfica.
//! Capa delgada: delegan en el catálogo y el estado, y arman DTOs.
//!
//! Todos los comandos llevan `#[tauri::command(async)]`: en Tauri v2 los
//! comandos síncronos corren en el hilo principal y congelarían la ventana
//! durante imports, refresh del feed o serialización de catálogos grandes.
//! Con el atributo cada handler corre en un hilo del runtime y la UI
//! sigue respondiendo; el Mutex de `SharedState` mantiene la exclusión.

use rust_decimal::Decimal;
use serde::Serialize;
use std::path::Path;
use tauri::State;
use uuid::Uuid;

use crate::catalog::{NewComponentInput, UpdateComponentInput};
use crate::domain::assembly::{Assembly, ComponentLookup, Slot, ValidationReport};
use crate::domain::classification::{classify_text, kind_of};
use crate::domain::component::{Component, ComponentKind, Specs};
use crate::domain::direct_quote::DirectQuote;
use crate::domain::money::{Currency, ExchangeRate, Money};
use crate::domain::quote::{
    MESES_DISPONIBLES, PrecioLista, QuoteSettings, Trato, precio_lista, precio_lista_con_redondeo,
};
use crate::domain::taxonomy::{Category, Subcategory};
use crate::store::{parse_uuid, AppState, CmdResult, DirectQuoteSummary, ListLoadStatus, OutOfStockHit, SharedState};
use crate::suppliers::{extract_specs, with_general_capacity};

/// Componente + precio convertido a pesos (regla: T.C redondeado hacia arriba).
#[derive(Serialize)]
pub struct ComponentDto {
    #[serde(flatten)]
    pub component: Component,
    pub price_mxp: Money,
}

fn dto(c: &Component, rate: &ExchangeRate) -> ComponentDto {
    ComponentDto {
        component: c.clone(),
        price_mxp: c.price_mxp(rate),
    }
}

/// Una oferta del renglón ligero: lo que las listas leen de ella. Los
/// campos de corrección (`price_overridden`, `list_price`, …) van solo en
/// el detalle completo (`get_component`).
#[derive(Debug, Clone, Serialize)]
pub struct OfferRow {
    pub supplier: String,
    pub price: Money,
    pub stock_ensamble: u32,
    pub stock_individual: u32,
    pub cd_only: bool,
    pub stock_label: Option<String>,
}

/// Un renglón de la lista compartida: lo que leen las listas, nada más.
/// Con la base del usuario pesa una fracción del DTO completo (que viaja
/// con llaves, nulos y datos repetidos que ninguna lista lee).
#[derive(Debug, Clone, Serialize)]
pub struct ComponentRow {
    pub id: Uuid,
    pub kind: ComponentKind,
    pub subcategory: Subcategory,
    pub sku: String,
    pub description: String,
    pub brand: String,
    pub condition: crate::domain::component::Condition,
    pub source: crate::domain::component::ComponentSource,
    pub supplier: String,
    pub price: Money,
    pub on_promotion: bool,
    pub stock_ensamble_total: u32,
    pub stock_individual_total: u32,
    pub cd_only_best: bool,
    /// Solo los valores presentes (sin nulos).
    pub specs: std::collections::BTreeMap<String, serde_json::Value>,
    pub overrides: crate::domain::component::Overrides,
    /// Solo cuando hay más de una oferta; con una, la vista la deduce de
    /// los totales.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub offers: Vec<OfferRow>,
    pub price_mxp: Money,
}

/// Arma el renglón ligero de un componente. Las especificaciones se
/// serializan y se les quitan las entradas nulas; NO se toca `Specs`
/// (cambiar su serialización afectaría al catálogo JSON).
pub fn row(c: &Component, rate: &ExchangeRate) -> ComponentRow {
    let specs_json = serde_json::to_value(&c.specs).unwrap_or(serde_json::Value::Null);
    let specs: std::collections::BTreeMap<String, serde_json::Value> = match specs_json {
        serde_json::Value::Object(map) => map
            .into_iter()
            .filter(|(_, v)| !v.is_null())
            .collect(),
        _ => Default::default(),
    };
    let mut offers: Vec<OfferRow> = c
        .offers
        .iter()
        .map(|o| OfferRow {
            supplier: o.supplier.clone(),
            price: o.price.clone(),
            stock_ensamble: o.stock_ensamble,
            stock_individual: o.stock_individual,
            cd_only: o.cd_only,
            stock_label: (!o.stock_label.is_empty()).then_some(o.stock_label.clone()),
        })
        .collect();
    if offers.len() <= 1 {
        // Con cero o una oferta no viaja el desglose: la vista lo deduce de
        // los totales y del proveedor ganador.
        offers.clear();
    }
    ComponentRow {
        id: c.id,
        kind: c.kind,
        subcategory: c.subcategory,
        sku: c.sku.clone(),
        description: c.description.clone(),
        brand: c.brand.clone(),
        condition: c.condition,
        source: c.source,
        supplier: c.supplier.clone(),
        price: c.price.clone(),
        on_promotion: c.on_promotion,
        stock_ensamble_total: c.stock_ensamble_total,
        stock_individual_total: c.stock_individual_total,
        cd_only_best: c.cd_only_best,
        specs,
        overrides: c.overrides.clone(),
        offers,
        price_mxp: c.price_mxp(rate),
    }
}

/// Una categoría del catálogo con sus subcategorías.
#[derive(Serialize)]
pub struct CategoryDto {
    pub code: &'static str,
    pub label: &'static str,
    pub subcategories: Vec<SubcategoryDto>,
}

#[derive(Serialize)]
pub struct SubcategoryDto {
    pub code: &'static str,
    pub label: &'static str,
    /// Tipo de ensamble que habita; `None` si no entra al selector de piezas.
    pub kind: Option<ComponentKind>,
}

/// La taxonomía en el orden en que se muestra.
pub fn taxonomy_dto() -> Vec<CategoryDto> {
    Category::ALL
        .iter()
        .map(|cat| CategoryDto {
            code: cat.code(),
            label: cat.label(),
            subcategories: cat
                .subcategories()
                .iter()
                .map(|sub| SubcategoryDto {
                    code: sub.code(),
                    label: sub.label(),
                    kind: sub.kind(),
                })
                .collect(),
        })
        .collect()
}

/// La taxonomía del catálogo (categorías → subcategorías). No toma el
/// estado: es la misma durante toda la sesión.
#[tauri::command(async)]
pub fn catalog_taxonomy() -> Vec<CategoryDto> {
    taxonomy_dto()
}

/// Lo que sugiere la app al capturar un producto a mano.
#[derive(Serialize)]
pub struct ClassificationSuggestion {
    pub subcategory: Subcategory,
    pub kind: ComponentKind,
    pub specs: Specs,
}

/// Sugerencia por texto: mismas reglas que una lista sin departamento.
pub fn suggest(description: &str) -> ClassificationSuggestion {
    let subcategory = classify_text(description);
    ClassificationSuggestion {
        kind: kind_of(subcategory),
        specs: with_general_capacity(extract_specs(subcategory, description, ""), description),
        subcategory,
    }
}

#[tauri::command(async)]
pub fn suggest_classification(descripcion: String) -> ClassificationSuggestion {
    suggest(&descripcion)
}

#[derive(Serialize)]
pub struct CatalogOverview {
    pub source_file: String,
    pub list_date: String,
    pub exchange_rate: ExchangeRate,
    pub effective_rate: ExchangeRate,
    pub exchange_rule: String,
    pub rate_is_overridden: bool,
    pub total_components: usize,
    pub counts_by_kind: std::collections::HashMap<String, usize>,
}

#[tauri::command(async)]
pub fn catalog_overview(state: State<'_, SharedState>) -> CmdResult<CatalogOverview> {
    let s = state.0.lock().unwrap();
    Ok(CatalogOverview {
        source_file: s.catalog().source_file.clone(),
        list_date: s.catalog().list_date.clone(),
        exchange_rate: s.catalog().exchange_rate,
        effective_rate: ExchangeRate::new(s.catalog().exchange_rate.effective()),
        exchange_rule: s.catalog().exchange_rule.clone(),
        rate_is_overridden: s.rate_is_overridden(),
        total_components: s.catalog().components.len(),
        counts_by_kind: s.catalog().counts_by_kind(),
    })
}

/// `include_other`: incluye los productos tipo «otro» (no ensambles) —
/// la venta individual vende cualquier cosa con existencias. Devuelve
/// renglones ligeros (`ComponentRow`), no el DTO completo.
#[tauri::command(async)]
pub fn list_components(
    state: State<'_, SharedState>,
    kind: Option<String>,
    search: Option<String>,
    include_other: Option<bool>,
) -> CmdResult<Vec<ComponentRow>> {
    let desde = std::time::Instant::now();
    let s = state.0.lock().unwrap();
    let kind = kind
        .as_deref()
        .and_then(ComponentKind::parse);
    let query = search.unwrap_or_default();
    let include_other = include_other.unwrap_or(false);
    let rate = s.rate();
    let rows: Vec<ComponentRow> = s
        .catalog()
        .search(kind, &query, include_other)
        .iter()
        .map(|c| row(c, &rate))
        .collect();
    // Bytes de la respuesta: se serializa una vez aparte solo para medir
    // (el panel «Rendimiento» muestra «X MB · Y ms»).
    let bytes = serde_json::to_string(&rows).map(|j| j.len() as u64).unwrap_or(0);
    s.perf().record_bytes("list_components", desde, Some(bytes));
    Ok(rows)
}

#[tauri::command(async)]
pub fn get_component(state: State<'_, SharedState>, id: String) -> CmdResult<ComponentDto> {
    let s = state.0.lock().unwrap();
    let id = parse_uuid(&id)?;
    let c = s
        .catalog()
        .get_component(&id)
        .ok_or_else(|| "Componente no encontrado".to_string())?;
    Ok(dto(c, &s.rate()))
}

/// El renglón ligero de UN producto: la recarga puntual (decisión K) pide
/// solo el que cambió en lugar de la lista entera.
#[tauri::command(async)]
pub fn get_component_row(state: State<'_, SharedState>, id: String) -> CmdResult<ComponentRow> {
    let s = state.0.lock().unwrap();
    let id = parse_uuid(&id)?;
    let c = s
        .catalog()
        .get_component(&id)
        .ok_or_else(|| "Componente no encontrado".to_string())?;
    Ok(row(c, &s.rate()))
}

#[tauri::command(async)]
pub fn add_manual_component(
    state: State<'_, SharedState>,
    input: NewComponentInput,
) -> CmdResult<ComponentDto> {
    let mut s = state.0.lock().unwrap();
    let c = s.add_manual_component(input)?;
    let rate = s.rate();
    Ok(dto(&c, &rate))
}

#[tauri::command(async)]
pub fn remove_manual_component(state: State<'_, SharedState>, id: String) -> CmdResult<bool> {
    let mut s = state.0.lock().unwrap();
    let id = parse_uuid(&id)?;
    s.remove_manual_component(id)
}

/// Edita un componente existente desde el catálogo (maestro siempre;
/// precio/existencia de la oferta indicada — en ofertas de lista queda
/// como corrección protegida del import).
#[tauri::command(async)]
pub fn update_component(
    state: State<'_, SharedState>,
    id: String,
    input: UpdateComponentInput,
) -> CmdResult<ComponentDto> {
    let mut s = state.0.lock().unwrap();
    let id = parse_uuid(&id)?;
    let c = s.update_component(id, input)?;
    let rate = s.rate();
    Ok(dto(&c, &rate))
}

/// Quita la corrección manual de una oferta de lista ("usar lista"):
/// vuelve a mandar el valor de la última importación.
#[tauri::command(async)]
pub fn clear_offer_override(
    state: State<'_, SharedState>,
    id: String,
    supplier: String,
) -> CmdResult<ComponentDto> {
    let mut s = state.0.lock().unwrap();
    let id = parse_uuid(&id)?;
    let c = s.clear_offer_override(id, &supplier)?;
    let rate = s.rate();
    Ok(dto(&c, &rate))
}

// ---------------------------------------------------------------------
// Consultas XML de CVA
// ---------------------------------------------------------------------

#[derive(Serialize)]
pub struct CvaFeedConfigDto {
    pub cliente: String,
    pub configured: bool,
}

#[tauri::command(async)]
pub fn get_cva_feed_config(state: State<'_, SharedState>) -> CmdResult<CvaFeedConfigDto> {
    let s = state.0.lock().unwrap();
    let cfg = crate::cva_feed::get_config(&s.db()).unwrap_or_default();
    let configured = cfg.is_configured();
    Ok(CvaFeedConfigDto {
        cliente: cfg.cliente,
        configured,
    })
}

#[tauri::command(async)]
pub fn set_cva_feed_config(
    state: State<'_, SharedState>,
    config: crate::cva_feed::FeedConfig,
) -> CmdResult<()> {
    let s = state.0.lock().unwrap();
    crate::cva_feed::set_config(&s.db(), &config)
}

#[tauri::command(async)]
pub fn cva_feed_query(
    state: State<'_, SharedState>,
    sku: String,
) -> CmdResult<Vec<crate::cva_feed::FeedQuote>> {
    let s = state.0.lock().unwrap();
    crate::cva_feed::query(&s.db(), &sku)
}

/// Resumen de una importación del feed CVA: contadores + cotizaciones por
/// grupo + el informe de ensambles vigentes afectados.
#[derive(Serialize)]
pub struct CvaImportSummary {
    pub updated: usize,
    pub inserted: usize,
    pub zeroed: usize,
    /// Artículos omitidos por datos inválidos (p. ej. "Sin Descuento").
    pub skipped: usize,
    pub total: usize,
    pub groups: Vec<(String, usize)>,
    pub out_of_stock: Vec<OutOfStockHit>,
}

/// Importa del feed XML de CVA los grupos pedidos (nombres con o sin %,
/// se consultan como `%<grupo>%`). Con `grupos` vacío importa TODO el
/// catálogo (`grupo=%`) — solo sirve en el horario 19:01–08:59 y SÍ barre
/// existencias de los SKU ausentes; los importes parciales no barren.
#[tauri::command(async)]
pub fn import_catalog_cva(
    state: State<'_, SharedState>,
    grupos: Vec<String>,
    marca: Option<String>,
) -> CmdResult<CvaImportSummary> {
    // Preparar (candado) → descargar (SIN candado) → aplicar (candado):
    // la descarga puede tardar más de un minuto y no debe bloquear el
    // resto de la app mientras corre.
    let plan = {
        let s = state.0.lock().unwrap();
        s.cva_import_plan(&grupos, marca.as_deref())?
    };
    let download = crate::cva_feed::download_cva(&plan)?;
    let mut s = state.0.lock().unwrap();
    let r = s.apply_cva_download(&plan, download)?;
    Ok(CvaImportSummary {
        updated: r.updated,
        inserted: r.inserted,
        zeroed: r.zeroed,
        skipped: r.skipped,
        total: s.catalog().components.len(),
        groups: r.groups,
        out_of_stock: r.out_of_stock,
    })
}

#[derive(Serialize)]
pub struct RateInfo {
    pub rate: ExchangeRate,
    pub effective_rate: ExchangeRate,
    /// T.C original de la lista de precios (no cambia con overrides).
    pub list_rate: ExchangeRate,
    pub exchange_rule: String,
    pub source_file: String,
    pub list_date: String,
    pub is_overridden: bool,
    /// ¿Hay clave API de Z.ai guardada? La clave NUNCA viaja al frontend;
    /// se reemplaza con `set_zai_key` y se borra enviando una cadena vacía.
    pub zai_configured: bool,
}

/// Arma el `RateInfo` que ven `get_rate` y `set_rate`. Único punto por si
/// algún día se agregan campos: aquí se decide lo que sale hacia el frontend.
fn build_rate_info(s: &crate::store::AppState, is_overridden: bool) -> RateInfo {
    RateInfo {
        rate: s.rate(),
        effective_rate: ExchangeRate::new(s.rate().effective()),
        list_rate: s.list_rate(),
        exchange_rule: s.catalog().exchange_rule.clone(),
        source_file: s.catalog().source_file.clone(),
        list_date: s.catalog().list_date.clone(),
        is_overridden,
        zai_configured: !s.db_query_zai().is_empty(),
    }
}

#[tauri::command(async)]
pub fn get_rate(state: State<'_, SharedState>) -> CmdResult<RateInfo> {
    let s = state.0.lock().unwrap();
    Ok(build_rate_info(&s, s.rate_is_overridden()))
}

#[tauri::command(async)]
pub fn set_rate(state: State<'_, SharedState>, rate: String) -> CmdResult<RateInfo> {
    let mut s = state.0.lock().unwrap();
    let parsed = rust_decimal::Decimal::from_str_exact(&rate)
        .map_err(|_| format!("Tipo de cambio inválido: {rate}"))?;
    if parsed <= rust_decimal::Decimal::ZERO {
        return Err("El tipo de cambio debe ser mayor que cero".into());
    }
    s.set_rate(ExchangeRate::new(parsed));
    Ok(build_rate_info(&s, true))
}

#[tauri::command(async)]
pub fn list_assemblies(
    state: State<'_, SharedState>,
    include_archived: Option<bool>,
) -> CmdResult<Vec<crate::store::AssemblySummary>> {
    let s = state.0.lock().unwrap();
    let list: Vec<_> = s
        .assemblies()
        .iter()
        .filter(|a| include_archived == Some(true) || a.archived_at.is_none())
        .map(|a| crate::store::summarize(a, &s))
        .collect();
    Ok(list)
}

/// Archiva o restaura una cotización. Archivar no borra nada: se puede
/// restaurar con su folio y su confirmación.
#[tauri::command(async)]
pub fn archive_assembly(
    state: State<'_, SharedState>,
    assembly_id: String,
    archived: bool,
) -> CmdResult<Assembly> {
    let mut s = state.0.lock().unwrap();
    let id = parse_uuid(&assembly_id)?;
    s.archive_assembly(id, archived)
}

/// Archiva todas las personalizadas caducadas (las plantillas no se tocan).
#[tauri::command(async)]
pub fn archive_expired_assemblies(state: State<'_, SharedState>) -> CmdResult<usize> {
    let mut s = state.0.lock().unwrap();
    s.archive_expired_assemblies()
}

/// Un clic, dos viajes: cotización + validación + costo + lista en una
/// sola respuesta (lo que el ensamble lee tras cada mutación).
#[tauri::command(async)]
pub fn assembly_tick(
    state: State<'_, SharedState>,
    assembly_id: String,
) -> CmdResult<crate::store::AssemblyTick> {
    let s = state.0.lock().unwrap();
    let assembly_id = parse_uuid(&assembly_id)?;
    s.tick(assembly_id)
}

/// Alta de una cotización. `client_name` es el cliente al que va dirigida
/// (los personalizados lo piden desde el alta; los preensambles van sin él).
#[tauri::command(async)]
pub fn create_assembly(
    state: State<'_, SharedState>,
    name: String,
    quote_type: Option<String>,
    client_name: Option<String>,
    attended_by: Option<String>,
) -> CmdResult<Assembly> {
    use crate::domain::assembly::QuoteType;
    let mut s = state.0.lock().unwrap();
    let quote_type = match quote_type.as_deref() {
        Some("preensamble") => QuoteType::Preensamble,
        _ => QuoteType::Personalizado,
    };
    s.create_assembly_for(name, quote_type, client_name, attended_by)
}

/// Cliente al que va dirigida la cotización (vacío lo quita).
#[tauri::command(async)]
pub fn set_assembly_client(
    state: State<'_, SharedState>,
    id: String,
    client_name: Option<String>,
) -> CmdResult<Assembly> {
    let mut s = state.0.lock().unwrap();
    let id = parse_uuid(&id)?;
    s.set_assembly_client(id, client_name)
}

/// Marca (o desmarca) una partida del ensamble como usada / reacondicionada.
#[tauri::command(async)]
pub fn set_assembly_item_used(
    state: State<'_, SharedState>,
    assembly_id: String,
    slot: String,
    component_id: String,
    used: bool,
) -> CmdResult<Assembly> {
    let mut s = state.0.lock().unwrap();
    let assembly_id = parse_uuid(&assembly_id)?;
    let slot = Slot::parse(&slot).ok_or_else(|| format!("Slot desconocido: {slot}"))?;
    let component_id = parse_uuid(&component_id)?;
    s.set_assembly_item_used(assembly_id, slot, component_id, used)
}

/// Duplica un ensamble (normalmente preensamble) como PERSONALIZADO.
#[tauri::command(async)]
pub fn duplicate_assembly(state: State<'_, SharedState>, id: String) -> CmdResult<Assembly> {
    let mut s = state.0.lock().unwrap();
    let id = parse_uuid(&id)?;
    s.duplicate_assembly(id)
}

/// Marca o desmarca la cotización como "en fabricación".
#[tauri::command(async)]
pub fn set_fabrication(
    state: State<'_, SharedState>,
    id: String,
    in_fabrication: bool,
) -> CmdResult<Assembly> {
    let mut s = state.0.lock().unwrap();
    let id = parse_uuid(&id)?;
    s.set_fabrication(id, in_fabrication)
}

/// Asigna el folio de cotización del día (DDMMAA-NC) y lo liga al ensamble.
#[tauri::command(async)]
pub fn assign_quote_number(state: State<'_, SharedState>, id: String) -> CmdResult<String> {
    let mut s = state.0.lock().unwrap();
    let id = parse_uuid(&id)?;
    s.assign_quote_number(id)
}

#[tauri::command(async)]
pub fn get_assembly(state: State<'_, SharedState>, id: String) -> CmdResult<Assembly> {
    let s = state.0.lock().unwrap();
    let id = parse_uuid(&id)?;
    s.assembly(id).cloned().ok_or_else(|| "Ensamble no encontrado".into())
}

#[tauri::command(async)]
pub fn rename_assembly(
    state: State<'_, SharedState>,
    id: String,
    name: String,
) -> CmdResult<Assembly> {
    let mut s = state.0.lock().unwrap();
    let id = parse_uuid(&id)?;
    s.rename_assembly(id, name)
}

/// Quién atiende esta cotización (vacío lo quita).
#[tauri::command(async)]
pub fn set_assembly_attended_by(
    state: State<'_, SharedState>,
    assembly_id: String,
    attended_by: Option<String>,
) -> CmdResult<Assembly> {
    let mut s = state.0.lock().unwrap();
    let id = parse_uuid(&assembly_id)?;
    s.set_assembly_attended_by(id, attended_by)
}

#[tauri::command(async)]
pub fn delete_assembly(state: State<'_, SharedState>, id: String) -> CmdResult<bool> {
    let mut s = state.0.lock().unwrap();
    let id = parse_uuid(&id)?;
    s.delete_assembly(id)
}

#[tauri::command(async)]
pub fn set_assembly_item(
    state: State<'_, SharedState>,
    assembly_id: String,
    slot: String,
    component_id: String,
    quantity: u32,
    supplier: Option<String>,
) -> CmdResult<Assembly> {
    let mut s = state.0.lock().unwrap();
    let assembly_id = parse_uuid(&assembly_id)?;
    let slot = Slot::parse(&slot).ok_or_else(|| format!("Slot desconocido: {slot}"))?;
    let component_id = parse_uuid(&component_id)?;
    s.set_assembly_item(assembly_id, slot, component_id, quantity, supplier)
}

#[tauri::command(async)]
pub fn clear_assembly_slot(
    state: State<'_, SharedState>,
    assembly_id: String,
    slot: String,
) -> CmdResult<Assembly> {
    let mut s = state.0.lock().unwrap();
    let assembly_id = parse_uuid(&assembly_id)?;
    let slot = Slot::parse(&slot).ok_or_else(|| format!("Slot desconocido: {slot}"))?;
    s.clear_assembly_slot(assembly_id, slot)
}

#[tauri::command(async)]
pub fn validate_assembly(
    state: State<'_, SharedState>,
    assembly_id: String,
) -> CmdResult<ValidationReport> {
    let s = state.0.lock().unwrap();
    let assembly_id = parse_uuid(&assembly_id)?;
    s.validate(assembly_id)
        .ok_or_else(|| "Ensamble no encontrado".into())
}

/// Desglose de costo del ensamble: subtotal en pesos, IVA 16% y total.
#[tauri::command(async)]
pub fn assembly_cost(
    state: State<'_, SharedState>,
    assembly_id: String,
) -> CmdResult<crate::domain::cost::CostBreakdown> {
    let s = state.0.lock().unwrap();
    let assembly_id = parse_uuid(&assembly_id)?;
    let asm = s
        .assembly(assembly_id)
        .ok_or_else(|| "Ensamble no encontrado".to_string())?;
    let rate = s.rate();
    Ok(crate::domain::cost::compute_cost(asm, s.catalog(), &rate))
}

/// Asigna y devuelve el número de cotización del día (DDMMAA-NC).
#[tauri::command(async)]
pub fn next_quote_number(state: State<'_, SharedState>) -> CmdResult<String> {
    let mut s = state.0.lock().unwrap();
    Ok(s.next_quote_number())
}

/// Guarda bytes (PNG/PDF) en la ruta dada por el diálogo de guardado.
#[tauri::command(async)]
pub fn save_export(
    state: State<'_, SharedState>,
    path: String,
    bytes_base64: String,
) -> CmdResult<String> {
    use base64::Engine as _;
    // Solo escribe un archivo: no toca el estado, no necesita el candado.
    let _ = &state;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(bytes_base64.as_bytes())
        .map_err(|e| format!("Export inválido: {e}"))?;
    crate::store::write_export_file(&path, &bytes)?;
    Ok(path)
}

/// Importa un catálogo JSON (formato catalog_seed.json) con UPSERT por
/// SKU: actualiza los existentes (conservando id) e inserta los nuevos.
#[tauri::command(async)]
pub fn import_catalog(
    state: State<'_, SharedState>,
    path: String,
) -> CmdResult<ImportSummary> {
    let json = std::fs::read_to_string(&path)
        .map_err(|e| format!("No se pudo leer {path}: {e}"))?;
    let mut s = state.0.lock().unwrap();
    let (updated, inserted) = s.import_catalog(&json)?;
    Ok(ImportSummary {
        updated,
        inserted,
        total: s.catalog().components.len(),
    })
}

#[derive(Serialize)]
pub struct ImportSummary {
    pub updated: usize,
    pub inserted: usize,
    pub total: usize,
}

/// Importa un Excel de lista de precios (cualquier proveedor registrado)
/// con UPSERT por SKU. Para arroba y CVA, los SKUs que ya no vienen quedan
/// agotados (`zeroed`). `out_of_stock` lista los componentes de ensambles
/// vigentes que quedaron sin existencia suficiente.
#[derive(Serialize)]
pub struct XlsxImportSummary {
    pub updated: usize,
    pub inserted: usize,
    pub zeroed: usize,
    pub total: usize,
    pub supplier: String,
    pub out_of_stock: Vec<OutOfStockHit>,
}

#[tauri::command(async)]
pub fn import_catalog_xlsx(
    state: State<'_, SharedState>,
    path: String,
) -> CmdResult<XlsxImportSummary> {
    // Parsear el archivo ANTES del candado: es trabajo de CPU/IO que no
    // toca el estado; el candado solo cubre la aplicación del catálogo.
    let parsed = crate::suppliers::import_xlsx(Path::new(&path))
        .map_err(|e| format!("No se pudo leer el Excel: {e}"))?;
    let mut s = state.0.lock().unwrap();
    let r = s.apply_xlsx_import(parsed)?;
    Ok(XlsxImportSummary {
        updated: r.updated,
        inserted: r.inserted,
        zeroed: r.zeroed,
        total: s.catalog().components.len(),
        supplier: r.supplier,
        out_of_stock: r.out_of_stock,
    })
}

/// Listas de marcas y departamentos para los filtros de la interfaz.
#[derive(Serialize)]
pub struct CatalogFilters {
    pub brands: Vec<String>,
    pub departments: Vec<String>,
}

#[tauri::command(async)]
pub fn catalog_filters(state: State<'_, SharedState>) -> CmdResult<CatalogFilters> {
    let s = state.0.lock().unwrap();
    Ok(CatalogFilters {
        brands: crate::db::list_brands(&s.db()).unwrap_or_default(),
        departments: crate::db::list_departments(&s.db()).unwrap_or_default(),
    })
}

/// Guarda la clave API de Z.ai (para el formateo asistido de títulos).
/// La cadena vacía la borra. La clave nunca se devuelve al frontend:
/// `RateInfo.zai_configured` solo informa de que existe.
#[tauri::command(async)]
pub fn set_zai_key(state: State<'_, SharedState>, key: String) -> CmdResult<()> {
    let s = state.0.lock().unwrap();
    crate::db::set_setting(&s.db(), "zai_api_key", &key).map_err(|e| e.to_string())
}

/// Normaliza los títulos de los productos con Z.ai (usa la clave guardada).
/// Procesa en lotes; devuelve cuántos títulos se mejoraron.
#[derive(Serialize)]
pub struct AiTitlesSummary {
    pub improved: usize,
    pub remaining: usize,
}

#[tauri::command(async)]
pub fn ai_normalize_titles(
    state: State<'_, SharedState>,
    limit: u32,
) -> CmdResult<AiTitlesSummary> {
    // Preparar (candado) → descargar (SIN candado) → aplicar (candado):
    // la llamada a Z.ai puede tardar hasta 90 s y no debe bloquear el resto
    // de la app mientras corre.
    let (key, candidatos) = {
        let s = state.0.lock().unwrap();
        s.ai_candidates(limit)?
    };
    let titulos = crate::ai::normalize_titles_batch(&key, &candidatos)?;
    let mut s = state.0.lock().unwrap();
    let (improved, remaining) = s.ai_apply(titulos)?;
    Ok(AiTitlesSummary { improved, remaining })
}

/// Fusiona los SKU con coma. `dryRun` arma el informe sin escribir; al
/// aplicar se respalda la base antes.
#[tauri::command(async)]
pub fn merge_duplicate_skus(state: State<'_, SharedState>, dry_run: bool) -> CmdResult<crate::db::MergeReport> {
    let mut s = state.0.lock().unwrap();
    s.merge_duplicate_skus(!dry_run)
}

/// Vuelve a clasificar el catálogo. `dryRun` arma el informe sin escribir;
/// al aplicar se respalda la base antes.
#[tauri::command(async)]
pub fn reclassify_catalog(state: State<'_, SharedState>, dry_run: bool) -> CmdResult<crate::db::ReclassifyReport> {
    let mut s = state.0.lock().unwrap();
    s.reclassify_catalog(!dry_run)
}

/// Valores de un catálogo de atributo normalizado (socket, ddr,
/// form_factor, ram_form).
#[tauri::command(async)]
pub fn list_spec_options(
    state: State<'_, SharedState>,
    kind: String,
) -> CmdResult<Vec<String>> {
    let s = state.0.lock().unwrap();
    Ok(crate::db::list_spec_options(&s.db(), &kind).unwrap_or_default())
}

/// Agrega un valor nuevo a un catálogo de atributo. Solo tipos conocidos.
#[tauri::command(async)]
pub fn add_spec_option(
    state: State<'_, SharedState>,
    kind: String,
    value: String,
) -> CmdResult<bool> {
    const KINDS: &[&str] = &["socket", "ddr", "form_factor", "ram_form"];
    if !KINDS.contains(&kind.as_str()) {
        return Err(format!("Catálogo desconocido: {kind}"));
    }
    let value = value.trim().to_uppercase();
    if value.is_empty() {
        return Err("El valor no puede estar vacío".into());
    }
    let s = state.0.lock().unwrap();
    crate::db::add_spec_option(&s.db(), &kind, &value).map_err(|e| e.to_string())
}

/// Agrega una marca nueva al catálogo de marcas.
#[tauri::command(async)]
pub fn add_brand(state: State<'_, SharedState>, name: String) -> CmdResult<()> {
    let s = state.0.lock().unwrap();
    crate::db::add_brand(&s.db(), name.trim()).map_err(|e| e.to_string())
}

/// Consulta principal de productos: por SKU (único).
#[tauri::command(async)]
pub fn get_component_by_sku(
    state: State<'_, SharedState>,
    sku: String,
) -> CmdResult<Option<ComponentDto>> {
    let s = state.0.lock().unwrap();
    Ok(s.find_by_sku(&sku).map(|c| dto(&c, &s.rate())))
}

/// Asigna el número de nota de venta del día (DDMMAAAA-NC).
#[tauri::command(async)]
pub fn next_sale_note_number(state: State<'_, SharedState>) -> CmdResult<String> {
    let mut s = state.0.lock().unwrap();
    Ok(s.next_sale_note_number())
}

/// Id opcional que llega como texto (vacío o ausente = None).
fn id_opcional(valor: Option<String>) -> CmdResult<Option<Uuid>> {
    match valor {
        Some(id) if !id.is_empty() => Ok(Some(parse_uuid(&id)?)),
        _ => Ok(None),
    }
}

/// Registra la nota de venta emitida con sus números de serie. El ensamble y
/// la cotización individual son opcionales: NULL cuando no aplican.
#[tauri::command(async)]
pub fn record_sale_note(
    state: State<'_, SharedState>,
    number: String,
    quote_number: Option<String>,
    assembly_id: Option<String>,
    direct_quote_id: Option<String>,
    lines: Vec<crate::domain::sale::SaleNoteLine>,
) -> CmdResult<crate::domain::sale::SaleNoteRecord> {
    use crate::domain::sale::SaleNoteRecord;
    let mut s = state.0.lock().unwrap();
    if lines.is_empty() {
        return Err("La nota de venta no tiene renglones".into());
    }
    let assembly_id = id_opcional(assembly_id)?;
    let direct_quote_id = id_opcional(direct_quote_id)?;
    let record = SaleNoteRecord {
        number,
        quote_number,
        assembly_id,
        direct_quote_id,
        created_at: chrono::Utc::now(),
        lines,
    };
    s.record_sale_note(record)
}

/// Ganancias de un carrito: mismas reglas que los ensambles (presets, IVA
/// recalculado con el objetivo). Lo comparten la vista de Carrito y la hoja
/// de la cotización individual.
fn cart_report(
    s: &AppState,
    items: &[crate::domain::cart::CartItem],
    percent: &str,
    target: Option<&str>,
) -> CmdResult<crate::domain::profit::ProfitReport> {
    let percent = rust_decimal::Decimal::from_str_exact(percent)
        .map_err(|_| format!("Porcentaje inválido: {percent}"))?;
    if percent < rust_decimal::Decimal::ZERO {
        return Err("El porcentaje de ganancia no puede ser negativo".into());
    }
    let rate = s.rate();
    let mut report = crate::domain::cart::compute_cart_profit(
        items,
        &|id| s.find_component(id),
        &rate,
        percent,
    );
    if let Some(t) = target {
        let t = rust_decimal::Decimal::from_str_exact(t)
            .map_err(|_| format!("Precio objetivo inválido: {t}"))?;
        if t < rust_decimal::Decimal::ZERO {
            return Err("El precio objetivo no puede ser negativo".into());
        }
        crate::domain::profit::apply_target(&mut report, t);
    }
    Ok(report)
}

/// Ganancia del carrito de venta individual.
#[tauri::command(async)]
pub fn cart_profit(
    state: State<'_, SharedState>,
    items: Vec<crate::domain::cart::CartItem>,
    percent: String,
    target: Option<String>,
) -> CmdResult<crate::domain::profit::ProfitReport> {
    let s = state.0.lock().unwrap();
    cart_report(&s, &items, &percent, target.as_deref())
}

// ---------------------------------------------------------------------
// Cotizaciones individuales (flujo de ventas)
// ---------------------------------------------------------------------

/// Alta de una cotización individual. El cliente y quién atiende pueden
/// capturarse después en la hoja.
#[tauri::command(async)]
pub fn create_direct_quote(
    state: State<'_, SharedState>,
    client_name: Option<String>,
    attended_by: Option<String>,
) -> CmdResult<DirectQuote> {
    let mut s = state.0.lock().unwrap();
    Ok(s.create_direct_quote(client_name, attended_by))
}

/// Lista para el selector de la vista de Carrito, de la más reciente.
#[tauri::command(async)]
pub fn list_direct_quotes(
    state: State<'_, SharedState>,
    include_archived: Option<bool>,
) -> CmdResult<Vec<DirectQuoteSummary>> {
    let s = state.0.lock().unwrap();
    Ok(s.direct_quotes(include_archived.unwrap_or(false)))
}

/// Archiva o restaura una cotización individual.
#[tauri::command(async)]
pub fn archive_direct_quote(
    state: State<'_, SharedState>,
    quote_id: String,
    archived: bool,
) -> CmdResult<DirectQuote> {
    let mut s = state.0.lock().unwrap();
    let id = parse_uuid(&quote_id)?;
    s.archive_direct_quote(id, archived)
}

#[tauri::command(async)]
pub fn get_direct_quote(state: State<'_, SharedState>, id: String) -> CmdResult<DirectQuote> {
    let s = state.0.lock().unwrap();
    let id = parse_uuid(&id)?;
    s.direct_quote(id)
        .cloned()
        .ok_or_else(|| "Cotización individual no encontrada".to_string())
}

/// Fija la cantidad de un producto en el carrito (0 lo quita).
#[tauri::command(async)]
pub fn set_direct_quote_item(
    state: State<'_, SharedState>,
    direct_quote_id: String,
    component_id: String,
    quantity: u32,
) -> CmdResult<DirectQuote> {
    let mut s = state.0.lock().unwrap();
    let quote_id = parse_uuid(&direct_quote_id)?;
    let component_id = parse_uuid(&component_id)?;
    s.set_direct_quote_item(quote_id, component_id, quantity)
}

/// Marca (o desmarca) una partida del carrito como usada / reacondicionada.
#[tauri::command(async)]
pub fn set_direct_quote_item_used(
    state: State<'_, SharedState>,
    direct_quote_id: String,
    component_id: String,
    used: bool,
) -> CmdResult<DirectQuote> {
    let mut s = state.0.lock().unwrap();
    let quote_id = parse_uuid(&direct_quote_id)?;
    let component_id = parse_uuid(&component_id)?;
    s.set_direct_quote_item_used(quote_id, component_id, used)
}

/// Cliente al que va dirigida la hoja (vacío lo quita).
#[tauri::command(async)]
pub fn set_direct_quote_client(
    state: State<'_, SharedState>,
    id: String,
    client_name: Option<String>,
) -> CmdResult<DirectQuote> {
    let mut s = state.0.lock().unwrap();
    let id = parse_uuid(&id)?;
    s.set_direct_quote_client(id, client_name)
}

/// Quién atiende la cotización (vacío lo quita).
#[tauri::command(async)]
pub fn set_direct_quote_attended_by(
    state: State<'_, SharedState>,
    id: String,
    attended_by: Option<String>,
) -> CmdResult<DirectQuote> {
    let mut s = state.0.lock().unwrap();
    let id = parse_uuid(&id)?;
    s.set_direct_quote_attended_by(id, attended_by)
}

/// Asigna el folio del día (DDMMYY-N) con el contador compartido de
/// cotizaciones.
#[tauri::command(async)]
pub fn assign_direct_quote_number(state: State<'_, SharedState>, id: String) -> CmdResult<String> {
    let mut s = state.0.lock().unwrap();
    let id = parse_uuid(&id)?;
    s.assign_direct_quote_number(id)
}

/// Borra la cotización y su carrito (no si ya tiene nota de venta).
#[tauri::command(async)]
pub fn delete_direct_quote(state: State<'_, SharedState>, id: String) -> CmdResult<bool> {
    let mut s = state.0.lock().unwrap();
    let id = parse_uuid(&id)?;
    s.delete_direct_quote(id)
}

/// Todo lo que necesita la hoja de una cotización individual, en una sola
/// ida y vuelta: ganancias (precio base) + ajustes + precio cargado con su
/// plan de pagos.
/// Todo lo que necesita la hoja de una cotización individual, en una sola
/// ida y vuelta: ganancias (precio base) + ajustes + precio cargado con su
/// plan de pagos. La ruta del comando, compartida con las pruebas.
pub(crate) fn direct_quote_data_de(
    s: &AppState,
    direct_quote_id: Uuid,
    percent: &str,
    target: Option<&str>,
) -> CmdResult<QuoteData> {
    let quote = s
        .direct_quote(direct_quote_id)
        .ok_or_else(|| "Cotización individual no encontrada".to_string())?;
    let items: Vec<crate::domain::cart::CartItem> = quote
        .items
        .iter()
        .map(|i| crate::domain::cart::CartItem {
            component_id: i.component_id,
            quantity: i.quantity,
        })
        .collect();
    let report = cart_report(s, &items, percent, target)?;
    let settings = s.quote_settings();
    let base: Vec<Decimal> = report.lines.iter().map(|l| l.price).collect();
    // Las ventas individuales NO se redondean a la centena: productos sueltos
    // (un mouse, un cable) no deben saltar hasta +$99.
    let precio = precio_lista_con_redondeo(&base, &settings, false)?;
    // Las cotizaciones individuales son SIEMPRE productos sueltos.
    let hay_usado = quote.items.iter().any(|i| i.used);
    let modulos = bloques_de(
        &s.quote_modules(),
        crate::domain::quote_modules::VarianteHoja::Productos,
        &settings,
        !precio.pagos.is_empty(),
        hay_usado,
    );
    Ok(QuoteData {
        report,
        settings,
        precio,
        modulos,
    })
}

#[tauri::command(async)]
pub fn direct_quote_data(
    state: State<'_, SharedState>,
    direct_quote_id: String,
    percent: String,
    target: Option<String>,
) -> CmdResult<QuoteData> {
    let s = state.0.lock().unwrap();
    let id = parse_uuid(&direct_quote_id)?;
    direct_quote_data_de(&s, id, &percent, target.as_deref())
}

/// Módulos de la descripción de la hoja, tal como están guardados, con los
/// textos de fábrica a la mano (para «Restaurar texto original»).
#[derive(Serialize)]
pub struct ModulosHojaDto {
    pub garantia_dos_anos: bool,
    pub modulos: Vec<crate::domain::quote_modules::ModuloHoja>,
    /// Los textos de fábrica: para el botón «Restaurar texto original».
    pub originales: crate::domain::quote_modules::ModulosHoja,
}

fn modulos_dto(m: crate::domain::quote_modules::ModulosHoja) -> ModulosHojaDto {
    ModulosHojaDto {
        garantia_dos_anos: m.garantia_dos_anos,
        modulos: m.modulos,
        originales: crate::domain::quote_modules::ModulosHoja::por_defecto(),
    }
}

#[tauri::command(async)]
pub fn get_quote_modulos(state: State<'_, SharedState>) -> CmdResult<ModulosHojaDto> {
    let s = state.0.lock().unwrap();
    Ok(modulos_dto(s.quote_modules()))
}

#[tauri::command(async)]
pub fn set_quote_modulos(
    state: State<'_, SharedState>,
    modulos: crate::domain::quote_modules::ModulosHoja,
) -> CmdResult<ModulosHojaDto> {
    let mut s = state.0.lock().unwrap();
    Ok(modulos_dto(s.set_quote_modules(modulos)?))
}

/// Resuelve qué se imprimiría, sin guardar nada. Puro: no toma el estado.
#[tauri::command(async)]
pub fn quote_modules_vista(
    modulos: crate::domain::quote_modules::ModulosHoja,
    variante: Option<String>,
    trato: Option<String>,
    con_msi: bool,
) -> CmdResult<Vec<crate::domain::quote_modules::BloqueHoja>> {
    let variante = match variante.as_deref() {
        Some("productos") => crate::domain::quote_modules::VarianteHoja::Productos,
        _ => crate::domain::quote_modules::VarianteHoja::Ensamble,
    };
    let trato = match trato.as_deref() {
        Some("usted") => Trato::Usted,
        _ => Trato::Tu,
    };
    Ok(modulos.bloques(variante, trato, con_msi, false))
}

/// Lista las notas de venta emitidas.
#[tauri::command(async)]
pub fn list_sale_notes(state: State<'_, SharedState>) -> CmdResult<Vec<crate::domain::sale::SaleNoteRecord>> {
    let s = state.0.lock().unwrap();
    Ok(s.sale_notes().to_vec())
}

/// Confirma el ensamble (debe estar completo) y lo guarda como cotización.
#[tauri::command(async)]
pub fn confirm_assembly(
    state: State<'_, SharedState>,
    assembly_id: String,
) -> CmdResult<Assembly> {
    let mut s = state.0.lock().unwrap();
    let assembly_id = parse_uuid(&assembly_id)?;
    s.confirm_assembly(assembly_id)
}

/// Renueva un preensamble caducado: re-fecha la vigencia y limpia la
/// confirmación para obligar a re-confirmar con los precios nuevos.
#[tauri::command(async)]
pub fn renew_assembly(
    state: State<'_, SharedState>,
    assembly_id: String,
) -> CmdResult<Assembly> {
    let mut s = state.0.lock().unwrap();
    let assembly_id = parse_uuid(&assembly_id)?;
    s.renew_assembly(assembly_id)
}

/// Actualiza precios/existencias de los componentes CVA del preensamble
/// consultando el feed XML SKU por SKU.
#[tauri::command(async)]
pub fn refresh_assembly_feed(
    state: State<'_, SharedState>,
    assembly_id: String,
    marca: Option<String>,
) -> CmdResult<crate::store::AssemblyRefreshReport> {
    // Preparar (candado) → descargar (SIN candado) → aplicar (candado).
    let assembly_id = parse_uuid(&assembly_id)?;
    let plan = {
        let s = state.0.lock().unwrap();
        s.refresh_plan(assembly_id, marca.as_deref())?
    };
    let download = crate::cva_feed::download_refresh(&plan)?;
    let mut s = state.0.lock().unwrap();
    s.apply_refresh(download)
}

/// Tabla de ganancias por componente con el porcentaje dado y, opcionalmente,
/// un precio objetivo (total con IVA) que ajusta la ganancia en partes iguales.
#[tauri::command(async)]
pub fn assembly_profit(
    state: State<'_, SharedState>,
    assembly_id: String,
    percent: String,
    target: Option<String>,
) -> CmdResult<crate::domain::profit::ProfitReport> {
    let s = state.0.lock().unwrap();
    let assembly_id = parse_uuid(&assembly_id)?;
    profit_report(&s, assembly_id, &percent, target.as_deref())
}

/// Reporte de ganancias de un ensamble. Lo comparten la vista de Ganancias
/// y la hoja de cotización (allí es el precio base, antes de cargarle la
/// comisión de los meses sin intereses).
fn profit_report(
    s: &AppState,
    assembly_id: Uuid,
    percent: &str,
    target: Option<&str>,
) -> CmdResult<crate::domain::profit::ProfitReport> {
    let asm = s
        .assembly(assembly_id)
        .ok_or_else(|| "Ensamble no encontrado".to_string())?;
    let rate = s.rate();

    let percent = rust_decimal::Decimal::from_str_exact(percent)
        .map_err(|_| format!("Porcentaje inválido: {percent}"))?;
    if percent < rust_decimal::Decimal::ZERO {
        return Err("El porcentaje de ganancia no puede ser negativo".into());
    }

    let mut report = crate::domain::profit::compute_profit(asm, s.catalog(), &rate, percent);
    if let Some(t) = target {
        let t = rust_decimal::Decimal::from_str_exact(t)
            .map_err(|_| format!("Precio objetivo inválido: {t}"))?;
        if t < rust_decimal::Decimal::ZERO {
            return Err("El precio objetivo no puede ser negativo".into());
        }
        crate::domain::profit::apply_target(&mut report, t);
    }
    Ok(report)
}

/// Ajustes de la cotización tal como los usa la interfaz: los valores
/// guardados (o de fábrica), los plazos que se ofrecen y una vista previa
/// sobre un precio base de ejemplo.
#[derive(Serialize)]
pub struct QuoteSettingsDto {
    #[serde(flatten)]
    pub settings: QuoteSettings,
    pub meses_disponibles: Vec<u32>,
    pub vista_previa: PrecioLista,
}

/// Precio base de la vista previa de Ajustes.
const VISTA_PREVIA_BASE: Decimal = rust_decimal_macros::dec!(10000);

/// Vista previa de unos ajustes: lo que vería la hoja con un precio base de
/// ejemplo. Puro: no toca la base.
fn vista_previa(settings: &QuoteSettings) -> CmdResult<PrecioLista> {
    precio_lista(&[VISTA_PREVIA_BASE], settings)
}

fn quote_settings_dto(settings: &QuoteSettings) -> CmdResult<QuoteSettingsDto> {
    Ok(QuoteSettingsDto {
        settings: settings.clone(),
        meses_disponibles: MESES_DISPONIBLES.to_vec(),
        vista_previa: vista_previa(settings)?,
    })
}

/// Vista previa de unos ajustes SIN guardarlos (la usa Ajustes al teclear).
#[tauri::command(async)]
pub fn quote_preview(settings: QuoteSettings) -> CmdResult<PrecioLista> {
    vista_previa(&settings)
}

#[tauri::command(async)]
pub fn get_quote_settings(state: State<'_, SharedState>) -> CmdResult<QuoteSettingsDto> {
    let s = state.0.lock().unwrap();
    quote_settings_dto(&s.quote_settings())
}

#[tauri::command(async)]
pub fn set_quote_settings(
    state: State<'_, SharedState>,
    settings: QuoteSettings,
) -> CmdResult<QuoteSettingsDto> {
    let mut s = state.0.lock().unwrap();
    let guardados = s.set_quote_settings(settings)?;
    quote_settings_dto(&guardados)
}

/// Todo lo que necesita la hoja de cotización, en una sola ida y vuelta.
#[derive(Serialize)]
pub struct QuoteData {
    /// Ganancias: aquí el precio de cada renglón es el precio base (de contado).
    pub report: crate::domain::profit::ProfitReport,
    pub settings: QuoteSettings,
    /// Precio de la hoja con la comisión cargada y su plan de pagos.
    pub precio: PrecioLista,
    /// Bloques de la descripción final ya resueltos, listos para imprimir.
    pub modulos: Vec<crate::domain::quote_modules::BloqueHoja>,
}

/// Resuelve los bloques que una cotización imprimiría con los módulos y la
/// promoción dados. `hay_usado` y la variante los decide el llamador según
/// la cotización real; esta función es pura.
fn bloques_de(
    modulos: &crate::domain::quote_modules::ModulosHoja,
    variante: crate::domain::quote_modules::VarianteHoja,
    settings: &QuoteSettings,
    con_msi: bool,
    hay_usado: bool,
) -> Vec<crate::domain::quote_modules::BloqueHoja> {
    modulos.bloques(variante, settings.trato, con_msi, hay_usado)
}

/// Arma el `QuoteData` de un ensamble: la ruta del comando `quote_data`,
/// compartida con las pruebas del store.
pub(crate) fn quote_data_de(
    s: &AppState,
    assembly_id: Uuid,
    percent: &str,
    target: Option<&str>,
) -> CmdResult<QuoteData> {
    let asm = s
        .assembly(assembly_id)
        .ok_or_else(|| "Ensamble no encontrado".to_string())?
        .clone();
    // El alcance del redondeo depende del TIPO de cotización de ensamble.
    let quote_type = asm.quote_type;
    let report = profit_report(s, assembly_id, percent, target)?;
    let settings = s.quote_settings();
    let base: Vec<Decimal> = report.lines.iter().map(|l| l.price).collect();
    let precio = precio_lista_con_redondeo(&base, &settings, settings.aplica_redondeo(quote_type))?;
    // La variante, el trato y los módulos se leen en el mismo instante que
    // el precio. La variante usa la misma regla que la hoja: hay AL MENOS
    // una partida de procesador = equipo armado.
    let variante = if asm
        .slots
        .get(&Slot::Cpu)
        .map_or(false, |v| !v.is_empty())
    {
        crate::domain::quote_modules::VarianteHoja::Ensamble
    } else {
        crate::domain::quote_modules::VarianteHoja::Productos
    };
    let hay_usado = asm.slots.values().flatten().any(|i| i.used);
    let modulos = bloques_de(
        &s.quote_modules(),
        variante,
        &settings,
        !precio.pagos.is_empty(),
        hay_usado,
    );
    Ok(QuoteData {
        report,
        settings,
        precio,
        modulos,
    })
}

#[tauri::command(async)]
pub fn quote_data(
    state: State<'_, SharedState>,
    assembly_id: String,
    percent: String,
    target: Option<String>,
) -> CmdResult<QuoteData> {
    let s = state.0.lock().unwrap();
    let assembly_id = parse_uuid(&assembly_id)?;
    quote_data_de(&s, assembly_id, &percent, target.as_deref())
}

/// Convierte un monto con la regla de la casa (T.C redondeado hacia arriba).
#[tauri::command(async)]
pub fn convert_money(
    state: State<'_, SharedState>,
    amount: String,
    currency: String,
) -> CmdResult<Money> {
    let s = state.0.lock().unwrap();
    let amount = rust_decimal::Decimal::from_str_exact(&amount)
        .map_err(|_| format!("Monto inválido: {amount}"))?;
    let currency = match currency.to_uppercase().as_str() {
        "USD" => Currency::Usd,
        "MXP" | "MXN" => Currency::Mxp,
        other => return Err(format!("Moneda no soportada: {other}")),
    };
    Ok(Money::new(amount, currency).to_mxp(&s.rate()))
}

/// Desglose exacto de un total CON IVA (subtotal + IVA = total), calculado
/// en el dominio con decimal exacto. El navegador nunca divide entre 1.16:
/// solo muestra este resultado en hojas y notas de venta.
#[tauri::command(async)]
pub fn iva_breakdown(total: String) -> CmdResult<crate::domain::profit::DesgloseIva> {
    let total = rust_decimal::Decimal::from_str_exact(&total)
        .map_err(|_| format!("Total inválido: {total}"))?;
    Ok(crate::domain::profit::desglose_iva(total))
}

/// ¿Ya se cargó hoy la lista completa de arroba? Alimenta el flujo de
/// «Actualizar»: si está al día, el asistente no vuelve a pedir el XLSX.
#[tauri::command(async)]
pub fn list_load_status(state: State<'_, SharedState>) -> CmdResult<ListLoadStatus> {
    let s = state.0.lock().unwrap();
    Ok(s.list_load_status())
}

/// Las últimas operaciones lentas de la app (panel «Rendimiento»).
#[tauri::command(async)]
pub fn perf_snapshot(state: State<'_, SharedState>) -> CmdResult<Vec<crate::store::PerfEntry>> {
    let s = state.0.lock().unwrap();
    Ok(s.perf().snapshot())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// La clave de Z.ai guardada no viaja al frontend: el JSON de RateInfo
    /// solo informa de que existe (`zai_configured`), sin el texto ni el
    /// nombre de campo de la clave.
    #[test]
    fn rate_info_never_leaks_the_zai_key() {
        let dir = std::env::temp_dir().join(format!(
            "genpresu-cmd-{}",
            uuid::Uuid::new_v4()
        ));
        let s = crate::store::AppState::load(None, dir.clone());
        crate::db::set_setting(s.db(), "zai_api_key", "sk-secreto-1234").unwrap();

        let info = build_rate_info(&s, s.rate_is_overridden());
        let json = serde_json::to_string(&info).unwrap();
        assert!(
            json.contains("\"zai_configured\":true"),
            "debe reportar que hay clave configurada: {json}"
        );
        assert!(!json.contains("zai_key"), "el campo con la clave no debe existir: {json}");
        assert!(!json.contains("sk-secreto-1234"), "el texto de la clave no debe aparecer: {json}");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// La taxonomía viaja completa y en el orden en que se muestra.
    #[test]
    fn taxonomy_dto_follows_the_display_order() {
        let dto = taxonomy_dto();
        let orden: Vec<&str> = dto.iter().map(|c| c.code).collect();
        assert_eq!(
            orden,
            [
                "components", "peripherals", "displays", "storage", "power", "networking",
                "printing", "software_services", "servers", "security", "accessories", "pos",
                "devices", "gaming", "home", "other",
            ]
        );
        assert_eq!(dto[0].label, "Componentes de cómputo");
        assert_eq!(dto.iter().map(|c| c.subcategories.len()).sum::<usize>(), 123);

        // Los códigos y el tipo viajan como los espera la interfaz; los que
        // no entran al selector de piezas van como `null`.
        assert_eq!(dto[0].subcategories[1].code, "motherboards");
        assert_eq!(dto[0].subcategories[1].kind, Some(ComponentKind::Motherboard));
        assert_eq!(dto[10].subcategories[0].code, "cables");
        assert_eq!(dto[10].subcategories[0].kind, None);
        let json = serde_json::to_string(&dto).unwrap();
        assert!(json.contains(r#""code":"internal_ssd""#), "{json}");
        assert!(json.contains(r#""kind":null"#), "{json}");
    }

    /// La sugerencia de la captura manual clasifica por el texto de la
    /// descripción, como una lista sin departamento, y de ahí salen el tipo
    /// y las especificaciones.
    #[test]
    fn suggestion_classifies_by_text() {
        let teclado = suggest("TECLADO MECANICO PRUEBA TKM-1");
        assert_eq!(teclado.subcategory, Subcategory::Keyboards);
        assert_eq!(teclado.kind, ComponentKind::Keyboard);

        let cable = suggest("CABLE HDMI 2.1 3M");
        assert_eq!(cable.subcategory, Subcategory::Cables);
        assert_eq!(cable.kind, ComponentKind::Other);

        // Las especificaciones son las que leería la importación.
        let memoria = suggest("MEMORIA DDR4 16GB 3200MHZ DIMM PRUEBA");
        assert_eq!(memoria.subcategory, Subcategory::Ram);
        assert_eq!(memoria.kind, ComponentKind::Ram);
        assert_eq!(memoria.specs.ddr.as_deref(), Some("DDR4"));
        assert_eq!(memoria.specs.capacity_gb, Some(16));
        assert_eq!(memoria.specs.ram_form.as_deref(), Some("DIMM"));

        // Un texto que no dice nada cae en «sin clasificar», sin tipo.
        let vacio = suggest("");
        assert_eq!(vacio.subcategory, Subcategory::Unclassified);
        assert_eq!(vacio.kind, ComponentKind::Other);
        assert_eq!(vacio.specs, Specs::default());
    }

    /// Un componente sintético para las pruebas de renglones.
    fn componente_prueba() -> Component {
        let mut c = Component {
            id: Uuid::new_v4(),
            sku: "TEST-ROW-1".into(),
            barcode: Some("7501234567890".into()),
            description: "PRODUCTO DE PRUEBA 8GB".into(),
            brand: "TESTBRAND".into(),
            department: "PRUEBAS".into(),
            kind: ComponentKind::Ram,
            subcategory: Subcategory::Ram,
            condition: crate::domain::component::Condition::Nuevo,
            price: Money::mxp(rust_decimal::Decimal::from(1500)),
            on_promotion: false,
            offer_stocks: Default::default(),
            source: crate::domain::component::ComponentSource::Lista,
            specs: Specs::default(),
            supplier: "arroba".into(),
            stock_ensamble_total: 5,
            stock_individual_total: 5,
            cd_only_best: false,
            offers: Vec::new(),
            overrides: Default::default(),
            list_kind: ComponentKind::Ram,
            list_specs: Specs::default(),
        };
        c.specs.ddr = Some("DDR4".into());
        c.specs.capacity_gb = Some(8);
        c.specs.ram_form = Some("DIMM".into());
        c.specs.socket = None;
        c
    }

    /// El renglón ligero deja fuera lo que ninguna lista lee: barcode,
    /// department, offer_stocks, list_specs, list_kind, las ofertas con una
    /// sola, y por oferta los campos de corrección. Solo viajan las
    /// especificaciones con valor.
    #[test]
    fn component_row_drops_what_no_list_reads() {
        let mut c = componente_prueba();
        c.specs.socket = None; // nula: no viaja
        c.specs.wattage = None;
        let rate = ExchangeRate::new(rust_decimal::Decimal::from(19));
        let renglon = row(&c, &rate);
        let json = serde_json::to_string(&renglon).unwrap();

        for campo in ["barcode", "department", "offer_stocks", "list_specs", "list_kind", "offers"] {
            assert!(!json.contains(format!("\"{campo}\"").as_str()), "el campo {campo} no debe viajar: {json}");
        }
        assert!(json.contains("\"stock_ensamble_total\":5"), "{json}");
        assert!(json.contains("\"stock_individual_total\":5"), "{json}");
        // Especificaciones: solo las que tienen valor (ddr, capacity_gb,
        // ram_form); socket y wattage son nulas y no viajan.
        assert!(json.contains("\"ddr\":\"DDR4\""), "{json}");
        assert!(json.contains("\"capacity_gb\":8"), "{json}");
        assert!(!json.contains("\"socket\""), "socket es nula y no viaja: {json}");
        assert!(!json.contains("\"wattage\""), "wattage es nula y no viaja: {json}");

        // Con DOS ofertas el desglose sí viaja (sin campos de corrección).
        c.offers.push(crate::domain::component::Offer {
            supplier: "arroba".into(),
            price: Money::mxp(rust_decimal::Decimal::from(1500)),
            on_promotion: false,
            stocks: Default::default(),
            stock_label: "CEN 5".into(),
            stock_ensamble: 5,
            stock_individual: 5,
            cd_only: false,
            price_overridden: true,
            stock_overridden: false,
            list_price: Some(Money::mxp(rust_decimal::Decimal::from(1200))),
            list_stock: None,
            supplier_key: Some("CL-1".into()),
        });
        c.offers.push(crate::domain::component::Offer {
            supplier: "cva".into(),
            price: Money::mxp(rust_decimal::Decimal::from(1600)),
            on_promotion: false,
            stocks: Default::default(),
            stock_label: "Disp 2".into(),
            stock_ensamble: 2,
            stock_individual: 2,
            cd_only: false,
            price_overridden: false,
            stock_overridden: false,
            list_price: None,
            list_stock: None,
            supplier_key: None,
        });
        let json2 = serde_json::to_string(&row(&c, &rate)).unwrap();
        assert!(json2.contains("\"offers\":[{"), "con dos ofertas viaja el desglose: {json2}");
        for campo in ["price_overridden", "stock_overridden", "list_price", "list_stock", "supplier_key"] {
            assert!(
                !json2.contains(format!("\"{campo}\"").as_str()),
                "el campo de corrección {campo} no viaja en el renglón: {json2}"
            );
        }
    }

    /// Mil productos sintéticos de tamaño realista: el JSON de la lista de
    /// renglones mide 650 bytes por producto o menos (la lista completa con
    /// el DTO pesaba ≈16.4 MB con la base del usuario).
    #[test]
    fn list_components_payload_stays_small() {
        let rate = ExchangeRate::new(rust_decimal::Decimal::from(19));
        let mut productos = Vec::with_capacity(1000);
        for i in 0..1000 {
            let mut c = componente_prueba();
            c.id = Uuid::new_v4();
            // SKU de 12 caracteres, marca de 8, descripción de 80, una oferta, tres specs.
            c.sku = format!("SKU-{i:08}");
            assert_eq!(c.sku.len(), 12);
            c.brand = "MARCA8CH".into();
            assert_eq!(c.brand.len(), 8);
            c.description = format!(
                "MEMORIA RAM DDR4 DE PRUEBA 8GB 3200MHZ CL16 PERFIL BAJO MODELO SINTETICO {i:07}"
            );
            assert_eq!(c.description.len(), 80);
            c.offers.push(crate::domain::component::Offer {
                supplier: "arroba".into(),
                price: Money::mxp(rust_decimal::Decimal::from(1500)),
                on_promotion: false,
                stocks: Default::default(),
                stock_label: "CEN 5".into(),
                stock_ensamble: 5,
                stock_individual: 5,
                cd_only: false,
                price_overridden: false,
                stock_overridden: false,
                list_price: None,
                list_stock: None,
                supplier_key: None,
            });
            productos.push(c);
        }
        let rows: Vec<ComponentRow> = productos.iter().map(|c| row(c, &rate)).collect();
        let bytes = serde_json::to_string(&rows).unwrap().len();
        let por_producto = bytes / 1000;
        assert!(
            por_producto <= 650,
            "el renglón mide {por_producto} bytes por producto (tope 650); \
             hay que aflojar el límite a mano tras revisarlo, no en silencio"
        );
    }
}
