//! Estado de la aplicación con persistencia SQLite (esquema v5, 3FN/BCNF).
//!
//! La base (`presupuestos.db`) es la fuente de verdad: productos maestros +
//! ofertas por proveedor + existencias por almacén, ensambles con partidas
//! normalizadas, notas de venta con renglones, contadores de folios y
//! ajustes. En memoria viven el catálogo y los ensambles para lecturas
//! rápidas; cada operación escribe de inmediato.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::catalog::{Catalog, NewComponentInput, UpdateComponentInput};
use crate::db;
use crate::domain::assembly::{self, Assembly, ComponentLookup, QuoteType, Slot};
use crate::domain::component::{Component, ComponentKind};
use crate::domain::direct_quote::DirectQuote;
use crate::domain::money::{Currency, ExchangeRate, Money};
use crate::domain::quote::QuoteSettings;

/// Resultado de importar un Excel de proveedor.
#[derive(Debug, Clone, Serialize)]
pub struct XlsxImportResult {
    pub updated: usize,
    pub inserted: usize,
    /// SKUs del proveedor que ya no venían en la lista y quedaron agotados.
    pub zeroed: usize,
    pub supplier: String,
    pub out_of_stock: Vec<OutOfStockHit>,
}

/// Componente de un ensamble vigente cuya existencia disponible quedó por
/// debajo de lo pedido tras la importación.
#[derive(Debug, Clone, Serialize)]
pub struct OutOfStockHit {
    pub component_id: Uuid,
    pub sku: String,
    pub description: String,
    pub kind: ComponentKind,
    /// Proveedor fijado en el renglón (None = mejor oferta).
    pub supplier: Option<String>,
    pub stock_after: u32,
    /// `true` si ANTES de importar sí alcanzaba: se acaba de agotar.
    pub newly_out: bool,
    pub assemblies: Vec<AffectedAssembly>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AffectedAssembly {
    pub id: Uuid,
    pub name: String,
    pub quote_type: QuoteType,
    pub quote_number: Option<String>,
    pub quantity: u32,
}

/// Estado de la última carga de la lista de arroba (decisión A): «hoy» es
/// la fecha local del momento de la carga. La GUI la usa para no volver a
/// pedir el XLSX de arroba en «Actualizar» cuando la lista ya está al día.
#[derive(Debug, Clone, Serialize)]
pub struct ListLoadStatus {
    pub arroba_loaded_today: bool,
    pub arroba_loaded_at: Option<String>,
    pub arroba_list_date: Option<String>,
}

/// Resultado de importar del feed XML de CVA.
#[derive(Debug, Clone, Serialize)]
pub struct CvaImportResult {
    pub updated: usize,
    pub inserted: usize,
    /// SKUs del proveedor que ya no venían y quedaron agotados (solo
    /// import COMPLETO: `grupo=%`).
    pub zeroed: usize,
    /// Artículos omitidos por datos inválidos (p. ej. precio no numérico).
    pub skipped: usize,
    /// Artículos descargados por grupo pedido.
    pub groups: Vec<(String, usize)>,
    pub out_of_stock: Vec<OutOfStockHit>,
}

/// Resultado de «Actualizar cotización» para un SKU del feed CVA.
#[derive(Debug, Clone, Serialize)]
pub struct RefreshItem {
    pub sku: String,
    /// `false` si el feed no lo regresó o su precio era inválido:
    /// conserva los valores actuales.
    pub found: bool,
    pub description: String,
    /// Precio efectivo (promo si hay, si no lista).
    pub price: String,
    pub currency: String,
    pub stock_ensamble: u32,
    pub stock_individual: u32,
    pub promo_description: Option<String>,
}

/// Un SKU de CVA que hay que consultar en el feed, con la clave de su oferta.
#[derive(Debug, Clone, PartialEq)]
pub struct CvaRef {
    /// El SKU del producto, tal como está guardado.
    pub sku: String,
    /// Clave de CVA guardada en la oferta; `None` en datos anteriores a ella.
    pub clave: Option<String>,
}

    /// Reporte completo de la actualización de una cotización.
    #[derive(Debug, Clone, Serialize)]
    pub struct AssemblyRefreshReport {
        pub items: Vec<RefreshItem>,
        pub skipped: usize,
        pub not_found: usize,
        pub out_of_stock: Vec<OutOfStockHit>,
    }

    /// Configuración y SKUs que una descarga de CVA necesita: se arma CON
    /// candado (`cva_import_plan` / `refresh_plan`) y viaja a la descarga
    /// SIN candado (`download_cva` / `download_refresh` en `cva_feed.rs`).
    #[derive(Debug, Clone)]
    pub struct CvaImportPlan {
        pub cliente: String,
        pub marca: Option<String>,
        /// Filtros de grupo ya normalizados; vacío = catálogo completo.
        pub group_filters: Vec<String>,
        /// SKUs de la cotización con la clave de su oferta (solo refresh).
        pub skus: Vec<CvaRef>,
    }

    /// Lo que una descarga de CVA deja listo para aplicar con candado
    /// (`apply_cva_download` / `apply_refresh`).
    pub struct CvaImportDownload {
        pub items: Vec<crate::cva_feed::CvaItem>,
        pub groups: Vec<(String, usize)>,
    }

    /// Resultado de la descarga SKU por SKU del refresh de una cotización
    /// (sin candado); va a `AppState::apply_refresh`.
    pub struct RefreshDownload {
        pub products: Vec<crate::suppliers::ParsedProduct>,
        pub promos: BTreeMap<String, Option<db::OfferPromoRow>>,
        pub items: Vec<RefreshItem>,
        pub skipped: usize,
        pub not_found: usize,
    }

    /// Resumen de lista de una cotización (lo que ven los selectores).
    #[derive(Debug, Clone, Serialize)]
    pub struct AssemblySummary {
        pub id: Uuid,
        pub name: String,
        pub updated_at: chrono::DateTime<chrono::Utc>,
        pub is_valid: bool,
        pub confirmed: bool,
        pub missing_count: usize,
        pub item_count: usize,
        pub quote_type: crate::domain::assembly::QuoteType,
        pub status: crate::domain::assembly::QuoteStatus,
        pub expiry_date: chrono::NaiveDate,
        pub quote_number: Option<String>,
        pub based_on: Option<String>,
        pub client_name: Option<String>,
        pub attended_by: Option<String>,
        pub archived_at: Option<chrono::DateTime<chrono::Utc>>,
    }

    /// Resumen de una cotización para la lista compartida: el único punto
    /// que lo arma; `list_assemblies` y `assembly_tick` lo reutilizan.
    pub fn summarize(asm: &Assembly, state: &AppState) -> AssemblySummary {
        let report = crate::domain::assembly::validate(asm, state.catalog());
        let today = chrono::Local::now().date_naive();
        AssemblySummary {
            id: asm.id,
            name: asm.name.clone(),
            updated_at: asm.updated_at,
            is_valid: report.is_valid,
            confirmed: asm.confirmed_at.is_some(),
            missing_count: report
                .issues
                .iter()
                .filter(|i| i.severity == crate::domain::assembly::Severity::Error)
                .count(),
            item_count: asm.slots.values().map(|v| v.len()).sum(),
            quote_type: asm.quote_type,
            status: asm.status(today),
            expiry_date: asm.expiry(),
            quote_number: asm.quote_number.clone(),
            based_on: asm.based_on.clone(),
            client_name: asm.client_name.clone(),
            attended_by: asm.attended_by.clone(),
            archived_at: asm.archived_at,
        }
    }

    /// Todo lo que un clic en una cantidad necesita, en un solo viaje: la
    /// cotización, su validación, su costo y la lista de resúmenes.
    #[derive(Debug, Clone, Serialize)]
    pub struct AssemblyTick {
        pub assembly: Assembly,
        pub report: assembly::ValidationReport,
        pub cost: crate::domain::cost::CostBreakdown,
        pub summaries: Vec<AssemblySummary>,
    }

/// Renglón de un ensamble vigente con su disponibilidad ANTES de importar.
struct LiveItem {
    component_id: Uuid,
    supplier: Option<String>,
    quantity: u32,
    available_before: u32,
    /// La partida es un extra: rige la existencia de venta, no la de ensamble.
    extra: bool,
    assembly: AffectedAssembly,
}

#[derive(Debug, Default, Deserialize)]
struct LegacyState {
    #[serde(default)]
    exchange_rate_override: Option<String>,
    #[serde(default)]
    manual_components: Vec<Component>,
    #[serde(default)]
    assemblies: Vec<Assembly>,
    #[serde(default)]
    quote_counters: BTreeMap<String, u32>,
    #[serde(default)]
    sale_note_counters: BTreeMap<String, u32>,
    #[serde(default)]
    sale_notes: Vec<crate::domain::sale::SaleNoteRecord>,
}

pub struct AppState {
    db: rusqlite::Connection,
    catalog: Catalog,
    assemblies: HashMap<Uuid, Assembly>,
    /// Cotizaciones individuales (flujo de ventas), por id.
    direct_quotes: HashMap<Uuid, DirectQuote>,
    list_rate: ExchangeRate,
    rate_override: Option<ExchangeRate>,
    quote_counters: BTreeMap<String, u32>,
    sale_note_counters: BTreeMap<String, u32>,
    sale_notes: Vec<crate::domain::sale::SaleNoteRecord>,
    /// Últimas operaciones lentas (panel «Rendimiento» de Ajustes).
    perf: PerfLog,
}

/// Cotización individual resumida, para el selector de la vista de Carrito.
#[derive(Debug, Clone, Serialize)]
pub struct DirectQuoteSummary {
    pub id: Uuid,
    pub quote_number: Option<String>,
    pub client_name: Option<String>,
    /// Productos distintos en el carrito.
    pub item_count: usize,
    /// Unidades en total.
    pub total_quantity: u32,
    /// Última nota de venta emitida a partir de esta cotización.
    pub note_number: Option<String>,
    pub updated_at: chrono::DateTime<chrono::Utc>,
    pub archived_at: Option<chrono::DateTime<chrono::Utc>>,
}

/// Una operación lenta registrada: qué fue, cuánto duró y cuándo. `bytes`
/// viaja solo en las respuestas grandes (p. ej. la lista de productos).
#[derive(Debug, Clone, Serialize)]
pub struct PerfEntry {
    pub op: String,
    pub ms: u64,
    pub at: chrono::DateTime<chrono::Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bytes: Option<u64>,
}

/// Las últimas 200 operaciones lentas de la app (decisión N). Vive dentro
/// de `AppState` (bajo el candado): el RefCell solo evita `mut` en firma.
pub struct PerfLog(std::cell::RefCell<std::collections::VecDeque<PerfEntry>>);

impl PerfLog {
    fn new() -> Self {
        Self(std::cell::RefCell::new(std::collections::VecDeque::with_capacity(200)))
    }

    /// Registra una operación terminada, medida con `Instant::now()`.
    pub fn record(&self, op: &str, desde: std::time::Instant) {
        self.record_bytes(op, desde, None);
    }

    /// Igual, con el tamaño de la respuesta (para la lista de productos).
    pub fn record_bytes(&self, op: &str, desde: std::time::Instant, bytes: Option<u64>) {
        let mut q = self.0.borrow_mut();
        if q.len() >= 200 {
            q.pop_front();
        }
        q.push_back(PerfEntry {
            op: op.to_string(),
            ms: desde.elapsed().as_millis() as u64,
            at: chrono::Utc::now(),
            bytes,
        });
    }

    /// Copia de las entradas, en orden (las más viejas primero).
    pub fn snapshot(&self) -> Vec<PerfEntry> {
        self.0.borrow().iter().cloned().collect()
    }
}

impl AppState {
    /// `seed_json` es la semilla opcional (data/catalog_seed.json generada
    /// por el script o la lista inicial). Si no existe, la app arranca con
    /// catálogo vacío y se llena importando un Excel desde Ajustes.
    pub fn load(seed_json: Option<&str>, dir: PathBuf) -> Self {
        let conn = db::open(&dir).expect("no se pudo abrir la base de datos");
        if db::count_products(&conn) == 0 {
            if let Some(json) = seed_json {
                // from_seed_json valida el T.C y normaliza el orden; si la
                // semilla es inválida se arranca con catálogo vacío.
                match Catalog::from_seed_json(json) {
                    Ok(seed) => {
                        for c in &seed.components {
                            let mut comp = c.clone();
                            comp.supplier = "arroba".into();
                            comp.stock_ensamble_total = comp.offer_stocks.values().sum();
                            comp.stock_individual_total = comp.stock_ensamble_total;
                            comp.offers.clear();
                            db::upsert_master(&conn, &comp, true, true).expect("seed de productos");
                            db::upsert_offer(&conn, &comp).expect("seed de ofertas");
                        }
                        let _ = db::set_setting(&conn, "list_rate", &seed.exchange_rate.rate.to_string());
                        let _ = db::set_setting(&conn, "list_date", &seed.list_date);
                        let _ = db::set_setting(&conn, "source_file", &seed.source_file);
                    }
                    Err(e) => {
                        eprintln!("Semilla del catálogo inválida, se arranca sin catálogo: {e}");
                    }
                }
            }
        }

        let legacy_path = dir.join("state.json");
        if legacy_path.exists() {
            if let Ok(text) = fs::read_to_string(&legacy_path) {
                if let Ok(legacy) = serde_json::from_str::<LegacyState>(&text) {
                    for c in &legacy.manual_components {
                        let mut comp = c.clone();
                        comp.supplier = "manual".into();
                        comp.stock_ensamble_total = 0;
                        comp.stock_individual_total = 0;
                        comp.offers.clear();
                        let _ = db::upsert_master(&conn, &comp, true, true);
                        let _ = db::upsert_offer(&conn, &comp);
                    }
                    for a in &legacy.assemblies {
                        let _ = db::upsert_assembly(&conn, a);
                    }
                    for n in &legacy.sale_notes {
                        let _ = db::insert_sale_note(&conn, n);
                    }
                    for (day, v) in &legacy.quote_counters {
                        let _ = db::set_counter(&conn, "quote", day, *v as i64);
                    }
                    for (day, v) in &legacy.sale_note_counters {
                        let _ = db::set_counter(&conn, "sale_note", day, *v as i64);
                    }
                    if let Some(rate) = &legacy.exchange_rate_override {
                        let _ = db::set_setting(&conn, "rate_override", rate);
                    }
                }
            }
            let _ = fs::rename(&legacy_path, dir.join("state.json.migrated"));
        }

        // La mejor oferta se elige comparando en pesos: la tasa efectiva
        // (override incluido) se lee ANTES de cargar los productos.
        let t_boot = std::time::Instant::now();
        let seed_rate = db::get_setting(&conn, "list_rate")
            .and_then(|r| rust_decimal::Decimal::from_str_exact(&r).ok())
            .map(ExchangeRate::new)
            .unwrap_or_else(|| ExchangeRate::new(rust_decimal::Decimal::from(19)));
        let list_rate = seed_rate;
        let rate_override = db::get_setting(&conn, "rate_override")
            .and_then(|r| rust_decimal::Decimal::from_str_exact(&r).ok())
            .map(ExchangeRate::new);
        let products = db::load_products(&conn, &rate_override.unwrap_or(seed_rate))
            .expect("leer productos");
        let mut catalog = Catalog::from_parts(
            products,
            seed_rate,
            "USD→MXP: tipo de cambio redondeado hacia arriba al entero superior",
            db::get_setting(&conn, "source_file").unwrap_or_default(),
            db::get_setting(&conn, "list_date").unwrap_or_default(),
        );

        if let Some(rate) = rate_override {
            catalog.set_exchange_rate(rate);
        }

        let mut assemblies = HashMap::new();
        for asm in db::load_assemblies(&conn).expect("leer ensambles") {
            assemblies.insert(asm.id, asm);
        }
        let sale_notes = db::load_sale_notes(&conn).expect("leer notas de venta");
        let quote_counters = db::load_counters(&conn, "quote").unwrap_or_default();
        let sale_note_counters = db::load_counters(&conn, "sale_note").unwrap_or_default();
        let direct_quotes = db::load_direct_quotes(&conn)
            .expect("leer cotizaciones individuales")
            .into_iter()
            .map(|q| (q.id, q))
            .collect();

        // La carga inicial del catálogo ya corrió; se registra lo que duró
        // leyendo la base (el panel de Rendimiento la muestra al abrir).
        let perf = PerfLog::new();
        perf.record("carga inicial del catálogo", t_boot);
        Self {
            db: conn,
            catalog,
            assemblies,
            direct_quotes,
            list_rate,
            rate_override,
            quote_counters,
            sale_note_counters,
            sale_notes,
            perf,
        }
    }

    /// Persiste el ensamble; `Err` en español para que las rutas que ya
    /// devuelven `Result` lo muestren en la GUI.
    fn persist_assembly(&self, asm: &Assembly) -> Result<(), String> {
        db::upsert_assembly(&self.db, asm)
            .map_err(|e| format!("No se pudo guardar el ensamble: {e}"))
    }

    /// Persiste la cotización individual; `Err` en español para que las
    /// rutas que ya devuelven `Result` lo muestren en la GUI.
    fn persist_direct_quote(&self, quote: &DirectQuote) -> Result<(), String> {
        db::upsert_direct_quote(&self.db, quote)
            .map_err(|e| format!("No se pudo guardar la cotización individual: {e}"))
    }

    fn set_counter_db(&self, scope: &str, day: &str, value: u32) {
        db::set_counter(&self.db, scope, day, value as i64).expect("persistir contador");
    }

    pub fn catalog(&self) -> &Catalog {
        &self.catalog
    }

    /// Registro de tiempos en memoria (las últimas 200 operaciones).
    pub fn perf(&self) -> &PerfLog {
        &self.perf
    }

    pub fn db(&self) -> &rusqlite::Connection {
        &self.db
    }

    pub fn db_query_zai(&self) -> String {
        crate::db::get_setting(&self.db, "zai_api_key").unwrap_or_default()
    }

    pub fn rate(&self) -> ExchangeRate {
        self.catalog.exchange_rate
    }

    #[allow(dead_code)]
    pub fn list_rate(&self) -> ExchangeRate {
        self.list_rate
    }

    pub fn rate_is_overridden(&self) -> bool {
        self.rate_override.is_some()
    }

    pub fn set_rate(&mut self, rate: ExchangeRate) {
        self.rate_override = Some(rate);
        self.catalog.set_exchange_rate(rate);
        db::set_setting(&self.db, "rate_override", &rate.rate.to_string())
            .expect("persistir T.C");
    }

    /// Ajustes de la cotización guardados en `settings` (con valores de
    /// fábrica para lo que nunca se ha capturado).
    pub fn quote_settings(&self) -> QuoteSettings {
        QuoteSettings::load(|key| db::get_setting(&self.db, key))
    }

    /// Guarda los ajustes tras validarlos. Devuelve lo guardado, ya
    /// normalizado (plazos ordenados, RFC en mayúsculas, sin espacios).
    pub fn set_quote_settings(&mut self, settings: QuoteSettings) -> Result<QuoteSettings, String> {
        let settings = settings.normalized();
        settings.validate()?;
        for (key, value) in settings.to_settings() {
            db::set_setting(&self.db, key, &value).map_err(|e| e.to_string())?;
        }
        Ok(settings)
    }

    /// Módulos de la descripción de la hoja guardados en `settings`
    /// (de fábrica si nunca se han guardado).
    pub fn quote_modules(&self) -> crate::domain::quote_modules::ModulosHoja {
        crate::domain::quote_modules::ModulosHoja::load(|key| db::get_setting(&self.db, key))
    }

    /// Guarda los módulos tras normalizarlos y validarlos. Devuelve lo
    /// guardado (fijos primero y completos, propios al final).
    pub fn set_quote_modules(
        &mut self,
        m: crate::domain::quote_modules::ModulosHoja,
    ) -> Result<crate::domain::quote_modules::ModulosHoja, String> {
        let m = m.normalizada();
        m.validar()?;
        db::set_setting(
            &self.db,
            crate::domain::quote_modules::KEY_MODULOS,
            &m.to_json(),
        )
        .map_err(|e| e.to_string())?;
        Ok(m)
    }

    pub fn find_by_sku(&self, sku: &str) -> Option<Component> {
        db::find_by_sku(&self.db, sku, &self.catalog.exchange_rate).ok().flatten()
    }

    pub fn find_component(&self, id: &Uuid) -> Option<Component> {
        self.catalog.get_component(id).cloned()
    }

    pub fn import_catalog(&mut self, json: &str) -> Result<(usize, usize), String> {
        // Misma validación que el arranque (from_seed_json valida el T.C).
        let seed = Catalog::from_seed_json(json)
            .map_err(|e| format!("JSON de catálogo inválido: {e}"))?;
        let (updated, inserted, _) = self.apply_import(
            seed.components,
            Some(seed.exchange_rate.rate),
            seed.list_date,
            seed.source_file,
            None,
            None,
        )?;
        Ok((updated, inserted))
    }

    /// Importa el Excel de un proveedor y devuelve, además de los
    /// contadores, el informe de componentes que quedaron sin existencia
    /// suficiente y están en un preensamble o personalizado vigente.
    pub fn import_xlsx_catalog(&mut self, path: &str) -> Result<XlsxImportResult, String> {
        let parsed = crate::suppliers::import_xlsx(Path::new(path))?;
        self.apply_xlsx_import(parsed)
    }

    /// Aplica un Excel ya parseado (el parseo corre fuera del candado;
    /// ver `import_catalog_xlsx` en commands.rs).
    pub fn apply_xlsx_import(
        &mut self,
        parsed: crate::suppliers::ParsedCatalog,
    ) -> Result<XlsxImportResult, String> {
        let supplier = parsed.supplier.clone();
        let components: Vec<Component> = parsed
            .products
            .into_iter()
            .map(|p| p.into_component())
            .collect();
        let before = self.snapshot_live_items();
        // El id del proveedor viaja en cada producto (`parsed.supplier` es
        // el nombre para mostrar). Solo las listas COMPLETAS de arroba y
        // CVA autorizan a dar por agotado lo que ya no viene; la genérica
        // puede ser parcial.
        let supplier_id = components
            .first()
            .map(|c| if c.supplier.is_empty() { "arroba".to_string() } else { c.supplier.clone() })
            .unwrap_or_default();
        let sweep = matches!(supplier_id.as_str(), "arroba" | "cva").then_some(supplier_id.as_str());
        let (updated, inserted, zeroed) = self.apply_import(
            components,
            parsed.exchange_rate,
            parsed.list_date.unwrap_or_default(),
            format!("{} ({})", parsed.source_file, supplier),
            sweep,
            None,
        )?;
        let out_of_stock = self.out_of_stock_report(&before);
        Ok(XlsxImportResult {
            updated,
            inserted,
            zeroed,
            supplier,
            out_of_stock,
        })
    }

    /// Paso 1 del import de CVA, CON candado: configuración y filtros de
    /// grupo. Sin configurar da el aviso. La descarga corre aparte, sin
    /// candado; después va `apply_cva_download`.
    pub fn cva_import_plan(
        &self,
        grupos: &[String],
        marca: Option<&str>,
    ) -> Result<CvaImportPlan, String> {
        let config = crate::cva_feed::get_config(&self.db).unwrap_or_default();
        if !config.is_configured() {
            return Err(
                "Configura tu número de cliente de CVA en Ajustes (y da de alta tu IP en su portal)."
                    .into(),
            );
        }
        let group_filters: Vec<String> = grupos
            .iter()
            .map(|g| g.trim().trim_matches('%').to_string())
            .filter(|g| !g.is_empty())
            .collect();
        Ok(CvaImportPlan {
            cliente: config.cliente,
            marca: marca.map(str::to_string),
            group_filters,
            skus: Vec::new(),
        })
    }

    /// Paso 3 del import de CVA, CON candado: convierte lo descargado en
    /// productos y lo aplica al catálogo. `download` es lo que devolvió
    /// `download_cva`.
    pub fn apply_cva_download(
        &mut self,
        plan: &CvaImportPlan,
        download: CvaImportDownload,
    ) -> Result<CvaImportResult, String> {
        let full_import = plan.group_filters.is_empty();
        // Las publicaciones repetidas de un código se resuelven sobre TODO
        // lo bajado, porque el mismo código puede venir en más de un grupo.
        let (items, mut skipped) = crate::cva_feed::resolve_repeated(download.items);
        let mut products: Vec<crate::suppliers::ParsedProduct> = Vec::new();
        let mut promos: BTreeMap<String, Option<db::OfferPromoRow>> = BTreeMap::new();
        for item in &items {
            // Un artículo con precio inválido se omite y se cuenta; no
            // tumba toda la corrida.
            match crate::cva_feed::to_parsed_product(item) {
                Ok(parsed) => {
                    promos.insert(parsed.sku.clone(), item.promo_row());
                    products.push(parsed);
                }
                Err(e) => {
                    skipped += 1;
                    eprintln!("[CVA] omitido: {e}");
                }
            }
        }

        let components: Vec<Component> = products
            .into_iter()
            .map(|p| p.into_component())
            .collect();
        let before = self.snapshot_live_items();
        let sweep = full_import.then_some("cva");
        let list_date = chrono::Local::now().date_naive().to_string();
        let source_file = if full_import {
            "Feed XML CVA (catálogo completo)".to_string()
        } else {
            format!(
                "Feed XML CVA (grupos: {})",
                plan.group_filters.join(", ")
            )
        };
        let (updated, inserted, zeroed) = self.apply_import(
            components,
            None,
            list_date,
            source_file,
            sweep,
            Some(&promos),
        )?;
        let out_of_stock = self.out_of_stock_report(&before);
        Ok(CvaImportResult {
            updated,
            inserted,
            zeroed,
            skipped,
            groups: download.groups,
            out_of_stock,
        })
    }

    /// Importa del feed XML de CVA los grupos pedidos (coincidencia por
    /// comodín `%grupo%`). Parcial por diseño: NO barre existencias — solo
    /// el import COMPLETO (grupos vacío) lo hace, y es el de la ventana
    /// nocturna 19:01–08:59 que trae todas las categorías y marcas.
    ///
    /// Composición de plan + descarga + aplicación: las pruebas y los
    /// comandos la usan como una sola llamada.
    pub fn import_catalog_cva(
        &mut self,
        grupos: &[String],
        marca: Option<&str>,
    ) -> Result<CvaImportResult, String> {
        let plan = self.cva_import_plan(grupos, marca)?;
        let download = crate::cva_feed::download_cva(&plan)?;
        self.apply_cva_download(&plan, download)
    }

    /// Existencia disponible por renglón de cada ensamble VIGENTE (ni
    /// caducado ni archivado) antes de importar:
    /// (component_id, supplier fijado) → (disponible, [referencias]).
    fn snapshot_live_items(&self) -> Vec<LiveItem> {
        let today = chrono::Local::now().date_naive();
        let mut out = Vec::new();
        for asm in self.assemblies.values() {
            if asm.status(today) == assembly::QuoteStatus::Caducada || asm.archived_at.is_some() {
                continue;
            }
            for &slot in Slot::ALL.iter() {
                for item in asm.items(slot) {
                    let available_before = self
                        .catalog
                        .get_component(&item.component_id)
                        .map(|c| assembly::stock_for_slot(c, slot, item.supplier.as_deref()))
                        .unwrap_or(0);
                    out.push(LiveItem {
                        component_id: item.component_id,
                        supplier: item.supplier.clone(),
                        quantity: item.quantity,
                        available_before,
                        extra: slot == Slot::Extra,
                        assembly: AffectedAssembly {
                            id: asm.id,
                            name: asm.name.clone(),
                            quote_type: asm.quote_type,
                            quote_number: asm.quote_number.clone(),
                            quantity: item.quantity,
                        },
                    });
                }
            }
        }
        out
    }

    /// Compara el snapshot con el catálogo ya recargado: todo renglón cuya
    /// existencia disponible quedó por debajo de lo pedido se reporta,
    /// marcando si ANTES sí alcanzaba (`newly_out`).
    fn out_of_stock_report(&self, before: &[LiveItem]) -> Vec<OutOfStockHit> {
        let mut by_component: BTreeMap<(Uuid, Option<String>), OutOfStockHit> = BTreeMap::new();
        for li in before {
            let comp = self.catalog.get_component(&li.component_id);
            let available_after = comp
                .map(|c| {
                    if li.extra {
                        c.stock_individual_total
                    } else {
                        c.stock_for_assembly(li.supplier.as_deref())
                    }
                })
                .unwrap_or(0);
            if available_after >= li.quantity {
                continue;
            }
            let key = (li.component_id, li.supplier.clone());
            let hit = by_component.entry(key).or_insert_with(|| OutOfStockHit {
                component_id: li.component_id,
                sku: comp.map(|c| c.sku.clone()).unwrap_or_default(),
                description: comp
                    .map(|c| c.description.clone())
                    .unwrap_or_else(|| "(componente eliminado)".into()),
                kind: comp.map(|c| c.kind).unwrap_or(crate::domain::component::ComponentKind::Other),
                supplier: li.supplier.clone(),
                stock_after: available_after,
                newly_out: false,
                assemblies: Vec::new(),
            });
            if li.available_before >= li.quantity {
                hit.newly_out = true;
            }
            hit.assemblies.push(li.assembly.clone());
        }
        let mut hits: Vec<OutOfStockHit> = by_component.into_values().collect();
        // Los que ACABAN de agotarse primero; luego por descripción.
        hits.sort_by(|a, b| b.newly_out.cmp(&a.newly_out).then(a.description.cmp(&b.description)));
        hits
    }

    /// UPSERT por SKU de todos los componentes y, si `sweep_supplier` viene,
    /// barrido de existencias del proveedor para los SKUs ausentes. Todo en
    /// una transacción: un Excel truncado no deja la base a medias.
    /// `promos` (import CVA) refresca/limpia la promoción por SKU.
    /// Devuelve (actualizados, insertados, agotados por barrido).
    fn apply_import(
        &mut self,
        components: Vec<Component>,
        rate: Option<rust_decimal::Decimal>,
        list_date: String,
        source_file: String,
        sweep_supplier: Option<&str>,
        promos: Option<&BTreeMap<String, Option<db::OfferPromoRow>>>,
    ) -> Result<(usize, usize, usize), String> {
        let desde = std::time::Instant::now();
        let tx = self.db.unchecked_transaction().map_err(|e| e.to_string())?;
        let mut updated = 0usize;
        let mut inserted = 0usize;
        let mut present: std::collections::HashSet<String> = std::collections::HashSet::new();
        for c in &components {
            let existed = db::sku_exists(&tx, &c.sku).map_err(|e| e.to_string())?;
            let supplier = if c.supplier.is_empty() { "arroba" } else { c.supplier.as_str() };
            let update_details = supplier == "arroba";
            let mut comp = c.clone();
            comp.supplier = supplier.to_string();
            normalize_title(&mut comp.description);
            // CVA clasifica siempre; arroba, solo si el SKU no tiene oferta de CVA.
            let clasifica = supplier != "arroba"
                || !db::has_offer_of(&tx, &comp.sku, "cva").map_err(|e| e.to_string())?;
            db::upsert_master(&tx, &comp, update_details, clasifica)
                .map_err(|e| format!("upsert_master {}: {e}", comp.sku))?;
            db::upsert_offer(&tx, &comp)
                .map_err(|e| format!("upsert_offer {}: {e}", comp.sku))?;
            if let Some(promos) = promos {
                db::upsert_offer_promo(
                    &tx,
                    &comp.sku,
                    supplier,
                    promos.get(&comp.sku).and_then(|p| p.as_ref()),
                )
                .map_err(|e| format!("upsert_offer_promo {}: {e}", comp.sku))?;
            }
            present.insert(comp.sku.clone());
            if existed {
                updated += 1;
            } else {
                inserted += 1;
            }
        }
        let zeroed = match sweep_supplier {
            Some(s) if !components.is_empty() => {
                db::zero_absent_offer_stock(&tx, s, &present).map_err(|e| e.to_string())?
            }
            _ => 0,
        };
        if let Some(rate) = rate {
            let previo = rust_decimal::Decimal::from_str_exact(
                &db::get_setting(&tx, "list_rate").unwrap_or_default(),
            )
            .unwrap_or(rate);
            let efectivo = rate.max(previo);
            db::set_setting(&tx, "list_rate", &efectivo.to_string())
                .map_err(|e| e.to_string())?;
            if self.rate_override.is_none() {
                self.catalog.set_exchange_rate(ExchangeRate::new(efectivo));
            }
            self.list_rate = ExchangeRate::new(efectivo);
        }
        let _ = db::set_setting(&tx, "list_date", &list_date);
        let _ = db::set_setting(&tx, "source_file", &source_file);
        // Registro de la última carga COMPLETA de arroba (decisión A): es lo
        // que alimenta «la lista del día ya está cargada» en «Actualizar».
        // Se guarda también la fecha propia de la lista por si la regla
        // cambia. Un import parcial y el refresh por SKU pasan None: no
        // registran nada.
        if sweep_supplier == Some("arroba") {
            db::set_setting(&tx, "list_loaded_arroba", &chrono::Local::now().to_rfc3339())
                .map_err(|e| e.to_string())?;
            db::set_setting(&tx, "list_arroba_fecha", &list_date).map_err(|e| e.to_string())?;
        }
        tx.commit().map_err(|e| e.to_string())?;
        let current_rate = self.catalog.exchange_rate;
        self.catalog = Catalog::from_parts(
            db::load_products(&self.db, &current_rate).map_err(|e| e.to_string())?,
            current_rate,
            "USD→MXP: tipo de cambio redondeado hacia arriba al entero superior",
            source_file,
            list_date,
        );
        self.perf.record("apply_import", desde);
        Ok((updated, inserted, zeroed))
    }

    /// Mejora de títulos con Z.ai (requiere clave API en Ajustes). Solo
    /// procesa productos PENDIENTES ('raw'): los ya normalizados con IA
    /// quedan excluidos, así cada corrida avanza por el catálogo. Devuelve
    /// (mejorados, pendientes restantes).
    pub fn ai_normalize_titles(&mut self, limit: u32) -> Result<(usize, usize), String> {
        if self.db_query_zai().trim().is_empty() {
            return Err("Configura tu clave API de Z.ai en Ajustes primero.".into());
        }
        self.ai_normalize_titles_with(limit, crate::ai::normalize_titles_batch)
    }

    /// Primer paso del lote de IA, CON candado: lee la clave y elige los
    /// títulos pendientes. La descarga (la llamada a Z.ai) corre aparte,
    /// sin candado; después va `ai_apply`.
    pub fn ai_candidates(&self, limit: u32) -> Result<(String, Vec<(String, String)>), String> {
        let key = self.db_query_zai();
        if key.trim().is_empty() {
            return Err("Configura tu clave API de Z.ai en Ajustes primero.".into());
        }
        let candidatos = db::list_raw_title_candidates(&self.db, limit)
            .map_err(|e| e.to_string())?;
        Ok((key, candidatos))
    }

    /// Segundo paso del lote de IA, CON candado: aplica los títulos que
    /// devolvió la descarga y recarga el catálogo. Devuelve (mejorados,
    /// pendientes restantes).
    pub fn ai_apply(
        &mut self,
        titulos: Vec<(String, String)>,
    ) -> Result<(usize, usize), String> {
        let desde = std::time::Instant::now();
        let mut mejorados = 0usize;
        // Toda la partida queda marcada 'ai' — incluso los que Z.ai dejó
        // igual: ya fueron revisados y no se reenvían en la próxima corrida.
        for (sku, titulo) in &titulos {
            if let Some(mut comp) = self
                .catalog
                .components
                .iter()
                .find(|c| c.sku == *sku)
                .cloned()
            {
                if comp.description != *titulo {
                    comp.description = titulo.clone();
                    normalize_title(&mut comp.description);
                    // Un título no clasifica: tipo, especificaciones,
                    // departamento y subcategoría se quedan como están, y la
                    // corrección manual sigue distinguiéndose de la lista.
                    db::upsert_master(&self.db, &comp, true, false).map_err(|e| e.to_string())?;
                    mejorados += 1;
                }
            }
            db::set_title_source(&self.db, sku, "ai").map_err(|e| e.to_string())?;
        }
        // Los que el lote no alcanzó a cubrir también quedan pendientes:
        // list_raw_title_candidates ya los excluye por marcado.
        let restantes = db::count_raw_title_candidates(&self.db) as usize;
        let current_rate = self.catalog.exchange_rate;
        self.catalog = Catalog::from_parts(
            db::load_products(&self.db, &current_rate).map_err(|e| e.to_string())?,
            current_rate,
            "USD→MXP: tipo de cambio redondeado hacia arriba al entero superior",
            self.catalog.source_file.clone(),
            self.catalog.list_date.clone(),
        );
        self.perf.record("ai_apply", desde);
        Ok((mejorados, restantes))
    }

    /// Variante con el llamador de Z.ai inyectable (para pruebas): la
    /// composición de la lectura de candidatos + la descarga + `ai_apply`.
    /// Sin la verificación de clave: las pruebas inyectan el llamador y no
    /// configuran Ajustes.
    fn ai_normalize_titles_with(
        &mut self,
        limit: u32,
        fetch: fn(&str, &[(String, String)]) -> Result<Vec<(String, String)>, String>,
    ) -> Result<(usize, usize), String> {
        let key = self.db_query_zai();
        let candidatos = db::list_raw_title_candidates(&self.db, limit)
            .map_err(|e| e.to_string())?;
        if candidatos.is_empty() {
            return Ok((0, 0));
        }
        let titulos = fetch(&key, &candidatos)?;
        self.ai_apply(titulos)
    }

    pub fn assemblies(&self) -> Vec<&Assembly> {
        let mut list: Vec<&Assembly> = self.assemblies.values().collect();
        list.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        list
    }

    pub fn assembly(&self, id: Uuid) -> Option<&Assembly> {
        self.assemblies.get(&id)
    }

    /// Alta sin cliente ni atiende: la usan las pruebas; los comandos van
    /// por `create_assembly_for`.
    #[allow(dead_code)]
    pub fn create_assembly(&mut self, name: String, quote_type: QuoteType) -> Assembly {
        self.create_assembly_for(name, quote_type, None, None)
            .expect("alta de prueba")
    }

    /// Alta de una cotización. `client_name` es el cliente al que va
    /// dirigida: los personalizados lo piden desde el alta; los preensambles
    /// son plantilla y nacen sin cliente. `attended_by` es quien atiende
    /// (se copia del valor de Ajustes). Una plantilla sin nombre no se crea.
    pub fn create_assembly_for(
        &mut self,
        name: String,
        quote_type: QuoteType,
        client_name: Option<String>,
        attended_by: Option<String>,
    ) -> Result<Assembly, String> {
        let name = name.trim().to_string();
        if name.is_empty() && quote_type == QuoteType::Preensamble {
            return Err("La plantilla necesita un nombre.".into());
        }
        let mut asm = Assembly::new(name, quote_type);
        asm.set_client_name(client_name);
        asm.set_attended_by(attended_by);
        self.assemblies.insert(asm.id, asm.clone());
        self.persist_assembly(&asm)?;
        Ok(asm)
    }

    /// Copia una cotización («Nueva desde aquí», decisión F): partidas y
    /// marcas de usado; nace sin folio, sin confirmar y sin archivar. Un
    /// personalizado se duplica para el MISMO cliente (hereda cliente y
    /// atiende); una plantilla nace sin cliente y su referencia es
    /// «{nombre} (personalizado)».
    pub fn duplicate_assembly(&mut self, id: Uuid) -> Result<Assembly, String> {
        let source = self
            .assemblies
            .get(&id)
            .ok_or_else(|| "Cotización no encontrada.".to_string())?;
        let mut copy = source.clone();
        copy.id = Uuid::new_v4();
        copy.name = if source.quote_type == QuoteType::Preensamble {
            // Ya no se apila: solo se anexa al salir de una plantilla.
            format!("{} (personalizado)", source.name)
        } else {
            source.name.clone()
        };
        copy.created_at = chrono::Utc::now();
        copy.updated_at = chrono::Utc::now();
        copy.confirmed_at = None;
        copy.quote_type = QuoteType::Personalizado;
        copy.in_fabrication = false;
        copy.quote_number = None;
        copy.client_name = if source.quote_type == QuoteType::Personalizado {
            source.client_name.clone()
        } else {
            None
        };
        copy.attended_by = source.attended_by.clone();
        copy.archived_at = None;
        // Las partidas (con sus marcas de usado) se copian.
        copy.based_on = Some(match source.quote_number {
            Some(ref folio) => format!("#{folio} {}", source.name),
            None => source.name.clone(),
        });
        self.assemblies.insert(copy.id, copy.clone());
        self.persist_assembly(&copy)?;
        Ok(copy)
    }

    pub fn set_fabrication(&mut self, id: Uuid, in_fabrication: bool) -> Result<Assembly, String> {
        let asm = self
            .assemblies
            .get_mut(&id)
            .ok_or_else(|| "Cotización no encontrada.".to_string())?;
        // Una archivada no vende ni se fabrica: primero se restaura.
        if asm.archived_at.is_some() {
            return Err(format!(
                "La cotización {} está archivada: restáurala para usarla.",
                asm.quote_number.as_deref().unwrap_or("sin folio")
            ));
        }
        asm.in_fabrication = in_fabrication;
        asm.updated_at = chrono::Utc::now();
        let clone = asm.clone();
        self.persist_assembly(&clone)?;
        Ok(clone)
    }

    /// Archiva o restaura una cotización (decisión H). No se borra nada y
    /// NO toca `updated_at`: al restaurar no salta al inicio de la lista.
    pub fn archive_assembly(&mut self, id: Uuid, archived: bool) -> Result<Assembly, String> {
        let asm = self
            .assemblies
            .get_mut(&id)
            .ok_or_else(|| "Cotización no encontrada.".to_string())?;
        asm.archived_at = archived.then_some(chrono::Utc::now());
        let clone = asm.clone();
        self.persist_assembly(&clone)?;
        Ok(clone)
    }

    /// Archiva todas las personalizadas CADUCADAS no archivadas (decisión I):
    /// las plantillas no se tocan (se renuevan con «Actualizar»). Una sola
    /// transacción en la base; la memoria se actualiza solo si commitó.
    /// Devuelve cuántas archivó.
    pub fn archive_expired_assemblies(&mut self) -> Result<usize, String> {
        let today = chrono::Local::now().date_naive();
        let ids: Vec<String> = self
            .assemblies
            .values()
            .filter(|a| {
                a.archived_at.is_none()
                    && a.quote_type == QuoteType::Personalizado
                    && a.status(today) == assembly::QuoteStatus::Caducada
            })
            .map(|a| a.id.to_string())
            .collect();
        if ids.is_empty() {
            return Ok(0);
        }
        let at = chrono::Utc::now().to_rfc3339();
        let clonados = ids.clone();
        let n = db::archive_many(&mut self.db, &clonados, Some(&at))
            .map_err(|e| e.to_string())?;
        let fecha = chrono::DateTime::parse_from_rfc3339(&at)
            .map(|d| d.with_timezone(&chrono::Utc))
            .unwrap_or_else(|_| chrono::Utc::now());
        for id in &ids {
            if let Some(a) = self.assemblies.get_mut(&id.parse::<Uuid>().unwrap_or_default()) {
                a.archived_at = Some(fecha);
            }
        }
        Ok(n)
    }

    /// Renueva un PREENSAMBLE caducado: re-fecha `created_at` a ahora (la
    /// vigencia se recalcula — día 1 del mes siguiente), limpia la
    /// confirmación (los precios cambiaron: hay que re-confirmar) y
    /// conserva folio y contenido. Vigentes y personalizados no se renuevan.
    pub fn renew_assembly(&mut self, id: Uuid) -> Result<Assembly, String> {
        let asm = self
            .assemblies
            .get_mut(&id)
            .ok_or_else(|| "Ensamble no encontrado".to_string())?;
        if asm.quote_type != QuoteType::Preensamble {
            return Err("Solo los preensambles se renuevan; un personalizado caducado no se vende — genera uno nuevo.".into());
        }
        let today = chrono::Local::now().date_naive();
        if asm.status(today) != assembly::QuoteStatus::Caducada {
            return Err("El preensamble sigue vigente: no hace falta renovarlo.".into());
        }
        asm.created_at = chrono::Utc::now();
        asm.confirmed_at = None;
        asm.updated_at = chrono::Utc::now();
        let clone = asm.clone();
        self.persist_assembly(&clone)?;
        Ok(clone)
    }

    /// SKUs de la cotización cuya oferta ELEGIDA es CVA (renglón fijado o,
    /// si no, la mejor oferta), deduplicados en orden de aparición, con la
    /// clave de CVA guardada en esa oferta.
    /// Los arroba los actualiza el XLSX y los pch/manual la aprobación.
    pub fn assembly_cva_skus(&self, id: Uuid) -> Vec<CvaRef> {
        let Some(asm) = self.assemblies.get(&id) else {
            return Vec::new();
        };
        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::new();
        for &slot in Slot::ALL.iter() {
            for item in asm.items(slot) {
                let Some(c) = self.catalog.get_component(&item.component_id) else {
                    continue;
                };
                let elegido = item
                    .supplier
                    .clone()
                    .unwrap_or_else(|| c.supplier.clone());
                if elegido != "cva" {
                    continue;
                }
                let Some(oferta) = c.offers.iter().find(|o| o.supplier == "cva") else {
                    continue;
                };
                if seen.insert(c.sku.clone()) {
                    out.push(CvaRef {
                        sku: c.sku.clone(),
                        clave: oferta.supplier_key.clone(),
                    });
                }
            }
        }
        out
    }

    /// Paso 1 del refresh de cotización, CON candado: configuración y SKUs
    /// de CVA de la cotización. La descarga corre aparte, sin candado;
    /// después va `apply_refresh`.
    pub fn refresh_plan(
        &self,
        id: Uuid,
        marca: Option<&str>,
    ) -> Result<CvaImportPlan, String> {
        let config = crate::cva_feed::get_config(&self.db).unwrap_or_default();
        if !config.is_configured() {
            return Err(
                "Configura tu número de cliente de CVA en Ajustes (y da de alta tu IP en su portal)."
                    .into(),
            );
        }
        let skus = self.assembly_cva_skus(id);
        if skus.is_empty() {
            return Err("Esta cotización no tiene componentes de CVA que actualizar.".into());
        }
        Ok(CvaImportPlan {
            cliente: config.cliente,
            marca: marca.map(str::to_string),
            group_filters: Vec::new(),
            skus,
        })
    }

    /// Paso 3 del refresh de cotización, CON candado: aplica los productos
    /// descargados al catálogo. `download` es lo que devolvió
    /// `download_refresh`.
    pub fn apply_refresh(
        &mut self,
        download: RefreshDownload,
    ) -> Result<AssemblyRefreshReport, String> {
        let RefreshDownload { mut products, promos, items, skipped, not_found } = download;
        let components: Vec<Component> = products
            .drain(..)
            .map(|p| p.into_component())
            .collect();
        let before = self.snapshot_live_items();
        self.apply_import(
            components,
            None,
            chrono::Local::now().date_naive().to_string(),
            "Feed XML CVA (actualización de cotización)".to_string(),
            None,
            Some(&promos),
        )?;
        let out_of_stock = self.out_of_stock_report(&before);
        Ok(AssemblyRefreshReport {
            items,
            skipped,
            not_found,
            out_of_stock,
        })
    }

    /// Actualiza precios y existencias de los componentes CVA de una
    /// cotización (preensamble o personalizado) consultando el feed XML SKU
    /// por SKU, y aplica los cambios al catálogo. Parcial: NO barre
    /// existencias. Devuelve el detalle por SKU + el informe de ensambles
    /// afectados.
    ///
    /// Composición de plan + descarga + aplicación: las pruebas y los
    /// comandos la usan como una sola llamada.
    pub fn refresh_assembly_feed(
        &mut self,
        id: Uuid,
        marca: Option<&str>,
    ) -> Result<AssemblyRefreshReport, String> {
        let plan = self.refresh_plan(id, marca)?;
        let download = crate::cva_feed::download_refresh(&plan)?;
        self.apply_refresh(download)
    }

    /// Guardián de venta (decisiones J y K): una cotización archivada no
    /// vende y una vencida tampoco — se genera una nueva desde aquí.
    fn ensure_sellable(asm: &Assembly, today: chrono::NaiveDate) -> Result<(), String> {
        if asm.archived_at.is_some() {
            return Err(format!(
                "La cotización {} está archivada: restáurala para usarla.",
                asm.quote_number.as_deref().unwrap_or("sin folio")
            ));
        }
        if asm.status(today) == assembly::QuoteStatus::Caducada {
            return Err(format!(
                "La cotización {} está vencida (desde el {}): genera una nueva desde aquí para venderla.",
                asm.quote_number.as_deref().unwrap_or("sin folio"),
                asm.expiry().format("%d/%m/%Y")
            ));
        }
        Ok(())
    }

    pub fn assign_quote_number(&mut self, id: Uuid) -> Result<String, String> {
        // Validar ANTES de sacar número: un rechazo no quema un folio.
        let asm = self
            .assemblies
            .get(&id)
            .ok_or_else(|| "Cotización no encontrada.".to_string())?;
        let today = chrono::Local::now().date_naive();
        Self::ensure_sellable(asm, today)?;
        let number = self.next_quote_number();
        let asm = self
            .assemblies
            .get_mut(&id)
            .ok_or_else(|| "Cotización no encontrada.".to_string())?;
        asm.quote_number = Some(number.clone());
        let clone = asm.clone();
        self.persist_assembly(&clone)?;
        Ok(number)
    }

    /// Referencia de la cotización (decisión A): cómo encontrarla en la
    /// lista; no se imprime. En una plantilla es el nombre y es obligatorio;
    /// en un personalizado puede quedar vacía (la lista muestra el cliente).
    pub fn rename_assembly(&mut self, id: Uuid, name: String) -> Result<Assembly, String> {
        let name = name.trim().to_string();
        let asm = self
            .assemblies
            .get_mut(&id)
            .ok_or_else(|| "Cotización no encontrada.".to_string())?;
        if name.is_empty() && asm.quote_type == QuoteType::Preensamble {
            return Err("La plantilla necesita un nombre.".into());
        }
        asm.name = name;
        let clone = asm.clone();
        self.persist_assembly(&clone)?;
        Ok(clone)
    }

    /// Quién atiende esta cotización (None o vacío lo quita).
    pub fn set_assembly_attended_by(
        &mut self,
        id: Uuid,
        attended_by: Option<String>,
    ) -> Result<Assembly, String> {
        let asm = self
            .assemblies
            .get_mut(&id)
            .ok_or_else(|| "Cotización no encontrada.".to_string())?;
        asm.set_attended_by(attended_by);
        let clone = asm.clone();
        self.persist_assembly(&clone)?;
        Ok(clone)
    }

    /// Cliente al que va dirigida la cotización (None o vacío lo quita).
    pub fn set_assembly_client(
        &mut self,
        id: Uuid,
        client_name: Option<String>,
    ) -> Result<Assembly, String> {
        let asm = self
            .assemblies
            .get_mut(&id)
            .ok_or_else(|| "Ensamble no encontrado".to_string())?;
        asm.set_client_name(client_name);
        let clone = asm.clone();
        self.persist_assembly(&clone)?;
        Ok(clone)
    }

    /// Borra la cotización con sus partidas (decisión L). Las que tienen
    /// nota de venta emitida no se pueden borrar.
    pub fn delete_assembly(&mut self, id: Uuid) -> Result<bool, String> {
        if db::has_sale_note_for_assembly(&self.db, &id.to_string())
            .map_err(|e| e.to_string())?
        {
            return Err(
                "Esta cotización ya tiene nota de venta emitida y no se puede borrar.".into(),
            );
        }
        let existed = self.assemblies.remove(&id).is_some();
        if existed {
            db::delete_assembly(&self.db, &id.to_string()).map_err(|e| e.to_string())?;
        }
        Ok(existed)
    }

    // -----------------------------------------------------------------
    // Cotizaciones individuales (flujo de ventas)
    // -----------------------------------------------------------------

    pub fn direct_quote(&self, id: Uuid) -> Option<&DirectQuote> {
        self.direct_quotes.get(&id)
    }

    /// Lista para el selector, de la más reciente a la más antigua.
    pub fn direct_quotes(&self, include_archived: bool) -> Vec<DirectQuoteSummary> {
        let mut list: Vec<DirectQuoteSummary> = self
            .direct_quotes
            .values()
            .filter(|q| include_archived || q.archived_at.is_none())
            .map(|q| DirectQuoteSummary {
                id: q.id,
                quote_number: q.quote_number.clone(),
                client_name: q.client_name.clone(),
                item_count: q.item_count(),
                total_quantity: q.total_quantity(),
                note_number: q.note_number.clone(),
                updated_at: q.updated_at,
                archived_at: q.archived_at,
            })
            .collect();
        list.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        list
    }

    /// Alta de una cotización individual. El cliente es opcional aquí (la
    /// hoja lo pide antes de exportar); si no se pasa quién atiende, se
    /// usa el «Atiende por defecto» de Ajustes → Cotización.
    pub fn create_direct_quote(
        &mut self,
        client_name: Option<String>,
        attended_by: Option<String>,
    ) -> DirectQuote {
        let atendente = crate::domain::direct_quote::texto_opcional(attended_by)
            .or_else(|| {
                let d = self.quote_settings();
                crate::domain::direct_quote::texto_opcional(Some(d.attended_by))
            });
        let quote = DirectQuote::new(client_name, atendente);
        self.direct_quotes.insert(quote.id, quote.clone());
        self.persist_direct_quote(&quote)
            .expect("persistir cotización individual");
        quote
    }

    /// Fija la cantidad de un producto en el carrito (0 lo quita). No se
    /// puede pedir más de lo vendible por venta individual; reducir o quitar
    /// siempre se permite, para poder corregir un carrito cuyo producto se
    /// agotó después.
    pub fn set_direct_quote_item(
        &mut self,
        quote_id: Uuid,
        component_id: Uuid,
        quantity: u32,
    ) -> Result<DirectQuote, String> {
        let component = self
            .catalog
            .get_component(&component_id)
            .cloned()
            .ok_or_else(|| "Componente no encontrado en el catálogo".to_string())?;
        let quote = self
            .direct_quotes
            .get_mut(&quote_id)
            .ok_or_else(|| "Cotización individual no encontrada".to_string())?;
        let actual = quote.item(component_id).map(|i| i.quantity).unwrap_or(0);
        if quantity > actual && quantity > component.stock_individual_total {
            return Err(format!(
                "Sin inventario suficiente: {} (pedido {}, disponible {}).",
                component.sku, quantity, component.stock_individual_total
            ));
        }
        // Una partida nueva de un producto dado de alta como USADO nace
        // marcada: la hoja debe imprimir su marca y garantía de 6 meses.
        let marca_usado = actual == 0
            && quantity > 0
            && component.condition == crate::domain::component::Condition::Usado;
        quote.set_quantity(component_id, quantity);
        if marca_usado {
            quote.set_item_used(component_id, true);
        }
        let clone = quote.clone();
        self.persist_direct_quote(&clone)?;
        Ok(clone)
    }

    /// Marca (o desmarca) una partida como usada / reacondicionada.
    pub fn set_direct_quote_item_used(
        &mut self,
        quote_id: Uuid,
        component_id: Uuid,
        used: bool,
    ) -> Result<DirectQuote, String> {
        let quote = self
            .direct_quotes
            .get_mut(&quote_id)
            .ok_or_else(|| "Cotización individual no encontrada".to_string())?;
        if !quote.set_item_used(component_id, used) {
            return Err("El producto no está en este carrito.".into());
        }
        let clone = quote.clone();
        self.persist_direct_quote(&clone)?;
        Ok(clone)
    }

    /// Cliente al que va dirigida la hoja (None o vacío lo quita).
    pub fn set_direct_quote_client(
        &mut self,
        quote_id: Uuid,
        client_name: Option<String>,
    ) -> Result<DirectQuote, String> {
        let quote = self
            .direct_quotes
            .get_mut(&quote_id)
            .ok_or_else(|| "Cotización individual no encontrada".to_string())?;
        quote.set_client_name(client_name);
        let clone = quote.clone();
        self.persist_direct_quote(&clone)?;
        Ok(clone)
    }

    /// Quién atiende la cotización (None o vacío lo quita).
    pub fn set_direct_quote_attended_by(
        &mut self,
        quote_id: Uuid,
        attended_by: Option<String>,
    ) -> Result<DirectQuote, String> {
        let quote = self
            .direct_quotes
            .get_mut(&quote_id)
            .ok_or_else(|| "Cotización individual no encontrada".to_string())?;
        quote.set_attended_by(attended_by);
        let clone = quote.clone();
        self.persist_direct_quote(&clone)?;
        Ok(clone)
    }

    /// Asigna el folio del día (DDMMYY-N) con el MISMO contador que las
    /// cotizaciones de ensamble: no se repite entre los dos flujos.
    pub fn assign_direct_quote_number(&mut self, quote_id: Uuid) -> Result<String, String> {
        // Validar ANTES de sacar número: un rechazo no quema un folio.
        let quote = self
            .direct_quotes
            .get(&quote_id)
            .ok_or_else(|| "Cotización individual no encontrada".to_string())?;
        if quote.archived_at.is_some() {
            return Err(format!(
                "La cotización {} está archivada: restáurala para usarla.",
                quote.quote_number.as_deref().unwrap_or("sin folio")
            ));
        }
        let number = self.next_quote_number();
        let quote = self
            .direct_quotes
            .get_mut(&quote_id)
            .ok_or_else(|| "Cotización individual no encontrada".to_string())?;
        quote.quote_number = Some(number.clone());
        let clone = quote.clone();
        self.persist_direct_quote(&clone)?;
        Ok(number)
    }

    /// Archiva o restaura una cotización individual. NO toca `updated_at`:
    /// al restaurar no salta al inicio de la lista.
    pub fn archive_direct_quote(
        &mut self,
        quote_id: Uuid,
        archived: bool,
    ) -> Result<DirectQuote, String> {
        let quote = self
            .direct_quotes
            .get_mut(&quote_id)
            .ok_or_else(|| "Cotización individual no encontrada".to_string())?;
        quote.archived_at = archived.then_some(chrono::Utc::now());
        let clone = quote.clone();
        self.persist_direct_quote(&clone)?;
        Ok(clone)
    }

    /// Borra la cotización y su carrito. Si ya tuvo nota de venta se
    /// conserva: la nota depende de ella.
    pub fn delete_direct_quote(&mut self, quote_id: Uuid) -> Result<bool, String> {
        let quote = self
            .direct_quotes
            .get(&quote_id)
            .ok_or_else(|| "Cotización individual no encontrada".to_string())?;
        if quote.note_number.is_some() {
            return Err(
                "Esta cotización ya tiene nota de venta emitida y no se puede borrar.".into(),
            );
        }
        db::delete_direct_quote(&self.db, &quote_id.to_string()).map_err(|e| e.to_string())?;
        Ok(self.direct_quotes.remove(&quote_id).is_some())
    }

    pub fn next_quote_number(&mut self) -> String {
        let today = chrono::Local::now().date_naive();
        let key = today.format("%Y-%m-%d").to_string();
        let counter = self.quote_counters.entry(key.clone()).or_insert(0);
        *counter += 1;
        let n = *counter;
        self.set_counter_db("quote", &key, n);
        format!("{}-{}", today.format("%d%m%y"), n)
    }

    pub fn next_sale_note_number(&mut self) -> String {
        let today = chrono::Local::now().date_naive();
        let key = today.format("%Y-%m-%d").to_string();
        let counter = self.sale_note_counters.entry(key.clone()).or_insert(0);
        *counter += 1;
        let n = *counter;
        self.set_counter_db("sale_note", &key, n);
        format!("{}-{}", today.format("%d%m%Y"), n)
    }

    pub fn record_sale_note(
        &mut self,
        mut record: crate::domain::sale::SaleNoteRecord,
    ) -> Result<crate::domain::sale::SaleNoteRecord, String> {
        if let Some(id) = record.assembly_id {
            let asm = self
                .assemblies
                .get(&id)
                .ok_or_else(|| "Ensamble no encontrado".to_string())?;
            let today = chrono::Local::now().date_naive();
            // Guardián: archivada o vencida no vende (en fabricación sí).
            Self::ensure_sellable(asm, today)?;
            // Un ensamble con componentes agotados (tras una actualización
            // de lista) tampoco se vende.
            let report = assembly::validate(asm, &self.catalog);
            let agotados: Vec<String> = report
                .issues
                .iter()
                .filter(|i| i.code == "out_of_stock")
                .map(|i| i.message.clone())
                .collect();
            if !agotados.is_empty() {
                return Err(format!(
                    "La cotización {} tiene componentes sin existencia y no se puede vender: {}",
                    asm.quote_number.as_deref().unwrap_or("sin folio"),
                    agotados.join(" ")
                ));
            }
        }
        // Nota de una cotización individual: se liga a su folio y la
        // cotización recuerda la nota, que a partir de ahí no se borra.
        let mut ligada = None;
        if let Some(id) = record.direct_quote_id {
            let quote = self
                .direct_quotes
                .get(&id)
                .ok_or_else(|| "Cotización individual no encontrada".to_string())?;
            if quote.archived_at.is_some() {
                return Err(format!(
                    "La cotización {} está archivada: restáurala para usarla.",
                    quote.quote_number.as_deref().unwrap_or("sin folio")
                ));
            }
            if record.quote_number.is_none() {
                record.quote_number = quote.quote_number.clone();
            }
            let mut copia = quote.clone();
            copia.note_number = Some(record.number.clone());
            ligada = Some(copia);
        }
        // Nota + note_number de la cotización se escriben juntos en una
        // sola transacción: sin nota huérfana ni vínculo roto.
        match ligada {
            Some(quote) => db::insert_sale_note_with_quote(&self.db, &record, &quote)
                .map_err(|e| e.to_string())?,
            None => db::insert_sale_note(&self.db, &record).map_err(|e| e.to_string())?,
        }
        if let Some(id) = record.direct_quote_id {
            if let Some(quote) = self.direct_quotes.get_mut(&id) {
                quote.note_number = Some(record.number.clone());
            }
        }
        self.sale_notes.push(record.clone());
        Ok(record)
    }

    pub fn sale_notes(&self) -> &[crate::domain::sale::SaleNoteRecord] {
        &self.sale_notes
    }

    pub fn save_export(&self, path: &str, bytes: &[u8]) -> Result<(), String> {
        write_export_file(path, bytes)
    }

    pub fn confirm_assembly(&mut self, id: Uuid) -> Result<Assembly, String> {
        let report = self
            .validate(id)
            .ok_or_else(|| "Cotización no encontrada.".to_string())?;
        if !report.is_valid {
            let pendientes: Vec<String> = report
                .issues
                .iter()
                .filter(|i| i.severity == assembly::Severity::Error)
                .map(|i| i.message.clone())
                .collect();
            return Err(format!("El ensamble está incompleto: {}", pendientes.join(" ")));
        }
        let asm = self
            .assemblies
            .get(&id)
            .ok_or_else(|| "Cotización no encontrada.".to_string())?;
        let today = chrono::Local::now().date_naive();
        Self::ensure_sellable(asm, today)?;
        let asm = self
            .assemblies
            .get_mut(&id)
            .ok_or_else(|| "Cotización no encontrada.".to_string())?;
        asm.confirmed_at = Some(chrono::Utc::now());
        let clone = asm.clone();
        self.persist_assembly(&clone)?;
        Ok(clone)
    }

    pub fn set_assembly_item(
        &mut self,
        assembly_id: Uuid,
        slot: Slot,
        component_id: Uuid,
        quantity: u32,
        supplier: Option<String>,
    ) -> Result<Assembly, String> {
        let component = self
            .catalog
            .get_component(&component_id)
            .cloned()
            .ok_or_else(|| "Componente no encontrado en el catálogo".to_string())?;
        let asm = self
            .assemblies
            .get_mut(&assembly_id)
            .ok_or_else(|| "Ensamble no encontrado".to_string())?;
        // No se puede PEDIR más de lo que rige la partida: los extras se
        // venden (existencia de venta individual) y el resto se arma
        // (oferta fijada o suma). Reducir o quitar (quantity 0) siempre se
        // permite, para poder corregir una partida que se agotó después.
        let actual = asm
            .items(slot)
            .iter()
            .find(|i| i.component_id == component_id)
            .map(|i| i.quantity)
            .unwrap_or(0);
        if quantity > actual {
            let disponible = assembly::stock_for_slot(&component, slot, supplier.as_deref());
            if quantity > disponible {
                return Err(if slot == Slot::Extra {
                    format!(
                        "Sin inventario suficiente: {} (pedido {}, disponible {}).",
                        component.sku, quantity, disponible
                    )
                } else {
                    format!(
                        "Sin existencia para ensamble: {} (pedido {}, disponible {}).",
                        component.sku, quantity, disponible
                    )
                });
            }
        }
        asm.set_quantity(slot, &component, quantity, supplier)
            .map_err(|e| e.to_string())?;
        // Una partida nueva de un producto dado de alta como USADO nace
        // marcada: la hoja debe imprimir su marca y garantía de 6 meses.
        if actual == 0 && quantity > 0 && component.condition == crate::domain::component::Condition::Usado {
            asm.set_item_used(slot, component_id, true);
        }
        let clone = asm.clone();
        self.persist_assembly(&clone)?;
        Ok(clone)
    }

    /// Marca (o desmarca) una partida como usada / reacondicionada.
    pub fn set_assembly_item_used(
        &mut self,
        assembly_id: Uuid,
        slot: Slot,
        component_id: Uuid,
        used: bool,
    ) -> Result<Assembly, String> {
        let asm = self
            .assemblies
            .get_mut(&assembly_id)
            .ok_or_else(|| "Ensamble no encontrado".to_string())?;
        if !asm.set_item_used(slot, component_id, used) {
            return Err("El componente no está en ese slot del ensamble.".into());
        }
        let clone = asm.clone();
        self.persist_assembly(&clone)?;
        Ok(clone)
    }

    pub fn clear_assembly_slot(&mut self, assembly_id: Uuid, slot: Slot) -> Result<Assembly, String> {
        let asm = self
            .assemblies
            .get_mut(&assembly_id)
            .ok_or_else(|| "Ensamble no encontrado".to_string())?;
        asm.clear_slot(slot);
        let clone = asm.clone();
        self.persist_assembly(&clone)?;
        Ok(clone)
    }

    pub fn validate(&self, assembly_id: Uuid) -> Option<assembly::ValidationReport> {
        self.assemblies
            .get(&assembly_id)
            .map(|asm| assembly::validate(asm, &self.catalog))
    }

    /// Un clic, un viaje: cotización + validación + costo + lista. Es lo
    /// que el frontend leía con cuatro comandos (get/validate/cost/list).
    /// No existe → "Ensamble no encontrado".
    pub fn tick(&self, id: Uuid) -> Result<AssemblyTick, String> {
        let asm = self
            .assemblies
            .get(&id)
            .ok_or_else(|| "Ensamble no encontrado".to_string())?;
        let report = assembly::validate(asm, &self.catalog);
        let cost = crate::domain::cost::compute_cost(asm, &self.catalog, &self.rate());
        let summaries = self.assemblies().iter().map(|a| summarize(a, self)).collect();
        Ok(AssemblyTick {
            assembly: asm.clone(),
            report,
            cost,
            summaries,
        })
    }

    pub fn add_manual_component(&mut self, input: NewComponentInput) -> Result<Component, String> {
        let existencia = input.stock.unwrap_or(0);
        let es_pch = input.supplier.as_deref() == Some("pch");
        let mut input = input;
        // SKU autogenerado con prefijo del proveedor si viene vacío
        if input.sku.as_deref().map_or(true, |s| s.trim().is_empty()) {
            let prefix = if es_pch { "PCH" } else { "MANUAL" };
            input.sku = Some(format!(
                "{}-{}",
                prefix,
                chrono::Utc::now().format("%Y%m%d%H%M%S%3f")
            ));
        }
        let sku = input.sku.clone().unwrap();

        // Regla multi-proveedor: si el SKU YA existe, una captura PCH no
        // crea un producto nuevo ni toca el maestro — registra/actualiza
        // SOLAMENTE la oferta PCH (precio + existencia). Una captura
        // manual genérica sobre un SKU existente sí se rechaza.
        if let Some(existing) = self.find_by_sku(&sku) {
            if !es_pch {
                return Err(format!(
                    "El SKU {} ya existe (proveedor {}). Si quieres actualizarlo, edítalo desde el catálogo.",
                    sku,
                    if existing.supplier.is_empty() { "sin proveedor" } else { &existing.supplier }
                ));
            }
            let precio = rust_decimal::Decimal::from_str_exact(&input.price_amount)
                .map_err(|_| format!("Precio inválido: {}", input.price_amount))?;
            let mut oferta_pch = existing.clone();
            oferta_pch.supplier = "pch".into();
            oferta_pch.price = Money::new(precio, input.price_currency);
            oferta_pch.on_promotion = false;
            oferta_pch.offer_stocks.clear();
            if existencia > 0 {
                oferta_pch.offer_stocks.insert("pch_existencia".into(), existencia);
            }
            oferta_pch.stock_ensamble_total = existencia;
            oferta_pch.stock_individual_total = existencia;
            oferta_pch.cd_only_best = false;
            db::upsert_offer(&self.db, &oferta_pch).map_err(|e| e.to_string())?;
            // El catálogo en memoria seguía sin la oferta hasta la siguiente
            // importación: se reconstruye para que la alta se vea de inmediato.
            self.reload_catalog()?;
            return self
                .find_by_sku(&sku)
                .ok_or_else(|| "No se pudo recargar la oferta".to_string());
        }

        let mut c = self.catalog.add_manual(input).map_err(|e| e.to_string())?;
        // Captura manual de proveedor: 'pch' (sin Excel, existencia a mano)
        // o 'manual' genérico.
        c.supplier = if es_pch { "pch".into() } else { "manual".into() };
        // SKU auto-generado con prefijo del proveedor
        if es_pch && c.sku.starts_with("MANUAL-") {
            c.sku = format!("PCH-{}", &c.sku["MANUAL-".len()..]);
        }
        c.stock_ensamble_total = existencia;
        c.stock_individual_total = existencia;
        c.offer_stocks.clear();
        if existencia > 0 {
            c.offer_stocks
                .insert(format!("{}_existencia", c.supplier), existencia);
        }
        c.offers = vec![crate::domain::component::Offer {
            supplier: c.supplier.clone(),
            price: c.price.clone(),
            on_promotion: c.on_promotion,
            stock_label: format!("Existencia {existencia}"),
            stocks: c.offer_stocks.clone(),
            stock_ensamble: existencia,
            stock_individual: existencia,
            cd_only: false,
            price_overridden: false,
            stock_overridden: false,
            list_price: None,
            list_stock: None,
            supplier_key: None,
        }];
        db::upsert_master(&self.db, &c, true, true).map_err(|e| e.to_string())?;
        db::upsert_offer(&self.db, &c).map_err(|e| e.to_string())?;
        // El catálogo en memoria recibió una copia sin oferta ni existencia
        // (add_manual la crea antes de fijarlas): se recarga desde la base
        // para que la validación de stock vea lo que realmente se guardó.
        self.reload_catalog()?;
        self.catalog
            .get_component(&c.id)
            .cloned()
            .ok_or_else(|| "No se pudo recargar el componente".into())
    }

    /// Edita un componente existente. El maestro (descripción, marca, tipo,
    /// condición, specs) siempre; precio/existencia solo de una oferta
    /// `manual` o `pch` — las de lista se actualizan con el Excel.
    pub fn update_component(
        &mut self,
        id: Uuid,
        input: UpdateComponentInput,
    ) -> Result<Component, String> {
        let existing = self
            .catalog
            .get_component(&id)
            .cloned()
            .ok_or_else(|| "Componente no encontrado en el catálogo".to_string())?;
        if input.description.trim().is_empty() {
            return Err("La descripción es obligatoria".into());
        }
        let mut description = input.description.trim().to_string();
        normalize_title(&mut description);
        let brand = input
            .brand
            .as_deref()
            .map(str::trim)
            .filter(|b| !b.is_empty())
            .unwrap_or("SIN MARCA");

        let tx = self.db.unchecked_transaction().map_err(|e| e.to_string())?;
        db::update_master_manual(
            &tx,
            &id.to_string(),
            &description,
            brand,
            input.condition,
            input.kind,
            input.subcategory.unwrap_or(existing.subcategory),
            &input.specs,
            existing.has_list_offer(),
        )
        .map_err(|e| e.to_string())?;

        if let Some(supplier) = input.supplier.as_deref() {
            let existing_offer = existing.offers.iter().find(|o| o.supplier == supplier);
            match supplier {
                // Captura a mano (sin Excel): se escribe directo en la
                // oferta y, si el producto aún no la tiene (p. ej. registrar
                // PCH sobre uno importado), se CREA — update_offer_manual es
                // un upsert; la existencia va al almacén pch/manual_existencia.
                "manual" | "pch" => {
                    let amount = match input.price_amount.as_deref() {
                        Some(a) => rust_decimal::Decimal::from_str_exact(a.trim())
                            .map_err(|_| format!("Precio inválido: {a}"))?,
                        None => existing_offer
                            .map(|o| o.price.amount)
                            .unwrap_or(rust_decimal::Decimal::ZERO),
                    };
                    if amount < rust_decimal::Decimal::ZERO {
                        return Err("El precio debe ser mayor o igual a cero".into());
                    }
                    let currency = input
                        .price_currency
                        .or(existing_offer.map(|o| o.price.currency))
                        .unwrap_or(Currency::Mxp);
                    let money = Money::new(amount, currency);
                    let stock = input
                        .stock
                        .unwrap_or_else(|| existing_offer.map(|o| o.stock_ensamble).unwrap_or(0));
                    db::update_offer_manual(&tx, &existing.sku, supplier, &money, stock)
                        .map_err(|e| e.to_string())?;
                }
                // Oferta de lista (arroba/cva/…): el Excel trae datos
                // incompletos, así que se permite corregir. Solo se protege
                // lo que difiere del valor vigente; si se deja igual a la
                // lista, la próxima importación vuelve a mandar. Debe existir:
                // una corrección sobre una oferta que no está no tiene sentido.
                supplier => {
                    let offer = existing_offer.ok_or_else(|| {
                        format!("El componente no tiene una oferta del proveedor {supplier}")
                    })?;
                    let amount = match input.price_amount.as_deref() {
                        Some(a) => rust_decimal::Decimal::from_str_exact(a.trim())
                            .map_err(|_| format!("Precio inválido: {a}"))?,
                        None => offer.price.amount,
                    };
                    if amount < rust_decimal::Decimal::ZERO {
                        return Err("El precio debe ser mayor o igual a cero".into());
                    }
                    let currency = input.price_currency.unwrap_or(offer.price.currency);
                    let money = Money::new(amount, currency);
                    let stock = input.stock.unwrap_or(offer.stock_ensamble);
                    let price_changed = money != offer.price;
                    let stock_changed = stock != offer.stock_ensamble;
                    if price_changed || stock_changed {
                        db::set_offer_override(
                            &tx,
                            &existing.sku,
                            supplier,
                            price_changed.then_some(&money),
                            stock_changed.then_some(stock),
                        )
                        .map_err(|e| e.to_string())?;
                    }
                }
            }
        }
        tx.commit().map_err(|e| e.to_string())?;
        self.reload_catalog()?;
        self.catalog
            .get_component(&id)
            .cloned()
            .ok_or_else(|| "No se pudo recargar el componente".into())
    }

    /// Quita la corrección manual de una oferta de lista ("usar lista"):
    /// vuelve a mandar el valor que trajo la última importación.
    pub fn clear_offer_override(&mut self, id: Uuid, supplier: &str) -> Result<Component, String> {
        let existing = self
            .catalog
            .get_component(&id)
            .cloned()
            .ok_or_else(|| "Componente no encontrado en el catálogo".to_string())?;
        if matches!(supplier, "manual" | "pch") {
            return Err("Las ofertas capturadas a mano no tienen valor de lista que restablecer".into());
        }
        let tx = self.db.unchecked_transaction().map_err(|e| e.to_string())?;
        db::clear_offer_override(&tx, &existing.sku, supplier).map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        self.reload_catalog()?;
        self.catalog
            .get_component(&id)
            .cloned()
            .ok_or_else(|| "No se pudo recargar el componente".into())
    }

    /// Reconstruye el catálogo en memoria desde la base conservando
    /// tipo de cambio, archivo y fecha de lista.
    fn reload_catalog(&mut self) -> Result<(), String> {
        let desde = std::time::Instant::now();
        let current_rate = self.catalog.exchange_rate;
        let source_file = self.catalog.source_file.clone();
        let list_date = self.catalog.list_date.clone();
        self.catalog = Catalog::from_parts(
            db::load_products(&self.db, &current_rate).map_err(|e| e.to_string())?,
            current_rate,
            "USD→MXP: tipo de cambio redondeado hacia arriba al entero superior",
            source_file,
            list_date,
        );
        self.perf.record("reload_catalog", desde);
        Ok(())
    }

    /// Fusiona los SKU con coma (D-11). Con `aplicar`, refresca el catálogo
    /// y los documentos en memoria: sus renglones pasaron a apuntar al
    /// producto conservado.
    pub fn merge_duplicate_skus(&mut self, aplicar: bool) -> Result<db::MergeReport, String> {
        let reporte = db::merge_duplicate_skus(&mut self.db, aplicar)
            .map_err(|e| format!("No se pudieron fusionar los SKU: {e}"))?;
        if aplicar {
            self.reload_catalog()?;
            self.reload_documents()?;
        }
        Ok(reporte)
    }

    /// Vuelve a clasificar el catálogo con las reglas vigentes (D-10). Con
    /// `aplicar`, refresca el catálogo.
    pub fn reclassify_catalog(&mut self, aplicar: bool) -> Result<db::ReclassifyReport, String> {
        let reporte = db::reclassify_catalog(&mut self.db, aplicar)
            .map_err(|e| format!("No se pudo reclasificar el catálogo: {e}"))?;
        if aplicar {
            self.reload_catalog()?;
        }
        Ok(reporte)
    }

    /// Vuelve a leer de la base los documentos que la app guarda en memoria
    /// (ensambles, cotizaciones individuales y notas de venta). Todo cambio
    /// en ellos se persiste al hacerlo, así que la base va al día.
    fn reload_documents(&mut self) -> Result<(), String> {
        let mut assemblies = HashMap::new();
        for asm in db::load_assemblies(&self.db).map_err(|e| e.to_string())? {
            assemblies.insert(asm.id, asm);
        }
        self.assemblies = assemblies;
        self.direct_quotes = db::load_direct_quotes(&self.db)
            .map_err(|e| e.to_string())?
            .into_iter()
            .map(|q| (q.id, q))
            .collect();
        self.sale_notes = db::load_sale_notes(&self.db).map_err(|e| e.to_string())?;
        Ok(())
    }

    /// ¿Ya se cargó hoy (hora local) la última lista completa de arroba?
    /// Toma el momento de `list_loaded_arroba` y lo compara con la fecha de
    /// hoy; también expone la fecha propia de la lista por si la regla cambia.
    pub fn list_load_status(&self) -> ListLoadStatus {
        let loaded_at = db::get_setting(&self.db, "list_loaded_arroba");
        let arroba_list_date = db::get_setting(&self.db, "list_arroba_fecha");
        let hoy = chrono::Local::now().date_naive();
        let arroba_loaded_today = loaded_at
            .as_deref()
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
            .map(|d| d.with_timezone(&chrono::Local).date_naive() == hoy)
            .unwrap_or(false);
        ListLoadStatus {
            arroba_loaded_today,
            arroba_loaded_at: loaded_at,
            arroba_list_date,
        }
    }

    pub fn remove_manual_component(&mut self, id: Uuid) -> Result<bool, String> {
        // Resguardo (decisión C): las claves foráneas de partidas hacia
        // `products` quedaron diferidas, así que la baja se rechaza aquí
        // si alguna cotización todavía usa el producto.
        let usos = db::count_quote_usages(&self.db, &id.to_string())
            .map_err(|e| e.to_string())?;
        if usos > 0 {
            return Err(format!(
                "Este producto está en {usos} cotización(es); quítalo de ellas antes de eliminarlo"
            ));
        }
        let removed = self.catalog.remove_manual(id);
        if removed {
            db::delete_product(&self.db, &id.to_string()).map_err(|e| e.to_string())?;
        }
        Ok(removed)
    }
}

/// Normalización mecánica del título único: colapsa espacios y recorta.
pub fn normalize_title(title: &mut String) {
    let collapsed: Vec<String> = title.split_whitespace().map(|w| w.to_string()).collect();
    *title = collapsed.join(" ");
}

/// Escritura de una exportación (PNG/PDF): no toca el estado, así que no
/// necesita el candado. Los comandos la llaman directo.
pub fn write_export_file(path: &str, bytes: &[u8]) -> Result<(), String> {
    let path = PathBuf::from(path);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("No se pudo crear la carpeta: {e}"))?;
    }
    fs::write(&path, bytes).map_err(|e| format!("No se pudo guardar: {e}"))
}

/// Estado compartido de Tauri.
pub struct SharedState(pub Mutex<AppState>);

pub type CmdResult<T> = Result<T, String>;

pub fn parse_uuid(s: &str) -> Result<Uuid, String> {
    Uuid::parse_str(s).map_err(|e| format!("UUID inválido: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::component::{ComponentKind, Overrides, Specs};
    use crate::domain::taxonomy::Subcategory;

    /// Semilla sintética para pruebas (datos inventados, sin precios reales
    /// de proveedores — los fixtures del repo son seguros de publicar).
    const SEED: &str = r#"{
        "source_file": "SEED-TEST.xlsx",
        "list_date": "2026-10-15",
        "exchange_rate": "18.52",
        "exchange_rule": "USD→MXP: tipo de cambio redondeado hacia arriba al entero superior",
        "components": [
            {"id": "11111111-1111-4111-8111-111111111101", "sku": "100-100001582WOF", "barcode": null,
             "description": "PROCESADOR AMD RYZEN 7 5800XT AM4 8NUCLEOS NO INCLUYE DISIPADOR",
             "brand": "AMD", "department": "PROCESADORES", "kind": "cpu", "condition": "nuevo",
             "price": {"amount": "210.50", "currency": "USD"}, "on_promotion": false, "offer_stocks": {"a_cen": 5},
             "specs": {"socket": "AM4", "includes_cooler": false}, "source": "lista"},
            {"id": "11111111-1111-4111-8111-111111111102", "sku": "100-100000263BOX", "barcode": null,
             "description": "PROCESADOR AMD RYZEN 7 5700G AM4 CON GRAFICAS CON DISIPADOR",
             "brand": "AMD", "department": "PROCESADORES", "kind": "cpu", "condition": "nuevo",
             "price": {"amount": "314.06", "currency": "USD"}, "on_promotion": false, "offer_stocks": {"a_cen": 5},
             "specs": {"socket": "AM4", "includes_cooler": true}, "source": "lista"},
            {"id": "11111111-1111-4111-8111-111111111103", "sku": "MB-AM5-TEST", "barcode": null,
             "description": "MB TEST AM5 DDR5 PCIE4.0",
             "brand": "TEST", "department": "MOTHER BOARD", "kind": "motherboard", "condition": "nuevo",
             "price": {"amount": "120.00", "currency": "USD"}, "on_promotion": false, "offer_stocks": {"a_cen": 5},
             "specs": {"socket": "AM5", "ddr": "DDR5", "form_factor": "ATX"}, "source": "lista"},
            {"id": "11111111-1111-4111-8111-111111111104", "sku": "MB-AM4-TEST", "barcode": null,
             "description": "MB TEST AM4 DDR4 MATX",
             "brand": "TEST", "department": "MOTHER BOARD", "kind": "motherboard", "condition": "nuevo",
             "price": {"amount": "80.00", "currency": "USD"}, "on_promotion": false, "offer_stocks": {"a_cen": 5},
             "specs": {"socket": "AM4", "ddr": "DDR4", "form_factor": "MICRO ATX"}, "source": "lista"},
            {"id": "11111111-1111-4111-8111-111111111105", "sku": "RAM-DDR5-TEST", "barcode": null,
             "description": "MEMORIA RAM DIMM 16GB DDR5 5600MHZ",
             "brand": "TEST", "department": "MEMORIA RAM", "kind": "ram", "condition": "nuevo",
             "price": {"amount": "60.00", "currency": "USD"}, "on_promotion": false, "offer_stocks": {"a_cen": 5},
             "specs": {"ddr": "DDR5", "ram_form": "DIMM", "capacity_gb": 16}, "source": "lista"},
            {"id": "11111111-1111-4111-8111-111111111106", "sku": "RAM-DDR4-TEST", "barcode": null,
             "description": "MEMORIA RAM DIMM 16GB DDR4 3200MHZ",
             "brand": "TEST", "department": "MEMORIA RAM", "kind": "ram", "condition": "nuevo",
             "price": {"amount": "40.00", "currency": "USD"}, "on_promotion": false, "offer_stocks": {"a_cen": 5},
             "specs": {"ddr": "DDR4", "ram_form": "DIMM", "capacity_gb": 16}, "source": "lista"},
            {"id": "11111111-1111-4111-8111-111111111107", "sku": "SSD-1TB-TEST", "barcode": null,
             "description": "SSD INTERNO 1TB NVME",
             "brand": "TEST", "department": "SSD INTERNO", "kind": "storage", "condition": "nuevo",
             "price": {"amount": "55.00", "currency": "USD"}, "on_promotion": false, "offer_stocks": {"a_cen": 5},
             "specs": {"storage_kind": "ssd", "internal": true, "capacity_raw": "1TB"}, "source": "lista"},
            {"id": "11111111-1111-4111-8111-111111111108", "sku": "PSU-650-TEST", "barcode": null,
             "description": "FUENTE DE PODER TEST 650W BRONCE",
             "brand": "TEST", "department": "COMPONENTES", "kind": "psu", "condition": "nuevo",
             "price": {"amount": "45.00", "currency": "USD"}, "on_promotion": false, "offer_stocks": {"a_cen": 5},
             "specs": {"wattage": 650}, "source": "lista"},
            {"id": "11111111-1111-4111-8111-111111111109", "sku": "EV-1015", "barcode": null,
             "description": "GABINETE TEST ATX CON FUENTE 600W",
             "brand": "TEST", "department": "COMPONENTES", "kind": "case", "condition": "nuevo",
             "price": {"amount": "269.57", "currency": "MXP"}, "on_promotion": false, "offer_stocks": {"a_cen": 5},
             "specs": {"includes_psu": true, "psu_watts": 600, "form_factor": "ATX"}, "source": "lista"},
            {"id": "11111111-1111-4111-8111-111111111110", "sku": "ENF-AIRE-TEST", "barcode": null,
             "description": "VENTILADOR TEST 120MM PWM",
             "brand": "TEST", "department": "ENFRIAMIENTO", "kind": "cooler_air", "condition": "nuevo",
             "price": {"amount": "10.00", "currency": "USD"}, "on_promotion": false, "offer_stocks": {"a_cen": 5},
             "specs": {}, "source": "lista"},
            {"id": "11111111-1111-4111-8111-111111111111", "sku": "ENF-LQ-240", "barcode": null,
             "description": "ENFRIAMIENTO LIQUIDO TEST 240MM",
             "brand": "TEST", "department": "ENFRIAMIENTO", "kind": "cooler_liquid", "condition": "nuevo",
             "price": {"amount": "89.90", "currency": "USD"}, "on_promotion": false, "offer_stocks": {"a_cen": 5},
             "specs": {}, "source": "lista"}
        ]
    }"#;

    fn temp_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("genpresu-test-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn first_of(state: &AppState, kind: ComponentKind) -> Uuid {
        state
            .catalog()
            .search(Some(kind), "", false)
            .iter()
            // Las SODIMM son para laptop: el flujo de escritorio usa DIMM.
            .find(|c| !crate::domain::assembly::is_laptop_ram(c))
            .map(|c| c.id)
            .or_else(|| state.catalog().search(Some(kind), "", false).first().map(|c| c.id))
            .expect("debe haber al menos un componente de ese tipo")
    }

    /// Flujo completo sobre la semilla real: crear ensamble, llenar slots con
    /// componentes del catálogo, validar y persistir/recargar.
    #[test]
    fn full_assembly_flow_with_real_seed() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());

        let asm = state.create_assembly("Equipo de oficina".into(), crate::domain::assembly::QuoteType::Personalizado);
        let cpu = first_of(&state, ComponentKind::Cpu);
        let mobo = first_of(&state, ComponentKind::Motherboard);
        let ram = first_of(&state, ComponentKind::Ram);
        let storage = first_of(&state, ComponentKind::Storage);
        let psu = first_of(&state, ComponentKind::Psu);
        let case = first_of(&state, ComponentKind::Case);

        for (slot, id) in [
            (Slot::Cpu, cpu),
            (Slot::Motherboard, mobo),
            (Slot::Ram, ram),
            (Slot::Storage, storage),
            (Slot::Psu, psu),
            (Slot::Case, case),
        ] {
            state.set_assembly_item(asm.id, slot, id, 1, None).unwrap();
        }

        // La mayoría de los CPU de la lista no traen disipador → falta enfriamiento
        let report = state.validate(asm.id).unwrap();
        if !report.is_valid {
            let cooler = first_of(&state, ComponentKind::CoolerAir);
            state.set_assembly_item(asm.id, Slot::Cooling, cooler, 1, None).unwrap();
        }
        let report = state.validate(asm.id).unwrap();
        assert!(report.is_valid, "issues: {:?}", report.issues);

        // Fase 2: el costo se calcula sobre la semilla real con la regla
        // subtotal (precios a MXN) + IVA 16% = total.
        let rate = state.rate();
        let cost = crate::domain::cost::compute_cost(
            state.assembly(asm.id).unwrap(),
            state.catalog(),
            &rate,
        );
        assert!(cost.subtotal.amount > rust_decimal::Decimal::ZERO);
        assert_eq!(
            cost.subtotal.amount + cost.iva.amount,
            cost.total.amount,
            "subtotal + IVA debe ser igual al total"
        );
        let iva_esperado = (cost.subtotal.amount
            * rust_decimal::Decimal::new(16, 2))
        .round_dp_with_strategy(
            2,
            rust_decimal::RoundingStrategy::MidpointAwayFromZero,
        );
        assert_eq!(cost.iva.amount, iva_esperado, "IVA debe ser 16% del subtotal");

        // Persistencia: recargar debe conservar el ensamble y su contenido
        let reloaded = AppState::load(Some(SEED), dir.clone());
        let saved = reloaded.assembly(asm.id).expect("el ensamble debe persistir");
        assert_eq!(saved.name, "Equipo de oficina");
        assert_eq!(saved.total_quantity(Slot::Cpu), 1);
        assert_eq!(saved.total_quantity(Slot::Storage), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Confirmar exige ensamble completo; al confirmar queda persistido.
    #[test]
    fn confirm_requires_valid_and_persists() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());

        // Ensamble vacío: no se puede confirmar
        let asm = state.create_assembly("Incompleto".into(), crate::domain::assembly::QuoteType::Personalizado);
        let err = state.confirm_assembly(asm.id).unwrap_err();
        assert!(err.contains("incompleto"), "error: {err}");

        // Llenar el ensamble y confirmar
        let cpu = first_of(&state, ComponentKind::Cpu);
        let mobo = first_of(&state, ComponentKind::Motherboard);
        let ram = first_of(&state, ComponentKind::Ram);
        let storage = first_of(&state, ComponentKind::Storage);
        let psu = first_of(&state, ComponentKind::Psu);
        let case = first_of(&state, ComponentKind::Case);
        for (slot, id) in [
            (Slot::Cpu, cpu),
            (Slot::Motherboard, mobo),
            (Slot::Ram, ram),
            (Slot::Storage, storage),
            (Slot::Psu, psu),
            (Slot::Case, case),
        ] {
            state.set_assembly_item(asm.id, slot, id, 1, None).unwrap();
        }
        let report = state.validate(asm.id).unwrap();
        if !report.is_valid {
            let cooler = first_of(&state, ComponentKind::CoolerAir);
            state.set_assembly_item(asm.id, Slot::Cooling, cooler, 1, None).unwrap();
        }

        let confirmed = state.confirm_assembly(asm.id).expect("debe confirmar");
        assert!(confirmed.confirmed_at.is_some());

        // Persistido tras recargar
        let reloaded = AppState::load(Some(SEED), dir.clone());
        assert!(reloaded
            .assembly(asm.id)
            .expect("persiste")
            .confirmed_at
            .is_some());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// El número de cotización es DDMMAA-NC: consecutivo por día y
    /// persistente entre corridas.
    #[test]
    fn quote_number_is_consecutive_and_persistent() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let n1 = state.next_quote_number();
        let n2 = state.next_quote_number();

        let today = chrono::Local::now().date_naive();
        let prefijo = today.format("%d%m%y").to_string();
        let sufijo = |s: &str| s.rsplit('-').next().unwrap().to_string();
        assert!(n1.starts_with(&prefijo), "n1={n1}");
        assert_eq!(sufijo(&n1), "1");
        assert_eq!(sufijo(&n2), "2");

        // Persistido: una nueva instancia continúa el consecutivo del día
        let mut reloaded = AppState::load(Some(SEED), dir.clone());
        let n3 = reloaded.next_quote_number();
        assert_eq!(sufijo(&n3), "3");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Número de nota de venta: DDMMAAAA-NC, consecutivo por día,
    /// independiente del contador de cotizaciones, y el registro persiste.
    #[test]
    fn sale_note_number_and_record_persist() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let n1 = state.next_sale_note_number();
        let n2 = state.next_sale_note_number();
        let today = chrono::Local::now().date_naive();
        let prefijo = today.format("%d%m%Y").to_string();
        let sufijo = |s: &str| s.rsplit('-').next().unwrap().to_string();
        assert!(n1.starts_with(&prefijo) && n1.ends_with("-1"), "n1={n1}");
        assert_eq!(sufijo(&n2), "2");

        let asm = state.create_assembly("Venta".into(), crate::domain::assembly::QuoteType::Personalizado);
        let record = state
            .record_sale_note(crate::domain::sale::SaleNoteRecord {
                number: n1.clone(),
                quote_number: Some("151026-1".into()),
                assembly_id: Some(asm.id),
                direct_quote_id: None,
                created_at: chrono::Utc::now(),
                lines: vec![],
            })
            .expect("el ensamble vigente permite vender");
        assert_eq!(record.number, n1);

        let mut reloaded = AppState::load(Some(SEED), dir.clone());
        assert_eq!(reloaded.sale_notes().len(), 1);
        assert_eq!(reloaded.sale_notes()[0].quote_number.as_deref(), Some("151026-1"));
        // El contador de la nota de venta también continúa
        assert_eq!(sufijo(&reloaded.next_sale_note_number()), "3");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// La nota de una cotización individual y su vínculo (`note_number`)
    /// se escriben en una sola transacción: ambas quedan ligadas tras
    /// recargar, y la nota conserva sus renglones.
    #[test]
    fn record_sale_note_links_direct_quote_atomically() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let comp = state.find_by_sku("EV-1015").expect("producto de la semilla");
        let quote = state.create_direct_quote(Some("Cliente".into()), None);
        state
            .set_direct_quote_item(quote.id, comp.id, 1)
            .expect("agregar al carrito");
        let number = state.next_sale_note_number();
        state
            .record_sale_note(crate::domain::sale::SaleNoteRecord {
                number: number.clone(),
                quote_number: None,
                assembly_id: None,
                direct_quote_id: Some(quote.id),
                created_at: chrono::Utc::now(),
                lines: vec![crate::domain::sale::SaleNoteLine {
                    component_id: comp.id,
                    sku: comp.sku.clone(),
                    description: comp.description.clone(),
                    kind: "Prueba".into(),
                    serial: "SN-9".into(),
                    price: comp.price.amount,
                    line_no: 0,
                }],
            })
            .expect("la cotización individual permite vender");

        let reloaded = AppState::load(Some(SEED), dir.clone());
        let dq = reloaded
            .direct_quote(quote.id)
            .expect("cotización individual persistida");
        assert_eq!(
            dq.note_number.as_deref(),
            Some(number.as_str()),
            "la cotización recuerda su nota"
        );
        assert_eq!(reloaded.sale_notes().len(), 1);
        assert_eq!(reloaded.sale_notes()[0].number, number);
        assert_eq!(reloaded.sale_notes()[0].lines.len(), 1, "la nota trae sus renglones");
        assert_eq!(reloaded.sale_notes()[0].lines[0].sku, comp.sku);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn exchange_rate_override_persists() {
        let dir = temp_dir();
        {
            let mut state = AppState::load(Some(SEED), dir.clone());
            assert!(!state.rate_is_overridden());
            state.set_rate(ExchangeRate::new(rust_decimal::Decimal::try_from(20.5).unwrap()));
        }
        let reloaded = AppState::load(Some(SEED), dir.clone());
        assert!(reloaded.rate_is_overridden());
        // 20.5 → efectivo 21
        assert_eq!(
            reloaded.rate().effective(),
            rust_decimal::Decimal::from(21)
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    /// La primera corrida registra TODOS los productos de la semilla en la
    /// base, consultables por SKU; la segunda no duplica.
    #[test]
    fn first_run_registers_all_products_queryable_by_sku() {
        let dir = temp_dir();
        let state = AppState::load(Some(SEED), dir.clone());
        assert_eq!(state.catalog().components.len(), 11, "11 productos sintéticos registrados");
        let case = state.find_by_sku("EV-1015").expect("consulta por SKU");
        assert_eq!(case.kind, ComponentKind::Case);
        assert_eq!(case.specs.psu_watts, Some(600));
        let reloaded = AppState::load(Some(SEED), dir.clone());
        assert_eq!(reloaded.catalog().components.len(), 11);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Importar un catálogo actualiza por SKU (conservando id) e inserta nuevos.
    #[test]
    fn import_catalog_upserts_by_sku() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let id_original = state.find_by_sku("EV-1015").unwrap().id;

        let mini = serde_json::json!({
            "source_file": "LISTA NUEVA.xlsx",
            "list_date": "2026-10-20",
            "exchange_rate": "19.50",
            "components": [
                {
                    "id": "00000000-0000-0000-0000-000000000099",
                    "sku": "EV-1015",
                    "barcode": null,
                    "description": "GABINETE EVOTEC ACTUALIZADO",
                    "brand": "EVOTEC", "department": "COMPONENTES",
                    "kind": "case", "condition": "nuevo",
                    "price": {"amount": "50.00", "currency": "USD"},
                    "on_promotion": false, "stock": {}, "source": "lista",
                    "specs": {"includes_psu": true, "psu_watts": 700}
                },
                {
                    "id": "00000000-0000-0000-0000-000000000098",
                    "sku": "NUEVO-SKU-1",
                    "barcode": null,
                    "description": "PRODUCTO NUEVO",
                    "brand": "X", "department": "COMPONENTES",
                    "kind": "psu", "condition": "nuevo",
                    "price": {"amount": "10.00", "currency": "USD"},
                    "on_promotion": false, "stock": {}, "source": "lista",
                    "specs": {"wattage": 750}
                }
            ]
        });
        let (updated, inserted) = state.import_catalog(&mini.to_string()).expect("importar");
        assert_eq!((updated, inserted), (1, 1));
        assert_eq!(state.catalog().components.len(), 12);

        let case = state.find_by_sku("EV-1015").unwrap();
        assert_eq!(case.description, "GABINETE EVOTEC ACTUALIZADO");
        assert_eq!(case.specs.psu_watts, Some(700));
        assert_eq!(case.id, id_original, "el id se conserva entre imports");

        let reloaded = AppState::load(Some(SEED), dir.clone());
        assert!(reloaded.find_by_sku("NUEVO-SKU-1").is_some());
        assert_eq!(reloaded.list_rate().effective(), rust_decimal::Decimal::from(20));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Un personalizado generado desde un preensamble guarda su origen.
    #[test]
    fn duplicate_from_preensamble_records_origin() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let pre = state.create_assembly(
            "Base Gamer".into(),
            crate::domain::assembly::QuoteType::Preensamble,
        );
        state.assign_quote_number(pre.id).unwrap();
        let folio = state
            .assembly(pre.id)
            .and_then(|a| a.quote_number.clone())
            .expect("folio asignado");

        let copy = state.duplicate_assembly(pre.id).unwrap();
        assert_eq!(copy.quote_type, crate::domain::assembly::QuoteType::Personalizado);
        assert_eq!(copy.based_on.as_deref(), Some(format!("#{folio} Base Gamer").as_str()));
        assert!(copy.quote_number.is_none());
        assert!(copy.confirmed_at.is_none());

        // Persistido
        let reloaded = AppState::load(Some(SEED), dir.clone());
        let saved = reloaded.assembly(copy.id).expect("persiste");
        assert_eq!(
            saved.based_on.as_deref(),
            Some(format!("#{folio} Base Gamer").as_str())
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Importar un Excel actualiza por SKU (conservando el id de EV-1015)
    /// e inserta los productos nuevos.
    #[test]
    fn import_xlsx_upserts_by_sku() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let id_original = state.find_by_sku("EV-1015").unwrap().id;

        let bytes = include_bytes!("../tests/fixtures/lista_nykniu.xlsx");
        let mut path = dir.clone();
        path.push("lista.xlsx");
        std::fs::write(&path, bytes).unwrap();

        let r = state.import_xlsx_catalog(path.to_str().unwrap()).unwrap();
        assert!(r.supplier.contains("arroba"), "supplier={}", r.supplier);
        assert_eq!(r.updated, 3, "5800XT, EV-1015 y ENF-LQ-240 ya existían");
        assert_eq!(r.inserted, 1, "solo la RAM Kingston es nueva");

        // El gabinete se actualizó (700W) conservando su id
        let case = state.find_by_sku("EV-1015").unwrap();
        assert_eq!(case.specs.psu_watts, Some(700));
        assert_eq!(case.price.amount, rust_decimal_macros::dec!(300));
        assert_eq!(case.id, id_original, "el id se conserva");

        // Barrido: los SKUs del SEED que no vienen en el Excel de arroba
        // quedan agotados pero conservan su oferta (último precio).
        assert_eq!(r.zeroed, 8, "11 del SEED − 3 que sí venían");
        let swept = state.find_by_sku("PSU-650-TEST").expect("la oferta se conserva");
        assert_eq!(swept.stock_ensamble_total, 0);
        assert_eq!(swept.price.amount, rust_decimal_macros::dec!(45.00));

        // El T.C de la lista nueva se aplicó (18.75 → efectivo 19)
        assert_eq!(state.list_rate().effective(), rust_decimal::Decimal::from(19));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// El registro de la última carga COMPLETA de arroba alimenta la regla
    /// «la lista del día ya está cargada»: importar la lista de arroba lo
    /// marca con la fecha de hoy; el import de CVA no lo registra ni lo borra.
    #[test]
    fn list_load_status_tracks_arroba_imports() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());

        // Antes de importar: sin registro.
        let status = state.list_load_status();
        assert!(!status.arroba_loaded_today);
        assert_eq!(status.arroba_loaded_at, None);
        assert_eq!(status.arroba_list_date, None);

        // El import de CVA no registra arroba.
        let bytes = include_bytes!("../tests/fixtures/lista_cva.xlsx");
        let mut path = dir.clone();
        path.push("cva.xlsx");
        std::fs::write(&path, bytes).unwrap();
        state.import_xlsx_catalog(path.to_str().unwrap()).unwrap();
        assert!(
            !state.list_load_status().arroba_loaded_today,
            "CVA no registra carga de arroba"
        );

        // La lista completa de arroba queda registrada con la fecha de hoy.
        let bytes = include_bytes!("../tests/fixtures/lista_nykniu.xlsx");
        let mut path = dir.clone();
        path.push("lista.xlsx");
        std::fs::write(&path, bytes).unwrap();
        state.import_xlsx_catalog(path.to_str().unwrap()).unwrap();

        let status = state.list_load_status();
        assert!(status.arroba_loaded_today, "la carga de hoy queda registrada");
        assert!(status.arroba_loaded_at.is_some(), "momento de la carga presente");
        assert!(status.arroba_list_date.is_some(), "fecha propia de la lista presente");

        // Otro import de CVA después no borra el registro de arroba.
        let bytes = include_bytes!("../tests/fixtures/lista_cva.xlsx");
        let mut path = dir.clone();
        path.push("cva2.xlsx");
        std::fs::write(&path, bytes).unwrap();
        state.import_xlsx_catalog(path.to_str().unwrap()).unwrap();
        assert!(
            state.list_load_status().arroba_loaded_today,
            "el import de CVA no borra el registro de arroba"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    /// IMPORTACIÓN REAL (#[ignore], se ejecuta manualmente con
    /// `cargo test import_cva_real -- --ignored --nocapture`): reimporta la
    /// lista CVA usando el SKU correcto (Código de Fabricante). Primero
    /// limpia las ofertas CVA previas (que usaban la Clave interna).
    #[test]
    #[ignore]
    fn import_cva_real() {
        let home = std::env::var("HOME").unwrap();
        let db_dir = std::path::PathBuf::from(home.clone())
            .join("Library/Application Support/com.harunoyukki.generador-presupuestos");
        let xls = std::path::PathBuf::from(home).join("Downloads/dtihoxjk4d.xls");
        let state = AppState::load(Some(SEED), db_dir.clone());

        // Limpiar ofertas CVA previas (claves internas obsoletas)
        {
            let conn = state.db();
            conn.execute("DELETE FROM offer_stock WHERE supplier = 'cva'", [])
                .expect("limpiar existencias CVA");
            conn.execute("DELETE FROM product_offers WHERE supplier = 'cva'", [])
                .expect("limpiar ofertas CVA");
            // Maestros que quedaron sin ninguna oferta: fuera
            conn.execute(
                "DELETE FROM products WHERE sku NOT IN (SELECT DISTINCT sku FROM product_offers)",
                [],
            )
            .expect("limpiar maestros huérfanos");
        }
        // Recargar tras la limpieza
        let mut state = AppState::load(Some(SEED), db_dir.clone());
        let r = state.import_xlsx_catalog(xls.to_str().unwrap()).expect("importar CVA");
        println!(
            "CVA reimportado con SKU de Código de Fabricante ({}): {} actualizados, {} nuevos, {} agotados, total {}",
            r.supplier,
            r.updated,
            r.inserted,
            r.zeroed,
            state.catalog().components.len()
        );
    }

    /// La normalización con IA solo procesa pendientes ('raw'): los ya
    /// normalizados quedan excluidos de las corridas siguientes.
    #[test]
    fn ai_titles_skip_already_normalized() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let total_raw = state.catalog().components.len() as u32;

        // Lote falso: duplica el título → nada "mejora", pero todo se marca
        let fetch_duplicar = |_: &str, entries: &[(String, String)]| {
            Ok(entries
                .iter()
                .map(|(sku, t)| (sku.clone(), format!("{t} X")))
                .collect())
        };
        let (improved1, remaining1) = state
            .ai_normalize_titles_with(3, fetch_duplicar)
            .expect("primer lote");
        assert_eq!(improved1, 3);
        assert_eq!(remaining1, total_raw as usize - 3);

        // Segunda corrida con el mismo lote falso: como los primeros 3 ya
        // están marcados 'ai', los candidatos son los SIGUIENTES 3.
        let (improved2, remaining2) = state
            .ai_normalize_titles_with(3, fetch_duplicar)
            .expect("segundo lote");
        assert_eq!(improved2, 3);
        assert_eq!(remaining2, total_raw as usize - 6);

        let _ = std::fs::remove_dir_all(dir);
    }

    /// Un artículo del feed de CVA armado a mano, con existencia en una
    /// sucursal (sin red).
    fn item_cva(clave: &str, codigo: &str, grupo: &str, descripcion: &str) -> crate::cva_feed::CvaItem {
        crate::cva_feed::CvaItem {
            clave: clave.into(),
            codigo_fabricante: codigo.into(),
            descripcion: descripcion.into(),
            grupo: grupo.into(),
            marca: "PRUEBA".into(),
            precio: "100".into(),
            moneda: "Pesos".into(),
            sucursales: vec![("RETAIL_CDMX".into(), 3)],
            ..Default::default()
        }
    }

    /// Mete al estado un artículo del feed de CVA por el mismo camino que
    /// «Actualizar»: `to_parsed_product` y `apply_import`.
    fn importar_item_cva(
        state: &mut AppState,
        item: &crate::cva_feed::CvaItem,
    ) -> Result<(usize, usize, usize), String> {
        let parsed = crate::cva_feed::to_parsed_product(item)?;
        let promos = BTreeMap::from([(parsed.sku.clone(), item.promo_row())]);
        state.apply_import(
            vec![parsed.into_component()],
            None,
            "2026-12-10".into(),
            "Feed XML CVA (prueba)".into(),
            None,
            Some(&promos),
        )
    }

    /// Un SKU que está en arroba y en CVA queda con lo de CVA, aunque la
    /// importación de arroba venga después.
    #[test]
    fn cva_wins_over_arroba_for_a_shared_sku() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let sku = "100-100001582WOF";

        let path = write_fixture(&dir);
        state.import_xlsx_catalog(&path).unwrap();
        let arroba = state.find_by_sku(sku).unwrap();
        assert_eq!((arroba.kind, arroba.subcategory), (ComponentKind::Cpu, Subcategory::Cpus));
        assert_eq!(arroba.department, "PROCESADORES");

        // CVA publica el mismo SKU como enfriador de aire.
        let item = item_cva("CL-COMPARTIDO", sku, "VENTILADORES", "DISIPADOR DE AIRE PARA CPU DE PRUEBA 120MM");
        importar_item_cva(&mut state, &item).unwrap();
        let cva = state.find_by_sku(sku).unwrap();
        assert_eq!((cva.kind, cva.subcategory), (ComponentKind::CoolerAir, Subcategory::AirCoolers));
        assert_eq!(cva.department, "VENTILADORES", "el departamento es el grupo de CVA");
        let proveedores: Vec<&str> = cva.offers.iter().map(|o| o.supplier.as_str()).collect();
        assert!(proveedores.contains(&"arroba") && proveedores.contains(&"cva"), "{proveedores:?}");

        // Arroba vuelve a importar: su oferta se actualiza, lo de CVA no se pisa.
        state.import_xlsx_catalog(&path).unwrap();
        let despues = state.find_by_sku(sku).unwrap();
        assert_eq!(
            (despues.kind, despues.subcategory),
            (ComponentKind::CoolerAir, Subcategory::AirCoolers)
        );
        assert_eq!(despues.department, "VENTILADORES");
        assert_eq!(despues.offers.len(), 2);
        assert_eq!(despues.list_kind, ComponentKind::CoolerAir);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Un SKU que solo está en arroba se clasifica con arroba en cada
    /// importación.
    #[test]
    fn arroba_still_classifies_its_own_skus() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let sku = "EV-1015";

        // Una clasificación vieja en la base: la lista la corrige al importar.
        state
            .db()
            .execute(
                "UPDATE products SET kind = 'gpu', subcategory = 'gpus', specs = '{}' WHERE sku = ?1",
                rusqlite::params![sku],
            )
            .unwrap();
        assert_eq!(state.find_by_sku(sku).unwrap().kind, ComponentKind::Gpu);

        let path = write_fixture(&dir);
        state.import_xlsx_catalog(&path).unwrap();
        let case = state.find_by_sku(sku).unwrap();
        assert_eq!((case.kind, case.subcategory), (ComponentKind::Case, Subcategory::Cases));
        assert_eq!(case.specs.psu_watts, Some(700), "las especificaciones vienen de la lista");
        assert_eq!(case.department, "COMPONENTES");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Una corrección manual de tipo o de especificaciones sobrevive a la
    /// importación de arroba y a la de CVA.
    #[test]
    fn manual_kind_override_survives_both_imports() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let sku = "EV-1015";
        let case = state.find_by_sku(sku).unwrap();
        let mut input = edit_input(&case);
        input.kind = ComponentKind::Other;
        input.specs.includes_psu = Some(false);
        let edited = state.update_component(case.id, input).unwrap();
        assert_eq!(edited.overrides.kind, Some(ComponentKind::Other));
        assert_eq!(edited.specs.includes_psu, Some(false));

        let path = write_fixture(&dir);
        state.import_xlsx_catalog(&path).unwrap();
        let tras_arroba = state.find_by_sku(sku).unwrap();
        assert_eq!(tras_arroba.kind, ComponentKind::Other, "arroba no pisa el tipo corregido");
        assert_eq!(tras_arroba.specs.includes_psu, Some(false), "ni la especificación corregida");
        assert_eq!(tras_arroba.list_kind, ComponentKind::Case);

        let item = item_cva("CL-GAB", sku, "GABINETES", "GABINETE DE PRUEBA ATX SIN FUENTE DE PODER");
        importar_item_cva(&mut state, &item).unwrap();
        let tras_cva = state.find_by_sku(sku).unwrap();
        assert_eq!(tras_cva.kind, ComponentKind::Other, "CVA tampoco pisa el tipo corregido");
        assert_eq!(tras_cva.specs.includes_psu, Some(false));
        assert_eq!(tras_cva.overrides.kind, Some(ComponentKind::Other));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Un título normalizado con IA no toca la clasificación: la corrección
    /// manual sigue distinguiéndose de lo que trajo la lista.
    #[test]
    fn ai_titles_do_not_touch_classification() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let case = state.find_by_sku("EV-1015").unwrap();
        let mut input = edit_input(&case);
        input.specs.includes_psu = Some(false);
        let editado = state.update_component(case.id, input).unwrap();
        assert_eq!(editado.list_specs.includes_psu, Some(true));

        let antes: BTreeMap<String, (ComponentKind, Subcategory, String)> = state
            .catalog()
            .components
            .iter()
            .map(|c| (c.sku.clone(), (c.kind, c.subcategory, c.department.clone())))
            .collect();
        let fetch = |_: &str, entries: &[(String, String)]| {
            Ok(entries
                .iter()
                .map(|(sku, titulo)| (sku.clone(), format!("TITULO IA {titulo}")))
                .collect())
        };
        let (mejorados, _) = state.ai_normalize_titles_with(1000, fetch).expect("lote de IA");
        assert!(mejorados > 0);

        for c in &state.catalog().components {
            assert_eq!(
                (c.kind, c.subcategory, c.department.clone()),
                antes[&c.sku],
                "{}",
                c.sku
            );
        }
        let despues = state.find_by_sku("EV-1015").unwrap();
        assert!(despues.description.starts_with("TITULO IA"), "{}", despues.description);
        assert_eq!(despues.list_specs.includes_psu, Some(true), "lo que trajo la lista no cambia");
        assert_eq!(despues.specs.includes_psu, Some(false), "y la corrección sigue aplicando");
        assert_eq!(despues.overrides.specs.len(), 1, "{:?}", despues.overrides.specs);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// El alta manual toma el tipo de la subcategoría elegida (D-13); si la
    /// subcategoría no trae tipo de ensamble, queda el del formulario.
    #[test]
    fn manual_capture_takes_the_kind_of_its_subcategory() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let alta = |state: &mut AppState, sku: &str, kind, subcategory| {
            state
                .add_manual_component(NewComponentInput {
                    description: "PRODUCTO DE PRUEBA CAPTURADO A MANO".into(),
                    sku: Some(sku.into()),
                    brand: None,
                    kind,
                    subcategory,
                    price_amount: "10".into(),
                    price_currency: crate::domain::money::Currency::Mxp,
                    condition: crate::domain::component::Condition::Nuevo,
                    specs: Specs::default(),
                    supplier: None,
                    stock: None,
                })
                .unwrap()
        };
        // Subcategoría «mice» con tipo «otro» en el formulario → tipo Mouse.
        let mouse = alta(&mut state, "MANUAL-SUG-MOUSE", ComponentKind::Other, Some(Subcategory::Mice));
        assert_eq!((mouse.kind, mouse.subcategory), (ComponentKind::Mouse, Subcategory::Mice));
        // Una subcategoría sin tipo de ensamble deja el del formulario.
        let cable = alta(&mut state, "MANUAL-SUG-CABLE", ComponentKind::Other, Some(Subcategory::Cables));
        assert_eq!((cable.kind, cable.subcategory), (ComponentKind::Other, Subcategory::Cables));
        // La subcategoría manda aunque el formulario traiga otro tipo.
        let teclado =
            alta(&mut state, "MANUAL-SUG-TECLADO", ComponentKind::Cpu, Some(Subcategory::Keyboards));
        assert_eq!((teclado.kind, teclado.subcategory), (ComponentKind::Keyboard, Subcategory::Keyboards));

        // Así queda guardado.
        let reloaded = AppState::load(Some(SEED), dir.clone());
        let por_sku = |sku: &str| reloaded.find_by_sku(sku).unwrap();
        assert_eq!(por_sku("MANUAL-SUG-MOUSE").kind, ComponentKind::Mouse);
        assert_eq!(por_sku("MANUAL-SUG-CABLE").subcategory, Subcategory::Cables);
        assert_eq!(por_sku("MANUAL-SUG-TECLADO").kind, ComponentKind::Keyboard);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Si el formulario no envía subcategoría se conserva la del producto;
    /// enviarla la cambia y la protege.
    #[test]
    fn update_component_keeps_the_subcategory_when_not_sent() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let case = state.find_by_sku("EV-1015").unwrap();
        assert_eq!(case.subcategory, Subcategory::Cases);

        let mut input = edit_input(&case);
        input.subcategory = None;
        input.kind = ComponentKind::Other;
        let edited = state.update_component(case.id, input).unwrap();
        assert_eq!(edited.subcategory, Subcategory::Cases, "sin envío se conserva");
        assert_eq!(edited.overrides.subcategory, None, "igual a la lista: no hay corrección");
        assert_eq!(edited.overrides.kind, Some(ComponentKind::Other));

        let mut input = edit_input(&edited);
        input.kind = ComponentKind::Other;
        input.subcategory = Some(Subcategory::Bags);
        let edited = state.update_component(case.id, input).unwrap();
        assert_eq!(edited.subcategory, Subcategory::Bags);
        assert_eq!(edited.overrides.subcategory, Some(Subcategory::Bags));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Una subcategoría corregida a mano se protege igual que el tipo: la
    /// importación de arroba y la de CVA no la pisan.
    #[test]
    fn manual_subcategory_override_survives_both_imports() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let sku = "EV-1015";
        let case = state.find_by_sku(sku).unwrap();
        assert_eq!((case.kind, case.subcategory), (ComponentKind::Case, Subcategory::Cases));
        let mut input = edit_input(&case);
        // El usuario dice que no es un gabinete sino una bolsa para laptop.
        input.kind = ComponentKind::Other;
        input.subcategory = Some(Subcategory::Bags);
        let edited = state.update_component(case.id, input).unwrap();
        assert_eq!(edited.subcategory, Subcategory::Bags);
        assert_eq!(edited.overrides.subcategory, Some(Subcategory::Bags));

        let path = write_fixture(&dir);
        state.import_xlsx_catalog(&path).unwrap();
        let tras_arroba = state.find_by_sku(sku).unwrap();
        assert_eq!(tras_arroba.subcategory, Subcategory::Bags, "arroba no la pisa");
        assert_eq!(tras_arroba.kind, ComponentKind::Other);
        assert_eq!(tras_arroba.list_kind, ComponentKind::Case);

        let item = item_cva("CL-GAB", sku, "GABINETES", "GABINETE DE PRUEBA ATX SIN FUENTE DE PODER");
        importar_item_cva(&mut state, &item).unwrap();
        let tras_cva = state.find_by_sku(sku).unwrap();
        assert_eq!(tras_cva.subcategory, Subcategory::Bags, "CVA tampoco");
        assert_eq!(tras_cva.overrides.subcategory, Some(Subcategory::Bags));
        assert_eq!(state.db().query_row("SELECT subcategory FROM products WHERE sku = ?1", rusqlite::params![sku], |r| r.get::<_, String>(0)).unwrap(), "cases", "lo que trajo la lista no cambia");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// La captura manual nace con la subcategoría propia del tipo que se
    /// eligió, y así se guarda.
    #[test]
    fn manual_capture_gets_the_subcategory_of_its_kind() {
        use crate::domain::component::StorageKind;
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let mut esperados = Vec::new();
        for (n, (kind, specs, esperada)) in [
            (ComponentKind::Cpu, Specs::default(), Subcategory::Cpus),
            (
                ComponentKind::Storage,
                Specs {
                    storage_kind: Some(StorageKind::Hdd),
                    ..Default::default()
                },
                Subcategory::InternalHdd,
            ),
            (ComponentKind::Storage, Specs::default(), Subcategory::InternalSsd),
            (ComponentKind::Other, Specs::default(), Subcategory::Unclassified),
        ]
        .into_iter()
        .enumerate()
        {
            let sku = format!("MANUAL-SUB-{n}");
            let c = state
                .add_manual_component(NewComponentInput {
                    description: "PRODUCTO DE PRUEBA CAPTURADO A MANO".into(),
                    sku: Some(sku.clone()),
                    brand: None,
                    kind,
                    subcategory: None,
                    price_amount: "10".into(),
                    price_currency: crate::domain::money::Currency::Mxp,
                    condition: crate::domain::component::Condition::Usado,
                    specs,
                    supplier: None,
                    stock: None,
                })
                .unwrap();
            assert_eq!(c.kind, kind);
            assert_eq!(c.subcategory, esperada, "{sku}");
            esperados.push((sku, esperada));
        }
        let reloaded = AppState::load(Some(SEED), dir.clone());
        for (sku, esperada) in esperados {
            assert_eq!(reloaded.find_by_sku(&sku).unwrap().subcategory, esperada, "{sku}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Una cotización que usaba el producto con coma sigue abierta y usa el
    /// conservado, con la misma cantidad (RF-09, CA-3).
    #[test]
    fn merge_keeps_open_quotes_on_the_kept_product() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let conservado = state.find_by_sku("EV-1015").unwrap();
        let duplicado = state
            .add_manual_component(NewComponentInput {
                description: "GABINETE DUPLICADO DE PRUEBA".into(),
                sku: Some("EV-1015,7501234567890".into()),
                brand: None,
                kind: ComponentKind::Case,
                subcategory: None,
                price_amount: "100".into(),
                price_currency: crate::domain::money::Currency::Mxp,
                condition: crate::domain::component::Condition::Nuevo,
                specs: Specs::default(),
                supplier: None,
                stock: Some(4),
            })
            .unwrap();
        let asm = state.create_assembly("Cotización con el duplicado".into(), QuoteType::Personalizado);
        state
            .set_assembly_item(asm.id, Slot::Case, duplicado.id, 2, None)
            .unwrap();

        let simulado = state.merge_duplicate_skus(false).unwrap();
        assert_eq!(simulado.fusiones.len(), 1);
        assert_eq!(
            state.find_component(&duplicado.id).map(|c| c.sku),
            Some("EV-1015,7501234567890".into()),
            "simular no cambia el catálogo"
        );

        let aplicado = state.merge_duplicate_skus(true).unwrap();
        assert_eq!(aplicado.fusiones.len(), 1);
        assert_eq!(aplicado.fusiones[0].ofertas_movidas, ["manual"]);
        // El catálogo en memoria ya no tiene el SKU con coma y el conservado
        // ganó la oferta.
        assert!(state.catalog().components.iter().all(|c| !c.sku.contains(',')));
        assert!(state.find_component(&duplicado.id).is_none(), "el duplicado ya no existe");
        assert!(state.find_by_sku("EV-1015").unwrap().offers.iter().any(|o| o.supplier == "manual"));

        // La cotización sigue abierta y usa el conservado, con su cantidad.
        let abierta = state.assembly(asm.id).expect("sigue abierta");
        assert_eq!(abierta.items(Slot::Case).len(), 1);
        assert_eq!(abierta.items(Slot::Case)[0].component_id, conservado.id);
        assert_eq!(abierta.items(Slot::Case)[0].quantity, 2);
        // Y se puede seguir editando y guardando.
        let editada = state
            .set_assembly_item(asm.id, Slot::Case, conservado.id, 3, None)
            .unwrap();
        assert_eq!(editada.total_quantity(Slot::Case), 3);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Producto PCH capturado a mano: proveedor 'pch', existencia propia,
    /// seleccionable en ensambles y ventanas de venta sin bloqueo por stock.
    #[test]
    fn pch_products_roundtrip() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());

        let c = state
            .add_manual_component(NewComponentInput {
                description: "PROCESADOR INTEL I5 PCH".into(),
                sku: None,
                brand: Some("INTEL".into()),
                kind: crate::domain::component::ComponentKind::Cpu,
                subcategory: None,
                price_amount: "4200".into(),
                price_currency: crate::domain::money::Currency::Mxp,
                condition: crate::domain::component::Condition::Nuevo,
                specs: crate::domain::component::Specs {
                    socket: Some("LGA1700".into()),
                    ..Default::default()
                },
                supplier: Some("pch".into()),
                stock: Some(4),
            })
            .expect("alta PCH");

        // Proveedor y existencia
        assert_eq!(c.supplier, "pch");
        assert_eq!(c.stock_ensamble_total, 4);
        assert_eq!(c.stock_individual_total, 4);
        assert!(c.sku.starts_with("PCH-"), "SKU autogenerado: {}", c.sku);

        // Persistido con existencias por almacén PCH
        let reloaded = AppState::load(Some(SEED), dir.clone());
        let saved = reloaded.find_by_sku(&c.sku).expect("consulta por SKU");
        assert_eq!(saved.supplier, "pch");
        assert_eq!(saved.stock_ensamble_total, 4);
        assert_eq!(saved.stock_individual_total, 4);
        assert!(!saved.cd_only_best, "PCH no es solo-CD");

        // Se puede usar en un ensamble sin bloqueo
        let mut asm = state.create_assembly(
            "Con PCH".into(),
            crate::domain::assembly::QuoteType::Personalizado,
        );
        asm = state.set_assembly_item(asm.id, Slot::Cpu, saved.id, 1, Some("pch".to_string())).unwrap();
        assert_eq!(asm.total_quantity(Slot::Cpu), 1);

        // No es PCH: alta manual genérica conserva supplier 'manual'
        let manual = state
            .add_manual_component(NewComponentInput {
                description: "USADO GENÉRICO".into(),
                sku: None,
                brand: None,
                kind: crate::domain::component::ComponentKind::Gpu,
                subcategory: None,
                price_amount: "500".into(),
                price_currency: crate::domain::money::Currency::Mxp,
                condition: crate::domain::component::Condition::Usado,
                specs: crate::domain::component::Specs::default(),
                supplier: None,
                stock: None,
            })
            .unwrap();
        assert_eq!(manual.supplier, "manual");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Resguardo de la decisión C: un producto manual usado en una
    /// cotización no se puede dar de baja (el error viaja como String) y
    /// sigue en el catálogo; sin usos, la baja procede.
    ///
    /// Los dos SKU son explícitos: el autogenerado se arma con un sello de
    /// milisegundos, así que dos altas seguidas podían caer en el mismo y la
    /// segunda se rechazaba («ya existe») por azar de reloj.
    #[test]
    fn remove_manual_component_rejects_products_used_in_quotes() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let usado = state
            .add_manual_component(NewComponentInput {
                description: "GPU MANUAL EN USO".into(),
                sku: Some("MANUAL-EN-USO".into()),
                brand: None,
                kind: crate::domain::component::ComponentKind::Gpu,
                subcategory: None,
                price_amount: "500".into(),
                price_currency: crate::domain::money::Currency::Mxp,
                condition: crate::domain::component::Condition::Usado,
                specs: crate::domain::component::Specs::default(),
                supplier: None,
                stock: Some(1),
            })
            .expect("alta manual");
        let libre = state
            .add_manual_component(NewComponentInput {
                description: "GPU MANUAL LIBRE".into(),
                sku: Some("MANUAL-LIBRE".into()),
                brand: None,
                kind: crate::domain::component::ComponentKind::Gpu,
                subcategory: None,
                price_amount: "600".into(),
                price_currency: crate::domain::money::Currency::Mxp,
                condition: crate::domain::component::Condition::Nuevo,
                specs: crate::domain::component::Specs::default(),
                supplier: None,
                stock: Some(1),
            })
            .expect("alta manual");

        let asm = state.create_assembly(
            "Con manual".into(),
            crate::domain::assembly::QuoteType::Personalizado,
        );
        let asm = state
            .set_assembly_item(asm.id, Slot::Gpu, usado.id, 1, Some("manual".into()))
            .expect("partida con el producto manual");
        assert_eq!(asm.total_quantity(Slot::Gpu), 1);

        let err = state
            .remove_manual_component(usado.id)
            .expect_err("debe rechazar la baja");
        assert!(
            err.contains("cotización"),
            "el mensaje debe señalar las cotizaciones: {err}"
        );
        assert!(
            state.find_by_sku(&usado.sku).is_some(),
            "el producto sigue en el catálogo"
        );

        assert!(
            state.remove_manual_component(libre.id).expect("baja sin usos"),
            "sin usos en cotizaciones sí se puede dar de baja"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Reglas de alta manual sobre SKUs existentes:
    /// - PCH sobre SKU existente → registra/actualiza SOLO su oferta
    ///   (precio + existencia), maestro intacto.
    /// - Captura manual genérica sobre SKU existente → rechazada.
    #[test]
    fn manual_sku_rules_over_existing() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let base = NewComponentInput {
            description: "PROCESADOR PCH UNO".into(),
            sku: Some("DUP-1".into()),
            brand: Some("INTEL".into()),
            kind: crate::domain::component::ComponentKind::Cpu,
            subcategory: None,
            price_amount: "4200".into(),
            price_currency: crate::domain::money::Currency::Mxp,
            condition: crate::domain::component::Condition::Nuevo,
            specs: crate::domain::component::Specs::default(),
            supplier: Some("pch".into()),
            stock: Some(2),
        };
        state.add_manual_component(base.clone()).expect("primera alta PCH");

        // Manual genérico sobre el mismo SKU → rechazada
        let err = state
            .add_manual_component(NewComponentInput {
                description: "PROCESADOR PCH DISTINTO".into(),
                sku: base.sku.clone(),
                brand: None,
                kind: crate::domain::component::ComponentKind::Cpu,
                subcategory: None,
                price_amount: "999".into(),
                price_currency: crate::domain::money::Currency::Mxp,
                condition: crate::domain::component::Condition::Nuevo,
                specs: crate::domain::component::Specs::default(),
                supplier: None,
                stock: None,
            })
            .unwrap_err();
        assert!(err.contains("DUP-1") && err.contains("ya existe"), "err: {err}");

        // PCH sobre SKU existente → actualiza SOLO su oferta PCH
        let updated = state
            .add_manual_component(NewComponentInput {
                description: "PROCESADOR PCH UNO (actualizado)".into(),
                sku: base.sku.clone(),
                brand: Some("INTEL".into()),
                kind: crate::domain::component::ComponentKind::Cpu,
                subcategory: None,
                price_amount: "3900".into(),
                price_currency: crate::domain::money::Currency::Mxp,
                condition: crate::domain::component::Condition::Nuevo,
                specs: crate::domain::component::Specs::default(),
                supplier: Some("pch".into()),
                stock: Some(7),
            })
            .expect("PCH sobre SKU existente registra su oferta");

        // Maestro intacto (no lo pisa la recaptura)
        assert_eq!(updated.description, "PROCESADOR PCH UNO");
        // Oferta PCH: precio y existencia actualizados
        let pch_offer = updated.offers.iter().find(|o| o.supplier == "pch").expect("oferta PCH");
        assert_eq!(pch_offer.price.amount.to_string(), "3900");
        assert_eq!(pch_offer.stock_individual, 7);
        assert_eq!(updated.stock_individual_total, 7);

        // Persistido tras recargar
        let reloaded = AppState::load(Some(SEED), dir.clone());
        let saved = reloaded.find_by_sku("DUP-1").unwrap();
        let pch = saved.offers.iter().find(|o| o.supplier == "pch").unwrap();
        assert_eq!(pch.price.amount.to_string(), "3900");
        assert_eq!(pch.stock_individual, 7);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// El state.json legacy se migra a SQLite una sola vez.    /// El state.json legacy se migra a SQLite una sola vez.
    #[test]
    fn legacy_state_json_migrates_once() {
        let dir = temp_dir();
        {
            let _state = AppState::load(Some(SEED), dir.clone());
            let asm = crate::domain::assembly::Assembly::new(
                "Legacy",
                crate::domain::assembly::QuoteType::Preensamble,
            );
            let legacy = serde_json::json!({
                "assemblies": [{
                    "id": asm.id.to_string(),
                    "name": "Legacy",
                    "created_at": "2026-10-01T00:00:00Z",
                    "updated_at": "2026-10-01T00:00:00Z",
                    "quote_type": "preensamble",
                    "slots": {}
                }],
                "quote_counters": {"2026-10-01": 5}
            });
            std::fs::write(dir.join("state.json"), legacy.to_string()).unwrap();
        }
        let reloaded = AppState::load(Some(SEED), dir.clone());
        let legacy = reloaded
            .assemblies()
            .into_iter()
            .find(|a| a.name == "Legacy")
            .expect("el ensamble legacy migró a SQLite");
        assert_eq!(legacy.quote_type, crate::domain::assembly::QuoteType::Preensamble);
        assert!(dir.join("state.json.migrated").exists());
        assert!(!dir.join("state.json").exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    fn write_fixture(dir: &PathBuf) -> String {
        let bytes = include_bytes!("../tests/fixtures/lista_nykniu.xlsx");
        let path = dir.join("lista.xlsx");
        std::fs::write(&path, bytes).unwrap();
        path.to_str().unwrap().to_string()
    }

    fn edit_input(c: &Component) -> UpdateComponentInput {
        UpdateComponentInput {
            description: c.description.clone(),
            brand: Some(c.brand.clone()),
            kind: c.kind,
            subcategory: None,
            condition: c.condition,
            specs: c.specs.clone(),
            supplier: None,
            price_amount: None,
            price_currency: None,
            stock: None,
        }
    }

    /// Marcar a mano "este gabinete NO incluye fuente" sobre un SKU de lista
    /// se guarda como override (solo la clave que difiere) y sobrevive a la
    /// siguiente importación de arroba, que sí pisa el resto de specs.
    #[test]
    fn manual_spec_override_survives_arroba_reimport() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let case = state.find_by_sku("EV-1015").unwrap();
        assert_eq!(case.specs.includes_psu, Some(true));
        assert!(case.has_list_offer());

        let mut input = edit_input(&case);
        input.specs.includes_psu = Some(false);
        let edited = state.update_component(case.id, input).unwrap();
        assert_eq!(edited.specs.includes_psu, Some(false));
        assert_eq!(edited.list_specs.includes_psu, Some(true), "la lista no se toca");
        assert_eq!(edited.overrides.specs.len(), 1, "solo la clave corregida: {:?}", edited.overrides.specs);
        assert!(edited.overrides.specs.contains_key("includes_psu"));
        assert!(edited.included_psu_spec().is_none());

        // Re-importar arroba: la lista trae EV-1015 CON FUENTE 700W.
        let path = write_fixture(&dir);
        state.import_xlsx_catalog(&path).unwrap();
        let after = state.find_by_sku("EV-1015").unwrap();
        assert_eq!(after.specs.includes_psu, Some(false), "el override gana");
        assert_eq!(after.specs.psu_watts, Some(700), "lo no corregido sí se actualiza");
        assert_eq!(after.list_specs.psu_watts, Some(700));

        // Volver al valor de la lista limpia el override.
        let mut input = edit_input(&after);
        input.specs.includes_psu = Some(true);
        let restored = state.update_component(after.id, input).unwrap();
        assert!(restored.overrides == Overrides::default(), "{:?}", restored.overrides);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Precio y existencia de una oferta de LISTA se corrigen a mano como
    /// override protegido del import (el Excel de CVA trae datos
    /// incompletos); las ofertas manual/PCH se escriben directo.
    #[test]
    fn update_component_manual_offer_and_list_price_rules() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let cpu = state.find_by_sku("100-100001582WOF").unwrap();
        assert_eq!(cpu.price.amount, rust_decimal_macros::dec!(210.50));

        // Corrección de precio sobre la oferta arroba: override con los
        // valores de lista preservados para poder revertir.
        let mut input = edit_input(&cpu);
        input.supplier = Some("arroba".into());
        input.price_amount = Some("1".into());
        let edited = state.update_component(cpu.id, input).unwrap();
        assert_eq!(edited.price.amount, rust_decimal_macros::dec!(1));
        let arroba = edited.offers.iter().find(|o| o.supplier == "arroba").unwrap();
        assert!(arroba.price_overridden);
        assert!(!arroba.stock_overridden);
        assert_eq!(arroba.list_price.as_ref().unwrap().amount, rust_decimal_macros::dec!(210.50));
        assert_eq!(arroba.list_stock, None, "solo se corrigió el precio");

        // Dejar el precio igual al vigente no crea override nuevo.
        let mut input = edit_input(&edited);
        input.supplier = Some("arroba".into());
        input.price_amount = Some("1".into());
        let same = state.update_component(edited.id, input).unwrap();
        assert!(same.offers[0].price_overridden, "el override previo se conserva");

        let manual = state
            .add_manual_component(NewComponentInput {
                description: "GPU USADA".into(),
                sku: Some("USADA-GPU".into()),
                brand: None,
                kind: crate::domain::component::ComponentKind::Gpu,
                subcategory: None,
                price_amount: "500".into(),
                price_currency: crate::domain::money::Currency::Mxp,
                condition: crate::domain::component::Condition::Usado,
                specs: crate::domain::component::Specs::default(),
                supplier: None,
                stock: Some(2),
            })
            .unwrap();
        assert_eq!(manual.stock_ensamble_total, 2, "la existencia manual se persiste");
        assert!(!manual.has_list_offer());

        let mut input = edit_input(&manual);
        input.description = "GPU USADA RTX 3060".into();
        input.specs.vram = Some("12GB".into());
        input.supplier = Some("manual".into());
        input.price_amount = Some("650".into());
        input.stock = Some(7);
        let edited = state.update_component(manual.id, input).unwrap();
        assert_eq!(edited.description, "GPU USADA RTX 3060");
        assert_eq!(edited.specs.vram.as_deref(), Some("12GB"));
        assert!(edited.overrides == Overrides::default(), "sin lista no hay override");
        assert_eq!(edited.price.amount, rust_decimal_macros::dec!(650));
        assert_eq!(edited.stock_ensamble_total, 7);

        let reloaded = AppState::load(Some(SEED), dir.clone());
        let saved = reloaded.find_by_sku("USADA-GPU").unwrap();
        assert_eq!(saved.stock_ensamble_total, 7);
        assert_eq!(saved.price.amount, rust_decimal_macros::dec!(650));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// El alta PCH sobre un SKU que ya existe registra su oferta y el
    /// catálogo en memoria —el que sirve `list_components`— la ve sin
    /// esperar a la siguiente importación. `find_by_sku` no sirve para
    /// verlo: lee la base directamente.
    #[test]
    fn pch_offer_over_existing_sku_is_visible_without_reloading() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let sku = "100-100001582WOF";
        let existing = state.find_by_sku(sku).unwrap();
        let pch = |c: &Component| c.offers.iter().find(|o| o.supplier == "pch").cloned();
        assert!(existing.offers.iter().all(|o| o.supplier != "pch"));
        assert!(
            pch(&state.find_component(&existing.id).unwrap()).is_none(),
            "el SKU importado no tiene oferta PCH"
        );

        state
            .add_manual_component(NewComponentInput {
                description: existing.description.clone(),
                sku: Some(sku.into()),
                brand: Some(existing.brand.clone()),
                kind: existing.kind,
                subcategory: None,
                price_amount: "250".into(),
                price_currency: Currency::Mxp,
                condition: crate::domain::component::Condition::Nuevo,
                specs: existing.specs.clone(),
                supplier: Some("pch".into()),
                stock: Some(7),
            })
            .unwrap();

        // Lo que devuelve el alta (lee la base)…
        let guardada = pch(&state.find_by_sku(sku).expect("el SKU sigue en la base"))
            .expect("el alta registra la oferta PCH");
        assert_eq!(guardada.stock_ensamble, 7);
        assert_eq!(guardada.price.amount, rust_decimal_macros::dec!(250));

        // …y lo que ve la interfaz: el catálogo en memoria.
        let vista = pch(&state.find_component(&existing.id).expect("el SKU sigue en el catálogo"))
            .expect("la oferta PCH se ve en el catálogo en memoria sin recargar la app");
        assert_eq!(vista.stock_ensamble, 7);
        assert_eq!(vista.stock_individual, 7);
        assert_eq!(vista.price.amount, rust_decimal_macros::dec!(250));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Registrar la existencia de PCH sobre un SKU importado que aún no
    /// tiene oferta PCH: la edición la CREA (upsert) sin tocar la oferta
    /// de lista; una corrección sobre una oferta inexistente se rechaza.
    #[test]
    fn update_component_creates_pch_offer_over_imported_sku() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let cpu = state.find_by_sku("100-100001582WOF").unwrap();
        assert!(cpu.offers.iter().all(|o| o.supplier != "pch"), "el SKU importado no tiene oferta PCH");

        // Captura PCH desde la edición del producto importado.
        let mut input = edit_input(&cpu);
        input.supplier = Some("pch".into());
        input.price_amount = Some("300".into());
        input.price_currency = Some(crate::domain::money::Currency::Mxp);
        input.stock = Some(4);
        let edited = state.update_component(cpu.id, input).unwrap();

        let pch = edited
            .offers
            .iter()
            .find(|o| o.supplier == "pch")
            .expect("la oferta PCH debe crearse");
        assert_eq!(pch.price.amount, rust_decimal_macros::dec!(300));
        assert_eq!(pch.stock_ensamble, 4);
        assert!(!pch.price_overridden, "es captura a mano, no override de lista");
        assert!(!pch.stock_overridden);
        // La oferta de lista queda intacta (sin overrides).
        let arroba = edited.offers.iter().find(|o| o.supplier == "arroba").unwrap();
        assert!(!arroba.price_overridden);
        assert!(!arroba.stock_overridden);
        assert_eq!(arroba.list_price, None);

        // Sobrevive a la recarga de la app.
        let reloaded = AppState::load(Some(SEED), dir.clone());
        let saved = reloaded.find_by_sku("100-100001582WOF").unwrap();
        let pch = saved.offers.iter().find(|o| o.supplier == "pch").unwrap();
        assert_eq!(pch.stock_ensamble, 4, "la existencia PCH se persiste");

        // Una oferta de lista que NO existe se sigue rechazando.
        let mut input = edit_input(&saved);
        input.supplier = Some("fantasma".into());
        input.price_amount = Some("1".into());
        assert!(
            state.update_component(saved.id, input).is_err(),
            "corregir una oferta de lista inexistente debe fallar"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    /// La corrección de una oferta de lista sobrevive a la reimportación
    /// del Excel (que sí actualiza lo no corregido), y "usar lista" la
    /// revierte al valor importado.
    #[test]
    fn list_offer_override_survives_reimport_and_reverts() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let psu = state.find_by_sku("PSU-650-TEST").unwrap();

        // Corregir la oferta arroba: precio y existencia.
        let mut input = edit_input(&psu);
        input.supplier = Some("arroba".into());
        input.price_amount = Some("99".into());
        input.stock = Some(42);
        let edited = state.update_component(psu.id, input).unwrap();
        assert_eq!(edited.price.amount, rust_decimal_macros::dec!(99));
        assert_eq!(edited.stock_ensamble_total, 42);

        // Reimportar arroba: la lista trae PSU-650-TEST con stock 0 (no
        // viene y el barrido lo agotaría), pero el override gana.
        let path = write_fixture(&dir);
        state.import_xlsx_catalog(&path).unwrap();
        let after = state.find_by_sku("PSU-650-TEST").unwrap();
        assert_eq!(after.price.amount, rust_decimal_macros::dec!(99), "el override de precio gana");
        assert_eq!(after.stock_ensamble_total, 42, "el override de existencia gana");
        let arroba = after.offers.iter().find(|o| o.supplier == "arroba").unwrap();
        assert_eq!(arroba.list_stock, Some(0), "la lista trajo agotado");
        assert_eq!(arroba.stock_label, "Editado a mano: 42");

        // Otro SKU sin override sí sigue la lista: quedó agotado por el barrido.
        let swept = state.find_by_sku("SSD-1TB-TEST").unwrap();
        assert_eq!(swept.stock_ensamble_total, 0);

        // "Usar lista" revierte al valor importado.
        let reverted = state.clear_offer_override(after.id, "arroba").unwrap();
        assert_eq!(reverted.price.amount, rust_decimal_macros::dec!(45.00));
        assert_eq!(reverted.stock_ensamble_total, 0);
        let arroba = reverted.offers.iter().find(|o| o.supplier == "arroba").unwrap();
        assert!(!arroba.price_overridden && !arroba.stock_overridden);
        assert!(arroba.list_price.is_none() && arroba.list_stock.is_none());

        // Revertir una oferta manual no procede.
        let err = state.clear_offer_override(psu.id, "pch").unwrap_err();
        assert!(err.contains("no tienen valor de lista"), "{err}");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// El pipeline del feed CVA (sin HTTP): parseo del XML de ejemplo del
    /// usuario → ParsedProduct → apply_import. Verifica precio efectivo con
    /// promo, existencias por sucursal, tipo «otro» para lo no-ensamble y
    /// la fila de promoción persistida.
    #[test]
    fn cva_feed_import_stores_promo_branches_and_kind() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let items = crate::cva_feed::parse_xml(crate::cva_feed::SAMPLE_FEED).unwrap();
        let mut components = Vec::new();
        let mut promos: BTreeMap<String, Option<db::OfferPromoRow>> = BTreeMap::new();
        for item in &items {
            promos.insert(item.codigo_fabricante.clone(), item.promo_row());
            components.push(crate::cva_feed::to_parsed_product(item).unwrap().into_component());
        }
        let (_, inserted, _) = state
            .apply_import(
                components,
                None,
                "2026-10-22".into(),
                "Feed XML CVA (prueba)".into(),
                None,
                Some(&promos),
            )
            .unwrap();
        assert_eq!(inserted, 6);

        // CPU: precio de promo como efectivo, sucursales, departamento mapeado.
        let cpu = state.find_by_sku("100-100000457BOX").unwrap();
        assert_eq!(cpu.kind, crate::domain::component::ComponentKind::Cpu);
        assert_eq!(cpu.price.amount, rust_decimal_macros::dec!(72.63));
        assert!(cpu.on_promotion);
        // Ensamble = disponible 5 + CD México 856; venta suma también
        // disponibleCD 2 y Guadalajara 7.
        assert_eq!(cpu.stock_ensamble_total, 861);
        assert_eq!(cpu.stock_individual_total, 870);
        assert_eq!(
            cpu.offers[0].stock_label,
            "Disp 5 · Disp CD 2 · CDM 856 · Retail CDMX 0 (+1 suc.)"
        );
        assert_eq!(cpu.department, "PROCESADORES");

        // Lo que se guardó por almacén recarga con la misma regla.
        assert_eq!(cpu.offer_stocks.get("disp"), Some(&5));
        assert_eq!(cpu.offer_stocks.get("disp_cd"), Some(&2));

        // Fuente: marca canónica sin (OEM) y watts de la descripción.
        let psu = state.find_by_sku("GP-P450B").unwrap();
        assert_eq!(psu.kind, crate::domain::component::ComponentKind::Psu);
        assert_eq!(psu.brand, "GIGABYTE");
        assert_eq!(psu.specs.wattage, Some(450));

        // Memoria USB: «otro», vendible en venta individual, jamás en ensamble.
        let usb = state.find_by_sku("USB-128").unwrap();
        assert_eq!(usb.kind, crate::domain::component::ComponentKind::Other);
        assert_eq!(usb.stock_individual_total, 50);

        // La bocina solo tiene en una sucursal de estado: sin existencia para
        // ensamble y marcada como «solo CD».
        let bocina = state.find_by_sku("SPK-ESTADO").unwrap();
        assert_eq!((bocina.stock_ensamble_total, bocina.stock_individual_total), (0, 6));
        assert!(bocina.offers[0].cd_only);
        assert!(bocina.cd_only_best, "su mejor oferta no sirve para ensamble");
        // El micrófono: disponibleCD negativo no resta.
        let mic = state.find_by_sku("MIC-USB-PRUEBA").unwrap();
        assert_eq!((mic.stock_ensamble_total, mic.stock_individual_total), (5, 5));
        assert!(!mic.offers[0].cd_only);

        // RAM con «Sin Descuento»: precio de lista, sin promo.
        let ram = state.find_by_sku("MEM-DDR4-8").unwrap();
        assert_eq!(ram.price.amount, rust_decimal_macros::dec!(18.50));
        assert!(!ram.on_promotion);
        let n: i64 = state
            .db()
            .query_row(
                "SELECT COUNT(*) FROM offer_promos WHERE sku = 'MEM-DDR4-8'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 0, "'Sin Descuento' no registra promo");

        // Promo persistida como entidad propia.
        let n: i64 = state
            .db()
            .query_row(
                "SELECT COUNT(*) FROM offer_promos WHERE sku = '100-100000457BOX'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Pipeline del feed con publicaciones repetidas (sin red): lo bajado
    /// pasa por `resolve_repeated` y el resultado por `apply_import`. Un
    /// código repetido deja un producto por descripción; la clave de CVA de
    /// la publicación elegida queda en la oferta.
    #[test]
    fn cva_import_absorbs_repeated_publications() {
        use crate::cva_feed::CvaItem;
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let publicacion = |clave: &str, codigo: &str, descripcion: &str, precio: &str, existencia: i64| CvaItem {
            clave: clave.into(),
            codigo_fabricante: codigo.into(),
            descripcion: descripcion.into(),
            grupo: "VIDEO".into(),
            marca: "TEST".into(),
            precio: precio.into(),
            moneda: "Pesos".into(),
            sucursales: vec![("RETAIL_CDMX".into(), existencia)],
            ..Default::default()
        };
        let (vivos, omitidas) = crate::cva_feed::resolve_repeated(vec![
            publicacion("CL-1", "GPU-REP", "TARJETA DE VIDEO DE PRUEBA 8GB", "5000", 0),
            publicacion("CL-1-CTO", "GPU-REP", "TARJETA DE VIDEO DE PRUEBA 8GB", "5200", 4),
            publicacion("CL-2", "GPU-REP", "TARJETA DE VIDEO DE PRUEBA 12GB", "9000", 2),
            publicacion("SIN-1", "N/A", "SERVICIO DE PRUEBA", "300", 1),
        ]);
        assert_eq!(omitidas, 2, "la publicación absorbida y el artículo sin código");

        let mut components = Vec::new();
        let mut promos: BTreeMap<String, Option<db::OfferPromoRow>> = BTreeMap::new();
        for item in &vivos {
            let parsed = crate::cva_feed::to_parsed_product(item).unwrap();
            promos.insert(parsed.sku.clone(), item.promo_row());
            components.push(parsed.into_component());
        }
        let (_, inserted, _) = state
            .apply_import(
                components,
                None,
                "2026-12-10".into(),
                "Feed XML CVA (prueba de repetidos)".into(),
                None,
                Some(&promos),
            )
            .unwrap();
        assert_eq!(inserted, 2, "dos descripciones = dos productos");

        // El código tiene dos descripciones: los dos productos llevan la
        // clave en el SKU. El de la primera se queda con la publicación que
        // tiene existencia (la más cara), y su clave viaja hasta la oferta.
        assert!(
            state.find_by_sku("GPU-REP").is_none(),
            "con dos descripciones no queda ningún producto con el SKU pelado"
        );
        let ocho = state
            .find_by_sku("GPU-REP [CL-1-CTO]")
            .expect("el producto de la primera descripción");
        assert_eq!(ocho.price.amount, rust_decimal_macros::dec!(5200));
        assert_eq!(ocho.stock_ensamble_total, 4);
        assert_eq!(
            ocho.offers[0].supplier_key.as_deref(),
            Some("CL-1-CTO"),
            "la clave viaja hasta la base"
        );
        let doce = state
            .find_by_sku("GPU-REP [CL-2]")
            .expect("el producto de la segunda descripción");
        assert_eq!(doce.price.amount, rust_decimal_macros::dec!(9000));
        assert_eq!(doce.offers[0].supplier_key.as_deref(), Some("CL-2"));
        assert!(
            state.find_by_sku("GPU-REP [CL-1]").is_none(),
            "la publicación absorbida no deja producto"
        );
        // El artículo sin código no entra, y no hay SKU con coma.
        assert!(state.find_by_sku("N/A").is_none());
        let con_coma: i64 = state
            .db()
            .query_row("SELECT COUNT(*) FROM products WHERE instr(sku, ',') > 0", [], |r| r.get(0))
            .unwrap();
        assert_eq!(con_coma, 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Renovar un preensamble CADUCADO lo re-fecha (nueva vigencia), limpia
    /// la confirmación y conserva contenido y folio; la fecha sobrevive el
    /// upsert (regresión: el UPDATE no tocaba created_at).
    #[test]
    fn renew_assembly_redates_caducado() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let asm = state.create_assembly("Base Gamer".into(), QuoteType::Preensamble);
        // Forzar caducidad: created_at en el pasado (día 10 → venció día 1).
        let asm = {
            let a = state.assemblies.get_mut(&asm.id).unwrap();
            a.created_at = chrono::Utc::now() - chrono::Duration::days(30);
            a.confirmed_at = Some(chrono::Utc::now());
            let clone = a.clone();
            state.persist_assembly(&clone).expect("persistir ensamble");
            clone
        };
        assert_eq!(asm.status(chrono::Local::now().date_naive()), assembly::QuoteStatus::Caducada);
        let folio = asm.quote_number.clone();

        let renewed = state.renew_assembly(asm.id).unwrap();
        assert_eq!(renewed.quote_type, QuoteType::Preensamble);
        assert_eq!(renewed.status(chrono::Local::now().date_naive()), assembly::QuoteStatus::Vigente);
        assert!(renewed.confirmed_at.is_none(), "re-confirmar con precios nuevos");
        assert_eq!(renewed.quote_number, folio, "el folio se conserva");
        assert!(renewed.expiry() > chrono::Local::now().date_naive());

        // La fecha nueva SOBREVIVE el persist+reload (created_at en el UPDATE).
        let reloaded = AppState::load(Some(SEED), dir.clone());
        let saved = reloaded.assembly(asm.id).unwrap();
        assert_eq!(saved.status(chrono::Local::now().date_naive()), assembly::QuoteStatus::Vigente,
            "created_at debe persistirse en el UPDATE");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Vigentes y personalizados NO se renuevan.
    #[test]
    fn renew_assembly_rejects_vigente_and_personalizado() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let vigente = state.create_assembly("Pre vigente".into(), QuoteType::Preensamble);
        let err = state.renew_assembly(vigente.id).unwrap_err();
        assert!(err.contains("vigente"), "{err}");

        let pers = state.create_assembly("Pers".into(), QuoteType::Personalizado);
        let err = state.renew_assembly(pers.id).unwrap_err();
        assert!(err.contains("Solo los preensambles"), "{err}");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Los SKUs a refrescar vía feed son los cuya oferta ELEGIDA es CVA
    /// (renglón fijado o mejor oferta), deduplicados; arroba y pch no.
    #[test]
    fn assembly_cva_skus_resolves_chosen_supplier() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        // Un componente con ofertas arroba Y cva, fijado a cva en el renglón.
        let cpu = state.find_by_sku("100-100001582WOF").unwrap();
        let mut dual = cpu.clone();
        dual.sku = "DUAL-SKU".into();
        dual.id = Uuid::new_v4();
        dual.offers.push(crate::domain::component::Offer {
            supplier: "cva".into(),
            price: dual.price.clone(),
            on_promotion: false,
            stocks: BTreeMap::new(),
            stock_label: String::new(),
            stock_ensamble: 2,
            stock_individual: 2,
            cd_only: false,
            price_overridden: false,
            stock_overridden: false,
            list_price: None,
            list_stock: None,
            supplier_key: None,
        });
        // Maestro primero (FK de product_offers → products.sku), luego oferta.
        {
            let mut comp = dual.clone();
            comp.supplier = "arroba".into();
            db::upsert_master(&state.db, &comp, true, true).unwrap();
            use rusqlite::params;
            let conn = &state.db;
            conn.execute(
                "INSERT OR IGNORE INTO product_offers (sku, supplier, price_amount, price_currency,
                    on_promotion, cd_only, supplier_key, updated_at)
                 VALUES ('DUAL-SKU', 'cva', '50.00', 'USD', 0, 0, 'CV-DUAL', datetime('now'))",
                [],
            ).unwrap();
            let wid: i64 = conn.query_row("SELECT id FROM warehouses WHERE name='disp'", [], |r| r.get(0)).unwrap();
            conn.execute(
                "INSERT OR IGNORE INTO offer_stock (sku, supplier, warehouse_id, quantity) VALUES ('DUAL-SKU','cva',?1,2)",
                params![wid],
            ).unwrap();
        }
        state.reload_catalog().unwrap();

        let asm = state.create_assembly("Mixto".into(), QuoteType::Preensamble);
        let dual_final = state.find_by_sku("DUAL-SKU").unwrap();
        let mb_arroba = state.find_by_sku("MB-AM4-TEST").unwrap();
        state.set_assembly_item(asm.id, Slot::Cpu, dual_final.id, 1, Some("cva".into())).unwrap();
        state.set_assembly_item(asm.id, Slot::Motherboard, mb_arroba.id, 1, None).unwrap();

        let skus = state.assembly_cva_skus(asm.id);
        assert_eq!(skus.len(), 1, "solo la oferta cva elegida: {skus:?}");
        assert_eq!(skus[0].sku, "DUAL-SKU");
        assert_eq!(skus[0].clave.as_deref(), Some("CV-DUAL"), "viaja la clave guardada en la oferta");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// El informe post-import lista los componentes de ensambles vigentes
    /// que quedaron sin existencia suficiente, marcando los que ACABAN de
    /// agotarse; los que siguen con existencia no aparecen.
    #[test]
    fn xlsx_import_reports_live_assemblies_out_of_stock() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let psu = state.find_by_sku("PSU-650-TEST").unwrap();
        let case = state.find_by_sku("EV-1015").unwrap();
        let asm = state.create_assembly("Oficina".into(), QuoteType::Preensamble);
        state.set_assembly_item(asm.id, Slot::Psu, psu.id, 1, None).unwrap();
        state.set_assembly_item(asm.id, Slot::Case, case.id, 1, None).unwrap();
        let asm2 = state.create_assembly("Gamer".into(), QuoteType::Personalizado);
        state.set_assembly_item(asm2.id, Slot::Psu, psu.id, 2, None).unwrap();

        let path = write_fixture(&dir);
        let r = state.import_xlsx_catalog(&path).unwrap();
        assert_eq!(r.out_of_stock.len(), 1, "{:?}", r.out_of_stock);
        let hit = &r.out_of_stock[0];
        assert_eq!(hit.sku, "PSU-650-TEST");
        assert_eq!(hit.stock_after, 0);
        assert!(hit.newly_out);
        let names: Vec<&str> = hit.assemblies.iter().map(|a| a.name.as_str()).collect();
        assert!(names.contains(&"Oficina") && names.contains(&"Gamer"), "{names:?}");
        assert!(hit.assemblies.iter().any(|a| a.quantity == 2));

        // La validación del ensamble ahora lo marca y bloquea confirmar.
        let report = state.validate(asm.id).unwrap();
        assert!(report.issues.iter().any(|i| i.code == "out_of_stock"));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// El plan de import de CVA lleva lo que la descarga necesita SIN
    /// estado: número de cliente y (para el refresh) los SKUs con su
    /// clave. Sin configuración da el aviso. Sin red: solo el plan.
    #[test]
    fn cva_import_plan_lleva_lo_que_la_descarga_necesita() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let asm = state.create_assembly("Con CVA".into(), QuoteType::Preensamble);
        let cpu = state.find_by_sku("100-100001582WOF").unwrap();
        state.set_assembly_item(asm.id, Slot::Cpu, cpu.id, 1, None).unwrap();
        // La oferta ELEGIDA del renglón debe ser CVA: importar el SKU como
        // artículo del feed (sin red, artículo armado a mano).
        importar_item_cva(&mut state, &item_cva("CL-TEST", "100-100001582WOF", "PROCESADORES", "PROCESADOR AMD RYZEN 7 5800XT DE PRUEBA")).unwrap();
        state.reload_catalog().unwrap();

        // Sin configurar: el aviso que ve el usuario en Ajustes.
        let err = state.cva_import_plan(&[], None).unwrap_err();
        assert!(err.contains("Configura tu número de cliente"), "{err}");
        let err = state.refresh_plan(asm.id, None).unwrap_err();
        assert!(err.contains("Configura tu número de cliente"), "{err}");

        // Configurada: el plan trae el cliente; el refresh, además los
        // SKUs de la cotización con su clave (aquí sin clave).
        crate::cva_feed::set_config(&state.db, &crate::cva_feed::FeedConfig {
            cliente: "74247".into(),
        }).unwrap();
        let plan = state.cva_import_plan(&["video".to_string()], Some("ASUS")).unwrap();
        assert_eq!(plan.cliente, "74247");
        assert_eq!(plan.marca.as_deref(), Some("ASUS"));
        assert_eq!(plan.group_filters, vec!["video".to_string()]);
        assert!(plan.skus.is_empty(), "el import no trae SKUs");

        let plan = state.refresh_plan(asm.id, None).unwrap();
        assert_eq!(plan.cliente, "74247");
        assert_eq!(plan.skus.len(), 1, "{:?}", plan.skus);
        assert_eq!(plan.skus[0].sku, "100-100001582WOF");

        // El import de una cotización SIN SKUs de CVA no es un plan: el
        // refresh da el aviso que ve el asistente.
        let pers = state.create_assembly("Sin CVA".into(), QuoteType::Personalizado);
        let err = state.refresh_plan(pers.id, None).unwrap_err();
        assert!(err.contains("no tiene componentes de CVA"), "{err}");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// El tick reúne en un viaje lo que el ensamble lee tras cada mutación:
    /// la cotización, su validación, su costo y la lista de resúmenes.
    #[test]
    fn assembly_tick_reune_la_cotizacion_su_validacion_su_costo_y_la_lista() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let psu = state.find_by_sku("PSU-650-TEST").unwrap();
        let asm = state.create_assembly("Tick".into(), QuoteType::Personalizado);
        state.set_assembly_item(asm.id, Slot::Psu, psu.id, 2, None).unwrap();

        let tick = state.tick(asm.id).unwrap();
        assert_eq!(tick.assembly.id, asm.id);
        let report = state.validate(asm.id).unwrap();
        assert_eq!(tick.report.is_valid, report.is_valid);
        let esperado = crate::domain::cost::compute_cost(
            state.assembly(asm.id).unwrap(),
            state.catalog(),
            &state.rate(),
        );
        assert_eq!(tick.cost.total, esperado.total);
        assert!(tick.summaries.iter().any(|s| s.id == asm.id), "la lista la contiene");
        assert_eq!(tick.assembly.slots.get(&Slot::Psu).map(|v| v.len()), Some(1));

        let err = state.tick(Uuid::new_v4()).unwrap_err();
        assert_eq!(err, "Ensamble no encontrado");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// El alta guarda quién atiende y una plantilla sin nombre se rechaza.
    #[test]
    fn create_assembly_guarda_quien_atiende_y_rechaza_plantilla_sin_nombre() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        // Personalizado con cliente y atiende vacío («  »): se guardan limpios.
        let pers = state
            .create_assembly_for(
                "  Para María ".into(),
                QuoteType::Personalizado,
                Some("María".into()),
                Some("   ".into()),
            )
            .unwrap();
        assert_eq!(pers.name, "Para María", "la referencia se recorta");
        assert_eq!(pers.client_name.as_deref(), Some("María"));
        assert_eq!(pers.attended_by, None, "vacío equivale a None");

        // Un personalizado SIN nombre sí se crea (la lista muestra el cliente).
        let sin_nombre = state
            .create_assembly_for("   ".into(), QuoteType::Personalizado, Some("Ana".into()), None)
            .unwrap();
        assert_eq!(sin_nombre.name, "");

        // Una plantilla sin nombre no se crea.
        let err = state
            .create_assembly_for("  ".into(), QuoteType::Preensamble, None, None)
            .unwrap_err();
        assert_eq!(err, "La plantilla necesita un nombre.");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Duplicar una plantilla nace sin cliente y con la referencia
    /// «{nombre} (personalizado)», sin apilar el sufijo al volver a duplicar.
    #[test]
    fn duplicate_desde_preensamble_nace_sin_cliente() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let pre = state
            .create_assembly_for("Gamer".into(), QuoteType::Preensamble, None, Some("Haru".into()))
            .unwrap();
        let copia = state.duplicate_assembly(pre.id).unwrap();
        assert_eq!(copia.name, "Gamer (personalizado)");
        assert_eq!(copia.client_name, None);
        assert_eq!(copia.attended_by.as_deref(), Some("Haru"), "hereda el atiende");
        assert_eq!(copia.quote_number, None);
        assert_eq!(copia.confirmed_at, None);
        // Duplicar la copia no apila el sufijo otra vez.
        let copia2 = state.duplicate_assembly(copia.id).unwrap();
        assert_eq!(copia2.name, "Gamer (personalizado)");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Duplicar un personalizado hereda cliente y atiende (misma persona) y
    /// nace sin archivar.
    #[test]
    fn duplicate_de_un_personalizado_hereda_cliente_y_atiende() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let pers = state
            .create_assembly_for(
                "PC diseño".into(),
                QuoteType::Personalizado,
                Some("María".into()),
                Some("Haru".into()),
            )
            .unwrap();
        state.assign_quote_number(pers.id).unwrap();
        // Sin confirmar (está incompleto): la copia hereda lo pedido igual.
        let mut pers = state.assembly(pers.id).unwrap().clone();
        pers.confirmed_at = Some(chrono::Utc::now());
        pers.archived_at = Some(chrono::Utc::now());
        {
            let a = state.assemblies.get_mut(&pers.id).unwrap();
            *a = pers.clone();
        }

        let copia = state.duplicate_assembly(pers.id).unwrap();
        assert_eq!(copia.client_name.as_deref(), Some("María"));
        assert_eq!(copia.attended_by.as_deref(), Some("Haru"));
        assert_eq!(copia.name, "PC diseño", "misma referencia");
        assert_eq!(copia.archived_at, None, "nace sin archivar");
        assert_eq!(copia.quote_number, None);
        assert_eq!(copia.confirmed_at, None);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// La referencia vacía solo se permite en personalizados; los espacios se
    /// recortan.
    #[test]
    fn rename_permite_referencia_vacia_solo_en_personalizados() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let pers = state
            .create_assembly_for("X".into(), QuoteType::Personalizado, Some("A".into()), None)
            .unwrap();
        let limpio = state.rename_assembly(pers.id, "  PC oficina  ".into()).unwrap();
        assert_eq!(limpio.name, "PC oficina");
        let vacio = state.rename_assembly(pers.id, "   ".into()).unwrap();
        assert_eq!(vacio.name, "", "vacío en personalizado se permite");

        let pre = state
            .create_assembly_for("Plantilla".into(), QuoteType::Preensamble, None, None)
            .unwrap();
        let err = state.rename_assembly(pre.id, "  ".into()).unwrap_err();
        assert_eq!(err, "La plantilla necesita un nombre.");
        let err = state.rename_assembly(Uuid::new_v4(), "Nada".into()).unwrap_err();
        assert_eq!(err, "Cotización no encontrada.");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// set_attended_by recorta y limpia los vacíos.
    #[test]
    fn set_assembly_attended_by_recorta_y_vacio_limpia() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let asm = state.create_assembly("C".into(), QuoteType::Personalizado);
        let a = state.set_assembly_attended_by(asm.id, Some(" Haru ".into())).unwrap();
        assert_eq!(a.attended_by.as_deref(), Some("Haru"));
        let a = state.set_assembly_attended_by(asm.id, Some("   ".into())).unwrap();
        assert_eq!(a.attended_by, None);
        let a = state.set_assembly_attended_by(asm.id, None).unwrap();
        assert_eq!(a.attended_by, None);
        let err = state.set_assembly_attended_by(Uuid::new_v4(), Some("X".into())).unwrap_err();
        assert_eq!(err, "Cotización no encontrada.");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Los módulos se guardan en `settings` y sobreviven un reinicio: un
    /// `AppState` nuevo sobre la misma base los lee iguales.
    #[test]
    fn modulos_se_guardan_y_se_releen_completos() {
        use crate::domain::quote_modules::{AlcanceModulo, ModuloHoja};
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());

        let mut m = state.quote_modules();
        // Un fijo apagado y un módulo propio con texto.
        m.modulos.iter_mut().find(|x| x.id == "entrega").unwrap().activo = false;
        m.modulos.push(ModuloHoja {
            id: "propio-test".into(),
            titulo: "Módulo propio".into(),
            activo: true,
            alcance: AlcanceModulo::Ambos,
            lista: false,
            textos: BTreeMap::from([("tu".into(), "Texto del módulo propio.".into())]),
        });
        let guardados = state.set_quote_modules(m).unwrap();
        assert!(!guardados.modulos.iter().find(|x| x.id == "entrega").unwrap().activo);
        assert_eq!(guardados.modulos.len(), 6);

        let relectura = state.quote_modules();
        assert_eq!(relectura, guardados);

        let nuevo = AppState::load(Some(SEED), dir.clone());
        assert_eq!(nuevo.quote_modules(), guardados, "sobrevive el reinicio");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Un módulo inválido se rechaza y lo guardado no cambia.
    #[test]
    fn set_quote_modules_rechaza_invalidos_y_no_guarda() {
        use crate::domain::quote_modules::{AlcanceModulo, ModuloHoja};
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let antes = state.quote_modules();

        let mut malo = state.quote_modules();
        malo.modulos.push(ModuloHoja {
            id: "sin-texto".into(),
            titulo: "Sin texto".into(),
            activo: true,
            alcance: AlcanceModulo::Ambos,
            lista: false,
            textos: BTreeMap::new(),
        });
        let err = state.set_quote_modules(malo).unwrap_err();
        assert!(err.contains("no tiene texto"), "{err}");
        assert_eq!(state.quote_modules(), antes, "lo guardado no cambia");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Cada cotización recibe los bloques ya resueltos para su variante,
    /// trato, meses activos y piezas usadas.
    #[test]
    fn quote_data_trae_los_bloques_resueltos() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let cpu = state.find_by_sku("100-100001582WOF").unwrap();
        let mb = state.find_by_sku("MB-AM4-TEST").unwrap();
        let psu = state.find_by_sku("PSU-650-TEST").unwrap();
        let case = state.find_by_sku("EV-1015").unwrap();

        // (a) ensamble con procesador: cinco bloques, garantía de fábrica.
        let asm = state.create_assembly("Con CPU".into(), QuoteType::Personalizado);
        state.set_assembly_item(asm.id, Slot::Cpu, cpu.id, 1, None).unwrap();
        state.set_assembly_item(asm.id, Slot::Motherboard, mb.id, 1, None).unwrap();
        state.set_assembly_item(asm.id, Slot::Psu, psu.id, 1, None).unwrap();
        state.set_assembly_item(asm.id, Slot::Case, case.id, 1, None).unwrap();
        let d = crate::commands::quote_data_de(&state, asm.id, "20", None).unwrap();
        assert_eq!(d.modulos.len(), 5, "{:?}", d.modulos.iter().map(|b| b.id.clone()).collect::<Vec<_>>());
        assert_eq!(d.modulos[0].id, "incluye");
        let garantia = d.modulos.iter().find(|b| b.id == "garantia").unwrap();
        assert!(garantia.introduccion[0].contains("2 años (730 días naturales)"), "{:?}", garantia.introduccion);

        // (b) sin meses: «Cómo pagar» pierde las líneas de meses.
        state.set_quote_settings(QuoteSettings {
            meses: vec![],
            ..state.quote_settings()
        }).unwrap();
        let d = crate::commands::quote_data_de(&state, asm.id, "20", None).unwrap();
        let pagar = d.modulos.iter().find(|b| b.id == "pagar").unwrap();
        assert!(!pagar.introduccion.iter().any(|l| l.contains("a meses")), "{:?}", pagar.introduccion);
        assert!(pagar.cierre.is_empty());
        assert!(pagar.con_tabla);

        // (c) con una partida usada: el aviso llega en cierre.
        state.set_assembly_item_used(asm.id, Slot::Cpu, cpu.id, true).unwrap();
        let d = crate::commands::quote_data_de(&state, asm.id, "20", None).unwrap();
        let garantia = d.modulos.iter().find(|b| b.id == "garantia").unwrap();
        assert_eq!(garantia.cierre.len(), 1);
        assert!(garantia.cierre[0].starts_with("Las piezas marcadas como usadas"));

        // (d) ensamble sin procesador: variante productos, sin «Qué incluye».
        // Quitar la partida elimina también su marca de usado.
        state.set_assembly_item(asm.id, Slot::Cpu, cpu.id, 0, None).unwrap();
        let d = crate::commands::quote_data_de(&state, asm.id, "20", None).unwrap();
        assert!(d.modulos.iter().all(|b| b.id != "incluye" && b.id != "entrega"));
        let garantia = d.modulos.iter().find(|b| b.id == "garantia").unwrap();
        assert!(garantia.introduccion[0].contains("365 días naturales"), "{:?}", garantia.introduccion[0]);

        // (e) `direct_quote_data`: variante productos.
        let dq = state.create_direct_quote(Some("Cliente Bloques".into()), None);
        state.set_direct_quote_item(dq.id, psu.id, 1).unwrap();
        let d = crate::commands::direct_quote_data_de(&state, dq.id, "20", None).unwrap();
        assert!(d.modulos.iter().all(|b| b.id != "incluye" && b.id != "entrega"));
        let garantia = d.modulos.iter().find(|b| b.id == "garantia").unwrap();
        assert!(garantia.introduccion[0].starts_with("Tus productos están cubiertos"));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// El registro de tiempos conserva solo las últimas 200 entradas, en orden.
    #[test]
    fn perf_log_keeps_the_latest_entries() {
        let log = PerfLog::new();
        for i in 0..250usize {
            log.record(&format!("op-{i}"), std::time::Instant::now());
        }
        let entries = log.snapshot();
        assert_eq!(entries.len(), 200);
        assert_eq!(entries.first().map(|e| e.op.as_str()), Some("op-50"));
        assert_eq!(entries.last().map(|e| e.op.as_str()), Some("op-249"));
    }

    /// No se puede pedir más de lo disponible; reducir o quitar siempre.
    #[test]
    fn set_assembly_item_respects_available_stock() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let psu = state.find_by_sku("PSU-650-TEST").unwrap();
        assert_eq!(psu.stock_ensamble_total, 5);
        let asm = state.create_assembly("Tope".into(), QuoteType::Personalizado);
        state.set_assembly_item(asm.id, Slot::Psu, psu.id, 5, None).unwrap();
        let err = state.set_assembly_item(asm.id, Slot::Psu, psu.id, 6, None).unwrap_err();
        assert!(err.contains("disponible 5"), "{err}");

        // Tras agotarse, reducir se permite; subir no.
        let path = write_fixture(&dir);
        state.import_xlsx_catalog(&path).unwrap();
        assert_eq!(state.find_by_sku("PSU-650-TEST").unwrap().stock_ensamble_total, 0);
        state.set_assembly_item(asm.id, Slot::Psu, psu.id, 2, None).unwrap();
        assert!(state.set_assembly_item(asm.id, Slot::Psu, psu.id, 3, None).is_err());
        let cleared = state.set_assembly_item(asm.id, Slot::Psu, psu.id, 0, None).unwrap();
        assert_eq!(cleared.total_quantity(Slot::Psu), 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// La marca de usado vive en la partida y sobrevive a la base; un
    /// producto dado de alta como USADO nace marcado en el ensamble; el
    /// cliente de la hoja se persiste y el duplicado lo hereda (decisión F).
    #[test]
    fn quote_data_persists_client_and_used_marks() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let psu = state.find_by_sku("PSU-650-TEST").unwrap();
        let asm = state.create_assembly("Marcas".into(), QuoteType::Personalizado);
        let con_cliente = state
            .set_assembly_client(asm.id, Some(" María López ".into()))
            .unwrap();
        assert_eq!(con_cliente.client_name.as_deref(), Some("María López"));

        // Los de lista nacen sin marca; marcada a mano, sobrevive al cambiar
        // la cantidad.
        let fresh = state.set_assembly_item(asm.id, Slot::Psu, psu.id, 2, None).unwrap();
        assert!(!fresh.items(Slot::Psu)[0].used);
        state.set_assembly_item_used(asm.id, Slot::Psu, psu.id, true).unwrap();
        let fresh = state.set_assembly_item(asm.id, Slot::Psu, psu.id, 1, None).unwrap();
        assert!(fresh.items(Slot::Psu)[0].used);
        // Marcar un componente que no está en el slot es un error.
        assert!(state.set_assembly_item_used(asm.id, Slot::Gpu, psu.id, true).is_err());

        // Un alta manual de usados nace marcada al entrar al ensamble.
        let gpu = state
            .add_manual_component(NewComponentInput {
                description: "GPU USADA".into(),
                sku: Some("GPU-USADA-1".into()),
                brand: None,
                kind: crate::domain::component::ComponentKind::Gpu,
                subcategory: None,
                price_amount: "500".into(),
                price_currency: crate::domain::money::Currency::Mxp,
                condition: crate::domain::component::Condition::Usado,
                specs: crate::domain::component::Specs::default(),
                supplier: Some("pch".into()),
                stock: Some(3),
            })
            .unwrap();
        let fresh = state
            .set_assembly_item(asm.id, Slot::Gpu, gpu.id, 1, Some("pch".to_string()))
            .unwrap();
        assert!(fresh.items(Slot::Gpu)[0].used, "un producto USADO nace marcado");

        // Recargar la base conserva cliente y marcas; el duplicado de un
        // personalizado hereda el cliente (es el mismo) y las marcas.
        let mut reloaded = AppState::load(Some(SEED), dir.clone());
        let guardado = reloaded.assembly(asm.id).unwrap().clone();
        assert_eq!(guardado.client_name.as_deref(), Some("María López"));
        assert!(guardado.items(Slot::Psu)[0].used);
        assert!(guardado.items(Slot::Gpu)[0].used);
        let copia = reloaded.duplicate_assembly(asm.id).unwrap();
        assert_eq!(copia.client_name.as_deref(), Some("María López"), "decisión F: hereda el cliente");
        assert!(copia.items(Slot::Gpu)[0].used);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// La cotización individual persiste su carrito (con el orden y las
    /// marcas de usado), reparte el folio con los ensambles desde el mismo
    /// contador, y su nota queda ligada al folio y le impide borrarse.
    #[test]
    fn direct_quote_persists_shares_folio_counter_and_links_its_note() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let psu = state.find_by_sku("PSU-650-TEST").unwrap();
        assert_eq!(psu.stock_individual_total, 5);

        let dq = state
            .create_direct_quote(Some(" María López ".into()), Some("Ana".into()));
        assert_eq!(dq.client_name.as_deref(), Some("María López"));
        state.set_direct_quote_item(dq.id, psu.id, 2).unwrap();
        // Tope por existencia vendible; reducir o quitar siempre se permite.
        let err = state.set_direct_quote_item(dq.id, psu.id, 6).unwrap_err();
        assert!(err.contains("disponible 5"), "{err}");
        state.set_direct_quote_item(dq.id, psu.id, 1).unwrap();

        // El folio sale del MISMO contador que las cotizaciones de ensamble.
        let asm = state.create_assembly("Base".into(), QuoteType::Personalizado);
        let n1 = state.assign_quote_number(asm.id).unwrap();
        let n2 = state.assign_direct_quote_number(dq.id).unwrap();
        let sufijo = |s: &str| s.rsplit('-').next().unwrap().to_string();
        assert_eq!(sufijo(&n1), "1");
        assert_eq!(sufijo(&n2), "2", "sigue al folio del ensamble");

        // Un producto dado de alta como USADO nace marcado en el carrito.
        let gpu = state
            .add_manual_component(NewComponentInput {
                description: "GPU USADA".into(),
                sku: Some("GPU-USADA-1".into()),
                brand: None,
                kind: crate::domain::component::ComponentKind::Gpu,
                subcategory: None,
                price_amount: "500".into(),
                price_currency: crate::domain::money::Currency::Mxp,
                condition: crate::domain::component::Condition::Usado,
                specs: crate::domain::component::Specs::default(),
                supplier: Some("pch".into()),
                stock: Some(3),
            })
            .unwrap();
        state.set_direct_quote_item(dq.id, gpu.id, 1).unwrap();
        assert!(state.direct_quote(dq.id).unwrap().item(gpu.id).unwrap().used);

        // Recargar conserva carrito (en orden), folio y quién atiende.
        let mut reloaded = AppState::load(Some(SEED), dir.clone());
        let guardada = reloaded.direct_quote(dq.id).unwrap().clone();
        assert_eq!(guardada.quote_number.as_deref(), Some(n2.as_str()));
        assert_eq!(guardada.attended_by.as_deref(), Some("Ana"));
        assert_eq!(guardada.items.len(), 2);
        assert_eq!(guardada.items[0].component_id, psu.id);
        assert_eq!(guardada.items[0].quantity, 1);
        assert!(!guardada.items[0].used);
        assert!(guardada.items[1].used);
        let lista = reloaded.direct_quotes(false);
        assert_eq!(lista.len(), 1);
        assert_eq!(lista[0].item_count, 2);
        assert_eq!(lista[0].total_quantity, 2);
        assert_eq!(lista[0].note_number, None);

        // Emitir la nota la liga al folio y bloquea borrar la cotización.
        let nota = reloaded
            .record_sale_note(crate::domain::sale::SaleNoteRecord {
                number: "01122026-1".into(),
                quote_number: None,
                assembly_id: None,
                direct_quote_id: Some(dq.id),
                created_at: chrono::Utc::now(),
                lines: vec![],
            })
            .unwrap();
        assert_eq!(nota.quote_number.as_deref(), Some(n2.as_str()));
        assert_eq!(
            reloaded.direct_quote(dq.id).unwrap().note_number.as_deref(),
            Some("01122026-1")
        );
        let err = reloaded.delete_direct_quote(dq.id).unwrap_err();
        assert!(err.contains("nota de venta"), "{err}");

        // Sin nota emitida sí se borra.
        let otra = reloaded.create_direct_quote(None, None);
        assert!(reloaded.delete_direct_quote(otra.id).unwrap());
        assert_eq!(reloaded.direct_quotes(false).len(), 1);

        // El «Atiende por defecto» de Ajustes cae en las altas sin atendente.
        reloaded
            .set_quote_settings(crate::domain::quote::QuoteSettings {
                attended_by: " Ana Torres ".into(),
                ..Default::default()
            })
            .unwrap();
        let con_default = reloaded.create_direct_quote(Some("Otro cliente".into()), None);
        assert_eq!(con_default.attended_by.as_deref(), Some("Ana Torres"));
        // Un atendente explícito manda sobre el default.
        let explicito = reloaded.create_direct_quote(None, Some("Beto".into()));
        assert_eq!(explicito.attended_by.as_deref(), Some("Beto"));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// El interruptor de redondeo a la centena y su alcance (llaves
    /// `quote_redondear_centena` y `quote_redondear_alcance`) sobreviven a
    /// cerrar y reabrir la app.
    #[test]
    fn quote_settings_redondear_centena_persists() {
        use crate::domain::quote::{AlcanceRedondeo, QuoteSettings};
        let dir = temp_dir();
        {
            let mut state = AppState::load(Some(SEED), dir.clone());
            state
                .set_quote_settings(QuoteSettings {
                    redondear_centena: true,
                    redondear_alcance: AlcanceRedondeo::Preensambles,
                    ..Default::default()
                })
                .expect("guardar ajustes");
        }
        let reloaded = AppState::load(Some(SEED), dir.clone());
        assert!(
            reloaded.quote_settings().redondear_centena,
            "el redondeo activado persiste"
        );
        assert_eq!(
            reloaded.quote_settings().redondear_alcance,
            AlcanceRedondeo::Preensambles,
            "el alcance del redondeo persiste"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Arma un ensamble completo con la semilla sintética (los seis slots de
    /// equipo + enfriamiento si el CPU no trae disipador). Helper para las
    /// pruebas de extras; el flujo original completo vive en su propia prueba.
    fn complete_assembly(state: &mut AppState) -> Uuid {
        let asm = state.create_assembly(
            "Equipo con extras".into(),
            crate::domain::assembly::QuoteType::Personalizado,
        );
        for (slot, kind) in [
            (Slot::Cpu, ComponentKind::Cpu),
            (Slot::Motherboard, ComponentKind::Motherboard),
            (Slot::Ram, ComponentKind::Ram),
            (Slot::Storage, ComponentKind::Storage),
            (Slot::Psu, ComponentKind::Psu),
            (Slot::Case, ComponentKind::Case),
        ] {
            let id = first_of(state, kind);
            state.set_assembly_item(asm.id, slot, id, 1, None).unwrap();
        }
        if !state.validate(asm.id).unwrap().is_valid {
            let cooler = first_of(state, ComponentKind::CoolerAir);
            state.set_assembly_item(asm.id, Slot::Cooling, cooler, 1, None).unwrap();
        }
        assert!(state.validate(asm.id).unwrap().is_valid, "el helper arma un equipo válido");
        asm.id
    }

    /// Los extras se guardan en su slot `extra`, entran a costo y ganancias
    /// como ÚLTIMOS renglones, se confirman, sobreviven a recargar y el
    /// personalizado generado desde la plantilla los hereda.
    #[test]
    fn extras_persist_and_reach_every_report() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let asm = complete_assembly(&mut state);
        let rate = state.rate();
        let sin_extras = crate::domain::profit::compute_profit(
            state.assembly(asm).unwrap(),
            state.catalog(),
            &rate,
            rust_decimal_macros::dec!(10),
        );
        let costo_antes = crate::domain::cost::compute_cost(
            state.assembly(asm).unwrap(),
            state.catalog(),
            &rate,
        )
        .subtotal
        .amount;

        let extra = state.find_by_sku("ENF-LQ-240").unwrap(); // 5 de existencia
        // Más de lo vendible se rechaza con el aviso de venta.
        assert!(state
            .set_assembly_item(asm, Slot::Extra, extra.id, 6, None)
            .unwrap_err()
            .contains("disponible 5"));
        state.set_assembly_item(asm, Slot::Extra, extra.id, 2, None).unwrap();
        assert!(state.validate(asm).unwrap().is_valid);

        // Costo y ganancias lo incluyen, como ÚLTIMO renglón.
        let report = crate::domain::profit::compute_profit(
            state.assembly(asm).unwrap(),
            state.catalog(),
            &rate,
            rust_decimal_macros::dec!(10),
        );
        assert_eq!(report.lines.len(), sin_extras.lines.len() + 1);
        assert_eq!(report.lines.last().unwrap().sku, "ENF-LQ-240");
        assert_eq!(report.lines.last().unwrap().quantity, 2);
        let costo = crate::domain::cost::compute_cost(
            state.assembly(asm).unwrap(),
            state.catalog(),
            &rate,
        )
        .subtotal
        .amount;
        assert!(costo > costo_antes);

        // Se confirma, se guarda en su propia fila y sobrevive a recargar.
        state.confirm_assembly(asm).unwrap();
        let fila: String = state
            .db()
            .query_row(
                "SELECT slot FROM assembly_items WHERE assembly_id = ?1 AND component_id = ?2",
                rusqlite::params![asm.to_string(), extra.id.to_string()],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(fila, "extra");
        let mut reloaded = AppState::load(Some(SEED), dir.clone());
        assert_eq!(reloaded.assembly(asm).unwrap().total_quantity(Slot::Extra), 2);
        // El personalizado generado desde una plantilla hereda los extras.
        assert_eq!(
            reloaded.duplicate_assembly(asm).unwrap().total_quantity(Slot::Extra),
            2
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Un producto solo vendible (existencia en Guadalajara, que no surte
    /// ensambles) entra como extra con la existencia de venta, llega al
    /// informe de agotados cuando la lista baja y bloquea la nota de venta
    /// hasta reducirlo.
    #[test]
    fn extras_follow_the_individual_stock_rule() {
        // El mismo XML del feed de prueba, con un artículo que SOLO tiene
        // existencia en VENTAS_GUADALAJARA (Guadalajara no surte ensambles).
        const SOLO_VENTA_XML: &str = r#"<articulos>
        <item>
            <clave>ACC-GDL</clave>
            <codigo_fabricante>ACC-SOLO-GDL</codigo_fabricante>
            <descripcion>CAMARA WEB FULL HD USB</descripcion>
            <grupo>PERIFERICOS</grupo>
            <subgrupo>CAMARAS WEB</subgrupo>
            <marca>GENERICA</marca>
            <precio>25.00</precio>
            <moneda>Dolares</moneda>
            <VENTAS_GUADALAJARA>7</VENTAS_GUADALAJARA>
        </item>
    </articulos>"#;

        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let importar = |state: &mut AppState, xml: &str| {
            let items = crate::cva_feed::parse_xml(xml).unwrap();
            let components: Vec<crate::domain::component::Component> = items
                .iter()
                .map(|i| crate::cva_feed::to_parsed_product(i).unwrap().into_component())
                .collect();
            state
                .apply_import(
                    components,
                    None,
                    "2026-12-04".into(),
                    "Feed XML CVA (prueba)".into(),
                    None,
                    None,
                )
                .unwrap();
        };
        importar(&mut state, SOLO_VENTA_XML);
        let acc = state.find_by_sku("ACC-SOLO-GDL").unwrap();
        assert_eq!(acc.kind, ComponentKind::Other);
        assert_eq!(acc.stock_ensamble_total, 0);
        assert_eq!(acc.stock_individual_total, 7);
        let asm = complete_assembly(&mut state);
        let acc_id = acc.id;

        // Entra como extra con la existencia de venta; a un slot de equipo no.
        state.set_assembly_item(asm, Slot::Extra, acc_id, 3, None).unwrap();
        assert!(state.set_assembly_item(asm, Slot::Ram, acc_id, 1, None).is_err());
        assert!(state.validate(asm).unwrap().is_valid);
        assert!(
            state
                .assembly_cva_skus(asm)
                .iter()
                .any(|r| r.sku == "ACC-SOLO-GDL")
        );

        // Con existencia suficiente no se reporta, aunque no se pueda ensamblar.
        let before = state.snapshot_live_items();
        assert!(before.iter().any(|li| li.component_id == acc_id && li.extra));
        assert!(state.out_of_stock_report(&before).is_empty());

        // La lista baja a 2: el extra queda por debajo de lo pedido…
        importar(&mut state, &SOLO_VENTA_XML.replace(">7<", ">2<"));
        let report = state.out_of_stock_report(&before);
        assert_eq!(report.len(), 1);
        assert_eq!(report[0].sku, "ACC-SOLO-GDL");
        assert_eq!(report[0].stock_after, 2);
        // …y bloquea la nota de venta hasta reducirlo.
        let nota = |n: String, id: Uuid| crate::domain::sale::SaleNoteRecord {
            number: n,
            quote_number: None,
            assembly_id: Some(id),
            direct_quote_id: None,
            created_at: chrono::Utc::now(),
            lines: vec![],
        };
        let numero_agotada = state.next_sale_note_number();
        let err = state.record_sale_note(nota(numero_agotada, asm)).unwrap_err();
        assert!(err.contains("sin existencia"), "{err}");
        state.set_assembly_item(asm, Slot::Extra, acc_id, 2, None).unwrap();
        let numero_buena = state.next_sale_note_number();
        state.record_sale_note(nota(numero_buena, asm)).unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Una archivada sale de la lista principal y de los avisos de agotados;
    /// restaurarla la regresa con folio y confirmación.
    #[test]
    fn archived_assemblies_leave_the_main_list_and_reports() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let asm = complete_assembly(&mut state);
        state.assign_quote_number(asm).unwrap();
        state.confirm_assembly(asm).unwrap();

        let archivada = state.archive_assembly(asm, true).unwrap();
        assert!(archivada.archived_at.is_some());
        // Fuera de la lista principal; dentro con include_archived.
        let lista = |s: &AppState, incl: bool| {
            s.assemblies()
                .iter()
                .filter(|a| incl || a.archived_at.is_none())
                .count()
        };
        assert_eq!(lista(&state, false), 0);
        assert_eq!(lista(&state, true), 1);

        // Los avisos de agotados no la cuentan.
        let psu = state.find_by_sku("PSU-650-TEST").unwrap();
        let before_con_archivada = state.snapshot_live_items();
        assert!(
            !before_con_archivada.iter().any(|li| li.component_id == psu.id),
            "la archivada no entra en el snapshot"
        );

        // Restaurar: sin fecha, con su folio y su confirmación.
        let restaurada = state.archive_assembly(asm, false).unwrap();
        assert_eq!(restaurada.archived_at, None);
        assert!(restaurada.quote_number.is_some());
        assert!(restaurada.confirmed_at.is_some());
        assert_eq!(lista(&state, false), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// «Archivar todas las vencidas» solo toma personalizadas caducadas: ni
    /// plantillas vencidas, ni vigentes, ni en fabricación vieja.
    #[test]
    fn archive_expired_only_takes_caducados_personales() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let forzar_caducidad = |s: &mut AppState, id: Uuid| {
            let a = s.assemblies.get_mut(&id).unwrap();
            a.created_at = chrono::Utc::now() - chrono::Duration::days(60);
            let clone = a.clone();
            s.persist_assembly(&clone).unwrap();
        };

        let pers_vencida = state.create_assembly("Pers vieja".into(), QuoteType::Personalizado);
        forzar_caducidad(&mut state, pers_vencida.id);
        let pre_vencida = state.create_assembly("Pre vieja".into(), QuoteType::Preensamble);
        forzar_caducidad(&mut state, pre_vencida.id);
        let vigente = state.create_assembly("Vigente".into(), QuoteType::Personalizado);
        let fab_vieja = state.create_assembly("Fab vieja".into(), QuoteType::Personalizado);
        forzar_caducidad(&mut state, fab_vieja.id);
        state.set_fabrication(fab_vieja.id, true).unwrap();

        let n = state.archive_expired_assemblies().unwrap();
        assert_eq!(n, 1, "solo la personalizada vencida");
        assert!(state.assembly(pers_vencida.id).unwrap().archived_at.is_some());
        assert!(state.assembly(pre_vencida.id).unwrap().archived_at.is_none());
        assert!(state.assembly(vigente.id).unwrap().archived_at.is_none());
        assert!(state.assembly(fab_vieja.id).unwrap().archived_at.is_none());

        // Segunda corrida: ya no queda nada por archivar.
        assert_eq!(state.archive_expired_assemblies().unwrap(), 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Una cotización con nota emitida no se borra; sin nota se borra con
    /// sus partidas.
    #[test]
    fn delete_rejects_assembly_with_sale_note() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let con_nota = complete_assembly(&mut state);
        state.assign_quote_number(con_nota).unwrap();
        let nota = crate::domain::sale::SaleNoteRecord {
            number: state.next_sale_note_number(),
            quote_number: None,
            assembly_id: Some(con_nota),
            direct_quote_id: None,
            created_at: chrono::Utc::now(),
            lines: vec![],
        };
        state.record_sale_note(nota).unwrap();
        let err = state.delete_assembly(con_nota).unwrap_err();
        assert_eq!(
            err,
            "Esta cotización ya tiene nota de venta emitida y no se puede borrar."
        );
        assert!(state.assembly(con_nota).is_some(), "sigue ahí");

        // Sin nota se borra con sus partidas.
        let sin_nota = complete_assembly(&mut state);
        let id = sin_nota;
        assert_eq!(state.delete_assembly(id).unwrap(), true);
        assert!(state.assembly(id).is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Archivada y vencida bloquean confirmar, asignar folio y emitir nota;
    /// los rechazos no queman folios.
    #[test]
    fn archived_and_caducada_block_confirm_folio_and_note() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let nota = |n: String, id: Uuid| crate::domain::sale::SaleNoteRecord {
            number: n,
            quote_number: None,
            assembly_id: Some(id),
            direct_quote_id: None,
            created_at: chrono::Utc::now(),
            lines: vec![],
        };
        let forzar_caducidad = |s: &mut AppState, id: Uuid| {
            let a = s.assemblies.get_mut(&id).unwrap();
            a.created_at = chrono::Utc::now() - chrono::Duration::days(60);
            let clone = a.clone();
            s.persist_assembly(&clone).unwrap();
        };

        let archivada = complete_assembly(&mut state);
        state.archive_assembly(archivada, true).unwrap();
        let vencida = complete_assembly(&mut state);
        forzar_caducidad(&mut state, vencida);

        for (id, esperado) in [(archivada, "archivada"), (vencida, "vencida")] {
            let err = state.confirm_assembly(id).unwrap_err();
            assert!(err.contains(esperado), "{esperado}: {err}");
            let err = state.assign_quote_number(id).unwrap_err();
            assert!(err.contains(esperado), "{esperado}: {err}");
            let numero = state.next_sale_note_number();
            let err = state.record_sale_note(nota(numero, id)).unwrap_err();
            assert!(err.contains(esperado), "{esperado}: {err}");
        }

        // Los rechazos no quemaron folios: la primera vigente obtiene -1.
        let buena = state.create_assembly("Buena".into(), QuoteType::Personalizado);
        let folio = state.assign_quote_number(buena.id).unwrap();
        assert!(folio.ends_with("-1"), "el contador no avanzó: {folio}");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Archivada no se pone «En fabricación»; una vencida sí, y al
    /// marcarla deja de estar vencida (regla de siempre).
    #[test]
    fn archived_blocks_fabrication_but_caducada_does_not() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let archivada = state.create_assembly("Arch".into(), QuoteType::Personalizado);
        state.archive_assembly(archivada.id, true).unwrap();
        let err = state.set_fabrication(archivada.id, true).unwrap_err();
        assert!(err.contains("archivada"), "{err}");

        let vencida = state.create_assembly("Venc".into(), QuoteType::Personalizado);
        let clone = {
            let a = state.assemblies.get_mut(&vencida.id).unwrap();
            a.created_at = chrono::Utc::now() - chrono::Duration::days(60);
            a.clone()
        };
        state.persist_assembly(&clone).unwrap();
        let today = chrono::Local::now().date_naive();
        assert_eq!(
            state.assembly(vencida.id).unwrap().status(today),
            assembly::QuoteStatus::Caducada
        );
        state.set_fabrication(vencida.id, true).unwrap();
        assert_eq!(
            state.assembly(vencida.id).unwrap().status(today),
            assembly::QuoteStatus::EnFabricacion,
            "en fabricación deja de estar vencida"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Las individuales archivadas salen de la lista, se restauran, y su
    /// folio y su nota se rechazan.
    #[test]
    fn archived_direct_quotes_leave_the_list_and_block_their_note() {
        let dir = temp_dir();
        let mut state = AppState::load(Some(SEED), dir.clone());
        let psu = state.find_by_sku("PSU-650-TEST").unwrap();
        let dq = state.create_direct_quote(Some("Cliente".into()), None);
        state.set_direct_quote_item(dq.id, psu.id, 1).unwrap();

        let archivada = state.archive_direct_quote(dq.id, true).unwrap();
        assert!(archivada.archived_at.is_some());
        assert_eq!(state.direct_quotes(false).len(), 0);
        assert_eq!(state.direct_quotes(true).len(), 1);

        let err = state.assign_direct_quote_number(dq.id).unwrap_err();
        assert!(err.contains("archivada"), "{err}");
        let numero = state.next_sale_note_number();
        let err = state
            .record_sale_note(crate::domain::sale::SaleNoteRecord {
                number: numero,
                quote_number: None,
                assembly_id: None,
                direct_quote_id: Some(dq.id),
                created_at: chrono::Utc::now(),
                lines: vec![],
            })
            .unwrap_err();
        assert!(err.contains("archivada"), "{err}");

        // Restaurar: sin fecha y con su contenido.
        let restaurada = state.archive_direct_quote(dq.id, false).unwrap();
        assert_eq!(restaurada.archived_at, None);
        assert_eq!(state.direct_quotes(false).len(), 1);
        assert_eq!(restaurada.items.len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }
}
