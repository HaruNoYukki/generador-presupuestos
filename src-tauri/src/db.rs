//! Persistencia SQLite — esquema v5..v8, normalizado a 3FN/BCNF.
//!
//! - `suppliers`, `brands`, `departments`, `warehouses`: catálogos.
//! - `products`: maestro del SKU (datos intrínsecos; marca y departamento
//!   por FK; `specs` queda en JSON por decisión de diseño acordada;
//!   `title_source` marca si el título ya pasó por la IA: 'raw' | 'ai';
//!   `overrides` (v8) guarda correcciones manuales de `kind`/`specs` que
//!   la importación de listas nunca pisa).
//! - `product_offers` + `offer_stock`: precio y existencias por
//!   (sku, proveedor, almacén). Varios proveedores pueden ofrecer el mismo
//!   SKU con precios y cantidades distintos.
//! - `assemblies` + `assembly_items`: partidas normalizadas (sin JSON),
//!   con el proveedor elegido por partida.
//! - `sale_notes` + `sale_note_lines`: renglones normalizados (snapshot
//!   congelado de descripción y precio, correcto contablemente).
//! - `counters`, `settings`: triviales.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use rusqlite::{named_params, params, Connection, OptionalExtension};
use serde::Serialize;

use crate::domain::assembly::{Assembly, AssemblyItem, Slot};
use crate::domain::component::{
    Component, ComponentKind, ComponentSource, Condition, Offer, Overrides, Specs,
};
use crate::domain::direct_quote::{DirectQuote, DirectQuoteItem};
use crate::domain::money::{Currency, ExchangeRate, Money};
use crate::domain::sale::SaleNoteRecord;
use crate::domain::taxonomy::Subcategory;

use crate::domain::classification::{classify_by_department, classify_cva, kind_of, normalize_key, scope_has_rules};
use crate::suppliers::{extract_specs, is_codeless, split_code, with_general_capacity};

pub const DB_FILE: &str = "presupuestos.db";

/// Abre (o crea) la base de datos en `dir` y aplica las migraciones.
pub fn open(dir: &Path) -> rusqlite::Result<Connection> {
    std::fs::create_dir_all(dir).ok();
    let conn = Connection::open(dir.join(DB_FILE))?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    // Rendimiento local: con WAL, NORMAL sincroniza solo en checkpoints
    // (sin fsync por escritura) manteniendo la consistencia ante caídas de
    // la app. temp_store en RAM y cache generosa aceleran imports masivos;
    // mmap evita copias al leer el catálogo completo al arranque.
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.pragma_update(None, "temp_store", "MEMORY")?;
    conn.pragma_update(None, "cache_size", -8000_i64)?; // 8 MB de páginas
    conn.pragma_update(None, "mmap_size", 268_435_456_i64)?; // 256 MB
    migrate(&conn)?;
    Ok(conn)
}

// ---------------------------------------------------------------------
// Migraciones
// ---------------------------------------------------------------------

fn create_v1(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS products (
            id              TEXT PRIMARY KEY,
            sku             TEXT NOT NULL UNIQUE,
            barcode         TEXT,
            description     TEXT NOT NULL,
            brand           TEXT NOT NULL,
            department      TEXT NOT NULL,
            kind            TEXT NOT NULL,
            condition       TEXT NOT NULL,
            price_amount    TEXT NOT NULL,
            price_currency  TEXT NOT NULL,
            on_promotion    INTEGER NOT NULL DEFAULT 0,
            stock           TEXT NOT NULL DEFAULT '{}',
            specs           TEXT NOT NULL DEFAULT '{}',
            source          TEXT NOT NULL DEFAULT 'lista',
            updated_at      TEXT NOT NULL DEFAULT (datetime('now'))
        );
        CREATE TABLE IF NOT EXISTS assemblies (
            id              TEXT PRIMARY KEY,
            name            TEXT NOT NULL,
            created_at      TEXT NOT NULL,
            updated_at      TEXT NOT NULL,
            confirmed_at    TEXT,
            quote_type      TEXT NOT NULL DEFAULT 'personalizado',
            in_fabrication  INTEGER NOT NULL DEFAULT 0,
            quote_number    TEXT,
            slots           TEXT NOT NULL DEFAULT '{}'
        );
        CREATE TABLE IF NOT EXISTS sale_notes (
            number          TEXT PRIMARY KEY,
            quote_number    TEXT,
            assembly_id     TEXT,
            created_at      TEXT NOT NULL,
            lines           TEXT NOT NULL DEFAULT '[]'
        );
        CREATE TABLE IF NOT EXISTS counters (
            scope           TEXT NOT NULL,
            day             TEXT NOT NULL,
            value           INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY (scope, day)
        );
        CREATE TABLE IF NOT EXISTS settings (
            key             TEXT PRIMARY KEY,
            value           TEXT NOT NULL
        );
        ",
    )
}

fn migrate(conn: &Connection) -> rusqlite::Result<()> {
    migrate_to(conn, None)
}

/// Aplica las migraciones hasta `target` (None = hasta la última), en la
/// misma secuencia que siempre. El tope existe para poder probar
/// migraciones desde versiones intermedias (p. ej. una base que quedó en
/// v12): una base detenida en 12 retoma el resto al migrar de nuevo.
fn migrate_to(conn: &Connection, target: Option<i64>) -> rusqlite::Result<()> {
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap_or(0);
    let tope = target.unwrap_or(i64::MAX);
    if version < 1 && 1 <= tope {
        create_v1(conn)?;
    }
    if version < 2 && 2 <= tope {
        migrate_v2_sale_notes_nullable(conn)?;
    }
    if version < 3 && 3 <= tope {
        migrate_v3_based_on(conn)?;
    }
    if version < 4 && 4 <= tope {
        migrate_v4_offers(conn)?;
    }
    if version < 5 && 5 <= tope {
        migrate_v5_normalized(conn)?;
    }
    if version < 6 && 6 <= tope {
        migrate_v6_title_source(conn)?;
    }
    // Proveedor PCH (captura manual, sin Excel): idempotente para bases
    // creadas antes de v6.
    conn.execute(
        "INSERT OR IGNORE INTO suppliers (id, name) VALUES ('pch', 'PCH')",
        [],
    )?;
    if version < 7 && 7 <= tope {
        migrate_v7_spec_options(conn)?;
    }
    if version < 8 && 8 <= tope {
        migrate_v8_overrides(conn)?;
    }
    if version < 9 && 9 <= tope {
        migrate_v9_offer_overrides(conn)?;
    }
    if version < 10 && 10 <= tope {
        migrate_v10_offer_promos(conn)?;
    }
    if version < 11 && 11 <= tope {
        migrate_v11_quote_data(conn)?;
    }
    if version < 12 && 12 <= tope {
        migrate_v12_direct_quotes(conn)?;
    }
    if version < 13 && 13 <= tope {
        migrate_v13_integrity(conn)?;
    }
    if version < 14 && 14 <= tope {
        migrate_v14_taxonomy(conn)?;
    }
    if version < 15 && 15 <= tope {
        migrate_v15_cotizaciones(conn)?;
    }
    conn.pragma_update(None, "user_version", target.unwrap_or(15))?;
    Ok(())
}

/// v12: cotizaciones individuales (flujo de ventas). Un carrito de cualquier
/// producto con cliente y folio; se guarda para reabrirla y para ligar su
/// nota de venta (`sale_notes.direct_quote_id`). A diferencia de
/// `assembly_items`, aquí las partidas sí llevan llave foránea con borrado en
/// cascada.
fn migrate_v12_direct_quotes(conn: &Connection) -> rusqlite::Result<()> {
    let has: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='direct_quotes'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if has == 0 {
        conn.execute_batch(
            "CREATE TABLE direct_quotes (
                id              TEXT PRIMARY KEY,
                quote_number    TEXT UNIQUE,
                client_name     TEXT,
                attended_by     TEXT,
                note_number     TEXT,
                created_at      TEXT NOT NULL,
                updated_at      TEXT NOT NULL
            );
            CREATE TABLE direct_quote_items (
                quote_id        TEXT NOT NULL REFERENCES direct_quotes(id) ON DELETE CASCADE,
                component_id    TEXT NOT NULL,
                quantity        INTEGER NOT NULL DEFAULT 1,
                used            INTEGER NOT NULL DEFAULT 0,
                position        INTEGER NOT NULL DEFAULT 0,
                PRIMARY KEY (quote_id, component_id)
            );",
        )?;
    }
    let columna: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('sale_notes') WHERE name = 'direct_quote_id'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if columna == 0 {
        conn.execute_batch(
            "ALTER TABLE sale_notes ADD COLUMN direct_quote_id TEXT REFERENCES direct_quotes(id);",
        )?;
    }
    Ok(())
}

/// v13: integridad referencial.
///
/// - `assembly_items` gana la clave foránea `assembly_id → assemblies(id)`
///   y `sale_note_lines` la de `note_number → sale_notes(number)`, ambas con
///   borrado en cascada (las tablas se recrean porque SQLite no puede
///   agregar FKs a una tabla existente).
/// - El índice único de folios de cotización, creado en v3, se había perdido
///   al recrear `assemblies` en v5: aquí vuelve (`quote_number` NULL excepto
///   el registro más antiguo cuando hay duplicados).
/// - Índices secundarios para las consultas frecuentes (catálogo, folios,
///   notas por ensamble/cotización).
///
/// Las referencias a `products` quedan DIFERIDAS a propósito (decisión C):
/// un producto manual/PCH dado de baja puede dejar partidas huérfanas y la
/// migración corre al arrancar, sin poder preguntar. El resguardo está en la
/// aplicación: `remove_manual_component` rechaza la baja de un producto usado
/// en cotizaciones.
fn migrate_v13_integrity(conn: &Connection) -> rusqlite::Result<()> {
    // 1. Huérfanos fuera ANTES de recrear (son filas muertas: ese es el bug).
    let huerfanas_items = conn.execute(
        "DELETE FROM assembly_items WHERE assembly_id NOT IN (SELECT id FROM assemblies)",
        [],
    )?;
    let huerfanas_renglones = conn.execute(
        "DELETE FROM sale_note_lines WHERE note_number NOT IN (SELECT number FROM sale_notes)",
        [],
    )?;
    if huerfanas_items + huerfanas_renglones > 0 {
        eprintln!(
            "Migración v13: se borraron {} partida(s) huérfana(s) de ensambles y {} renglón/ones huérfano(s) de notas de venta.",
            huerfanas_items, huerfanas_renglones
        );
    }

    // 2. Folios duplicados: conserva el folio en el registro más antiguo y
    //    quítalo (NULL) en los demás, registrando cada caso.
    {
        let mut stmt = conn.prepare(
            "SELECT id, quote_number FROM assemblies
             WHERE quote_number IS NOT NULL
             ORDER BY quote_number ASC, created_at ASC, rowid ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?;
        let mut primero_por_folio: BTreeMap<String, String> = BTreeMap::new();
        let mut duplicados: Vec<(String, String)> = Vec::new();
        for row in rows {
            let (id, folio) = row?;
            if primero_por_folio.contains_key(&folio) {
                duplicados.push((id, folio));
            } else {
                primero_por_folio.insert(folio.clone(), id);
            }
        }
        drop(stmt);
        for (id, folio) in duplicados {
            eprintln!(
                "Migración v13: folio duplicado {}; se conserva en el registro más antiguo y se quita de la cotización {}.",
                folio, id
            );
            conn.execute(
                "UPDATE assemblies SET quote_number = NULL WHERE id = ?1",
                params![id],
            )?;
        }
    }

    // 3. Recrear las dos tablas con sus claves foráneas (patrón de v5:
    //    crear _v13, copiar, DROP, RENAME) y crear el resto de índices,
    //    todo en una transacción.
    conn.execute_batch(
        "BEGIN;
         CREATE TABLE assembly_items_v13 (
             assembly_id     TEXT NOT NULL REFERENCES assemblies(id) ON DELETE CASCADE,
             slot            TEXT NOT NULL,
             component_id    TEXT NOT NULL,
             quantity        INTEGER NOT NULL DEFAULT 1,
             supplier        TEXT,
             used            INTEGER NOT NULL DEFAULT 0,
             PRIMARY KEY (assembly_id, slot, component_id)
         );
         INSERT INTO assembly_items_v13 (assembly_id, slot, component_id, quantity, supplier, used)
             SELECT assembly_id, slot, component_id, quantity, supplier, used FROM assembly_items;
         DROP TABLE assembly_items;
         ALTER TABLE assembly_items_v13 RENAME TO assembly_items;

         CREATE TABLE sale_note_lines_v13 (
             note_number     TEXT NOT NULL REFERENCES sale_notes(number) ON DELETE CASCADE,
             line_no         INTEGER NOT NULL,
             component_id    TEXT,
             sku             TEXT NOT NULL,
             description     TEXT NOT NULL,
             kind            TEXT NOT NULL,
             serial          TEXT NOT NULL DEFAULT '',
             price_amount    TEXT NOT NULL,
             PRIMARY KEY (note_number, line_no)
         );
         INSERT INTO sale_note_lines_v13 (note_number, line_no, component_id, sku,
             description, kind, serial, price_amount)
             SELECT note_number, line_no, component_id, sku, description, kind,
                 serial, price_amount FROM sale_note_lines;
         DROP TABLE sale_note_lines;
         ALTER TABLE sale_note_lines_v13 RENAME TO sale_note_lines;

         CREATE UNIQUE INDEX IF NOT EXISTS idx_assemblies_quote_number_unique
             ON assemblies(quote_number) WHERE quote_number IS NOT NULL;
         CREATE INDEX IF NOT EXISTS idx_products_brand ON products(brand_id);
         CREATE INDEX IF NOT EXISTS idx_products_department ON products(department_id);
         CREATE INDEX IF NOT EXISTS idx_products_kind ON products(kind);
         CREATE INDEX IF NOT EXISTS idx_products_title_source ON products(title_source);
         CREATE INDEX IF NOT EXISTS idx_product_offers_supplier ON product_offers(supplier);
         CREATE INDEX IF NOT EXISTS idx_assembly_items_component ON assembly_items(component_id);
         CREATE INDEX IF NOT EXISTS idx_assembly_items_assembly ON assembly_items(assembly_id);
         CREATE INDEX IF NOT EXISTS idx_direct_quote_items_component ON direct_quote_items(component_id);
         CREATE INDEX IF NOT EXISTS idx_sale_notes_assembly ON sale_notes(assembly_id);
         CREATE INDEX IF NOT EXISTS idx_sale_notes_direct_quote ON sale_notes(direct_quote_id);
         CREATE INDEX IF NOT EXISTS idx_sale_notes_created_at ON sale_notes(created_at);
         COMMIT;",
    )?;
    Ok(())
}

/// Cuántas cotizaciones (ensambles + individuales) usan un producto en sus
/// partidas. Resguardo de la decisión C: sustituye a la clave foránea
/// diferida hacia `products` al momento de dar de baja un producto manual.
pub fn count_quote_usages(conn: &Connection, component_id: &str) -> rusqlite::Result<i64> {
    conn.query_row(
        "SELECT
            (SELECT COUNT(DISTINCT assembly_id) FROM assembly_items WHERE component_id = ?1) +
            (SELECT COUNT(DISTINCT quote_id) FROM direct_quote_items WHERE component_id = ?1)",
        params![component_id],
        |r| r.get(0),
    )
}

/// v11: datos de la hoja de cotización. `assemblies.client_name` es el
/// cliente al que va dirigida (NULL en preensambles, que son plantilla);
/// `assembly_items.used` marca la partida como usada o reacondicionada
/// (la hoja imprime la marca y su garantía de 6 meses).
fn migrate_v11_quote_data(conn: &Connection) -> rusqlite::Result<()> {
    let column = |table: &str, name: &str| -> i64 {
        conn.query_row(
            "SELECT COUNT(*) FROM pragma_table_info(?1) WHERE name = ?2",
            params![table, name],
            |r| r.get(0),
        )
        .unwrap_or(0)
    };
    if column("assemblies", "client_name") == 0 {
        conn.execute_batch("ALTER TABLE assemblies ADD COLUMN client_name TEXT;")?;
    }
    if column("assembly_items", "used") == 0 {
        conn.execute_batch(
            "ALTER TABLE assembly_items ADD COLUMN used INTEGER NOT NULL DEFAULT 0;",
        )?;
    }
    Ok(())
}

/// v10: promociones vigentes por oferta (feed XML de CVA). Entidad propia
/// 1:1 con la oferta del proveedor que la trae; el precio efectivo de la
/// oferta ya es el de promoción cuando existe, aquí queda el detalle
/// (descripción, vencimiento, unidades) como referencia. Solo un import
/// del MISMO proveedor la refresca o limpia.
fn migrate_v10_offer_promos(conn: &Connection) -> rusqlite::Result<()> {
    let has: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='offer_promos'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if has == 0 {
        conn.execute_batch(
            "CREATE TABLE offer_promos (
                 sku             TEXT NOT NULL,
                 supplier        TEXT NOT NULL,
                 clave           TEXT,
                 descripcion     TEXT,
                 vencimiento     TEXT,
                 precio_descuento TEXT,
                 moneda          TEXT,
                 disponible      INTEGER,
                 updated_at      TEXT,
                 PRIMARY KEY (sku, supplier),
                 FOREIGN KEY (sku, supplier)
                     REFERENCES product_offers(sku, supplier) ON DELETE CASCADE
             );",
        )?;
    }
    Ok(())
}

/// v9: correcciones manuales de precio/existencia por OFERTA (p. ej. CVA,
/// cuyo Excel trae datos incompletos). La importación de listas nunca toca
/// esta tabla; `load_products` la aplica encima de lo importado.
fn migrate_v9_offer_overrides(conn: &Connection) -> rusqlite::Result<()> {
    let has: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='offer_overrides'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if has == 0 {
        conn.execute_batch(
            "CREATE TABLE offer_overrides (
                 sku            TEXT NOT NULL,
                 supplier       TEXT NOT NULL,
                 price_amount   TEXT,
                 price_currency TEXT,
                 stock          INTEGER,
                 updated_at     TEXT,
                 PRIMARY KEY (sku, supplier),
                 FOREIGN KEY (sku, supplier)
                     REFERENCES product_offers(sku, supplier) ON DELETE CASCADE
             );",
        )?;
    }
    Ok(())
}

/// v8: correcciones manuales del maestro (`kind` y claves de `specs`,
/// p. ej. "este gabinete sí incluye fuente") en una columna JSON que la
/// importación de listas nunca toca. `load_products` las aplica encima de
/// lo que trajo la lista.
fn migrate_v8_overrides(conn: &Connection) -> rusqlite::Result<()> {
    let has: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('products') WHERE name = 'overrides'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if has == 0 {
        conn.execute(
            "ALTER TABLE products ADD COLUMN overrides TEXT NOT NULL DEFAULT '{}'",
            [],
        )?;
    }
    Ok(())
}

/// v14: subcategoría del maestro (taxonomía de catálogo) y clave propia
/// del proveedor en la oferta (CVA: su «clave»). Lo ya guardado recibe la
/// subcategoría propia de su tipo hasta que el usuario reclasifique; «otro»
/// queda en «Sin clasificar».
///
/// Los literales son los que serializa serde: `ComponentKind` y
/// `StorageKind` van en snake_case.
fn migrate_v14_taxonomy(conn: &Connection) -> rusqlite::Result<()> {
    let columna = |tabla: &str, nombre: &str| -> i64 {
        conn.query_row(
            "SELECT COUNT(*) FROM pragma_table_info(?1) WHERE name = ?2",
            params![tabla, nombre],
            |r| r.get(0),
        )
        .unwrap_or(0)
    };
    if columna("products", "subcategory") == 0 {
        // En una sola transacción: si el relleno falla, no queda la columna
        // creada a medias y el siguiente arranque lo reintenta.
        // `json_valid` resguarda la migración: una fila con specs ilegibles
        // no debe impedir que la app arranque (cae en SSD interno).
        conn.execute_batch(
            "BEGIN;
             ALTER TABLE products ADD COLUMN subcategory TEXT NOT NULL DEFAULT '';
             UPDATE products SET subcategory = CASE kind
                 WHEN 'cpu'               THEN 'cpus'
                 WHEN 'motherboard'       THEN 'motherboards'
                 WHEN 'ram'               THEN 'ram'
                 WHEN 'storage'           THEN CASE
                     WHEN json_valid(specs) AND json_extract(specs, '$.storage_kind') = 'hdd'
                         THEN 'internal_hdd'
                     ELSE 'internal_ssd' END
                 WHEN 'psu'               THEN 'psus'
                 WHEN 'case'              THEN 'cases'
                 WHEN 'cooler_air'        THEN 'air_coolers'
                 WHEN 'cooler_liquid'     THEN 'liquid_coolers'
                 WHEN 'gpu'               THEN 'gpus'
                 WHEN 'monitor'           THEN 'monitors'
                 WHEN 'keyboard'          THEN 'keyboards'
                 WHEN 'mouse'             THEN 'mice'
                 WHEN 'keyboard_mouse_kit' THEN 'keyboard_mouse_kits'
                 WHEN 'expansion_card'    THEN 'expansion_cards'
                 WHEN 'software'          THEN 'software_licenses'
                 ELSE 'unclassified'
             END;
             COMMIT;",
        )?;
    }
    if columna("product_offers", "supplier_key") == 0 {
        conn.execute_batch("ALTER TABLE product_offers ADD COLUMN supplier_key TEXT;")?;
    }
    Ok(())
}

/// v15: quién atiende cada cotización de ensamble y la fecha de archivado
/// (ensambles y cotizaciones individuales). Las cotizaciones existentes
/// copian el valor de «Atiende por defecto» de Ajustes; las individuales ya
/// traían su `attended_by` propio desde v12.
fn migrate_v15_cotizaciones(conn: &Connection) -> rusqlite::Result<()> {
    let columna = |tabla: &str, nombre: &str| -> i64 {
        conn.query_row(
            "SELECT COUNT(*) FROM pragma_table_info(?1) WHERE name = ?2",
            params![tabla, nombre],
            |r| r.get(0),
        )
        .unwrap_or(0)
    };
    if columna("assemblies", "attended_by") == 0 {
        conn.execute("ALTER TABLE assemblies ADD COLUMN attended_by TEXT;", [])?;
    }
    if columna("assemblies", "archived_at") == 0 {
        conn.execute("ALTER TABLE assemblies ADD COLUMN archived_at TEXT;", [])?;
    }
    if columna("direct_quotes", "archived_at") == 0 {
        conn.execute("ALTER TABLE direct_quotes ADD COLUMN archived_at TEXT;", [])?;
    }
    // Quién atiende en las cotizaciones existentes: el valor de Ajustes.
    let llave = crate::domain::quote::KEY_ATIENDE;
    conn.execute(
        "UPDATE assemblies
            SET attended_by = (SELECT NULLIF(TRIM(value), '')
                                 FROM settings WHERE key = ?1)
          WHERE attended_by IS NULL",
        params![llave],
    )?;
    Ok(())
}

/// v7: catalogo de valores permitidos para los atributos normalizados
/// (socket, ddr, form_factor, ram_form). Los selects de la GUI se alimentan
/// de aqui; valores nuevos se agregan desde su propio menu en Ajustes o
/// automaticamente al importar listas que traigan valores nuevos.
fn migrate_v7_spec_options(conn: &Connection) -> rusqlite::Result<()> {
    let has: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='spec_options'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if has == 0 {
        conn.execute_batch(
            "CREATE TABLE spec_options (
                 id      INTEGER PRIMARY KEY,
                 kind    TEXT NOT NULL,
                 value   TEXT NOT NULL,
                 UNIQUE(kind, value)
             );
             INSERT INTO spec_options (kind, value) VALUES
                 ('socket', 'AM4'), ('socket', 'AM5'),
                 ('socket', 'LGA1700'), ('socket', 'LGA1851'),
                 ('socket', 'LGA1200'), ('socket', 'LGA1151'),
                 ('ddr', 'DDR3'), ('ddr', 'DDR4'), ('ddr', 'DDR5'),
                 ('form_factor', 'ATX'), ('form_factor', 'MICRO ATX'),
                 ('form_factor', 'MINI ITX'),
                 ('ram_form', 'DIMM'), ('ram_form', 'SODIMM');",
        )?;
    }
    Ok(())
}

fn migrate_v2_sale_notes_nullable(conn: &Connection) -> rusqlite::Result<()> {
    let not_null: i64 = conn
        .query_row(
            "SELECT \"notnull\" FROM pragma_table_info('sale_notes') WHERE name = 'assembly_id'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(1);
    if not_null != 0 {
        conn.execute_batch(
            "BEGIN;
             CREATE TABLE sale_notes_v2 (
                 number          TEXT PRIMARY KEY,
                 quote_number    TEXT,
                 assembly_id     TEXT,
                 created_at      TEXT NOT NULL,
                 lines           TEXT NOT NULL DEFAULT '[]'
             );
             INSERT INTO sale_notes_v2
                 SELECT number, quote_number, assembly_id, created_at, lines FROM sale_notes;
             DROP TABLE sale_notes;
             ALTER TABLE sale_notes_v2 RENAME TO sale_notes;
             COMMIT;",
        )?;
    }
    Ok(())
}

fn migrate_v3_based_on(conn: &Connection) -> rusqlite::Result<()> {
    let has: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('assemblies') WHERE name = 'based_on'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if has == 0 {
        conn.execute_batch("ALTER TABLE assemblies ADD COLUMN based_on TEXT;")?;
    }
    let _ = conn.execute_batch(
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_assemblies_quote_number_unique
         ON assemblies(quote_number) WHERE quote_number IS NOT NULL;",
    );
    Ok(())
}

fn migrate_v4_offers(conn: &Connection) -> rusqlite::Result<()> {
    let has_offers: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='product_offers'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if has_offers == 0 {
        conn.execute_batch(
            "BEGIN;
             CREATE TABLE products_v4 (
                 id              TEXT PRIMARY KEY,
                 sku             TEXT NOT NULL UNIQUE,
                 barcode         TEXT,
                 description     TEXT NOT NULL,
                 brand           TEXT NOT NULL,
                 department      TEXT NOT NULL,
                 kind            TEXT NOT NULL,
                 condition       TEXT NOT NULL,
                 specs           TEXT NOT NULL DEFAULT '{}',
                 updated_at      TEXT NOT NULL DEFAULT (datetime('now'))
             );
             INSERT INTO products_v4 (id, sku, barcode, description, brand,
                 department, kind, condition, specs, updated_at)
                 SELECT id, sku, barcode, description, brand, department,
                     kind, condition, specs, updated_at FROM products;
             CREATE TABLE product_offers (
                 sku                 TEXT NOT NULL,
                 supplier            TEXT NOT NULL,
                 barcode             TEXT,
                 price_amount        TEXT NOT NULL,
                 price_currency      TEXT NOT NULL,
                 on_promotion        INTEGER NOT NULL DEFAULT 0,
                 stock_json          TEXT NOT NULL DEFAULT '{}',
                 stock_ensamble      INTEGER NOT NULL DEFAULT 0,
                 stock_individual    INTEGER NOT NULL DEFAULT 0,
                 cd_only             INTEGER NOT NULL DEFAULT 0,
                 updated_at          TEXT NOT NULL DEFAULT (datetime('now')),
                 PRIMARY KEY (sku, supplier)
             );
             INSERT INTO product_offers (sku, supplier, barcode, price_amount,
                 price_currency, on_promotion, stock_json, stock_ensamble,
                 stock_individual, cd_only)
             SELECT sku,
                 CASE WHEN source = 'manual' THEN 'manual' ELSE 'arroba' END,
                 barcode, price_amount, price_currency, on_promotion, stock,
                 CASE WHEN source = 'manual' THEN 0
                      ELSE COALESCE(json_extract(stock, '$.a_cen'), 0)
                         + COALESCE(json_extract(stock, '$.ave_2'), 0)
                         + COALESCE(json_extract(stock, '$.cedis'), 0) END,
                 CASE WHEN source = 'manual' THEN 0
                      ELSE COALESCE(json_extract(stock, '$.a_cen'), 0)
                         + COALESCE(json_extract(stock, '$.ave_2'), 0)
                         + COALESCE(json_extract(stock, '$.cedis'), 0) END,
                 0
             FROM products;
             DROP TABLE products;
             ALTER TABLE products_v4 RENAME TO products;
             COMMIT;",
        )?;
    }
    Ok(())
}

/// v5: normalización a 3FN/BCNF. Catálogos en SQL; los JSON de slots y
/// líneas de nota se extraen en Rust.
fn migrate_v5_normalized(conn: &Connection) -> rusqlite::Result<()> {
    let has_brands: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='brands'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if has_brands > 0 {
        return Ok(()); // ya migrado
    }

    conn.execute_batch(
        "BEGIN;
         CREATE TABLE suppliers (id TEXT PRIMARY KEY, name TEXT NOT NULL);
         INSERT INTO suppliers (id, name) VALUES
            ('arroba', 'Arroba (proveedor actual)'),
            ('cva', 'CVA'),
            ('pch', 'PCH'),
            ('manual', 'Captura manual');

         CREATE TABLE brands (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE);
         CREATE TABLE departments (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE);
         INSERT INTO brands (name) SELECT DISTINCT brand FROM products ORDER BY brand;
         INSERT INTO departments (name) SELECT DISTINCT department FROM products ORDER BY department;

         CREATE TABLE warehouses (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE);
         INSERT INTO warehouses (name) VALUES
            ('a_cen'), ('ave_2'), ('cedis'), ('cmal'), ('gdl'), ('disp'), ('disp_cd');

         CREATE TABLE products_v5 (
             id              TEXT PRIMARY KEY,
             sku             TEXT NOT NULL UNIQUE,
             barcode         TEXT,
             description     TEXT NOT NULL,
             brand_id        INTEGER NOT NULL REFERENCES brands(id),
             department_id   INTEGER NOT NULL REFERENCES departments(id),
             kind            TEXT NOT NULL,
             condition       TEXT NOT NULL,
             specs           TEXT NOT NULL DEFAULT '{}',
             updated_at      TEXT NOT NULL DEFAULT (datetime('now'))
         );
         INSERT INTO products_v5 (id, sku, barcode, description, brand_id,
             department_id, kind, condition, specs, updated_at)
         SELECT p.id, p.sku, p.barcode, p.description, b.id, d.id,
             p.kind, p.condition, p.specs, p.updated_at
         FROM products p
         JOIN brands b ON b.name = p.brand
         JOIN departments d ON d.name = p.department;

         CREATE TABLE product_offers_v5 (
             sku                 TEXT NOT NULL REFERENCES products_v5(sku) ON DELETE CASCADE,
             supplier            TEXT NOT NULL REFERENCES suppliers(id),
             barcode             TEXT,
             price_amount        TEXT NOT NULL,
             price_currency      TEXT NOT NULL,
             on_promotion        INTEGER NOT NULL DEFAULT 0,
             cd_only             INTEGER NOT NULL DEFAULT 0,
             updated_at          TEXT NOT NULL DEFAULT (datetime('now')),
             PRIMARY KEY (sku, supplier)
         );
         INSERT INTO product_offers_v5 (sku, supplier, barcode, price_amount,
             price_currency, on_promotion, cd_only)
         SELECT sku, supplier, barcode, price_amount, price_currency, on_promotion, cd_only
         FROM product_offers;

         CREATE TABLE offer_stock (
             sku             TEXT NOT NULL,
             supplier        TEXT NOT NULL,
             warehouse_id    INTEGER NOT NULL REFERENCES warehouses(id),
             quantity        INTEGER NOT NULL DEFAULT 0,
             PRIMARY KEY (sku, supplier, warehouse_id),
             FOREIGN KEY (sku, supplier) REFERENCES product_offers_v5(sku, supplier) ON DELETE CASCADE
         );
         INSERT INTO offer_stock (sku, supplier, warehouse_id, quantity)
         SELECT o.sku, o.supplier, w.id, COALESCE(json_extract(o.stock_json, '$.' || w.name), 0)
         FROM product_offers o
         JOIN warehouses w ON w.name IN ('a_cen', 'ave_2', 'cedis', 'cmal', 'gdl')
         WHERE o.supplier IN ('arroba', 'manual')
           AND COALESCE(json_extract(o.stock_json, '$.' || w.name), 0) > 0;
         INSERT INTO offer_stock (sku, supplier, warehouse_id, quantity)
         SELECT sku, 'cva', (SELECT id FROM warehouses WHERE name = 'disp'), stock_ensamble
         FROM product_offers WHERE supplier = 'cva' AND stock_ensamble > 0;
         INSERT INTO offer_stock (sku, supplier, warehouse_id, quantity)
         SELECT sku, 'cva', (SELECT id FROM warehouses WHERE name = 'disp_cd'),
             stock_individual - stock_ensamble
         FROM product_offers WHERE supplier = 'cva' AND stock_individual > stock_ensamble;

         CREATE TABLE assemblies_v5 (
             id              TEXT PRIMARY KEY,
             name            TEXT NOT NULL,
             created_at      TEXT NOT NULL,
             updated_at      TEXT NOT NULL,
             confirmed_at    TEXT,
             quote_type      TEXT NOT NULL DEFAULT 'personalizado',
             in_fabrication  INTEGER NOT NULL DEFAULT 0,
             quote_number    TEXT,
             based_on        TEXT
         );
         INSERT INTO assemblies_v5 SELECT id, name, created_at, updated_at,
             confirmed_at, quote_type, in_fabrication, quote_number, based_on
         FROM assemblies;
         CREATE TABLE assembly_items (
             assembly_id     TEXT NOT NULL,
             slot            TEXT NOT NULL,
             component_id    TEXT NOT NULL,
             quantity        INTEGER NOT NULL DEFAULT 1,
             supplier        TEXT,
             PRIMARY KEY (assembly_id, slot, component_id)
         );
         CREATE TABLE sale_note_lines (
             note_number     TEXT NOT NULL,
             line_no         INTEGER NOT NULL,
             component_id    TEXT,
             sku             TEXT NOT NULL,
             description     TEXT NOT NULL,
             kind            TEXT NOT NULL,
             serial          TEXT NOT NULL DEFAULT '',
             price_amount    TEXT NOT NULL,
             PRIMARY KEY (note_number, line_no)
         );
         COMMIT;",
    )?;

    // Partidas de ensamble desde el JSON de slots (estructuras anidadas).
    {
        let mut stmt = conn.prepare("SELECT id, slots FROM assemblies")?;
        let pairs: Vec<(String, String)> = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        drop(stmt);
        for (id, slots_json) in pairs {
            let slots: BTreeMap<String, Vec<serde_json::Value>> =
                match serde_json::from_str(&slots_json) {
                    Ok(v) => v,
                    Err(_) => continue,
                };
            for (slot, items) in slots {
                for item in items {
                    let component_id = match item.get("component_id").and_then(|v| v.as_str()) {
                        Some(v) => v.to_string(),
                        None => continue,
                    };
                    let quantity = item.get("quantity").and_then(|v| v.as_i64()).unwrap_or(1);
                    let supplier = item.get("supplier").and_then(|v| v.as_str());
                    let _ = conn.execute(
                        "INSERT OR IGNORE INTO assembly_items
                         (assembly_id, slot, component_id, quantity, supplier)
                         VALUES (?1,?2,?3,?4,?5)",
                        params![id, slot, component_id, quantity, supplier],
                    );
                }
            }
        }
    }
    // Renglones de nota de venta desde el JSON (snapshot congelado).
    {
        let mut stmt = conn.prepare("SELECT number, lines FROM sale_notes")?;
        let pairs: Vec<(String, String)> = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        drop(stmt);
        for (number, lines_json) in pairs {
            let lines: Vec<serde_json::Value> = match serde_json::from_str(&lines_json) {
                Ok(v) => v,
                Err(_) => continue,
            };
            for (i, line) in lines.iter().enumerate() {
                let _ = conn.execute(
                    "INSERT OR IGNORE INTO sale_note_lines
                     (note_number, line_no, component_id, sku, description, kind, serial, price_amount)
                     VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
                    params![
                        number,
                        i as i64,
                        line.get("component_id").and_then(|v| v.as_str()),
                        line.get("sku").and_then(|v| v.as_str()).unwrap_or(""),
                        line.get("description").and_then(|v| v.as_str()).unwrap_or(""),
                        line.get("kind").and_then(|v| v.as_str()).unwrap_or(""),
                        line.get("serial").and_then(|v| v.as_str()).unwrap_or(""),
                        line.get("price").and_then(|v| v.as_str()).unwrap_or("0"),
                    ],
                );
            }
        }
    }

    // Swap final: tablas normalizadas toman el nombre oficial.
    conn.execute_batch(
        "BEGIN;
         DROP TABLE product_offers;
         DROP TABLE products;
         ALTER TABLE products_v5 RENAME TO products;
         ALTER TABLE product_offers_v5 RENAME TO product_offers;
         DROP TABLE assemblies;
         ALTER TABLE assemblies_v5 RENAME TO assemblies;
         ALTER TABLE sale_notes RENAME TO sale_notes_old;
         CREATE TABLE sale_notes (
             number          TEXT PRIMARY KEY,
             quote_number    TEXT,
             assembly_id     TEXT,
             created_at      TEXT NOT NULL
         );
         INSERT INTO sale_notes (number, quote_number, assembly_id, created_at)
             SELECT number, quote_number, assembly_id, created_at FROM sale_notes_old;
         DROP TABLE sale_notes_old;
         COMMIT;",
    )?;
    Ok(())
}

/// v6: marcado de títulos normalizados con IA. Los productos nuevos nacen
/// 'raw'; el flujo de IA los marca 'ai', y upsert_master los devuelve a
/// 'raw' si el proveedor cambia la descripción después de normalizar.
fn migrate_v6_title_source(conn: &Connection) -> rusqlite::Result<()> {
    let has: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('products') WHERE name = 'title_source'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if has == 0 {
        conn.execute_batch(
            "ALTER TABLE products ADD COLUMN title_source TEXT NOT NULL DEFAULT 'raw';",
        )?;
    }
    Ok(())
}

// ---------------------------------------------------------------------
// Catálogos (marcas, departamentos, proveedores, almacenes)
// ---------------------------------------------------------------------

fn catalog_id(conn: &Connection, table: &str, name: &str) -> rusqlite::Result<i64> {
    // prepare_cached: en imports masivos se llama miles de veces por tabla;
    // el statement queda cacheado por conexión y se evita re-parsear el SQL.
    let mut ins = conn.prepare_cached(&format!("INSERT OR IGNORE INTO {table} (name) VALUES (?1)"))?;
    ins.execute(params![name])?;
    let mut sel = conn.prepare_cached(&format!("SELECT id FROM {table} WHERE name = ?1"))?;
    sel.query_row(params![name], |r| r.get(0))
}

/// Valores registrados de un atributo normalizado (socket, ddr,
/// form_factor, ram_form).
pub fn list_spec_options(conn: &Connection, kind: &str) -> rusqlite::Result<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT value FROM spec_options WHERE kind = ?1 ORDER BY value",
    )?;
    let rows = stmt.query_map(params![kind], |r| r.get(0))?;
    rows.collect()
}

/// Agrega un valor a un atributo normalizado (idempotente).
pub fn add_spec_option(conn: &Connection, kind: &str, value: &str) -> rusqlite::Result<bool> {
    let mut stmt = conn.prepare_cached(
        "INSERT OR IGNORE INTO spec_options (kind, value) VALUES (?1, ?2)",
    )?;
    let n = stmt.execute(params![kind, value])?;
    Ok(n > 0)
}

/// Registra automaticamente los valores de specs normalizadas que traiga
/// un producto importado (para que los selects siempre esten completos).
fn register_spec_values(conn: &Connection, specs: &Specs) {
    let pairs = [
        ("socket", specs.socket.as_deref()),
        ("ddr", specs.ddr.as_deref()),
        ("form_factor", specs.form_factor.as_deref()),
        ("ram_form", specs.ram_form.as_deref()),
    ];
    for (kind, value) in pairs {
        if let Some(v) = value {
            if !v.trim().is_empty() {
                let _ = add_spec_option(conn, kind, v.trim());
            }
        }
    }
}

/// Agrega una marca al catálogo (idempotente).
pub fn add_brand(conn: &Connection, name: &str) -> rusqlite::Result<()> {
    catalog_id(conn, "brands", name)?;
    Ok(())
}

/// Lista de marcas para filtros de la interfaz.
pub fn list_brands(conn: &Connection) -> rusqlite::Result<Vec<String>> {
    let mut stmt = conn.prepare("SELECT name FROM brands ORDER BY name")?;
    let rows = stmt.query_map([], |r| r.get(0))?;
    rows.collect()
}

/// Lista de departamentos para filtros de la interfaz.
pub fn list_departments(conn: &Connection) -> rusqlite::Result<Vec<String>> {
    let mut stmt = conn.prepare("SELECT name FROM departments ORDER BY name")?;
    let rows = stmt.query_map([], |r| r.get(0))?;
    rows.collect()
}

// ---------------------------------------------------------------------
// Productos: maestro + ofertas
// ---------------------------------------------------------------------

/// Inserta o actualiza el MAESTRO de un SKU (datos intrínsecos). La marca y
/// el departamento se resuelven contra sus tablas catálogo. El `id` se
/// conserva si el SKU ya existía.
///
/// `update_details=false` respeta la descripción y la marca existentes
/// (importaciones de otros proveedores). `clasifica=false` respeta lo que la
/// lista clasificó —tipo, especificaciones, departamento y subcategoría—:
/// arroba no clasifica un SKU que ya tiene oferta de CVA, y un título
/// normalizado con IA no clasifica. Si el proveedor cambia la descripción de
/// un título ya normalizado con IA, el marcado vuelve a 'raw' para que la IA
/// lo revise de nuevo.
pub fn upsert_master(
    conn: &Connection,
    c: &Component,
    update_details: bool,
    clasifica: bool,
) -> rusqlite::Result<()> {
    let brand_id = catalog_id(conn, "brands", &c.brand)?;
    let dept_id = catalog_id(conn, "departments", &c.department)?;
    let specs = serde_json::to_string(&c.specs).unwrap_or_else(|_| "{}".into());
    register_spec_values(conn, &c.specs);
    // Sin clasificar se guarda la subcategoría propia del tipo.
    let subcategory = if c.subcategory == Subcategory::Unclassified {
        Subcategory::fallback_for(c.kind, &c.specs)
    } else {
        c.subcategory
    };
    let mut stmt = conn.prepare_cached(
        "INSERT INTO products (id, sku, barcode, description, brand_id, department_id,
             kind, condition, specs, subcategory, title_source, updated_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?12,'raw', datetime('now'))
         ON CONFLICT(sku) DO UPDATE SET
            barcode        = COALESCE(excluded.barcode, products.barcode),
            description    = CASE WHEN ?10 THEN excluded.description ELSE products.description END,
            brand_id       = CASE WHEN ?10 THEN excluded.brand_id ELSE products.brand_id END,
            department_id  = CASE WHEN ?11 THEN excluded.department_id ELSE products.department_id END,
            kind           = CASE WHEN ?11 THEN excluded.kind ELSE products.kind END,
            specs          = CASE WHEN ?11 AND excluded.specs != '{}' THEN excluded.specs ELSE products.specs END,
            subcategory    = CASE WHEN ?11 THEN excluded.subcategory ELSE products.subcategory END,
            title_source   = CASE WHEN ?10 AND excluded.description != products.description
                                  THEN 'raw' ELSE products.title_source END,
            updated_at     = datetime('now')",
    )?;
    stmt.execute(params![
        c.id.to_string(),
        c.sku,
        c.barcode,
        c.description,
        brand_id,
        dept_id,
        serde_json::to_value(c.kind).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default(),
        serde_json::to_value(c.condition).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default(),
        specs,
        update_details,
        clasifica,
        subcategory.code(),
    ])?;
    Ok(())
}

/// ¿El SKU ya tiene oferta de ese proveedor? Decide quién clasifica: arroba
/// solo clasifica un SKU que CVA no tiene.
pub fn has_offer_of(conn: &Connection, sku: &str, supplier: &str) -> rusqlite::Result<bool> {
    match conn.query_row(
        "SELECT 1 FROM product_offers WHERE sku = ?1 AND supplier = ?2",
        params![sku, supplier],
        |_| Ok(()),
    ) {
        Ok(()) => Ok(true),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(false),
        Err(e) => Err(e),
    }
}

/// ¿La cotización de ensamble ya tiene nota de venta emitida? Las que
/// tienen nota no se pueden borrar.
pub fn has_sale_note_for_assembly(conn: &Connection, id: &str) -> rusqlite::Result<bool> {
    match conn.query_row(
        "SELECT 1 FROM sale_notes WHERE assembly_id = ?1",
        params![id],
        |_| Ok(()),
    ) {
        Ok(()) => Ok(true),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(false),
        Err(e) => Err(e),
    }
}

/// Archiva (o restaura) muchas cotizaciones de ensamble en UNA transacción:
/// `at` es la fecha RFC 3339 de archivado, o NULL para restaurar.
pub fn archive_many(conn: &mut Connection, ids: &[String], at: Option<&str>) -> rusqlite::Result<usize> {
    let tx = conn.unchecked_transaction()?;
    let mut up = tx.prepare_cached("UPDATE assemblies SET archived_at = ?1 WHERE id = ?2")?;
    let mut n = 0usize;
    for id in ids {
        n += up.execute(params![at, id])?;
    }
    drop(up);
    tx.commit()?;
    Ok(n)
}

/// Inserta o actualiza la OFERTA de un proveedor para un SKU, con su
/// desglose de existencias por almacén (3FN). Clave de conflicto:
/// (sku, supplier).
pub fn upsert_offer(conn: &Connection, c: &Component) -> rusqlite::Result<()> {
    // La clave propia del proveedor viaja en la oferta del componente.
    let supplier_key = c
        .offers
        .iter()
        .find(|o| o.supplier == c.supplier)
        .and_then(|o| o.supplier_key.clone());
    let mut up = conn.prepare_cached(
        "INSERT INTO product_offers (sku, supplier, barcode, price_amount, price_currency,
            on_promotion, cd_only, supplier_key, updated_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8, datetime('now'))
         ON CONFLICT(sku, supplier) DO UPDATE SET
            barcode         = excluded.barcode,
            price_amount    = excluded.price_amount,
            price_currency  = excluded.price_currency,
            on_promotion    = excluded.on_promotion,
            cd_only         = excluded.cd_only,
            supplier_key    = excluded.supplier_key,
            updated_at      = datetime('now')",
    )?;
    up.execute(params![
        c.sku,
        c.supplier,
        c.barcode,
        c.price.amount.to_string(),
        serde_json::to_value(c.price.currency).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default(),
        c.on_promotion as i64,
        c.cd_only_best as i64,
        supplier_key,
    ])?;
    let mut del = conn.prepare_cached(
        "DELETE FROM offer_stock WHERE sku = ?1 AND supplier = ?2",
    )?;
    del.execute(params![c.sku, c.supplier])?;
    let mut ins = conn.prepare_cached(
        "INSERT INTO offer_stock (sku, supplier, warehouse_id, quantity)
         VALUES (?1,?2,?3,?4)",
    )?;
    for (warehouse, qty) in &c.offer_stocks {
        if *qty == 0 {
            continue;
        }
        let wid: i64 = catalog_id(conn, "warehouses", warehouse)?;
        ins.execute(params![c.sku, c.supplier, wid, *qty as i64])?;
    }
    Ok(())
}

pub fn delete_product(conn: &Connection, id: &str) -> rusqlite::Result<usize> {
    let sku: Option<String> = conn
        .query_row("SELECT sku FROM products WHERE id = ?1", params![id], |r| r.get(0))
        .ok();
    let mut n = conn.execute("DELETE FROM products WHERE id = ?1", params![id])?;
    if let Some(sku) = sku {
        n += conn.execute("DELETE FROM offer_stock WHERE sku = ?1", params![sku])?;
        n += conn.execute("DELETE FROM product_offers WHERE sku = ?1", params![sku])?;
    }
    Ok(n)
}

/// Carga el catálogo completo: maestro + ofertas (con existencias por
/// almacén) agrupados por SKU. Cada `Component` representa la MEJOR oferta
/// (menor precio CONVERTIDO A PESOS con el tipo de cambio dado, con
/// disponibilidad individual) y trae el desglose.
pub fn load_products(conn: &Connection, rate: &ExchangeRate) -> rusqlite::Result<Vec<Component>> {
    load_products_filtered(conn, rate, None)
}

/// Cuerpo de `load_products` con un filtro opcional por SKU: las tres
/// consultas (maestros, ofertas, overrides) se limitan al SKU pedido, así
/// `find_by_sku` responde con una consulta puntual en vez de reconstruir
/// todo el catálogo.
fn load_products_filtered(
    conn: &Connection,
    rate: &ExchangeRate,
    only_sku: Option<&str>,
) -> rusqlite::Result<Vec<Component>> {
    // Cláusula WHERE por consulta: los alias difieren entre ellas.
    let filtro_overrides = only_sku.map(|_| " WHERE sku = ?1").unwrap_or("");
    let filtro_maestro = only_sku.map(|_| " WHERE p.sku = ?1").unwrap_or("");
    let filtro_ofertas = only_sku.map(|_| " WHERE o.sku = ?1").unwrap_or("");
    let params_sku: Vec<&str> = only_sku.into_iter().collect();
    struct MasterRow {
        id: uuid::Uuid,
        barcode: Option<String>,
        description: String,
        brand: String,
        department: String,
        kind: ComponentKind,
        condition: Condition,
        specs: Specs,
        overrides: Overrides,
        /// Código guardado en la columna; vacío si nunca se clasificó.
        subcategory: Option<String>,
    }
    struct OfferRow {
        supplier: String,
        barcode: Option<String>,
        price: Money,
        on_promotion: bool,
        stocks: BTreeMap<String, u32>,
        stock_ensamble: u32,
        stock_individual: u32,
        cd_only: bool,
        price_overridden: bool,
        stock_overridden: bool,
        list_price: Option<Money>,
        list_stock: Option<u32>,
        supplier_key: Option<String>,
        /// Etiqueta fija cuando un override de existencia la reemplaza.
        stock_label_override: Option<String>,
    }

    let mut masters: BTreeMap<String, MasterRow> = BTreeMap::new();
    let mut offers_by_sku: BTreeMap<String, Vec<OfferRow>> = BTreeMap::new();

    // Correcciones manuales de ofertas (v9): precio/existencia que la
    // importación no debe pisar. Se cargan de una vez y se aplican después
    // de las reglas por proveedor, ANTES de elegir la mejor oferta.
    struct OfferOverride {
        price: Option<Money>,
        stock: Option<u32>,
    }
    let mut offer_overrides: BTreeMap<(String, String), OfferOverride> = BTreeMap::new();
    {
        let mut stmt = conn.prepare(&format!(
            "SELECT sku, supplier, price_amount, price_currency, stock FROM offer_overrides{filtro_overrides}"
        ))?;
        let rows = stmt.query_map(rusqlite::params_from_iter(&params_sku), |row| {
            let sku: String = row.get("sku")?;
            let supplier: String = row.get("supplier")?;
            let price = match row.get::<_, Option<String>>("price_amount")? {
                Some(amount) => {
                    let currency: Option<String> = row.get("price_currency")?;
                    let currency = currency
                        .and_then(|c| {
                            serde_json::from_value(serde_json::Value::String(c)).ok()
                        })
                        .unwrap_or(Currency::Mxp);
                    rust_decimal::Decimal::from_str_exact(&amount)
                        .ok()
                        .map(|amount| Money::new(amount, currency))
                }
                None => None,
            };
            let stock: Option<u32> = row
                .get::<_, Option<i64>>("stock")?
                .and_then(|s| u32::try_from(s.max(0)).ok());
            offer_overrides.insert(
                (sku, supplier),
                OfferOverride { price, stock },
            );
            Ok(())
        })?;
        rows.collect::<rusqlite::Result<()>>()?;
        drop(stmt);
    }

    let mut stmt = conn.prepare(&format!(
        "SELECT p.id, p.sku, p.barcode, p.description,
                b.name AS brand_name, d.name AS department_name,
                p.kind, p.condition, p.specs, p.overrides, p.subcategory
         FROM products p
         JOIN brands b ON b.id = p.brand_id
         JOIN departments d ON d.id = p.department_id{filtro_maestro}
         ORDER BY p.sku"
    ))?;
    let rows = stmt.query_map(rusqlite::params_from_iter(&params_sku), |row| {
        let sku: String = row.get("sku")?;
        let kind_s: String = row.get("kind")?;
        let condition_s: String = row.get("condition")?;
        let specs_s: String = row.get("specs")?;
        let overrides_s: String = row.get("overrides")?;
        masters.insert(
            sku,
            MasterRow {
                id: uuid::Uuid::parse_str(&row.get::<_, String>("id")?).unwrap_or_default(),
                barcode: row.get("barcode")?,
                description: row.get("description")?,
                brand: row.get("brand_name")?,
                department: row.get("department_name")?,
                kind: serde_json::from_value(serde_json::Value::String(kind_s))
                    .unwrap_or(ComponentKind::Other),
                condition: serde_json::from_value(serde_json::Value::String(condition_s))
                    .unwrap_or(Condition::Nuevo),
                specs: serde_json::from_str(&specs_s).unwrap_or_default(),
                overrides: serde_json::from_str(&overrides_s).unwrap_or_default(),
                subcategory: row.get("subcategory")?,
            },
        );
        Ok(())
    })?;
    rows.collect::<rusqlite::Result<()>>()?;
    drop(stmt);

    let mut stmt = conn.prepare(&format!(
        "SELECT o.sku, o.supplier, o.barcode, o.price_amount, o.price_currency,
                o.on_promotion, o.cd_only, o.supplier_key, w.name, os.quantity
         FROM product_offers o
         LEFT JOIN offer_stock os ON os.sku = o.sku AND os.supplier = o.supplier
         LEFT JOIN warehouses w ON w.id = os.warehouse_id{filtro_ofertas}
         ORDER BY o.sku, o.supplier"
    ))?;
    let rows = stmt.query_map(rusqlite::params_from_iter(&params_sku), |row| {
        let sku: String = row.get("sku")?;
        let currency_s: String = row.get("price_currency")?;
        let entry = offers_by_sku.entry(sku).or_default();
        let supplier: String = row.get("supplier")?;
        if entry
            .last()
            .map(|last| last.supplier != supplier)
            .unwrap_or(true)
        {
            entry.push(OfferRow {
                supplier: supplier.clone(),
                barcode: row.get("barcode")?,
                price: Money::new(
                    rust_decimal::Decimal::from_str_exact(&row.get::<_, String>("price_amount")?)
                        .unwrap_or_default(),
                    serde_json::from_value(serde_json::Value::String(currency_s))
                        .unwrap_or(Currency::Mxp),
                ),
                on_promotion: row.get::<_, i64>("on_promotion")? != 0,
                stocks: BTreeMap::new(),
                stock_ensamble: 0,
                stock_individual: 0,
                cd_only: row.get::<_, i64>("cd_only")? != 0,
                price_overridden: false,
                stock_overridden: false,
                list_price: None,
                list_stock: None,
                supplier_key: row.get("supplier_key")?,
                stock_label_override: None,
            });
        }
        let warehouse: Option<String> = row.get("name")?;
        let qty: Option<i64> = row.get("quantity")?;
        if let (Some(warehouse), Some(qty)) = (warehouse, qty) {
            if let Some(last) = entry.last_mut() {
                last.stocks.insert(warehouse, qty.max(0) as u32);
            }
        }
        Ok(())
    })?;
    rows.collect::<rusqlite::Result<()>>()?;
    drop(stmt);

    let mut out = Vec::new();
    for (sku, master) in masters {
        let mut offers = offers_by_sku.remove(&sku).unwrap_or_default();
        for o in &mut offers {
            // Reglas por proveedor sobre el desglose de almacenes
            match o.supplier.as_str() {
                "cva" => {
                    // Una sola regla para las dos vías: ensamble = Disp +
                    // Retail CDMX + CD México; venta individual = todos los
                    // almacenes. Una oferta del Excel solo trae `disp` y
                    // `disp_cd`, así que da lo mismo que siempre.
                    o.stock_ensamble = o.stocks.get("disp").copied().unwrap_or(0)
                        + o.stocks.get("retail_cdmx").copied().unwrap_or(0)
                        + o.stocks.get("cdm_mexico").copied().unwrap_or(0);
                    o.stock_individual = o.stocks.values().sum();
                }
                "arroba" => {
                    let s: u32 = ["a_cen", "ave_2", "cedis"]
                        .iter()
                        .filter_map(|w| o.stocks.get(*w).copied())
                        .sum();
                    o.stock_ensamble = s;
                    o.stock_individual = s;
                }
                // PCH / manual: existencia capturada a mano (almacén
                // '<proveedor>_existencia'). No se valida por sistema: al
                // usarla en fabricación se pide verificar existencia
                // manualmente.
                "pch" | "manual" => {
                    let key = format!("{}_existencia", o.supplier);
                    let s = o.stocks.get(&key).copied().unwrap_or(0);
                    o.stock_ensamble = s;
                    o.stock_individual = s;
                }
                _ => {
                    o.stock_ensamble = 0;
                    o.stock_individual = 0;
                }
            }
            // Corrección manual (v9): gana sobre lo importado. Los valores
            // de lista se conservan en la oferta para poder revertir.
            if let Some(ov) = offer_overrides.get(&(sku.clone(), o.supplier.clone())) {
                let list_price = o.price.clone();
                let list_stock = o.stock_ensamble;
                if let Some(price) = &ov.price {
                    o.price = price.clone();
                }
                if let Some(st) = ov.stock {
                    o.stock_ensamble = st;
                    o.stock_individual = st;
                    if st > 0 {
                        // El usuario afirmó existencia real: deja de ser
                        // "solo CD" para efectos de ensambles.
                        o.cd_only = false;
                    }
                    o.stock_label_override = Some(format!("Editado a mano: {st}"));
                }
                o.price_overridden = ov.price.is_some();
                o.stock_overridden = ov.stock.is_some();
                if o.price_overridden {
                    o.list_price = Some(list_price);
                }
                if o.stock_overridden {
                    o.list_stock = Some(list_stock);
                }
            }
        }

        // La mejor oferta es la más barata EN PESOS (una oferta en USD
        // crudo menor no gana si convertida queda más cara); desempate por
        // proveedor mantiene `arroba` antes que `cva`.
        let best = offers
            .iter()
            .filter(|o| o.stock_individual > 0)
            .min_by_key(|o| (o.price.to_mxp(rate).amount, o.supplier.clone()))
            .or_else(|| {
                offers
                    .iter()
                    .min_by_key(|o| (o.price.to_mxp(rate).amount, o.supplier.clone()))
            });

        let (price, on_promotion, supplier, cd_only_best, offer_stocks) = match best {
            Some(o) => (
                o.price.clone(),
                o.on_promotion,
                o.supplier.clone(),
                o.cd_only && o.stock_individual > 0,
                o.stocks.clone(),
            ),
            None => (
                Money::mxp(rust_decimal::Decimal::ZERO),
                false,
                String::new(),
                false,
                BTreeMap::new(),
            ),
        };

        let effective_kind = master.overrides.kind.unwrap_or(master.kind);
        let effective_specs = master.overrides.apply_specs(&master.specs);
        // Subcategoría efectiva: la corregida a mano; si no, la guardada; y
        // si nunca se clasificó (vacía o código desconocido), la de su tipo.
        let subcategory = master
            .overrides
            .subcategory
            .or_else(|| master.subcategory.as_deref().and_then(Subcategory::from_code))
            .unwrap_or_else(|| Subcategory::fallback_for(effective_kind, &effective_specs));
        out.push(Component {
            id: master.id,
            sku,
            barcode: master.barcode.or_else(|| best.and_then(|o| o.barcode.clone())),
            description: master.description,
            brand: master.brand,
            department: master.department,
            kind: effective_kind,
            subcategory,
            condition: master.condition,
            price,
            on_promotion,
            offer_stocks,
            source: if offers.len() == 1 && offers[0].supplier == "manual" {
                ComponentSource::Manual
            } else {
                ComponentSource::Lista
            },
            specs: effective_specs,
            supplier,
            stock_ensamble_total: offers.iter().map(|o| o.stock_ensamble).sum(),
            stock_individual_total: offers.iter().map(|o| o.stock_individual).sum(),
            cd_only_best,
            offers: offers
                .iter()
                .map(|o| Offer {
                    supplier: o.supplier.clone(),
                    price: o.price.clone(),
                    on_promotion: o.on_promotion,
                    stock_label: o
                        .stock_label_override
                        .clone()
                        .unwrap_or_else(|| stock_label(&o.supplier, &o.stocks)),
                    stocks: o.stocks.clone(),
                    stock_ensamble: o.stock_ensamble,
                    stock_individual: o.stock_individual,
                    cd_only: o.cd_only,
                    price_overridden: o.price_overridden,
                    stock_overridden: o.stock_overridden,
                    list_price: o.list_price.clone(),
                    list_stock: o.list_stock,
                    supplier_key: o.supplier_key.clone(),
                })
                .collect(),
            overrides: master.overrides,
            list_kind: master.kind,
            list_specs: master.specs,
        });
    }
    Ok(out)
}

/// Etiqueta legible del desglose de una oferta, según sus almacenes.
fn stock_label(supplier: &str, stocks: &BTreeMap<String, u32>) -> String {
    match supplier {
        "cva" => {
            // Una sola etiqueta para las dos vías (Excel y feed): los cuatro
            // almacenes propios y, si las hay, cuántas sucursales más suman.
            let otras = stocks
                .keys()
                .filter(|k| !matches!(k.as_str(), "disp" | "disp_cd" | "cdm_mexico" | "retail_cdmx"))
                .count();
            let mut s = format!(
                "Disp {} · Disp CD {} · CDM {} · Retail CDMX {}",
                stocks.get("disp").copied().unwrap_or(0),
                stocks.get("disp_cd").copied().unwrap_or(0),
                stocks.get("cdm_mexico").copied().unwrap_or(0),
                stocks.get("retail_cdmx").copied().unwrap_or(0)
            );
            if otras > 0 {
                s.push_str(&format!(" (+{otras} suc.)"));
            }
            s
        }
        "arroba" => format!(
            "CEN {} · AVE-2 {} · CEDIS {}",
            stocks.get("a_cen").copied().unwrap_or(0),
            stocks.get("ave_2").copied().unwrap_or(0),
            stocks.get("cedis").copied().unwrap_or(0)
        ),
        "pch" | "manual" => format!(
            "Existencia {}",
            stocks
                .get(&format!("{supplier}_existencia"))
                .copied()
                .unwrap_or(0)
        ),
        _ => String::new(),
    }
}

/// Promoción vigente reportada por el feed de CVA (referencia; el precio
/// efectivo ya vive en `product_offers.price_amount`).
#[derive(Debug, Clone, Default)]
pub struct OfferPromoRow {
    pub clave: Option<String>,
    pub descripcion: Option<String>,
    pub vencimiento: Option<String>,
    pub precio_descuento: Option<String>,
    pub moneda: Option<String>,
    pub disponible: Option<i64>,
}

/// Corrección manual de precio/existencia de UNA oferta de lista (v9).
/// Solo se guardan las partes que cambiaron (`None` conserva lo previo vía
/// COALESCE); la importación de listas nunca toca esta tabla y
/// `load_products` aplica el override encima de lo importado.
pub fn set_offer_override(
    conn: &Connection,
    sku: &str,
    supplier: &str,
    price: Option<&Money>,
    stock: Option<u32>,
) -> rusqlite::Result<()> {
    let (amount, currency) = match price {
        Some(m) => (
            Some(m.amount.to_string()),
            serde_json::to_value(m.currency)
                .ok()
                .and_then(|v| v.as_str().map(str::to_string)),
        ),
        None => (None, None),
    };
    conn.execute(
        "INSERT INTO offer_overrides (sku, supplier, price_amount, price_currency, stock, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, datetime('now'))
         ON CONFLICT(sku, supplier) DO UPDATE SET
            price_amount   = COALESCE(excluded.price_amount, offer_overrides.price_amount),
            price_currency = COALESCE(excluded.price_currency, offer_overrides.price_currency),
            stock          = COALESCE(excluded.stock, offer_overrides.stock),
            updated_at     = datetime('now')",
        params![sku, supplier, amount, currency, stock.map(|s| s as i64)],
    )?;
    Ok(())
}

/// Quita la corrección manual de una oferta: vuelve a mandar el valor de
/// la lista (el que traiga la última importación).
pub fn clear_offer_override(conn: &Connection, sku: &str, supplier: &str) -> rusqlite::Result<()> {
    conn.execute(
        "DELETE FROM offer_overrides WHERE sku = ?1 AND supplier = ?2",
        params![sku, supplier],
    )?;
    Ok(())
}

/// Promoción vigente de una oferta (feed CVA). `None` limpia la fila:
/// un re-import del MISMO proveedor sin promo indica que ya no aplica.
pub fn upsert_offer_promo(
    conn: &Connection,
    sku: &str,
    supplier: &str,
    promo: Option<&OfferPromoRow>,
) -> rusqlite::Result<()> {
    match promo {
        None => {
            conn.execute(
                "DELETE FROM offer_promos WHERE sku = ?1 AND supplier = ?2",
                params![sku, supplier],
            )?;
        }
        Some(p) => {
            conn.execute(
                "INSERT INTO offer_promos (sku, supplier, clave, descripcion, vencimiento,
                        precio_descuento, moneda, disponible, updated_at)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8, datetime('now'))
                 ON CONFLICT(sku, supplier) DO UPDATE SET
                    clave            = excluded.clave,
                    descripcion      = excluded.descripcion,
                    vencimiento      = excluded.vencimiento,
                    precio_descuento = excluded.precio_descuento,
                    moneda           = excluded.moneda,
                    disponible       = excluded.disponible,
                    updated_at       = datetime('now')",
                params![
                    sku,
                    supplier,
                    p.clave,
                    p.descripcion,
                    p.vencimiento,
                    p.precio_descuento,
                    p.moneda,
                    p.disponible
                ],
            )?;
        }
    }
    Ok(())
}

/// Edición manual del maestro desde el catálogo. Descripción, marca y
/// condición se escriben directo. Para `kind`, `subcategory` y `specs`:
/// - si el SKU tiene oferta de lista (`has_list_offer`), `products.kind`,
///   `products.subcategory` y `products.specs` quedan intactos y solo se
///   guardan en `overrides` lo que difiere de lo que trajo la lista, así la
///   próxima importación sigue actualizando lo que NO se corrigió a mano;
/// - si es captura manual/PCH pura, se escriben directo y los overrides se
///   limpian (no hay import del que protegerse).
/// Un título editado a mano se marca `title_source='manual'` para que la IA
/// no lo vuelva a tocar.
#[allow(clippy::too_many_arguments)]
pub fn update_master_manual(
    conn: &Connection,
    id: &str,
    description: &str,
    brand: &str,
    condition: Condition,
    kind: ComponentKind,
    subcategory: Subcategory,
    specs: &Specs,
    has_list_offer: bool,
) -> rusqlite::Result<()> {
    let brand_id = catalog_id(conn, "brands", brand)?;
    register_spec_values(conn, specs);
    let enum_str = |v: serde_json::Result<serde_json::Value>| {
        v.ok()
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_default()
    };
    let condition_s = enum_str(serde_json::to_value(condition));
    let kind_s = enum_str(serde_json::to_value(kind));

    if has_list_offer {
        let (list_kind_s, list_specs_s, list_sub_s): (Option<String>, String, Option<String>) =
            conn.query_row(
                "SELECT kind, specs, subcategory FROM products WHERE id = ?1",
                params![id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?;
        let list_kind = list_kind_s
            .as_deref()
            .and_then(ComponentKind::parse)
            .unwrap_or(ComponentKind::Other);
        let list_specs: Specs = serde_json::from_str(&list_specs_s).unwrap_or_default();
        // Vacía o con un código que ya no existe cuenta como distinta.
        let list_subcategory = list_sub_s.as_deref().and_then(Subcategory::from_code);
        let overrides = Overrides {
            kind: (kind != list_kind).then_some(kind),
            subcategory: (Some(subcategory) != list_subcategory).then_some(subcategory),
            specs: Overrides::diff_specs(&list_specs, specs),
        };
        let overrides_s = serde_json::to_string(&overrides).unwrap_or_else(|_| "{}".into());
        conn.execute(
            "UPDATE products SET
                description  = ?2,
                brand_id     = ?3,
                condition    = ?4,
                overrides    = ?5,
                title_source = CASE WHEN description != ?2 THEN 'manual' ELSE title_source END,
                updated_at   = datetime('now')
             WHERE id = ?1",
            params![id, description, brand_id, condition_s, overrides_s],
        )?;
    } else {
        let specs_s = serde_json::to_string(specs).unwrap_or_else(|_| "{}".into());
        conn.execute(
            "UPDATE products SET
                description  = ?2,
                brand_id     = ?3,
                condition    = ?4,
                kind         = ?5,
                subcategory  = ?7,
                specs        = ?6,
                overrides    = '{}',
                title_source = CASE WHEN description != ?2 THEN 'manual' ELSE title_source END,
                updated_at   = datetime('now')
             WHERE id = ?1",
            params![id, description, brand_id, condition_s, kind_s, specs_s, subcategory.code()],
        )?;
    }
    Ok(())
}

/// Precio y existencia de una oferta capturada a mano ('manual' | 'pch').
/// La existencia vive en el almacén '<proveedor>_existencia'.
pub fn update_offer_manual(
    conn: &Connection,
    sku: &str,
    supplier: &str,
    price: &Money,
    stock: u32,
) -> rusqlite::Result<()> {
    let currency = serde_json::to_value(price.currency)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default();
    conn.execute(
        "INSERT INTO product_offers (sku, supplier, price_amount, price_currency,
            on_promotion, cd_only, updated_at)
         VALUES (?1,?2,?3,?4,0,0, datetime('now'))
         ON CONFLICT(sku, supplier) DO UPDATE SET
            price_amount   = excluded.price_amount,
            price_currency = excluded.price_currency,
            updated_at     = datetime('now')",
        params![sku, supplier, price.amount.to_string(), currency],
    )?;
    conn.execute(
        "DELETE FROM offer_stock WHERE sku = ?1 AND supplier = ?2",
        params![sku, supplier],
    )?;
    if stock > 0 {
        let wid = catalog_id(conn, "warehouses", &format!("{supplier}_existencia"))?;
        conn.execute(
            "INSERT INTO offer_stock (sku, supplier, warehouse_id, quantity)
             VALUES (?1,?2,?3,?4)",
            params![sku, supplier, wid, stock as i64],
        )?;
    }
    Ok(())
}

// ---------------------------------------------------------------------
// Mantenimiento del catálogo
// ---------------------------------------------------------------------

/// Una fusión: el producto de SKU limpio absorbe al de SKU con coma.
#[derive(Debug, Serialize)]
pub struct MergeGroup {
    /// El SKU que queda.
    pub sku: String,
    /// El SKU que se elimina (tenía coma).
    pub sku_duplicado: String,
    pub descripcion: String,
    /// Proveedores cuya oferta pasó al producto conservado.
    pub ofertas_movidas: Vec<String>,
    /// Proveedores que el conservado ya tenía: su oferta del duplicado se descarta.
    pub ofertas_descartadas: Vec<String>,
    /// Los dos traían corrección manual y se conservó la del que queda.
    pub correccion_descartada: bool,
}

/// Un SKU con coma al que se le quitó la coma porque no había gemelo.
#[derive(Debug, Serialize)]
pub struct SkuRename {
    pub sku: String,
    pub sku_anterior: String,
    pub descripcion: String,
}

#[derive(Debug, Serialize)]
pub struct MergeReport {
    pub aplicado: bool,
    /// Ruta de la copia de respaldo; solo al aplicar.
    pub respaldo: Option<String>,
    pub fusiones: Vec<MergeGroup>,
    pub renombres: Vec<SkuRename>,
    /// SKU con coma cuya parte inicial no es un código utilizable: no se tocan.
    pub sin_codigo: usize,
}

#[derive(Debug, Serialize)]
pub struct ReclassifyChange {
    pub sku: String,
    pub descripcion: String,
    pub tipo_antes: ComponentKind,
    pub tipo_despues: ComponentKind,
    pub subcategoria_antes: Subcategory,
    pub subcategoria_despues: Subcategory,
}

#[derive(Debug, Serialize)]
pub struct ReclassifyReport {
    pub aplicado: bool,
    pub respaldo: Option<String>,
    pub total: usize,
    pub cambian_tipo: usize,
    pub cambian_subcategoria: usize,
    pub sin_clasificar: usize,
    /// Con corrección manual de tipo, de subcategoría o de especificaciones:
    /// se respetaron.
    pub con_correccion_manual: usize,
    /// Las primeras 500, para que la interfaz no pinte miles de renglones.
    pub cambios: Vec<ReclassifyChange>,
}

/// Copia de respaldo junto a la base, antes de un cambio masivo:
/// `presupuestos.respaldo-<AAAAMMDD-HHMMSS>.db`. Va fuera de toda transacción.
fn respaldo(conn: &Connection) -> rusqlite::Result<PathBuf> {
    let base = conn.path().ok_or_else(|| {
        rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CANTOPEN),
            Some("La base no está en un archivo: no hay dónde dejar el respaldo".into()),
        )
    })?;
    let base = Path::new(base);
    let sello = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    // Dos respaldos dentro del mismo segundo no se pisan.
    let mut destino = base.with_extension(format!("respaldo-{sello}.db"));
    let mut n = 1;
    while destino.exists() {
        destino = base.with_extension(format!("respaldo-{sello}-{n}.db"));
        n += 1;
    }
    conn.execute("VACUUM INTO ?1", params![destino.to_string_lossy()])?;
    Ok(destino)
}

/// Una columna JSON de correcciones cuenta como vacía si es `{}`.
fn sin_correccion(json: &str) -> bool {
    let t = json.trim();
    t.is_empty() || t == "{}"
}

/// Un producto con coma en el SKU, candidato de la fusión.
struct Candidato {
    id: String,
    sku: String,
    descripcion: String,
    barcode: Option<String>,
    overrides: String,
    /// Sus ofertas, en orden de proveedor.
    proveedores: Vec<String>,
    /// Ofertas con corrección manual de precio o existencia.
    correcciones_de_oferta: HashSet<String>,
}

/// Lo que ya se decidió sobre un SKU limpio en esta corrida. La simulación
/// no escribe en la base, así que lo decidido antes (un renombre que crea el
/// gemelo de un duplicado posterior, una corrección ya copiada) se lleva
/// aquí; al aplicar, la base va al mismo paso.
#[derive(Debug, Clone)]
struct Gemelo {
    id: String,
    descripcion: String,
    barcode: Option<String>,
    overrides: String,
    proveedores: HashSet<String>,
    correcciones_de_oferta: HashSet<String>,
}

/// Ofertas de un SKU (en orden de proveedor) y cuáles tienen corrección
/// manual de precio o existencia.
fn leer_ofertas(conn: &Connection, sku: &str) -> rusqlite::Result<(Vec<String>, HashSet<String>)> {
    let proveedores = conn
        .prepare("SELECT supplier FROM product_offers WHERE sku = ?1 ORDER BY supplier")?
        .query_map(params![sku], |r| r.get(0))?
        .collect::<rusqlite::Result<Vec<String>>>()?;
    let corregidas = conn
        .prepare("SELECT supplier FROM offer_overrides WHERE sku = ?1")?
        .query_map(params![sku], |r| r.get(0))?
        .collect::<rusqlite::Result<HashSet<String>>>()?;
    Ok((proveedores, corregidas))
}

/// Pasa ofertas de un SKU a otro: inserta la oferta con el SKU nuevo, mueve
/// sus hijos (existencias, correcciones y promos) y borra la vieja. Las
/// tablas hijas tienen clave foránea inmediata, así que el orden importa.
/// Con `proveedor` solo se mueve esa oferta; sin él, todas.
fn mover_ofertas(conn: &Connection, viejo: &str, nuevo: &str, proveedor: Option<&str>) -> rusqlite::Result<()> {
    let filtro = if proveedor.is_some() { " AND supplier = ?3" } else { "" };
    // `?1` es el SKU viejo y `?2` el nuevo en todas.
    let ejecutar = |sql: String| -> rusqlite::Result<usize> {
        let mut stmt = conn.prepare(&sql)?;
        match proveedor {
            Some(p) => stmt.execute(params![viejo, nuevo, p]),
            None => stmt.execute(params![viejo, nuevo]),
        }
    };
    ejecutar(format!(
        "INSERT OR IGNORE INTO product_offers (sku, supplier, barcode, price_amount,
             price_currency, on_promotion, cd_only, supplier_key, updated_at)
         SELECT ?2, supplier, barcode, price_amount, price_currency, on_promotion,
             cd_only, supplier_key, updated_at
         FROM product_offers WHERE sku = ?1{filtro}"
    ))?;
    for tabla in ["offer_stock", "offer_overrides", "offer_promos"] {
        ejecutar(format!("UPDATE {tabla} SET sku = ?2 WHERE sku = ?1{filtro}"))?;
    }
    match proveedor {
        Some(p) => conn.execute(
            "DELETE FROM product_offers WHERE sku = ?1 AND supplier = ?2",
            params![viejo, p],
        ),
        None => conn.execute("DELETE FROM product_offers WHERE sku = ?1", params![viejo]),
    }?;
    Ok(())
}

/// Los renglones de cotizaciones y notas de venta pasan del duplicado al
/// conservado. Donde los dos estaban en el mismo renglón, las cantidades se
/// suman (D-11). Ninguna de las tres tablas tiene clave foránea a `products`.
/// Los parámetros van por nombre: el orden en que aparecen no es el de la lista.
fn repuntar_renglones(conn: &Connection, conservado: &str, dup: &str) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE assembly_items SET quantity = quantity + (
             SELECT quantity FROM assembly_items d
             WHERE d.assembly_id = assembly_items.assembly_id AND d.slot = assembly_items.slot
               AND d.component_id = :dup)
         WHERE component_id = :conservado AND EXISTS (
             SELECT 1 FROM assembly_items d
             WHERE d.assembly_id = assembly_items.assembly_id AND d.slot = assembly_items.slot
               AND d.component_id = :dup)",
        named_params! {":conservado": conservado, ":dup": dup},
    )?;
    conn.execute(
        "DELETE FROM assembly_items WHERE component_id = :dup AND (assembly_id, slot) IN (
             SELECT assembly_id, slot FROM assembly_items WHERE component_id = :conservado)",
        named_params! {":conservado": conservado, ":dup": dup},
    )?;
    conn.execute(
        "UPDATE assembly_items SET component_id = :conservado WHERE component_id = :dup",
        named_params! {":conservado": conservado, ":dup": dup},
    )?;
    conn.execute(
        "UPDATE direct_quote_items SET quantity = quantity + (
             SELECT quantity FROM direct_quote_items d
             WHERE d.quote_id = direct_quote_items.quote_id AND d.component_id = :dup)
         WHERE component_id = :conservado AND EXISTS (
             SELECT 1 FROM direct_quote_items d
             WHERE d.quote_id = direct_quote_items.quote_id AND d.component_id = :dup)",
        named_params! {":conservado": conservado, ":dup": dup},
    )?;
    conn.execute(
        "DELETE FROM direct_quote_items WHERE component_id = :dup AND quote_id IN (
             SELECT quote_id FROM direct_quote_items WHERE component_id = :conservado)",
        named_params! {":conservado": conservado, ":dup": dup},
    )?;
    conn.execute(
        "UPDATE direct_quote_items SET component_id = :conservado WHERE component_id = :dup",
        named_params! {":conservado": conservado, ":dup": dup},
    )?;
    conn.execute(
        "UPDATE sale_note_lines SET component_id = :conservado WHERE component_id = :dup",
        named_params! {":conservado": conservado, ":dup": dup},
    )?;
    Ok(())
}

fn fusionar(conn: &Connection, aplicar: bool) -> rusqlite::Result<MergeReport> {
    let mut reporte = MergeReport {
        aplicado: aplicar,
        respaldo: None,
        fusiones: Vec::new(),
        renombres: Vec::new(),
        sin_codigo: 0,
    };
    let mut gemelos: HashMap<String, Gemelo> = HashMap::new();

    // Se leen todos los candidatos antes de escribir: modificar `products`
    // mientras corre una consulta sobre ella puede saltarse renglones.
    let candidatos: Vec<(String, String, String, Option<String>, String)> = conn
        .prepare(
            "SELECT id, sku, description, barcode, overrides FROM products
             WHERE instr(sku, ',') > 0 ORDER BY sku",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
        .collect::<rusqlite::Result<_>>()?;

    for (id, sku, descripcion, barcode, overrides) in candidatos {
        let limpio = split_code(&sku).sku;
        if is_codeless(&limpio) {
            reporte.sin_codigo += 1;
            continue;
        }
        let (proveedores, correcciones_de_oferta) = leer_ofertas(conn, &sku)?;
        let dup = Candidato {
            id,
            sku,
            descripcion,
            barcode,
            overrides,
            proveedores,
            correcciones_de_oferta,
        };

        // El gemelo: lo ya decidido en esta corrida o lo que hay en la base.
        if !gemelos.contains_key(&limpio) {
            let existente = conn
                .query_row(
                    "SELECT id, description, barcode, overrides FROM products WHERE sku = ?1",
                    params![limpio],
                    |r| {
                        Ok((
                            r.get::<_, String>(0)?,
                            r.get::<_, String>(1)?,
                            r.get::<_, Option<String>>(2)?,
                            r.get::<_, String>(3)?,
                        ))
                    },
                )
                .optional()?;
            if let Some((id, descripcion, barcode, overrides)) = existente {
                let (proveedores, correcciones_de_oferta) = leer_ofertas(conn, &limpio)?;
                gemelos.insert(
                    limpio.clone(),
                    Gemelo {
                        id,
                        descripcion,
                        barcode,
                        overrides,
                        proveedores: proveedores.into_iter().collect(),
                        correcciones_de_oferta,
                    },
                );
            }
        }

        let Some(gemelo) = gemelos.get_mut(&limpio) else {
            // Sin gemelo: solo se le quita la coma al SKU. Primero pasan las
            // ofertas a su nuevo SKU, porque borrar el viejo las arrastra.
            if aplicar {
                mover_ofertas(conn, &dup.sku, &limpio, None)?;
                conn.execute("UPDATE products SET sku = ?1 WHERE id = ?2", params![limpio, dup.id])?;
            }
            reporte.renombres.push(SkuRename {
                sku: limpio.clone(),
                sku_anterior: dup.sku.clone(),
                descripcion: dup.descripcion.clone(),
            });
            // Desde ahora el renombrado es el dueño del SKU limpio.
            let renombrado = Gemelo {
                id: dup.id,
                descripcion: dup.descripcion,
                barcode: dup.barcode,
                overrides: dup.overrides,
                proveedores: dup.proveedores.iter().cloned().collect(),
                correcciones_de_oferta: dup.correcciones_de_oferta,
            };
            gemelos.insert(limpio, renombrado);
            continue;
        };

        let mut movidas = Vec::new();
        let mut descartadas = Vec::new();
        for proveedor in &dup.proveedores {
            if gemelo.proveedores.contains(proveedor) {
                // El conservado ya tenía ese proveedor: la oferta del
                // duplicado, y lo que cuelga de ella, se descarta.
                if aplicar {
                    conn.execute(
                        "DELETE FROM product_offers WHERE sku = ?1 AND supplier = ?2",
                        params![dup.sku, proveedor],
                    )?;
                }
                descartadas.push(proveedor.clone());
            } else {
                if aplicar {
                    mover_ofertas(conn, &dup.sku, &limpio, Some(proveedor))?;
                }
                if dup.correcciones_de_oferta.contains(proveedor) {
                    gemelo.correcciones_de_oferta.insert(proveedor.clone());
                }
                gemelo.proveedores.insert(proveedor.clone());
                movidas.push(proveedor.clone());
            }
        }

        // Código de barras: el del duplicado solo si el conservado no tiene.
        if gemelo.barcode.is_none() && dup.barcode.is_some() {
            if aplicar {
                conn.execute(
                    "UPDATE products SET barcode = ?1 WHERE id = ?2",
                    params![dup.barcode, gemelo.id],
                )?;
            }
            gemelo.barcode = dup.barcode.clone();
        }

        // Corrección manual del maestro: manda la del conservado; si no
        // tiene, se le pasa la del duplicado.
        let conservado_sin = sin_correccion(&gemelo.overrides);
        let dup_sin = sin_correccion(&dup.overrides);
        let correccion_descartada = !conservado_sin && !dup_sin;
        if conservado_sin && !dup_sin {
            if aplicar {
                conn.execute(
                    "UPDATE products SET overrides = ?1 WHERE id = ?2",
                    params![dup.overrides, gemelo.id],
                )?;
            }
            gemelo.overrides = dup.overrides.clone();
        }

        if aplicar {
            repuntar_renglones(conn, &gemelo.id, &dup.id)?;
            // Las ofertas que queden del duplicado van en cascada.
            conn.execute("DELETE FROM products WHERE id = ?1", params![dup.id])?;
        }
        reporte.fusiones.push(MergeGroup {
            sku: limpio.clone(),
            sku_duplicado: dup.sku.clone(),
            descripcion: gemelo.descripcion.clone(),
            ofertas_movidas: movidas,
            ofertas_descartadas: descartadas,
            correccion_descartada,
        });
    }
    Ok(reporte)
}

/// Fusiona los productos cuyo SKU tiene coma con su gemelo de SKU limpio
/// (D-11). Con `aplicar = false` solo lee y arma el informe; con `true`
/// respalda la base y hace todo en una transacción.
pub fn merge_duplicate_skus(conn: &mut Connection, aplicar: bool) -> rusqlite::Result<MergeReport> {
    if !aplicar {
        return fusionar(conn, false);
    }
    let respaldo = respaldo(conn)?;
    let tx = conn.unchecked_transaction()?;
    // Al renombrar, las ofertas pasan al SKU nuevo antes de que el producto
    // lo tenga: `product_offers.sku` apunta a `products.sku`, así que las
    // claves foráneas se revisan al confirmar, cuando todo ya cierra.
    tx.pragma_update(None, "defer_foreign_keys", "ON")?;
    let mut reporte = fusionar(&tx, true)?;
    tx.commit()?;
    reporte.respaldo = Some(respaldo.to_string_lossy().into_owned());
    Ok(reporte)
}

/// Una fila del maestro tal como la ve la reclasificación.
struct Fila {
    id: String,
    sku: String,
    descripcion: String,
    kind: String,
    specs: String,
    subcategory: String,
    overrides: String,
    department: String,
    /// Ofertas de arroba o de CVA: las únicas que clasifican.
    de_lista: i64,
    /// Ofertas de CVA: su lista manda y sus especificaciones no llevan la
    /// capacidad general del Excel.
    de_cva: i64,
}

fn reclasificar(conn: &Connection, aplicar: bool) -> rusqlite::Result<ReclassifyReport> {
    let mut reporte = ReclassifyReport {
        aplicado: aplicar,
        respaldo: None,
        total: 0,
        cambian_tipo: 0,
        cambian_subcategoria: 0,
        sin_clasificar: 0,
        con_correccion_manual: 0,
        cambios: Vec::new(),
    };
    // Se lee todo antes de escribir (ver `fusionar`).
    let filas: Vec<Fila> = conn
        .prepare(
            "SELECT p.id, p.sku, p.description, p.kind, p.specs, p.subcategory, p.overrides,
                 d.name AS department,
                 (SELECT COUNT(*) FROM product_offers o
                  WHERE o.sku = p.sku AND o.supplier IN ('arroba','cva')) AS de_lista,
                 (SELECT COUNT(*) FROM product_offers o
                  WHERE o.sku = p.sku AND o.supplier = 'cva') AS de_cva
             FROM products p JOIN departments d ON d.id = p.department_id
             ORDER BY p.sku",
        )?
        .query_map([], |r| {
            Ok(Fila {
                id: r.get(0)?,
                sku: r.get(1)?,
                descripcion: r.get(2)?,
                kind: r.get(3)?,
                specs: r.get(4)?,
                subcategory: r.get(5)?,
                overrides: r.get(6)?,
                department: r.get(7)?,
                de_lista: r.get(8)?,
                de_cva: r.get(9)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;

    for f in filas {
        reporte.total += 1;
        // Vacía o con un código que la taxonomía ya no conoce: lo mismo.
        let guardada = Subcategory::from_code(&f.subcategory);
        let subcategoria_antes = guardada.unwrap_or(Subcategory::Unclassified);
        let tipo_antes = ComponentKind::parse(&f.kind).unwrap_or(ComponentKind::Other);

        if f.de_lista == 0 {
            // Captura manual: no se reclasifica; solo recibe la subcategoría
            // propia de su tipo si está vacía.
            let queda = match guardada {
                Some(guardada) => guardada,
                None => {
                    let specs: Specs = serde_json::from_str(&f.specs).unwrap_or_default();
                    let subcategoria = Subcategory::fallback_for(tipo_antes, &specs);
                    if aplicar {
                        conn.execute(
                            "UPDATE products SET subcategory = ?1, updated_at = datetime('now') WHERE id = ?2",
                            params![subcategoria.code(), f.id],
                        )?;
                    }
                    reporte.cambian_subcategoria += 1;
                    if reporte.cambios.len() < 500 {
                        reporte.cambios.push(ReclassifyChange {
                            sku: f.sku,
                            descripcion: f.descripcion,
                            tipo_antes,
                            tipo_despues: tipo_antes,
                            subcategoria_antes,
                            subcategoria_despues: subcategoria,
                        });
                    }
                    subcategoria
                }
            };
            reporte.sin_clasificar += usize::from(queda == Subcategory::Unclassified);
            continue;
        }

        // El departamento ya normalizado decide la puerta (D-10).
        let subcategoria = if scope_has_rules(&normalize_key(&f.department)) {
            classify_cva(&f.department, &f.descripcion, None, None)
        } else {
            classify_by_department(&f.department, &f.descripcion)
        };
        let tipo_despues = kind_of(subcategoria);
        // Las especificaciones salen igual que en la importación: la lista
        // de Excel completa la capacidad general; la de CVA, no.
        let limpio = split_code(&f.sku).sku;
        let specs = extract_specs(subcategoria, &f.descripcion, &limpio);
        let specs = if f.de_cva > 0 {
            specs
        } else {
            with_general_capacity(specs, &f.descripcion)
        };

        let correccion = serde_json::from_str::<Overrides>(&f.overrides).unwrap_or_default();
        if correccion.kind.is_some() || correccion.subcategory.is_some() || !correccion.specs.is_empty() {
            reporte.con_correccion_manual += 1;
        }

        let cambia_tipo = tipo_despues != tipo_antes;
        let cambia_subcategoria = subcategoria != subcategoria_antes;
        let specs_json = serde_json::to_string(&specs).unwrap_or_else(|_| "{}".into());
        if cambia_tipo || cambia_subcategoria || specs_json != f.specs {
            if aplicar {
                // `overrides` no se escribe nunca: la corrección manual sigue
                // mandando al cargar.
                conn.execute(
                    "UPDATE products SET kind = ?1, specs = ?2, subcategory = ?3,
                         updated_at = datetime('now') WHERE id = ?4",
                    params![
                        serde_json::to_value(tipo_despues).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default(),
                        specs_json,
                        subcategoria.code(),
                        f.id,
                    ],
                )?;
                register_spec_values(conn, &specs);
            }
            reporte.cambian_tipo += usize::from(cambia_tipo);
            reporte.cambian_subcategoria += usize::from(cambia_subcategoria);
            if reporte.cambios.len() < 500 && (cambia_tipo || cambia_subcategoria) {
                reporte.cambios.push(ReclassifyChange {
                    sku: f.sku,
                    descripcion: f.descripcion,
                    tipo_antes,
                    tipo_despues,
                    subcategoria_antes,
                    subcategoria_despues: subcategoria,
                });
            }
        }
        reporte.sin_clasificar += usize::from(subcategoria == Subcategory::Unclassified);
    }
    Ok(reporte)
}

/// Vuelve a clasificar los productos con lista a partir del departamento y
/// la descripción guardados (D-10) y rellena la subcategoría de la captura
/// manual que no la tiene. Las correcciones manuales se respetan. Con
/// `aplicar = false` solo lee y arma el informe; con `true` respalda la base
/// y hace todo en una transacción.
pub fn reclassify_catalog(conn: &mut Connection, aplicar: bool) -> rusqlite::Result<ReclassifyReport> {
    if !aplicar {
        return reclasificar(conn, false);
    }
    let respaldo = respaldo(conn)?;
    let tx = conn.unchecked_transaction()?;
    let mut reporte = reclasificar(&tx, true)?;
    tx.commit()?;
    reporte.respaldo = Some(respaldo.to_string_lossy().into_owned());
    Ok(reporte)
}

/// Un SKU que YA no viene en la lista nueva de un proveedor se interpreta
/// como agotado en ese proveedor: se borra su existencia pero se conserva
/// la oferta (último precio conocido) y las ofertas de otros proveedores.
/// Devuelve cuántos SKUs quedaron agotados.
pub fn zero_absent_offer_stock(
    conn: &Connection,
    supplier: &str,
    present_skus: &std::collections::HashSet<String>,
) -> rusqlite::Result<usize> {
    let mut stmt = conn.prepare(
        "SELECT DISTINCT sku FROM offer_stock WHERE supplier = ?1",
    )?;
    let stocked: Vec<String> = stmt
        .query_map(params![supplier], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    drop(stmt);
    let mut zeroed = 0usize;
    for sku in stocked {
        if present_skus.contains(&sku) {
            continue;
        }
        conn.execute(
            "DELETE FROM offer_stock WHERE sku = ?1 AND supplier = ?2",
            params![sku, supplier],
        )?;
        conn.execute(
            "UPDATE product_offers SET updated_at = datetime('now')
             WHERE sku = ?1 AND supplier = ?2",
            params![sku, supplier],
        )?;
        zeroed += 1;
    }
    Ok(zeroed)
}

/// Consulta principal por SKU (único): consulta puntual, no recarga el
/// catálogo completo.
pub fn find_by_sku(
    conn: &Connection,
    sku: &str,
    rate: &ExchangeRate,
) -> rusqlite::Result<Option<Component>> {
    Ok(load_products_filtered(conn, rate, Some(sku))?.into_iter().next())
}

/// ¿Existe el SKU en el maestro? Consulta puntual para los imports.
pub fn sku_exists(conn: &Connection, sku: &str) -> rusqlite::Result<bool> {
    match conn.query_row("SELECT 1 FROM products WHERE sku = ?1", params![sku], |_| Ok(())) {
        Ok(()) => Ok(true),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(false),
        Err(e) => Err(e),
    }
}

pub fn count_products(conn: &Connection) -> i64 {
    conn.query_row("SELECT COUNT(*) FROM products", [], |r| r.get(0))
        .unwrap_or(0)
}

// ---------------------------------------------------------------------
// Títulos: candidatos para normalización con IA
// ---------------------------------------------------------------------

/// Productos pendientes de normalización con IA ('raw'), en orden de SKU.
pub fn list_raw_title_candidates(
    conn: &Connection,
    limit: u32,
) -> rusqlite::Result<Vec<(String, String)>> {
    let mut stmt = conn.prepare(
        "SELECT sku, description FROM products
         WHERE title_source = 'raw'
         ORDER BY sku LIMIT ?1",
    )?;
    let rows = stmt.query_map(params![limit as i64], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
    })?;
    rows.collect()
}

/// Marca el estado del título de un SKU: 'raw' | 'ai'.
pub fn set_title_source(conn: &Connection, sku: &str, source: &str) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE products SET title_source = ?2, updated_at = datetime('now') WHERE sku = ?1",
        params![sku, source],
    )?;
    Ok(())
}

pub fn count_raw_title_candidates(conn: &Connection) -> i64 {
    conn.query_row(
        "SELECT COUNT(*) FROM products WHERE title_source = 'raw'",
        [],
        |r| r.get(0),
    )
    .unwrap_or(0)
}

// ---------------------------------------------------------------------
// Ensamles + partidas
// ---------------------------------------------------------------------

pub fn upsert_assembly(conn: &Connection, a: &Assembly) -> rusqlite::Result<()> {
    // Una sola transacción: un fallo a medias no deja el ensamble sin partidas.
    let tx = conn.unchecked_transaction()?;
    {
        let mut up = tx.prepare_cached(
            "INSERT INTO assemblies (id, name, created_at, updated_at, confirmed_at,
                quote_type, in_fabrication, quote_number, based_on, client_name,
                attended_by, archived_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                created_at = excluded.created_at,
                updated_at = excluded.updated_at,
                confirmed_at = excluded.confirmed_at,
                quote_type = excluded.quote_type,
                in_fabrication = excluded.in_fabrication,
                quote_number = excluded.quote_number,
                based_on = excluded.based_on,
                client_name = excluded.client_name,
                attended_by = excluded.attended_by,
                archived_at = excluded.archived_at",
        )?;
        up.execute(params![
            a.id.to_string(),
            a.name,
            a.created_at.to_rfc3339(),
            a.updated_at.to_rfc3339(),
            a.confirmed_at.map(|d| d.to_rfc3339()),
            serde_json::to_value(a.quote_type).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default(),
            a.in_fabrication as i64,
            a.quote_number,
            a.based_on,
            a.client_name,
            a.attended_by,
            a.archived_at.map(|d| d.to_rfc3339()),
        ])?;
        let mut del = tx.prepare_cached(
            "DELETE FROM assembly_items WHERE assembly_id = ?1",
        )?;
        del.execute(params![a.id.to_string()])?;
        let mut ins = tx.prepare_cached(
            "INSERT INTO assembly_items (assembly_id, slot, component_id, quantity, supplier, used)
             VALUES (?1,?2,?3,?4,?5,?6)",
        )?;
        for (slot, items) in &a.slots {
            for item in items {
                ins.execute(params![
                    a.id.to_string(),
                    serde_json::to_value(slot).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default(),
                    item.component_id.to_string(),
                    item.quantity as i64,
                    item.supplier,
                    item.used as i64,
                ])?;
            }
        }
    }
    tx.commit()
}

pub fn delete_assembly(conn: &Connection, id: &str) -> rusqlite::Result<usize> {
    conn.execute("DELETE FROM assemblies WHERE id = ?1", params![id])
}

pub fn load_assemblies(conn: &Connection) -> rusqlite::Result<Vec<Assembly>> {
    let mut assemblies = BTreeMap::new();
    let mut stmt = conn.prepare(
        "SELECT id, name, created_at, updated_at, confirmed_at, quote_type,
                in_fabrication, quote_number, based_on, client_name,
                attended_by, archived_at
         FROM assemblies ORDER BY updated_at DESC",
    )?;
    let rows = stmt.query_map([], |row| {
        let created: String = row.get("created_at")?;
        let updated: String = row.get("updated_at")?;
        let confirmed: Option<String> = row.get("confirmed_at")?;
        let quote_type: String = row.get("quote_type")?;
        // RFC 3339; una fecha ilegible equivale a no archivada.
        let archived_at: Option<String> = row.get("archived_at")?;
        Ok((
            row.get::<_, String>("id")?,
            Assembly {
                id: uuid::Uuid::parse_str(&row.get::<_, String>("id")?).unwrap_or_default(),
                name: row.get("name")?,
                created_at: chrono::DateTime::parse_from_rfc3339(&created)
                    .map(|d| d.with_timezone(&chrono::Utc))
                    .unwrap_or_default(),
                updated_at: chrono::DateTime::parse_from_rfc3339(&updated)
                    .map(|d| d.with_timezone(&chrono::Utc))
                    .unwrap_or_default(),
                confirmed_at: confirmed
                    .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
                    .map(|d| d.with_timezone(&chrono::Utc)),
                quote_type: serde_json::from_value(serde_json::Value::String(quote_type))
                    .unwrap_or(crate::domain::assembly::QuoteType::Personalizado),
                in_fabrication: row.get::<_, i64>("in_fabrication")? != 0,
                quote_number: row.get("quote_number")?,
                based_on: row.get("based_on")?,
                client_name: row.get("client_name")?,
                attended_by: row.get("attended_by")?,
                archived_at: archived_at
                    .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
                    .map(|d| d.with_timezone(&chrono::Utc)),
                slots: BTreeMap::new(),
            },
        ))
    })?;
    for pair in rows {
        let (id, asm) = pair?;
        assemblies.insert(id, asm);
    }
    drop(stmt);

    let mut stmt = conn.prepare(
        "SELECT assembly_id, slot, component_id, quantity, supplier, used
         FROM assembly_items",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, i64>(3)?,
            row.get::<_, Option<String>>(4)?,
            row.get::<_, i64>(5)?,
        ))
    })?;
    for row in rows {
        let (assembly_id, slot_s, component_id, quantity, supplier, used) = row?;
        if let Some(asm) = assemblies.get_mut(&assembly_id) {
            let slot: Slot = serde_json::from_value(serde_json::Value::String(slot_s))
                .unwrap_or(Slot::Storage);
            let item = AssemblyItem {
                component_id: uuid::Uuid::parse_str(&component_id).unwrap_or_default(),
                quantity: quantity.max(0) as u32,
                supplier,
                used: used != 0,
            };
            asm.slots.entry(slot).or_default().push(item);
        }
    }
    drop(stmt);

    Ok(assemblies.into_values().collect())
}

// ---------------------------------------------------------------------
// Cotizaciones individuales (carrito de ventas)
// ---------------------------------------------------------------------

/// Escritura cruda de la cotización individual, sin transacción propia:
/// la usan `upsert_direct_quote` (transacción propia) y
/// `insert_sale_note_with_quote` (transacción compartida con la nota).
fn write_direct_quote(conn: &Connection, q: &DirectQuote) -> rusqlite::Result<()> {
    let mut up = conn.prepare_cached(
        "INSERT INTO direct_quotes (id, quote_number, client_name, attended_by,
            note_number, created_at, updated_at, archived_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8)
         ON CONFLICT(id) DO UPDATE SET
            quote_number = excluded.quote_number,
            client_name = excluded.client_name,
            attended_by = excluded.attended_by,
            note_number = excluded.note_number,
            created_at = excluded.created_at,
            updated_at = excluded.updated_at,
            archived_at = excluded.archived_at",
    )?;
    up.execute(params![
        q.id.to_string(),
        q.quote_number,
        q.client_name,
        q.attended_by,
        q.note_number,
        q.created_at.to_rfc3339(),
        q.updated_at.to_rfc3339(),
        q.archived_at.map(|d| d.to_rfc3339()),
    ])?;
    let mut del = conn.prepare_cached("DELETE FROM direct_quote_items WHERE quote_id = ?1")?;
    del.execute(params![q.id.to_string()])?;
    let mut ins = conn.prepare_cached(
        "INSERT INTO direct_quote_items (quote_id, component_id, quantity, used, position)
         VALUES (?1,?2,?3,?4,?5)",
    )?;
    // `position` conserva el orden en que se agregó cada producto.
    for (pos, item) in q.items.iter().enumerate() {
        ins.execute(params![
            q.id.to_string(),
            item.component_id.to_string(),
            item.quantity as i64,
            item.used as i64,
            pos as i64,
        ])?;
    }
    Ok(())
}

pub fn upsert_direct_quote(conn: &Connection, q: &DirectQuote) -> rusqlite::Result<()> {
    // Una sola transacción: un fallo a medias no deja la cotización sin partidas.
    let tx = conn.unchecked_transaction()?;
    write_direct_quote(&tx, q)?;
    tx.commit()
}

pub fn delete_direct_quote(conn: &Connection, id: &str) -> rusqlite::Result<usize> {
    // Las partidas se van en cascada.
    conn.execute("DELETE FROM direct_quotes WHERE id = ?1", params![id])
}

pub fn load_direct_quotes(conn: &Connection) -> rusqlite::Result<Vec<DirectQuote>> {
    let mut quotes = BTreeMap::new();
    let mut stmt = conn.prepare(
        "SELECT id, quote_number, client_name, attended_by, note_number,
                created_at, updated_at, archived_at
         FROM direct_quotes ORDER BY updated_at DESC",
    )?;
    let rows = stmt.query_map([], |row| {
        let created: String = row.get("created_at")?;
        let updated: String = row.get("updated_at")?;
        // RFC 3339; una fecha ilegible equivale a no archivada.
        let archived_at: Option<String> = row.get("archived_at")?;
        let id = uuid::Uuid::parse_str(&row.get::<_, String>("id")?).unwrap_or_default();
        Ok((
            id,
            DirectQuote {
                id,
                quote_number: row.get("quote_number")?,
                client_name: row.get("client_name")?,
                attended_by: row.get("attended_by")?,
                note_number: row.get("note_number")?,
                created_at: chrono::DateTime::parse_from_rfc3339(&created)
                    .map(|d| d.with_timezone(&chrono::Utc))
                    .unwrap_or_default(),
                updated_at: chrono::DateTime::parse_from_rfc3339(&updated)
                    .map(|d| d.with_timezone(&chrono::Utc))
                    .unwrap_or_default(),
                items: Vec::new(),
                archived_at: archived_at
                    .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
                    .map(|d| d.with_timezone(&chrono::Utc)),
            },
        ))
    })?;
    for row in rows {
        let (id, quote) = row?;
        quotes.insert(id, quote);
    }
    drop(stmt);

    let mut stmt = conn.prepare(
        "SELECT quote_id, component_id, quantity, used
         FROM direct_quote_items ORDER BY quote_id, position",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            DirectQuoteItem {
                component_id: uuid::Uuid::parse_str(&row.get::<_, String>(1)?).unwrap_or_default(),
                quantity: row.get::<_, i64>(2)?.max(0) as u32,
                used: row.get::<_, i64>(3)? != 0,
            },
        ))
    })?;
    for row in rows {
        let (quote_id, item) = row?;
        // La consulta trae el id como texto y la mapa está indexada por Uuid.
        let quote_id = uuid::Uuid::parse_str(&quote_id).unwrap_or_default();
        if let Some(quote) = quotes.get_mut(&quote_id) {
            quote.items.push(item);
        }
    }
    drop(stmt);

    Ok(quotes.into_values().collect())
}

// ---------------------------------------------------------------------
// Notas de venta
// ---------------------------------------------------------------------

/// Escritura cruda de la nota y sus renglones, sin transacción propia:
/// la usan `insert_sale_note` (transacción propia) y
/// `insert_sale_note_with_quote` (transacción compartida).
fn write_sale_note(conn: &Connection, n: &SaleNoteRecord) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO sale_notes (number, quote_number, assembly_id,
            direct_quote_id, created_at)
         VALUES (?1,?2,?3,?4,?5)",
        params![
            n.number,
            n.quote_number,
            n.assembly_id.map(|id| id.to_string()),
            n.direct_quote_id.map(|id| id.to_string()),
            n.created_at.to_rfc3339(),
        ],
    )?;
    conn.execute(
        "DELETE FROM sale_note_lines WHERE note_number = ?1",
        params![n.number],
    )?;
    for (i, line) in n.lines.iter().enumerate() {
        conn.execute(
            "INSERT INTO sale_note_lines (note_number, line_no, component_id, sku,
                 description, kind, serial, price_amount)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
            params![
                n.number,
                i as i64,
                line.component_id.to_string(),
                line.sku,
                line.description,
                line.kind,
                line.serial,
                line.price.to_string(),
            ],
        )?;
    }
    Ok(())
}

pub fn insert_sale_note(conn: &Connection, n: &SaleNoteRecord) -> rusqlite::Result<()> {
    // Una sola transacción: un fallo a medias no deja la nota sin renglones.
    let tx = conn.unchecked_transaction()?;
    write_sale_note(&tx, n)?;
    tx.commit()
}

/// Nota de venta y el vínculo con su cotización individual en UNA
/// transacción: la nota y el `note_number` de la cotización se escriben
/// juntos o no se escriben.
pub fn insert_sale_note_with_quote(
    conn: &Connection,
    n: &SaleNoteRecord,
    quote: &DirectQuote,
) -> rusqlite::Result<()> {
    let tx = conn.unchecked_transaction()?;
    // La cotización va primero: la FK de sale_notes.direct_quote_id la exige.
    write_direct_quote(&tx, quote)?;
    write_sale_note(&tx, n)?;
    tx.commit()
}

pub fn load_sale_notes(conn: &Connection) -> rusqlite::Result<Vec<SaleNoteRecord>> {
    let mut notes = BTreeMap::new();
    let mut stmt = conn.prepare(
        "SELECT number, quote_number, assembly_id, direct_quote_id, created_at
         FROM sale_notes ORDER BY created_at DESC",
    )?;
    let rows = stmt.query_map([], |row| {
        let created: String = row.get("created_at")?;
        let assembly_id: Option<String> = row.get("assembly_id")?;
        let direct_quote_id: Option<String> = row.get("direct_quote_id")?;
        Ok((
            row.get::<_, String>("number")?,
            SaleNoteRecord {
                number: row.get("number")?,
                quote_number: row.get("quote_number")?,
                assembly_id: assembly_id.and_then(|s| uuid::Uuid::parse_str(&s).ok()),
                direct_quote_id: direct_quote_id
                    .and_then(|s| uuid::Uuid::parse_str(&s).ok()),
                created_at: chrono::DateTime::parse_from_rfc3339(&created)
                    .map(|d| d.with_timezone(&chrono::Utc))
                    .unwrap_or_default(),
                lines: Vec::new(),
            },
        ))
    })?;
    for pair in rows {
        let (number, note) = pair?;
        notes.insert(number, note);
    }
    drop(stmt);

    let mut stmt = conn.prepare(
        "SELECT note_number, line_no, component_id, sku, description, kind, serial, price_amount
         FROM sale_note_lines ORDER BY note_number, line_no",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok((
            row.get::<_, String>("note_number")?,
            crate::domain::sale::SaleNoteLine {
                component_id: row
                    .get::<_, Option<String>>("component_id")?
                    .and_then(|s| uuid::Uuid::parse_str(&s).ok())
                    .unwrap_or_default(),
                sku: row.get("sku")?,
                description: row.get("description")?,
                kind: row.get("kind")?,
                serial: row.get("serial")?,
                price: rust_decimal::Decimal::from_str_exact(
                    &row.get::<_, String>("price_amount")?,
                )
                .unwrap_or_default(),
                line_no: row.get::<_, i64>("line_no")? as u32,
            },
        ))
    })?;
    for row in rows {
        let (number, line) = row?;
        if let Some(note) = notes.get_mut(&number) {
            note.lines.push(line);
        }
    }

    Ok(notes.into_values().collect())
}

// ---------------------------------------------------------------------
// Contadores y ajustes
// ---------------------------------------------------------------------

pub fn set_counter(conn: &Connection, scope: &str, day: &str, value: i64) -> rusqlite::Result<()> {
    let mut stmt = conn.prepare_cached(
        "INSERT INTO counters (scope, day, value) VALUES (?1,?2,?3)
         ON CONFLICT(scope, day) DO UPDATE SET value = excluded.value",
    )?;
    stmt.execute(params![scope, day, value])?;
    Ok(())
}

pub fn load_counters(conn: &Connection, scope: &str) -> rusqlite::Result<BTreeMap<String, u32>> {
    let mut stmt = conn.prepare("SELECT day, value FROM counters WHERE scope = ?1")?;
    let rows = stmt.query_map(params![scope], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, u32>(1)?))
    })?;
    let mut map = BTreeMap::new();
    for r in rows {
        let (day, value) = r?;
        map.insert(day, value);
    }
    Ok(map)
}

pub fn get_setting(conn: &Connection, key: &str) -> Option<String> {
    conn.query_row("SELECT value FROM settings WHERE key = ?1", params![key], |r| {
        r.get(0)
    })
    .ok()
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> rusqlite::Result<()> {
    let mut stmt = conn.prepare_cached(
        "INSERT INTO settings (key, value) VALUES (?1,?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
    )?;
    stmt.execute(params![key, value])?;
    Ok(())
}

// ---------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::money::Currency;
    use rust_decimal_macros::dec;
    use uuid::Uuid;

    fn conn() -> Connection {
        let dir = std::env::temp_dir().join(format!("genpresu-db-{}", Uuid::new_v4()));
        let c = open(&dir).unwrap();
        let _ = std::thread::spawn(move || drop(dir));
        c
    }

    fn rate(n: rust_decimal::Decimal) -> ExchangeRate {
        ExchangeRate::new(n)
    }

    /// Conexión cruda a una base detenida en v12 (sin claves foráneas de
    /// partidas, sin índice único de folios) para probar la migración v13.
    fn conn_v12() -> Connection {
        let dir = std::env::temp_dir().join(format!("genpresu-db-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let c = Connection::open(dir.join(DB_FILE)).unwrap();
        migrate_to(&c, Some(12)).unwrap();
        let _ = std::thread::spawn(move || drop(dir));
        c
    }

    /// Conexión cruda a una base detenida en v13 (sin subcategoría ni clave
    /// del proveedor) para probar la migración v14.
    fn conn_v13() -> Connection {
        let dir = std::env::temp_dir().join(format!("genpresu-db-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let c = Connection::open(dir.join(DB_FILE)).unwrap();
        migrate_to(&c, Some(13)).unwrap();
        let _ = std::thread::spawn(move || drop(dir));
        c
    }

    /// Conexión cruda a una base detenida en v14 (sin quién atiende ni
    /// fecha de archivado) para probar la migración v15.
    fn conn_v14() -> Connection {
        let dir = std::env::temp_dir().join(format!("genpresu-db-{}", Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let c = Connection::open(dir.join(DB_FILE)).unwrap();
        migrate_to(&c, Some(14)).unwrap();
        let _ = std::thread::spawn(move || drop(dir));
        c
    }

    /// Mete un maestro tal como quedó en una base v13: sin subcategoría.
    /// `kind` es el literal que serializa serde (snake_case).
    fn insertar_maestro_v13(c: &Connection, sku: &str, kind: &str, specs: &str) {
        c.execute(
            "INSERT INTO products (id, sku, description, brand_id, department_id,
                 kind, condition, specs)
             VALUES (?1, ?2, ?3, 1, 1, ?4, 'nuevo', ?5)",
            params![
                Uuid::new_v4().to_string(),
                sku,
                format!("Producto de prueba {sku}"),
                kind,
                specs
            ],
        )
        .unwrap();
    }

    /// La marca y el departamento que referencian los maestros de prueba.
    fn catalogos_de_prueba(c: &Connection) {
        c.execute_batch(
            "INSERT INTO brands (name) VALUES ('TEST');
             INSERT INTO departments (name) VALUES ('TEST');",
        )
        .unwrap();
    }

    /// Código de subcategoría guardado en la columna.
    fn subcategory_guardada(c: &Connection, sku: &str) -> String {
        c.query_row(
            "SELECT subcategory FROM products WHERE sku = ?1",
            params![sku],
            |r| r.get(0),
        )
        .unwrap()
    }

    fn product(sku: &str, price: &str, desc: &str) -> Component {
        Component {
            id: Uuid::new_v4(),
            sku: sku.into(),
            barcode: None,
            description: desc.into(),
            brand: "TEST".into(),
            department: "TEST".into(),
            kind: ComponentKind::Psu,
            subcategory: Subcategory::Psus,
            condition: Condition::Nuevo,
            price: Money::new(
                rust_decimal::Decimal::from_str_exact(price).unwrap(),
                Currency::Usd,
            ),
            on_promotion: false,
            offer_stocks: BTreeMap::new(),
            source: ComponentSource::Lista,
            specs: Specs { wattage: Some(650), ..Default::default() },
            supplier: "arroba".into(),
            stock_ensamble_total: 0,
            stock_individual_total: 0,
            cd_only_best: false,
            offers: vec![],
            overrides: Default::default(),
            list_kind: ComponentKind::Psu,
            list_specs: Specs { wattage: Some(650), ..Default::default() },
        }
    }

    /// Oferta suelta de un proveedor (sin almacenes), con o sin clave propia.
    fn oferta(supplier: &str, price: &str, clave: Option<&str>) -> Offer {
        Offer {
            supplier: supplier.into(),
            price: Money::new(
                rust_decimal::Decimal::from_str_exact(price).unwrap(),
                Currency::Usd,
            ),
            on_promotion: false,
            stocks: BTreeMap::new(),
            stock_label: String::new(),
            stock_ensamble: 0,
            stock_individual: 0,
            cd_only: false,
            price_overridden: false,
            stock_overridden: false,
            list_price: None,
            list_stock: None,
            supplier_key: clave.map(str::to_string),
        }
    }

    #[test]
    fn upsert_by_sku_updates_fields_and_keeps_id() {
        let c = conn();
        let mut original = product("SKU-1", "54.00", "Fuente original");
        original.offer_stocks.insert("a_cen".into(), 5);
        original.stock_ensamble_total = 5;
        original.stock_individual_total = 5;
        upsert_master(&c, &original, true, true).unwrap();
        upsert_offer(&c, &original).unwrap();

        // Mismo SKU, otros datos (p. ej. lista de precios nueva)
        let mut updated = original.clone();
        updated.description = "Fuente 2027".into();
        updated.price = Money::new(dec!(49.99), Currency::Usd);
        upsert_master(&c, &updated, true, true).unwrap();
        upsert_offer(&c, &updated).unwrap();

        assert_eq!(count_products(&c), 1, "mismo SKU = una sola fila");
        let found = find_by_sku(&c, "SKU-1", &rate(dec!(19)))
            .unwrap()
            .expect("debe existir");
        assert_eq!(found.description, "Fuente 2027");
        assert_eq!(found.price.amount, dec!(49.99));
        // El id se conserva para no romper referencias de ensambles
        assert_eq!(found.id, original.id);
        // La oferta trae su desglose de almacén
        assert_eq!(found.offer_stocks.get("a_cen"), Some(&5));
    }

    #[test]
    fn new_sku_inserts_and_finds() {
        let c = conn();
        for (sku, price, desc) in [("AAA-1", "10.00", "Uno"), ("BBB-2", "20.00", "Dos")] {
            let mut p = product(sku, price, desc);
            p.offer_stocks.insert("a_cen".into(), 1);
            p.stock_ensamble_total = 1;
            p.stock_individual_total = 1;
            upsert_master(&c, &p, true, true).unwrap();
            upsert_offer(&c, &p).unwrap();
        }
        assert_eq!(count_products(&c), 2);
        let found = find_by_sku(&c, "BBB-2", &rate(dec!(19))).unwrap().unwrap();
        assert_eq!(found.description, "Dos");
        assert!(find_by_sku(&c, "ZZZ-9", &rate(dec!(19))).unwrap().is_none());
    }

    #[test]
    fn same_sku_two_suppliers_best_price_wins() {
        let c = conn();
        let mut arroba = product("SKU-DUP", "100.00", "Fuente compartida");
        arroba.supplier = "arroba".into();
        arroba.offer_stocks.insert("a_cen".into(), 5);
        arroba.stock_ensamble_total = 5;
        arroba.stock_individual_total = 5;
        upsert_master(&c, &arroba, true, true).unwrap();
        upsert_offer(&c, &arroba).unwrap();
        let mut cva = product("SKU-DUP", "80.00", "Fuente compartida");
        cva.supplier = "cva".into();
        cva.price = Money::new(dec!(80.00), Currency::Usd);
        cva.offer_stocks.insert("disp".into(), 3);
        cva.offer_stocks.insert("disp_cd".into(), 6);
        cva.stock_ensamble_total = 3;
        cva.stock_individual_total = 9;
        upsert_master(&c, &cva, false, true).unwrap();
        upsert_offer(&c, &cva).unwrap();

        let best = find_by_sku(&c, "SKU-DUP", &rate(dec!(19))).unwrap().expect("existe");
        assert_eq!(best.price.amount, dec!(80.00), "gana el menor precio");
        assert_eq!(best.supplier, "cva", "indicando su procedencia");
        assert_eq!(best.offers.len(), 2, "desglose de ambas ofertas");
        // Totales por flujo suman ambos proveedores
        assert_eq!(best.stock_ensamble_total, 8);
        assert_eq!(best.stock_individual_total, 14);
        // Etiquetas de inventario por proveedor
        let cva_offer = best.offers.iter().find(|o| o.supplier == "cva").unwrap();
        assert!(cva_offer.stock_label.contains("Disp 3"));
    }

    /// find_by_sku responde lo mismo que la carga completa para el SKU
    /// pedido (consulta puntual), None si no existe, y aplica los
    /// offer_overrides del SKU consultado.
    #[test]
    fn find_by_sku_matches_load_products_and_respects_overrides() {
        let c = conn();
        let mut arroba = product("SKU-FB", "100.00", "Fuente compartida");
        arroba.offer_stocks.insert("a_cen".into(), 5);
        arroba.stock_ensamble_total = 5;
        arroba.stock_individual_total = 5;
        upsert_master(&c, &arroba, true, true).unwrap();
        upsert_offer(&c, &arroba).unwrap();
        let mut otro = product("SKU-OTRO", "70.00", "Otro");
        otro.offer_stocks.insert("a_cen".into(), 1);
        otro.stock_ensamble_total = 1;
        otro.stock_individual_total = 1;
        upsert_master(&c, &otro, true, true).unwrap();
        upsert_offer(&c, &otro).unwrap();

        let r = rate(dec!(19));
        let completo = load_products(&c, &r).unwrap();
        let esperado = completo
            .iter()
            .find(|x| x.sku == "SKU-FB")
            .expect("en la carga completa");
        let puntual = find_by_sku(&c, "SKU-FB", &r).unwrap().expect("puntual");
        assert_eq!(puntual.id, esperado.id);
        assert_eq!(puntual.price, esperado.price);
        assert_eq!(puntual.supplier, esperado.supplier);
        assert_eq!(puntual.offers.len(), esperado.offers.len());

        assert!(find_by_sku(&c, "NO-EXISTE", &r).unwrap().is_none());

        // El override de precio del SKU consultado se aplica en la puntual.
        set_offer_override(&c, "SKU-FB", "arroba", Some(&Money::mxp(dec!(88))), None).unwrap();
        let con_override = find_by_sku(&c, "SKU-FB", &r).unwrap().expect("puntual");
        assert_eq!(con_override.price.amount, dec!(88), "override aplicado");
        let oferta = con_override.offers.iter().find(|o| o.supplier == "arroba").unwrap();
        assert_eq!(
            oferta.list_price.as_ref().map(|m| m.amount),
            Some(dec!(100)),
            "el valor de lista queda para revertir"
        );
    }

    /// La mejor oferta se elige comparando EN PESOS con el tipo de cambio:
    /// USD 150 × 19 = 2850 pierde contra MXP 2400 aunque 150 < 2400 crudo.
    #[test]
    fn best_offer_compares_prices_in_mxp() {
        let c = conn();
        let mut arroba = product("SKU-MIX", "150.00", "Fuente en dólares");
        arroba.supplier = "arroba".into();
        arroba.offer_stocks.insert("a_cen".into(), 5);
        arroba.stock_ensamble_total = 5;
        arroba.stock_individual_total = 5;
        upsert_master(&c, &arroba, true, true).unwrap();
        upsert_offer(&c, &arroba).unwrap();
        let mut cva = product("SKU-MIX", "2400.00", "Fuente en dólares");
        cva.supplier = "cva".into();
        cva.price = Money::new(dec!(2400), Currency::Mxp);
        cva.offer_stocks.insert("disp".into(), 3);
        cva.stock_ensamble_total = 3;
        cva.stock_individual_total = 3;
        upsert_master(&c, &cva, false, true).unwrap();
        upsert_offer(&c, &cva).unwrap();

        // T.C. 19: 150 × 19 = 2850 > 2400 → gana cva.
        let best = find_by_sku(&c, "SKU-MIX", &rate(dec!(19))).unwrap().expect("existe");
        assert_eq!(best.supplier, "cva", "2400 pesos vencen a 150×19=2850");
        assert_eq!(best.price.amount, dec!(2400));

        // T.C. 15: 150 × 15 = 2250 < 2400 → gana arroba.
        let best = find_by_sku(&c, "SKU-MIX", &rate(dec!(15))).unwrap().expect("existe");
        assert_eq!(best.supplier, "arroba", "150×15=2250 vence a 2400");
        assert_eq!(best.price.amount, dec!(150));

        // Empate exacto en pesos (150 × 16 = 2400) → desempate: gana arroba.
        let best = find_by_sku(&c, "SKU-MIX", &rate(dec!(16))).unwrap().expect("existe");
        assert_eq!(best.supplier, "arroba", "empate en pesos lo rompe el proveedor");
    }

    #[test]
    fn title_source_lifecycle() {
        let c = conn();
        let mut p = product("SKU-AI", "10.00", "TITULO CRUDO DEL PROVEEDOR");
        p.offer_stocks.insert("a_cen".into(), 1);
        p.stock_ensamble_total = 1;
        p.stock_individual_total = 1;
        upsert_master(&c, &p, true, true).unwrap();
        upsert_offer(&c, &p).unwrap();

        // Nace como candidato 'raw'
        let cand = list_raw_title_candidates(&c, 10).unwrap();
        assert_eq!(cand.len(), 1);
        assert_eq!(cand[0].0, "SKU-AI");

        // La IA lo procesa → se marca 'ai' y sale de los candidatos
        set_title_source(&c, "SKU-AI", "ai").unwrap();
        assert!(list_raw_title_candidates(&c, 10).unwrap().is_empty());
        assert_eq!(count_raw_title_candidates(&c), 0);

        // Reimportar el mismo SKU sin cambio de descripción NO lo devuelve a raw
        upsert_master(&c, &p, true, true).unwrap();
        assert!(list_raw_title_candidates(&c, 10).unwrap().is_empty());

        // Si el proveedor CAMBIA la descripción → vuelve a 'raw'
        let mut changed = p.clone();
        changed.description = "TITULO NUEVO DEL PROVEEDOR 2027".into();
        upsert_master(&c, &changed, true, true).unwrap();
        let cand = list_raw_title_candidates(&c, 10).unwrap();
        assert_eq!(cand.len(), 1, "descripción nueva = candidato de nuevo");
        assert_eq!(cand[0].1, "TITULO NUEVO DEL PROVEEDOR 2027");
    }

    /// Con `clasifica = false` el maestro conserva tipo, especificaciones,
    /// departamento y subcategoría; la descripción sigue a `update_details`.
    #[test]
    fn upsert_master_does_not_classify_when_told_not_to() {
        let c = conn();
        let lista = product("SKU-CLAS", "10", "FUENTE DE LISTA");
        upsert_master(&c, &lista, true, true).unwrap();

        let mut otra = lista.clone();
        otra.description = "OTRA DESCRIPCION".into();
        otra.department = "ENERGIA".into();
        otra.kind = ComponentKind::Case;
        otra.subcategory = Subcategory::Cases;
        otra.specs = Specs {
            includes_psu: Some(false),
            ..Default::default()
        };

        // Sin clasificar solo cambia la descripción.
        upsert_master(&c, &otra, true, false).unwrap();
        let found = find_by_sku(&c, "SKU-CLAS", &rate(dec!(19))).unwrap().unwrap();
        assert_eq!(found.description, "OTRA DESCRIPCION");
        assert_eq!(found.kind, ComponentKind::Psu);
        assert_eq!(found.specs, lista.specs);
        assert_eq!(found.department, "TEST");
        assert_eq!(found.subcategory, Subcategory::Psus);
        assert_eq!(count_products(&c), 1);

        // Clasificando cambian los cuatro.
        upsert_master(&c, &otra, true, true).unwrap();
        let found = find_by_sku(&c, "SKU-CLAS", &rate(dec!(19))).unwrap().unwrap();
        assert_eq!(found.kind, ComponentKind::Case);
        assert_eq!(found.specs, otra.specs);
        assert_eq!(found.department, "ENERGIA");
        assert_eq!(found.subcategory, Subcategory::Cases);
    }

    /// `has_offer_of` dice si el SKU ya tiene oferta de ese proveedor: es lo
    /// que decide si arroba clasifica un SKU.
    #[test]
    fn has_offer_of_sees_the_supplier_of_the_sku() {
        let c = conn();
        let mut p = product("SKU-OFF", "10", "Fuente");
        upsert_master(&c, &p, true, true).unwrap();
        assert!(!has_offer_of(&c, "SKU-OFF", "cva").unwrap(), "sin ofertas todavía");
        upsert_offer(&c, &p).unwrap();
        assert!(has_offer_of(&c, "SKU-OFF", "arroba").unwrap());
        assert!(!has_offer_of(&c, "SKU-OFF", "cva").unwrap(), "arroba no cuenta como CVA");
        p.supplier = "cva".into();
        upsert_offer(&c, &p).unwrap();
        assert!(has_offer_of(&c, "SKU-OFF", "cva").unwrap());
        assert!(!has_offer_of(&c, "SKU-INEXISTENTE", "cva").unwrap());
    }

    #[test]
    fn spec_options_catalog_and_auto_registration() {
        let c = conn();
        // Semilla v7: valores iniciales por atributo
        let sockets = list_spec_options(&c, "socket").unwrap();
        assert!(sockets.contains(&"AM4".to_string()));
        assert!(sockets.contains(&"LGA1700".to_string()));
        assert_eq!(list_spec_options(&c, "ram_form").unwrap().len(), 2);

        // Agregar valor nuevo (idempotente)
        assert!(add_spec_option(&c, "socket", "AM5+").unwrap());
        assert!(!add_spec_option(&c, "socket", "AM5+").unwrap(), "duplicado ignorado");
        assert!(list_spec_options(&c, "socket").unwrap().contains(&"AM5+".to_string()));

        // Auto-registro desde specs de un producto importado
        let mut p = product("SKU-SPEC", "10.00", "Producto con LGA1851");
        p.specs = Specs {
            socket: Some("LGA1851".into()),
            ddr: Some("DDR5".into()),
            form_factor: Some("EEE-ATX".into()),
            ..Default::default()
        };
        upsert_master(&c, &p, true, true).unwrap();
        upsert_offer(&c, &p).unwrap();
        assert!(list_spec_options(&c, "socket").unwrap().contains(&"LGA1851".to_string()));
        assert!(list_spec_options(&c, "ddr").unwrap().contains(&"DDR5".to_string()));
        assert!(list_spec_options(&c, "form_factor").unwrap().contains(&"EEE-ATX".to_string()));
    }

    #[test]
    fn assemblies_roundtrip_with_slots() {
        use crate::domain::assembly::{Assembly, QuoteType, Slot};
        let c = conn();
        let mut asm = Assembly::new("Equipo", QuoteType::Preensamble);
        let p = product("SKU-1", "54.00", "Fuente");
        asm.set_quantity(Slot::Psu, &p, 2, None).unwrap();
        asm.confirmed_at = Some(chrono::Utc::now());
        asm.quote_number = Some("161026-1".into());
        asm.set_client_name(Some("María López".into()));
        asm.set_item_used(Slot::Psu, p.id, true);
        upsert_assembly(&c, &asm).unwrap();

        let loaded = load_assemblies(&c).unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].quote_number.as_deref(), Some("161026-1"));
        assert_eq!(loaded[0].quote_type, QuoteType::Preensamble);
        assert_eq!(loaded[0].total_quantity(Slot::Psu), 2);
        assert!(loaded[0].confirmed_at.is_some());
        // v11: cliente de la hoja y marca de usado por partida.
        assert_eq!(loaded[0].client_name.as_deref(), Some("María López"));
        assert!(loaded[0].items(Slot::Psu)[0].used);

        // Un ensamble de antes de la migración nace sin cliente y sin marcas.
        let mut viejo = Assembly::new("Sin datos nuevos", QuoteType::Personalizado);
        viejo.set_quantity(Slot::Psu, &p, 1, None).unwrap();
        upsert_assembly(&c, &viejo).unwrap();
        let loaded = load_assemblies(&c).unwrap();
        let viejo = loaded.iter().find(|a| a.name == "Sin datos nuevos").unwrap();
        assert_eq!(viejo.client_name, None);
        assert!(!viejo.items(Slot::Psu)[0].used);
    }

    /// El ensamble se escribe completo en UNA transacción: las 3 partidas,
    /// en slots distintos, sobreviven a la recarga.
    #[test]
    fn upsert_assembly_writes_all_items_in_one_transaction() {
        use crate::domain::assembly::{Assembly, QuoteType, Slot};
        let c = conn();
        let mut asm = Assembly::new("Equipo de 3", QuoteType::Personalizado);
        let psu = product("SKU-TX-1", "54.00", "Fuente");
        let mut ram = product("SKU-TX-2", "80.00", "Memoria");
        ram.kind = crate::domain::component::ComponentKind::Ram;
        ram.list_kind = ram.kind;
        let mut cpu = product("SKU-TX-3", "200.00", "Procesador");
        cpu.kind = crate::domain::component::ComponentKind::Cpu;
        cpu.list_kind = cpu.kind;
        asm.set_quantity(Slot::Psu, &psu, 1, None).unwrap();
        asm.set_quantity(Slot::Ram, &ram, 2, None).unwrap();
        asm.set_quantity(Slot::Cpu, &cpu, 1, None).unwrap();
        upsert_assembly(&c, &asm).unwrap();

        let loaded = load_assemblies(&c).unwrap();
        assert_eq!(loaded.len(), 1);
        let cargado = &loaded[0];
        assert_eq!(cargado.total_quantity(Slot::Psu), 1);
        assert_eq!(cargado.total_quantity(Slot::Ram), 2);
        assert_eq!(cargado.total_quantity(Slot::Cpu), 1);
    }

    #[test]
    fn direct_quotes_and_their_sale_notes_roundtrip() {
        use crate::domain::direct_quote::DirectQuote;
        use crate::domain::sale::{SaleNoteLine, SaleNoteRecord};
        let c = conn();
        let monitor = product("SKU-DQ-1", "3200.00", "Monitor");
        let cable = product("SKU-DQ-2", "150.00", "Cable");
        let mut dq = DirectQuote::new(Some("María López".into()), Some("Ana".into()));
        dq.set_quantity(monitor.id, 2);
        dq.set_quantity(cable.id, 1);
        dq.set_item_used(monitor.id, true);
        dq.quote_number = Some("011226-2".into());
        upsert_direct_quote(&c, &dq).unwrap();
        // Otra sin folio, para ver que las partidas no se mezclan.
        let mut otra = DirectQuote::new(None, None);
        otra.set_quantity(cable.id, 3);
        upsert_direct_quote(&c, &otra).unwrap();

        let loaded = load_direct_quotes(&c).unwrap();
        assert_eq!(loaded.len(), 2);
        let guardada = loaded.iter().find(|q| q.id == dq.id).unwrap();
        assert_eq!(guardada.quote_number.as_deref(), Some("011226-2"));
        assert_eq!(guardada.client_name.as_deref(), Some("María López"));
        assert_eq!(guardada.attended_by.as_deref(), Some("Ana"));
        // Las partidas conservan el orden en que se agregaron.
        assert_eq!(guardada.items.len(), 2);
        assert_eq!(guardada.items[0].component_id, monitor.id);
        assert_eq!(guardada.items[0].quantity, 2);
        assert!(guardada.items[0].used);
        assert_eq!(guardada.items[1].component_id, cable.id);
        let sin_folio = loaded.iter().find(|q| q.id == otra.id).unwrap();
        assert_eq!(sin_folio.quote_number, None);
        assert_eq!(sin_folio.items.len(), 1);
        assert_eq!(sin_folio.items[0].quantity, 3);
        assert!(!sin_folio.items[0].used);

        // La nota ligada conserva la cotización individual de origen.
        let nota = SaleNoteRecord {
            number: "01122026-1".into(),
            quote_number: Some("011226-2".into()),
            assembly_id: None,
            direct_quote_id: Some(dq.id),
            created_at: chrono::Utc::now(),
            lines: vec![SaleNoteLine {
                component_id: monitor.id,
                sku: "SKU-DQ-1".into(),
                description: "Monitor".into(),
                kind: "Monitor".into(),
                serial: "SN-1".into(),
                price: rust_decimal_macros::dec!(62.64),
                line_no: 0,
            }],
        };
        insert_sale_note(&c, &nota).unwrap();
        let notas = load_sale_notes(&c).unwrap();
        assert_eq!(notas.len(), 1);
        assert_eq!(notas[0].direct_quote_id, Some(dq.id));
        assert_eq!(notas[0].quote_number.as_deref(), Some("011226-2"));

        // Borrar una cotización arrastra sus partidas y no toca las notas.
        assert_eq!(delete_direct_quote(&c, &otra.id.to_string()).unwrap(), 1);
        assert_eq!(load_direct_quotes(&c).unwrap().len(), 1);
        assert_eq!(load_sale_notes(&c).unwrap().len(), 1);
    }

    #[test]
    fn counters_and_settings_roundtrip() {
        let c = conn();
        set_counter(&c, "quote", "2026-10-16", 3).unwrap();
        set_counter(&c, "sale_note", "2026-10-16", 1).unwrap();
        assert_eq!(load_counters(&c, "quote").unwrap()["2026-10-16"], 3);
        set_setting(&c, "list_rate", "18.52").unwrap();
        assert_eq!(get_setting(&c, "list_rate").as_deref(), Some("18.52"));
    }

    /// Migración v13 desde una base v12: la partida huérfana desaparece, el
    /// resto sigue íntegro (incluida la columna `used`), `foreign_key_check`
    /// queda vacío, y las claves foráneas nuevas aplican en cascada y
    /// rechazan renglones sin nota.
    #[test]
    fn migration_v13_removes_orphans_and_enforces_integrity() {
        let c = conn_v12();
        c.execute_batch(
            "INSERT INTO assemblies (id, name, created_at, updated_at, quote_type)
             VALUES ('a-1', 'Bueno', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z', 'personalizado'),
                    ('a-2', 'Segundo', '2026-02-01T00:00:00Z', '2026-02-01T00:00:00Z', 'personalizado');
             INSERT INTO assembly_items (assembly_id, slot, component_id, quantity, used)
             VALUES ('a-1', 'psu', '11111111-1111-1111-1111-111111111111', 1, 0),
                    ('a-2', 'ram', '22222222-2222-2222-2222-222222222222', 2, 1),
                    ('fantasma', 'cpu', '33333333-3333-3333-3333-333333333333', 1, 0);
             INSERT INTO sale_notes (number, created_at) VALUES ('N-1', '2026-03-01T00:00:00Z');
             INSERT INTO sale_note_lines (note_number, line_no, sku, description, kind, price_amount)
             VALUES ('N-1', 0, 'SKU-1', 'Monitor', 'Monitor', '100'),
                    ('FANTASMA', 0, 'SKU-2', 'Cable', 'Other', '10');",
        )
        .unwrap();

        migrate_to(&c, None).unwrap();

        let items: i64 = c
            .query_row("SELECT COUNT(*) FROM assembly_items", [], |r| r.get(0))
            .unwrap();
        assert_eq!(items, 2, "solo quedan las partidas de ensambles reales");
        let lineas: i64 = c
            .query_row("SELECT COUNT(*) FROM sale_note_lines", [], |r| r.get(0))
            .unwrap();
        assert_eq!(lineas, 1, "el renglón huérfano desapareció");
        let usadas: i64 = c
            .query_row("SELECT COUNT(*) FROM assembly_items WHERE used = 1", [], |r| r.get(0))
            .unwrap();
        assert_eq!(usadas, 1, "la columna `used` sobrevivió a la recreación");

        let mut stmt = c.prepare("PRAGMA foreign_key_check").unwrap();
        let violaciones = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .unwrap()
            .collect::<rusqlite::Result<Vec<String>>>()
            .unwrap();
        drop(stmt);
        assert!(violaciones.is_empty(), "violaciones: {violaciones:?}");

        // Con las claves foráneas activas, borrar un ensamble arrastra sus
        // partidas y un renglón sin nota se rechaza.
        c.execute("PRAGMA foreign_keys=ON", []).unwrap();
        c.execute("DELETE FROM assemblies WHERE id = 'a-2'", []).unwrap();
        let items: i64 = c
            .query_row("SELECT COUNT(*) FROM assembly_items", [], |r| r.get(0))
            .unwrap();
        assert_eq!(items, 1, "la cascada borra las partidas del ensamble");
        let err = c.execute(
            "INSERT INTO sale_note_lines (note_number, line_no, sku, description, kind, price_amount)
             VALUES ('NO-EXISTE', 0, 'X', 'Y', 'Z', '1')",
            [],
        );
        assert!(err.is_err(), "la FK de sale_note_lines debe rechazar renglones sin nota");
    }

    /// Dos ensambles con el mismo folio en v12: tras migrar solo conserva el
    /// folio el más antiguo y el índice único impide duplicarlo otra vez.
    #[test]
    fn migration_v13_keeps_only_the_oldest_duplicate_folio() {
        let c = conn_v12();
        c.execute_batch(
            "INSERT INTO assemblies (id, name, created_at, updated_at, quote_type, quote_number)
             VALUES ('viejo', 'Viejo', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z', 'preensamble', '010126-1'),
                    ('nuevo', 'Nuevo', '2026-05-01T00:00:00Z', '2026-05-01T00:00:00Z', 'preensamble', '010126-1');",
        )
        .unwrap();

        migrate_to(&c, None).unwrap();

        let folio_viejo: Option<String> = c
            .query_row("SELECT quote_number FROM assemblies WHERE id = 'viejo'", [], |r| r.get(0))
            .unwrap();
        let folio_nuevo: Option<String> = c
            .query_row("SELECT quote_number FROM assemblies WHERE id = 'nuevo'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(
            folio_viejo.as_deref(),
            Some("010126-1"),
            "el más antiguo conserva el folio"
        );
        assert_eq!(folio_nuevo, None, "el duplicado lo pierde");
        let err = c.execute(
            "UPDATE assemblies SET quote_number = '010126-1' WHERE id = 'nuevo'",
            [],
        );
        assert!(err.is_err(), "el índice único debe impedir duplicar el folio");
    }

    /// Migrar dos veces no cambia nada ni falla; en una base nueva
    /// `user_version` termina en 14 y todos los índices nuevos existen.
    #[test]
    fn migration_v13_is_idempotent_and_creates_indexes() {
        let c = conn_v12();
        c.execute_batch(
            "INSERT INTO assemblies (id, name, created_at, updated_at, quote_type, quote_number)
             VALUES ('a-1', 'Uno', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z', 'personalizado', '010126-1');",
        )
        .unwrap();

        migrate_to(&c, None).unwrap();
        migrate_to(&c, None).unwrap();

        let version: i64 = c
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, 15);
        let ensambles: i64 = c
            .query_row("SELECT COUNT(*) FROM assemblies", [], |r| r.get(0))
            .unwrap();
        assert_eq!(ensambles, 1, "la segunda pasada no duplica ni borra");

        for nombre in [
            "idx_assemblies_quote_number_unique",
            "idx_products_brand",
            "idx_products_department",
            "idx_products_kind",
            "idx_products_title_source",
            "idx_product_offers_supplier",
            "idx_assembly_items_component",
            "idx_assembly_items_assembly",
            "idx_direct_quote_items_component",
            "idx_sale_notes_assembly",
            "idx_sale_notes_direct_quote",
            "idx_sale_notes_created_at",
        ] {
            let n: i64 = c
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type = 'index' AND name = ?1",
                    params![nombre],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(n, 1, "falta el índice {nombre}");
        }
    }

    /// Una base v13 gana las dos columnas de la taxonomía y queda en v14;
    /// volver a migrar no las duplica.
    #[test]
    fn migration_v14_adds_subcategory_and_supplier_key() {
        let c = conn_v13();
        let columnas = |tabla: &str, nombre: &str| -> i64 {
            c.query_row(
                "SELECT COUNT(*) FROM pragma_table_info(?1) WHERE name = ?2",
                params![tabla, nombre],
                |r| r.get(0),
            )
            .unwrap()
        };
        assert_eq!(columnas("products", "subcategory"), 0, "v13 no tiene la columna");
        assert_eq!(columnas("product_offers", "supplier_key"), 0, "v13 no tiene la columna");

        migrate_to(&c, None).unwrap();

        let (tipo, notnull, por_omision): (String, i64, Option<String>) = c
            .query_row(
                "SELECT \"type\", \"notnull\", dflt_value FROM pragma_table_info('products')
                 WHERE name = 'subcategory'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(tipo, "TEXT");
        assert_eq!(notnull, 1);
        assert_eq!(por_omision.as_deref(), Some("''"), "nace vacía, no en NULL");
        let (tipo, notnull): (String, i64) = c
            .query_row(
                "SELECT \"type\", \"notnull\" FROM pragma_table_info('product_offers')
                 WHERE name = 'supplier_key'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(tipo, "TEXT");
        assert_eq!(notnull, 0, "la clave es opcional: solo CVA la trae");
        let version: i64 = c
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, 15, "migrar desde v13 llega a la versión actual");

        migrate_to(&c, None).unwrap();
        assert_eq!(columnas("products", "subcategory"), 1, "migrar dos veces no duplica la columna");
        assert_eq!(columnas("product_offers", "supplier_key"), 1);

        // Una base nueva arranca directamente en la versión actual.
        let nueva = conn();
        let version: i64 = nueva
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, 15);
    }

    /// Lo ya guardado recibe la subcategoría propia de su tipo, con los 16
    /// tipos de ensamble; el disco se separa por el tipo que traía en sus
    /// especificaciones y «otro» queda sin clasificar. El relleno corre una
    /// sola vez: no pisa lo que después se corrija.
    ///
    /// El literal de cada tipo sale de serde: así el `CASE` de la migración
    /// se mide contra lo que de verdad se guarda, no contra lo que se leyó.
    #[test]
    fn migration_v14_fills_subcategory_by_kind() {
        let casos = [
            (ComponentKind::Cpu, r#"{"socket":"AM4"}"#, Subcategory::Cpus),
            (ComponentKind::Motherboard, "{}", Subcategory::Motherboards),
            (ComponentKind::Ram, r#"{"ddr":"DDR4"}"#, Subcategory::Ram),
            (
                ComponentKind::Storage,
                r#"{"storage_kind":"hdd","internal":true}"#,
                Subcategory::InternalHdd,
            ),
            (
                ComponentKind::Storage,
                r#"{"storage_kind":"ssd","internal":true}"#,
                Subcategory::InternalSsd,
            ),
            (ComponentKind::Storage, "{}", Subcategory::InternalSsd),
            (ComponentKind::Psu, r#"{"wattage":650}"#, Subcategory::Psus),
            (ComponentKind::Case, r#"{"includes_psu":false}"#, Subcategory::Cases),
            (ComponentKind::CoolerAir, "{}", Subcategory::AirCoolers),
            (ComponentKind::CoolerLiquid, "{}", Subcategory::LiquidCoolers),
            (ComponentKind::Gpu, r#"{"vram":"8GB"}"#, Subcategory::Gpus),
            (ComponentKind::Monitor, r#"{"inches":"24"}"#, Subcategory::Monitors),
            (ComponentKind::Keyboard, "{}", Subcategory::Keyboards),
            (ComponentKind::Mouse, "{}", Subcategory::Mice),
            (ComponentKind::KeyboardMouseKit, "{}", Subcategory::KeyboardMouseKits),
            (ComponentKind::ExpansionCard, "{}", Subcategory::ExpansionCards),
            (ComponentKind::Software, "{}", Subcategory::SoftwareLicenses),
            (ComponentKind::Other, "{}", Subcategory::Unclassified),
        ];
        let c = conn_v13();
        catalogos_de_prueba(&c);
        for (i, (kind, specs, _)) in casos.iter().enumerate() {
            let literal = serde_json::to_value(kind).unwrap();
            insertar_maestro_v13(&c, &format!("MIG-{i}"), literal.as_str().unwrap(), specs);
        }
        // Especificaciones ilegibles y un tipo que la app ya no conoce: no
        // deben impedir que la app arranque.
        insertar_maestro_v13(&c, "ROTO-JSON", "storage", "{no es json");
        insertar_maestro_v13(&c, "ROTO-TIPO", "tipo-retirado", "{}");

        migrate_to(&c, None).unwrap();

        for (i, (kind, specs, esperada)) in casos.iter().enumerate() {
            let sku = format!("MIG-{i}");
            assert_eq!(subcategory_guardada(&c, &sku), esperada.code(), "{kind:?} con {specs}");
            // El relleno coincide con lo que el cargador deduce para una fila
            // sin subcategoría: migrar o no migrar da el mismo resultado.
            let specs: Specs = serde_json::from_str(specs).unwrap();
            assert_eq!(Subcategory::fallback_for(*kind, &specs), *esperada, "{kind:?}");
        }
        assert_eq!(subcategory_guardada(&c, "ROTO-JSON"), "internal_ssd");
        assert_eq!(subcategory_guardada(&c, "ROTO-TIPO"), "unclassified");

        // Migrar otra vez no vuelve a rellenar.
        c.execute("UPDATE products SET subcategory = 'mice' WHERE sku = 'MIG-0'", [])
            .unwrap();
        migrate_to(&c, None).unwrap();
        assert_eq!(subcategory_guardada(&c, "MIG-0"), "mice");
    }

    /// La migración v15 agrega quién atiende y la fecha de archivado; las
    /// cotizaciones existentes copian el «Atiende por defecto» de Ajustes
    /// (vacío o ausente queda en `None`) y conservan sus partidas.
    #[test]
    fn migracion_v15_agrega_atiende_y_archivado() {
        let c = conn_v14();
        c.execute(
            "INSERT INTO assemblies (id, name, created_at, updated_at, quote_type)
             VALUES ('a-1', 'Cotización vieja', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z', 'personalizado')",
            [],
        )
        .unwrap();
        c.execute(
            "INSERT INTO assembly_items (assembly_id, slot, component_id, quantity, used)
             VALUES ('a-1', 'psu', '11111111-1111-1111-1111-111111111111', 1, 0)",
            [],
        )
        .unwrap();
        set_setting(&c, "empresa_atiende", "  Haru ").unwrap();
        migrate_to(&c, None).unwrap();
        let version: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(version, 15);
        let columna = |nombre: &str| -> i64 {
            c.query_row(
                "SELECT COUNT(*) FROM pragma_table_info('assemblies') WHERE name = ?1",
                params![nombre],
                |r| r.get(0),
            )
            .unwrap()
        };
        assert_eq!(columna("attended_by"), 1);
        assert_eq!(columna("archived_at"), 1);
        let columna = |nombre: &str| -> i64 {
            c.query_row(
                "SELECT COUNT(*) FROM pragma_table_info('direct_quotes') WHERE name = ?1",
                params![nombre],
                |r| r.get(0),
            )
            .unwrap()
        };
        assert_eq!(columna("archived_at"), 1);

        let asms = load_assemblies(&c).unwrap();
        assert_eq!(asms.len(), 1);
        assert_eq!(asms[0].attended_by.as_deref(), Some("Haru"), "recortado del ajuste");
        assert_eq!(asms[0].archived_at, None);
        assert_eq!(asms[0].items(Slot::Psu).len(), 1, "conserva sus partidas");

        // Con el ajuste vacío o ausente, queda None.
        let c = conn_v14();
        c.execute(
            "INSERT INTO assemblies (id, name, created_at, updated_at, quote_type)
             VALUES ('a-2', 'Otra', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z', 'personalizado')",
            [],
        )
        .unwrap();
        set_setting(&c, "empresa_atiende", "   ").unwrap();
        migrate_to(&c, None).unwrap();
        let asms = load_assemblies(&c).unwrap();
        assert_eq!(asms[0].attended_by, None, "ajuste vacío queda None");

        let c = conn_v14();
        c.execute(
            "INSERT INTO assemblies (id, name, created_at, updated_at, quote_type)
             VALUES ('a-3', 'Tercera', '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z', 'preensamble')",
            [],
        )
        .unwrap();
        migrate_to(&c, None).unwrap();
        let asms = load_assemblies(&c).unwrap();
        assert_eq!(asms[0].attended_by, None, "ajuste ausente queda None");
    }

    /// Guardar y leer una cotización conserva quién atiende y la fecha de
    /// archivado; quitar la fecha la borra de la base.
    #[test]
    fn assemblies_roundtrip_con_atiende_y_archivado() {
        let dir = std::env::temp_dir().join(format!("genpresu-db-{}", Uuid::new_v4()));
        let c = conn();
        let mut asm = Assembly::new("Con atiende", crate::domain::assembly::QuoteType::Personalizado);
        asm.set_attended_by(Some(" Haru ".into()));
        asm.archived_at = Some(chrono::Utc::now());
        upsert_assembly(&c, &asm).unwrap();
        let leidos = load_assemblies(&c).unwrap();
        assert_eq!(leidos.len(), 1);
        assert_eq!(leidos[0].attended_by.as_deref(), Some("Haru"));
        assert!(leidos[0].archived_at.is_some());

        // Al guardar sin fecha, se quita.
        asm.archived_at = None;
        upsert_assembly(&c, &asm).unwrap();
        let leidos = load_assemblies(&c).unwrap();
        assert_eq!(leidos[0].archived_at, None);
        let _ = dir;
    }

    /// Lo mismo para una cotización individual.
    #[test]
    fn direct_quotes_roundtrip_con_archivado() {
        let c = conn();
        let mut q = DirectQuote::new(Some("Cliente".into()), Some("Haru".into()));
        q.archived_at = Some(chrono::Utc::now());
        upsert_direct_quote(&c, &q).unwrap();
        let leidos = load_direct_quotes(&c).unwrap();
        assert_eq!(leidos.len(), 1);
        assert!(leidos[0].archived_at.is_some());

        q.archived_at = None;
        upsert_direct_quote(&c, &q).unwrap();
        let leidos = load_direct_quotes(&c).unwrap();
        assert_eq!(leidos[0].archived_at, None);
    }

    /// Un renglón que nunca se clasificó (columna vacía, o con un código que
    /// la taxonomía ya no conoce) carga con la subcategoría propia de su tipo.
    #[test]
    fn load_products_falls_back_to_the_kind_subcategory() {
        let c = conn();
        for (sku, kind, specs, esperada) in [
            ("VACIA-FUENTE", ComponentKind::Psu, Specs::default(), Subcategory::Psus),
            (
                "VACIA-HDD",
                ComponentKind::Storage,
                Specs {
                    storage_kind: Some(crate::domain::component::StorageKind::Hdd),
                    ..Default::default()
                },
                Subcategory::InternalHdd,
            ),
            ("VACIA-SSD", ComponentKind::Storage, Specs::default(), Subcategory::InternalSsd),
            ("VACIA-OTRO", ComponentKind::Other, Specs::default(), Subcategory::Unclassified),
        ] {
            let mut p = product(sku, "10", "Producto sin clasificar");
            p.kind = kind;
            p.subcategory = Subcategory::Unclassified;
            p.specs = specs.clone();
            p.list_kind = kind;
            p.list_specs = specs;
            upsert_master(&c, &p, true, true).unwrap();
            // Sin clasificar, el alta guarda la subcategoría propia del tipo.
            assert_eq!(subcategory_guardada(&c, sku), esperada.code(), "{sku}: alta");
            // Un renglón que nunca se clasificó: la columna quedó vacía.
            c.execute("UPDATE products SET subcategory = '' WHERE sku = ?1", params![sku])
                .unwrap();
            let cargado = find_by_sku(&c, sku, &rate(dec!(19))).unwrap().unwrap();
            assert_eq!(cargado.subcategory, esperada, "{sku}: columna vacía");
        }

        c.execute(
            "UPDATE products SET subcategory = 'codigo-retirado' WHERE sku = 'VACIA-OTRO'",
            [],
        )
        .unwrap();
        let cargado = find_by_sku(&c, "VACIA-OTRO", &rate(dec!(19))).unwrap().unwrap();
        assert_eq!(
            cargado.subcategory,
            Subcategory::Unclassified,
            "un código desconocido no rompe la carga"
        );
    }

    /// La columna manda sobre la propia del tipo, y una subcategoría
    /// corregida a mano manda sobre la columna.
    #[test]
    fn load_products_reads_the_stored_subcategory_and_the_override_wins() {
        let c = conn();
        let p = product("COL-RED", "10", "Tarjeta de red");
        upsert_master(&c, &p, true, true).unwrap();
        let carga = || find_by_sku(&c, "COL-RED", &rate(dec!(19))).unwrap().unwrap();

        c.execute(
            "UPDATE products SET subcategory = 'network_cards' WHERE sku = 'COL-RED'",
            [],
        )
        .unwrap();
        assert_eq!(carga().subcategory, Subcategory::NetworkCards);
        assert_eq!(carga().overrides.subcategory, None, "sin corrección no hay protección");

        c.execute(
            r#"UPDATE products SET overrides = '{"subcategory":"mice"}' WHERE sku = 'COL-RED'"#,
            [],
        )
        .unwrap();
        let cargado = carga();
        assert_eq!(cargado.subcategory, Subcategory::Mice, "la corrección gana sobre la columna");
        assert_eq!(cargado.overrides.subcategory, Some(Subcategory::Mice));
        assert_eq!(
            cargado.kind,
            ComponentKind::Psu,
            "sin corrección de tipo, el tipo sigue siendo el de la lista"
        );
    }

    /// Editar la subcategoría de un SKU de lista la protege igual que el
    /// tipo: la que difiere de la lista queda en `overrides` y la carga la
    /// respeta; la que coincide no deja corrección. En una captura manual
    /// (sin oferta de lista) se escribe directo.
    #[test]
    fn manual_subcategory_is_protected_as_an_override() {
        let c = conn();
        let mut p = product("SUB-LISTA", "10", "PRODUCTO DE PRUEBA SUB LISTA");
        p.kind = ComponentKind::Other;
        p.subcategory = Subcategory::Unclassified;
        p.specs = Specs::default();
        p.list_kind = ComponentKind::Other;
        p.list_specs = Specs::default();
        upsert_master(&c, &p, true, true).unwrap();
        let carga = || find_by_sku(&c, "SUB-LISTA", &rate(dec!(19))).unwrap().unwrap();
        let editar = |kind: ComponentKind, subcategory: Subcategory| {
            update_master_manual(
                &c,
                &p.id.to_string(),
                &p.description,
                "TEST",
                Condition::Nuevo,
                kind,
                subcategory,
                &Specs::default(),
                true,
            )
            .unwrap()
        };
        let overrides_crudos = || -> String {
            c.query_row(
                "SELECT overrides FROM products WHERE sku = 'SUB-LISTA'",
                [],
                |r| r.get(0),
            )
            .unwrap()
        };

        // Distinta de la lista, y con tipo de ensamble: ambas van a overrides.
        editar(ComponentKind::Mouse, Subcategory::Mice);
        assert_eq!(overrides_crudos(), r#"{"kind":"mouse","subcategory":"mice"}"#);
        assert_eq!(subcategory_guardada(&c, "SUB-LISTA"), "unclassified", "la lista no se toca");
        let cargado = carga();
        assert_eq!((cargado.kind, cargado.subcategory), (ComponentKind::Mouse, Subcategory::Mice));
        assert_eq!(cargado.list_kind, ComponentKind::Other);
        assert_eq!(cargado.overrides.subcategory, Some(Subcategory::Mice));

        // Solo la subcategoría, sin tipo de ensamble: el tipo no se protege.
        editar(ComponentKind::Other, Subcategory::Cables);
        assert_eq!(overrides_crudos(), r#"{"subcategory":"cables"}"#);
        let cargado = carga();
        assert_eq!((cargado.kind, cargado.subcategory), (ComponentKind::Other, Subcategory::Cables));

        // Igual a la lista: no hay corrección.
        editar(ComponentKind::Other, Subcategory::Unclassified);
        assert_eq!(overrides_crudos(), "{}");
        let cargado = carga();
        assert_eq!(cargado.subcategory, Subcategory::Unclassified);
        assert_eq!(cargado.overrides, Overrides::default());

        // Un código que ya no existe en la lista cuenta como distinto.
        c.execute(
            "UPDATE products SET subcategory = 'codigo-retirado' WHERE sku = 'SUB-LISTA'",
            [],
        )
        .unwrap();
        assert_eq!(carga().subcategory, Subcategory::Unclassified, "la carga no rompe");
        editar(ComponentKind::Other, Subcategory::Cables);
        assert_eq!(overrides_crudos(), r#"{"subcategory":"cables"}"#);
        assert_eq!(carga().subcategory, Subcategory::Cables);

        // Captura manual (sin oferta de lista): se escribe directo.
        let mut m = product("SUB-MANUAL", "10", "PRODUCTO DE PRUEBA SUB MANUAL");
        m.source = ComponentSource::Manual;
        m.supplier = "manual".into();
        upsert_master(&c, &m, true, true).unwrap();
        update_master_manual(
            &c,
            &m.id.to_string(),
            &m.description,
            "TEST",
            Condition::Nuevo,
            ComponentKind::Mouse,
            Subcategory::Mice,
            &Specs::default(),
            false,
        )
        .unwrap();
        let cargado = find_by_sku(&c, "SUB-MANUAL", &rate(dec!(19))).unwrap().unwrap();
        assert_eq!((cargado.kind, cargado.subcategory), (ComponentKind::Mouse, Subcategory::Mice));
        assert_eq!(subcategory_guardada(&c, "SUB-MANUAL"), "mice");
        assert_eq!(cargado.overrides, Overrides::default(), "sin lista no hay nada que proteger");
    }

    /// La clave propia del proveedor se guarda con la oferta y se vuelve a
    /// leer, también al reimportar con otra clave.
    #[test]
    fn upsert_offer_keeps_the_supplier_key() {
        let c = conn();
        let mut p = product("CLAVE-1", "10", "Producto de CVA con clave");
        p.supplier = "cva".into();
        p.offers = vec![oferta("cva", "10", Some("AC-1"))];
        upsert_master(&c, &p, true, true).unwrap();
        upsert_offer(&c, &p).unwrap();
        let clave = || {
            find_by_sku(&c, "CLAVE-1", &rate(dec!(19)))
                .unwrap()
                .unwrap()
                .offers[0]
                .supplier_key
                .clone()
        };
        assert_eq!(clave().as_deref(), Some("AC-1"));

        // Reimportar con otra clave la actualiza: no deja la vieja.
        p.offers[0].supplier_key = Some("AC-2".into());
        upsert_offer(&c, &p).unwrap();
        assert_eq!(clave().as_deref(), Some("AC-2"));

        // Un proveedor sin clave la deja vacía.
        let mut s = product("SIN-CLAVE", "10", "Producto de arroba");
        s.offers = vec![oferta("arroba", "10", None)];
        upsert_master(&c, &s, true, true).unwrap();
        upsert_offer(&c, &s).unwrap();
        let sin = find_by_sku(&c, "SIN-CLAVE", &rate(dec!(19))).unwrap().unwrap();
        assert_eq!(sin.offers[0].supplier_key, None);
    }

    /// Una sola regla de existencia de CVA para las dos vías: ensamble =
    /// Disp + Retail CDMX + CD México; venta individual = todos los almacenes.
    #[test]
    fn cva_stock_rule_is_one_for_both_origins() {
        let c = conn();
        let oferta_cva = |sku: &str, almacenes: &[(&str, u32)]| {
            let mut p = product(sku, "10", "Producto de CVA");
            p.supplier = "cva".into();
            for (almacen, cantidad) in almacenes {
                p.offer_stocks.insert((*almacen).to_string(), *cantidad);
            }
            upsert_master(&c, &p, true, true).unwrap();
            upsert_offer(&c, &p).unwrap();
        };
        // Vía feed: Disp, CD México y una sucursal.
        oferta_cva(
            "CVA-FEED",
            &[("disp", 3), ("retail_cdmx", 0), ("cdm_mexico", 2), ("ventas_guadalajara", 7)],
        );
        // Vía Excel: solo trae Disp y Disp CD.
        oferta_cva("CVA-EXCEL", &[("disp", 4), ("disp_cd", 6)]);
        // Solo en una sucursal de estado: nada para ensamble.
        oferta_cva("CVA-ESTADO", &[("ventas_monterrey", 9)]);

        let carga = |sku: &str| find_by_sku(&c, sku, &rate(dec!(19))).unwrap().unwrap();
        let feed = carga("CVA-FEED");
        assert_eq!(feed.stock_ensamble_total, 5, "3 de Disp + 2 de CD México");
        assert_eq!(feed.stock_individual_total, 12, "todos los almacenes");
        assert_eq!(
            feed.offers[0].stock_label,
            "Disp 3 · Disp CD 0 · CDM 2 · Retail CDMX 0 (+1 suc.)"
        );

        let excel = carga("CVA-EXCEL");
        assert_eq!(excel.stock_ensamble_total, 4, "igual que siempre: Disp");
        assert_eq!(excel.stock_individual_total, 10, "Disp + Disp CD");
        assert_eq!(excel.offers[0].stock_label, "Disp 4 · Disp CD 6 · CDM 0 · Retail CDMX 0");

        let estado = carga("CVA-ESTADO");
        assert_eq!((estado.stock_ensamble_total, estado.stock_individual_total), (0, 9));
        assert_eq!(estado.offers[0].stock_label, "Disp 0 · Disp CD 0 · CDM 0 · Retail CDMX 0 (+1 suc.)");
    }

    /// Atomicidad de la nota ligada (cierre de la Tarea 2): si la segunda
    /// escritura de la transacción falla (folio duplicado de la cotización),
    /// la función devuelve error, la nota nueva no queda escrita y la nota
    /// anterior sigue intacta con todos sus renglones.
    #[test]
    fn insert_sale_note_with_quote_rolls_back_on_mid_write_failure() {
        use crate::domain::direct_quote::DirectQuote;
        use crate::domain::sale::{SaleNoteLine, SaleNoteRecord};
        let c = conn();
        let monitor = product("SKU-AT-1", "3200.00", "Monitor");

        // Nota previa, intacta tras el fallo.
        let mut dq1 = DirectQuote::new(Some("Cliente 1".into()), None);
        dq1.quote_number = Some("FOLIO-A".into());
        let nota1 = SaleNoteRecord {
            number: "N-1".into(),
            quote_number: None,
            assembly_id: None,
            direct_quote_id: Some(dq1.id),
            created_at: chrono::Utc::now(),
            lines: vec![
                SaleNoteLine {
                    component_id: monitor.id,
                    sku: "SKU-AT-1".into(),
                    description: "Monitor".into(),
                    kind: "Monitor".into(),
                    serial: "SN-1".into(),
                    price: rust_decimal_macros::dec!(100),
                    line_no: 0,
                },
                SaleNoteLine {
                    component_id: monitor.id,
                    sku: "SKU-AT-1".into(),
                    description: "Monitor".into(),
                    kind: "Monitor".into(),
                    serial: "SN-2".into(),
                    price: rust_decimal_macros::dec!(100),
                    line_no: 1,
                },
            ],
        };
        insert_sale_note_with_quote(&c, &nota1, &dq1).unwrap();

        // Segunda nota cuya cotización repite el folio FOLIO-A: la escritura
        // de la cotización falla a mitad de la transacción.
        let mut dq2 = DirectQuote::new(Some("Cliente 2".into()), None);
        dq2.quote_number = Some("FOLIO-A".into());
        let nota2 = SaleNoteRecord {
            number: "N-2".into(),
            quote_number: None,
            assembly_id: None,
            direct_quote_id: Some(dq2.id),
            created_at: chrono::Utc::now(),
            lines: vec![SaleNoteLine {
                component_id: monitor.id,
                sku: "SKU-AT-1".into(),
                description: "Monitor".into(),
                kind: "Monitor".into(),
                serial: "SN-3".into(),
                price: rust_decimal_macros::dec!(100),
                line_no: 0,
            }],
        };
        assert!(
            insert_sale_note_with_quote(&c, &nota2, &dq2).is_err(),
            "el folio duplicado debe hacer fallar la escritura"
        );

        // Rollback completo: ni la nota N-2 ni sus renglones quedaron.
        let notas = load_sale_notes(&c).unwrap();
        assert_eq!(notas.len(), 1, "solo sobrevive la nota N-1");
        assert_eq!(notas[0].number, "N-1");
        assert_eq!(notas[0].lines.len(), 2, "la nota anterior conserva sus renglones");
        let cotizaciones = load_direct_quotes(&c).unwrap();
        assert_eq!(cotizaciones.len(), 1, "solo la cotización de la primera nota");
    }

    // --- Mantenimiento del catálogo ---

    use crate::domain::assembly::{Assembly, QuoteType, Slot};
    use crate::domain::component::StorageKind;
    use crate::domain::direct_quote::DirectQuote;
    use crate::domain::sale::{SaleNoteLine, SaleNoteRecord};

    const TABLAS_DEL_MANTENIMIENTO: &[&str] = &[
        "products",
        "product_offers",
        "offer_stock",
        "offer_overrides",
        "offer_promos",
        "assembly_items",
        "direct_quote_items",
        "sale_note_lines",
    ];

    /// Todas las filas de una tabla como texto, para comparar antes y después.
    fn volcado(c: &Connection, tabla: &str) -> Vec<String> {
        let mut stmt = c.prepare(&format!("SELECT * FROM {tabla} ORDER BY rowid")).unwrap();
        let columnas = stmt.column_count();
        stmt.query_map([], |r| {
            (0..columnas)
                .map(|i| Ok(format!("{:?}", r.get_ref(i)?)))
                .collect::<rusqlite::Result<Vec<String>>>()
        })
        .unwrap()
        .map(|fila| fila.unwrap().join(" | "))
        .collect()
    }

    fn foto(c: &Connection) -> Vec<Vec<String>> {
        TABLAS_DEL_MANTENIMIENTO.iter().map(|t| volcado(c, t)).collect()
    }

    /// Nombres de los archivos que hay junto a la base.
    fn archivos_junto_a_la_base(c: &Connection) -> Vec<String> {
        let dir = Path::new(c.path().unwrap()).parent().unwrap().to_path_buf();
        let mut nombres: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        nombres.sort();
        nombres
    }

    fn filas(c: &Connection, sql: &str, sku: &str) -> i64 {
        c.query_row(sql, params![sku], |r| r.get(0)).unwrap()
    }

    /// Un producto de lista con su oferta: el proveedor decide en qué almacén
    /// va la existencia.
    fn con_oferta(
        c: &Connection,
        sku: &str,
        departamento: &str,
        descripcion: &str,
        proveedor: &str,
        existencia: u32,
        clave: Option<&str>,
    ) -> Component {
        let mut p = product(sku, "100", descripcion);
        p.department = departamento.into();
        p.supplier = proveedor.into();
        p.offers = vec![oferta(proveedor, "100", clave)];
        if existencia > 0 {
            let almacen = match proveedor {
                "cva" => "retail_cdmx",
                "pch" => "pch_existencia",
                "manual" => "manual_existencia",
                _ => "a_cen",
            };
            p.offer_stocks.insert(almacen.into(), existencia);
        }
        upsert_master(c, &p, true, true).unwrap();
        upsert_offer(c, &p).unwrap();
        p
    }

    fn promo_de_prueba() -> OfferPromoRow {
        OfferPromoRow {
            clave: Some("P-1".into()),
            descripcion: Some("PROMO DE PRUEBA".into()),
            vencimiento: None,
            precio_descuento: Some("90".into()),
            moneda: Some("Pesos".into()),
            disponible: Some(9),
        }
    }

    /// El caso de la fusión: un gemelo limpio con su oferta de arroba, un
    /// duplicado con coma (oferta de CVA con existencia, clave, promoción y
    /// corrección de precio) usado en una cotización, una venta individual y
    /// una nota; un SKU con coma sin gemelo y otro sin código utilizable.
    fn montar_caso_de_fusion(c: &Connection) {
        con_oferta(c, "ABC-1", "COMPONENTES", "GABINETE DE PRUEBA ATX", "arroba", 2, None);
        let dup = con_oferta(c, "ABC-1,7501234567890", "GABINETES", "GABINETE DE PRUEBA ATX", "cva", 4, Some("CL-DUP"));
        c.execute(
            "UPDATE products SET barcode = '7501234567890' WHERE id = ?1",
            params![dup.id.to_string()],
        )
        .unwrap();
        upsert_offer_promo(c, "ABC-1,7501234567890", "cva", Some(&promo_de_prueba())).unwrap();
        set_offer_override(
            c,
            "ABC-1,7501234567890",
            "cva",
            Some(&Money::mxp(dec!(90))),
            None,
        )
        .unwrap();

        let mut asm = Assembly::new("Equipo", QuoteType::Personalizado);
        asm.set_quantity(Slot::Psu, &dup, 2, Some("cva".into())).unwrap();
        upsert_assembly(c, &asm).unwrap();
        let mut dq = DirectQuote::new(None, None);
        dq.set_quantity(dup.id, 3);
        upsert_direct_quote(c, &dq).unwrap();
        insert_sale_note(
            c,
            &SaleNoteRecord {
                number: "NOTA-M-1".into(),
                quote_number: None,
                assembly_id: Some(asm.id),
                direct_quote_id: None,
                created_at: chrono::Utc::now(),
                lines: vec![SaleNoteLine {
                    component_id: dup.id,
                    sku: dup.sku.clone(),
                    description: "GABINETE DE PRUEBA ATX".into(),
                    kind: "Case".into(),
                    serial: String::new(),
                    price: dec!(100),
                    line_no: 0,
                }],
            },
        )
        .unwrap();

        con_oferta(c, "SIN-GEMELO,7501234567891", "ACCESORIOS", "CABLE DE PRUEBA", "cva", 1, None);
        con_oferta(c, "N/A,7501234567892", "ACCESORIOS", "SERVICIO DE PRUEBA", "cva", 1, None);
    }

    /// Simular no escribe nada: ni la base ni un respaldo (RF-09, CA-1).
    #[test]
    fn merge_dry_run_writes_nothing() {
        let mut c = conn();
        catalogos_de_prueba(&c);
        montar_caso_de_fusion(&c);
        let antes = foto(&c);
        let archivos_antes = archivos_junto_a_la_base(&c);

        let reporte = merge_duplicate_skus(&mut c, false).unwrap();
        assert!(!reporte.aplicado);
        assert_eq!(reporte.respaldo, None);
        assert_eq!(reporte.fusiones.len(), 1, "{reporte:?}");
        assert_eq!(reporte.renombres.len(), 1);
        assert_eq!(reporte.sin_codigo, 1);
        // El informe de la simulación es el de la aplicación (lo comprueba
        // `merge_simulation_sees_the_twin_created_by_an_earlier_rename`).
        assert_eq!(foto(&c), antes, "la base queda igual");
        assert_eq!(archivos_junto_a_la_base(&c), archivos_antes, "no se crea respaldo");
    }

    /// Al aplicar, las ofertas pasan al conservado con todo lo que cuelga de
    /// ellas y los renglones de cotizaciones y notas lo apuntan.
    #[test]
    fn merge_moves_offers_and_repoints_quote_lines() {
        let mut c = conn();
        catalogos_de_prueba(&c);
        montar_caso_de_fusion(&c);
        let r = rate(dec!(19));
        let id_conservado = find_by_sku(&c, "ABC-1", &r).unwrap().unwrap().id;

        let reporte = merge_duplicate_skus(&mut c, true).unwrap();
        assert!(reporte.aplicado);
        assert_eq!(reporte.fusiones.len(), 1);
        let fusion = &reporte.fusiones[0];
        assert_eq!(fusion.sku, "ABC-1");
        assert_eq!(fusion.sku_duplicado, "ABC-1,7501234567890");
        assert_eq!(fusion.ofertas_movidas, ["cva"]);
        assert!(fusion.ofertas_descartadas.is_empty(), "{reporte:?}");
        assert!(!fusion.correccion_descartada);

        // El duplicado desaparece; el conservado conserva su id y gana el
        // código de barras.
        assert_eq!(count_products(&c), 3, "conservado, el renombrado y el sin código");
        assert!(!sku_exists(&c, "ABC-1,7501234567890").unwrap());
        let kept = find_by_sku(&c, "ABC-1", &r).unwrap().unwrap();
        assert_eq!(kept.id, id_conservado);
        assert_eq!(kept.barcode.as_deref(), Some("7501234567890"));

        // La oferta de CVA viaja entera: clave, existencias, promoción y
        // corrección de precio.
        let cva = kept.offers.iter().find(|o| o.supplier == "cva").unwrap();
        assert_eq!(cva.supplier_key.as_deref(), Some("CL-DUP"));
        assert_eq!(cva.stocks.get("retail_cdmx"), Some(&4));
        assert_eq!(cva.price.amount, dec!(90), "la corrección de precio sigue puesta");
        assert!(cva.price_overridden);
        assert!(kept.offers.iter().any(|o| o.supplier == "arroba"), "la suya no se toca");
        assert_eq!(filas(&c, "SELECT COUNT(*) FROM offer_promos WHERE sku = ?1 AND supplier = 'cva'", "ABC-1"), 1);
        assert_eq!(filas(&c, "SELECT COUNT(*) FROM offer_stock WHERE sku = ?1 AND supplier = 'cva'", "ABC-1"), 1);

        // Los renglones apuntan al conservado, con su cantidad y su proveedor.
        let ensambles = load_assemblies(&c).unwrap();
        assert_eq!(ensambles.len(), 1);
        assert_eq!(ensambles[0].total_quantity(Slot::Psu), 2);
        let item = &ensambles[0].items(Slot::Psu)[0];
        assert_eq!(item.component_id, id_conservado);
        assert_eq!(item.supplier.as_deref(), Some("cva"));
        let cotizaciones = load_direct_quotes(&c).unwrap();
        assert_eq!(cotizaciones[0].items.len(), 1);
        assert_eq!(cotizaciones[0].items[0].component_id, id_conservado);
        assert_eq!(cotizaciones[0].items[0].quantity, 3);
        assert_eq!(load_sale_notes(&c).unwrap()[0].lines[0].component_id, id_conservado);

        // Sin gemelo: solo se le quita la coma, con su oferta. Sin código: intacto.
        let renombrado = find_by_sku(&c, "SIN-GEMELO", &r).unwrap().unwrap();
        assert_eq!(renombrado.offers.len(), 1);
        assert_eq!(reporte.renombres[0].sku, "SIN-GEMELO");
        assert_eq!(reporte.renombres[0].sku_anterior, "SIN-GEMELO,7501234567891");
        assert!(sku_exists(&c, "N/A,7501234567892").unwrap());
    }

    /// Sin gemelo no se fusiona nada: es el mismo producto con el SKU sin
    /// coma, y sus ofertas viajan con todo lo que cuelga de ellas.
    #[test]
    fn merge_renames_the_sku_when_there_is_no_twin() {
        let mut c = conn();
        catalogos_de_prueba(&c);
        let viejo_sku = "SIN-GEMELO,7501234567891";
        let viejo = con_oferta(&c, viejo_sku, "ACCESORIOS", "CABLE DE PRUEBA", "cva", 3, Some("CL-1"));
        c.execute(
            "UPDATE products SET barcode = '7501234567891' WHERE id = ?1",
            params![viejo.id.to_string()],
        )
        .unwrap();
        upsert_offer_promo(&c, viejo_sku, "cva", Some(&promo_de_prueba())).unwrap();
        set_offer_override(&c, viejo_sku, "cva", Some(&Money::mxp(dec!(90))), Some(7)).unwrap();
        let mut asm = Assembly::new("Equipo", QuoteType::Personalizado);
        asm.set_quantity(Slot::Extra, &viejo, 1, Some("cva".into())).unwrap();
        upsert_assembly(&c, &asm).unwrap();

        let reporte = merge_duplicate_skus(&mut c, true).unwrap();
        assert!(reporte.fusiones.is_empty());
        assert_eq!(reporte.renombres.len(), 1);
        assert_eq!(reporte.renombres[0].sku, "SIN-GEMELO");
        assert_eq!(reporte.renombres[0].sku_anterior, viejo_sku);
        assert_eq!(reporte.renombres[0].descripcion, "CABLE DE PRUEBA");

        assert!(!sku_exists(&c, viejo_sku).unwrap());
        let nuevo = find_by_sku(&c, "SIN-GEMELO", &rate(dec!(19))).unwrap().unwrap();
        assert_eq!(nuevo.id, viejo.id, "es el mismo producto");
        assert_eq!(nuevo.barcode.as_deref(), Some("7501234567891"));
        assert_eq!(nuevo.offers.len(), 1);
        let cva = &nuevo.offers[0];
        assert_eq!(cva.supplier_key.as_deref(), Some("CL-1"));
        assert_eq!(cva.stocks.get("retail_cdmx"), Some(&3));
        assert_eq!(cva.price.amount, dec!(90), "la corrección de precio viaja");
        assert_eq!(filas(&c, "SELECT COUNT(*) FROM offer_promos WHERE sku = ?1", "SIN-GEMELO"), 1);
        for tabla in ["product_offers", "offer_stock", "offer_overrides", "offer_promos"] {
            assert_eq!(filas(&c, &format!("SELECT COUNT(*) FROM {tabla} WHERE sku = ?1"), viejo_sku), 0, "{tabla}");
        }
        // El renglón de la cotización sigue siendo válido: el id no cambió.
        assert_eq!(load_assemblies(&c).unwrap()[0].items(Slot::Extra)[0].component_id, viejo.id);
        // Fuera de la transacción las claves foráneas vuelven a revisarse en
        // el momento: una existencia no puede apuntar a un SKU sin oferta.
        assert!(
            c.execute("UPDATE offer_stock SET sku = 'SKU-SIN-OFERTA' WHERE sku = 'SIN-GEMELO'", []).is_err(),
            "las claves foráneas vuelven a revisarse al momento"
        );
    }

    /// El conservado gana el código de barras y la corrección manual que no
    /// tiene; si los dos traen corrección, manda la del conservado.
    #[test]
    fn merge_keeps_barcode_and_manual_correction() {
        let mut c = conn();
        catalogos_de_prueba(&c);
        // A: el conservado no tiene nada; el duplicado trae las dos cosas.
        con_oferta(&c, "A-1", "COMPONENTES", "GABINETE A", "arroba", 1, None);
        let a = con_oferta(&c, "A-1,111", "GABINETES", "GABINETE A", "cva", 1, None);
        c.execute(
            "UPDATE products SET barcode = '7500000000111',
                 overrides = '{\"specs\":{\"includes_psu\":false}}' WHERE id = ?1",
            params![a.id.to_string()],
        )
        .unwrap();
        // B: los dos traen corrección.
        con_oferta(&c, "B-1", "COMPONENTES", "GABINETE B", "arroba", 1, None);
        con_oferta(&c, "B-1,222", "GABINETES", "GABINETE B", "cva", 1, None);
        c.execute_batch(
            "UPDATE products SET barcode = '7500000000222', overrides = '{\"kind\":\"ram\"}' WHERE sku = 'B-1';
             UPDATE products SET barcode = '7500000000223', overrides = '{\"kind\":\"gpu\"}' WHERE sku = 'B-1,222';",
        )
        .unwrap();
        // C: solo el conservado trae corrección.
        con_oferta(&c, "C-1", "COMPONENTES", "GABINETE C", "arroba", 1, None);
        con_oferta(&c, "C-1,333", "GABINETES", "GABINETE C", "cva", 1, None);
        c.execute(
            "UPDATE products SET overrides = '{\"kind\":\"gpu\"}' WHERE sku = 'C-1'",
            [],
        )
        .unwrap();

        let reporte = merge_duplicate_skus(&mut c, true).unwrap();
        assert_eq!(reporte.fusiones.len(), 3);
        let correccion = |sku: &str| {
            reporte
                .fusiones
                .iter()
                .find(|f| f.sku == sku)
                .unwrap_or_else(|| panic!("falta {sku}"))
                .correccion_descartada
        };
        assert!(!correccion("A-1"), "el conservado no tenía corrección: se le pasa la del duplicado");
        assert!(correccion("B-1"), "los dos tenían: se conserva la del que queda");
        assert!(!correccion("C-1"));

        let r = rate(dec!(19));
        let a = find_by_sku(&c, "A-1", &r).unwrap().unwrap();
        assert_eq!(a.barcode.as_deref(), Some("7500000000111"));
        assert_eq!(a.specs.includes_psu, Some(false), "la corrección del duplicado se aplicó");
        assert_eq!(a.overrides.specs.len(), 1);
        let b = find_by_sku(&c, "B-1", &r).unwrap().unwrap();
        assert_eq!(b.barcode.as_deref(), Some("7500000000222"), "el conservado tenía código de barras");
        assert_eq!(b.overrides.kind, Some(ComponentKind::Ram));
        assert_eq!(b.kind, ComponentKind::Ram);
        let c_ = find_by_sku(&c, "C-1", &r).unwrap().unwrap();
        assert_eq!(c_.overrides.kind, Some(ComponentKind::Gpu));
        assert_eq!(c_.kind, ComponentKind::Gpu);
    }

    /// Si los dos estaban en el mismo renglón de una cotización, las
    /// cantidades se suman y queda uno (D-11).
    #[test]
    fn merge_adds_quantities_when_both_are_in_the_same_slot() {
        let mut c = conn();
        catalogos_de_prueba(&c);
        let conservado = con_oferta(&c, "D-1", "COMPONENTES", "FUENTE DE PRUEBA 650W", "arroba", 5, None);
        let dup = con_oferta(&c, "D-1,444", "ENERGIA", "FUENTE DE PRUEBA 650W", "cva", 5, None);

        let mut ambas = Assembly::new("Las dos", QuoteType::Personalizado);
        ambas.set_quantity(Slot::Psu, &conservado, 1, Some("arroba".into())).unwrap();
        ambas.set_quantity(Slot::Psu, &dup, 2, Some("cva".into())).unwrap();
        upsert_assembly(&c, &ambas).unwrap();
        let mut sola = Assembly::new("Solo la duplicada", QuoteType::Personalizado);
        sola.set_quantity(Slot::Psu, &dup, 5, None).unwrap();
        upsert_assembly(&c, &sola).unwrap();
        let mut dq = DirectQuote::new(None, None);
        dq.set_quantity(conservado.id, 1);
        dq.set_quantity(dup.id, 4);
        upsert_direct_quote(&c, &dq).unwrap();

        merge_duplicate_skus(&mut c, true).unwrap();

        let ensambles = load_assemblies(&c).unwrap();
        let ambas = ensambles.iter().find(|a| a.name == "Las dos").unwrap();
        assert_eq!(ambas.total_quantity(Slot::Psu), 3, "1 + 2");
        assert_eq!(ambas.items(Slot::Psu).len(), 1, "un solo renglón");
        assert_eq!(ambas.items(Slot::Psu)[0].component_id, conservado.id);
        assert_eq!(
            ambas.items(Slot::Psu)[0].supplier.as_deref(),
            Some("arroba"),
            "queda el renglón que ya estaba"
        );
        let sola = ensambles.iter().find(|a| a.name == "Solo la duplicada").unwrap();
        assert_eq!(sola.total_quantity(Slot::Psu), 5);
        assert_eq!(sola.items(Slot::Psu)[0].component_id, conservado.id);
        let cotizacion = &load_direct_quotes(&c).unwrap()[0];
        assert_eq!(cotizacion.items.len(), 1);
        assert_eq!(cotizacion.items[0].component_id, conservado.id);
        assert_eq!(cotizacion.items[0].quantity, 5, "1 + 4");
    }

    /// Dos duplicados del mismo código y ningún gemelo limpio: el primero se
    /// renombra y el segundo se fusiona con él. La simulación, que no
    /// escribe, tiene que ver lo mismo que la aplicación.
    #[test]
    fn merge_simulation_sees_the_twin_created_by_an_earlier_rename() {
        let montar = |c: &Connection| {
            catalogos_de_prueba(c);
            con_oferta(c, "DOS,111", "ACCESORIOS", "CABLE DE PRUEBA", "cva", 1, Some("CL-1"));
            c.execute("UPDATE products SET barcode = '7500000000111' WHERE sku = 'DOS,111'", [])
                .unwrap();
            con_oferta(c, "DOS,222", "ACCESORIOS", "CABLE DE PRUEBA", "cva", 1, Some("CL-2"));
            let mut pch = product("DOS,222", "50", "CABLE DE PRUEBA");
            pch.department = "ACCESORIOS".into();
            pch.supplier = "pch".into();
            upsert_offer(c, &pch).unwrap();
        };
        let mut simulado = conn();
        montar(&simulado);
        let mut aplicado = conn();
        montar(&aplicado);

        let s = merge_duplicate_skus(&mut simulado, false).unwrap();
        let a = merge_duplicate_skus(&mut aplicado, true).unwrap();

        assert_eq!(s.renombres.len(), 1, "el primero solo se renombra");
        assert_eq!(s.renombres[0].sku, "DOS");
        assert_eq!(s.renombres[0].sku_anterior, "DOS,111");
        assert_eq!(s.fusiones.len(), 1, "el segundo ya tiene gemelo: se fusiona");
        assert_eq!(s.fusiones[0].sku, "DOS");
        assert_eq!(s.fusiones[0].sku_duplicado, "DOS,222");
        assert_eq!(s.fusiones[0].ofertas_movidas, ["pch"]);
        assert_eq!(s.fusiones[0].ofertas_descartadas, ["cva"]);
        // Las mismas decisiones en la aplicación.
        let resumen = |r: &MergeReport| {
            (
                r.renombres.iter().map(|x| (x.sku.clone(), x.sku_anterior.clone())).collect::<Vec<_>>(),
                r.fusiones
                    .iter()
                    .map(|f| (f.sku.clone(), f.sku_duplicado.clone(), f.ofertas_movidas.clone(), f.ofertas_descartadas.clone()))
                    .collect::<Vec<_>>(),
            )
        };
        assert_eq!(resumen(&s), resumen(&a));
        assert_eq!(count_products(&simulado), 2, "simular no cambia nada");

        let kept = find_by_sku(&aplicado, "DOS", &rate(dec!(19))).unwrap().unwrap();
        let proveedores: Vec<&str> = kept.offers.iter().map(|o| o.supplier.as_str()).collect();
        assert!(proveedores.contains(&"cva") && proveedores.contains(&"pch"), "{proveedores:?}");
        assert_eq!(kept.offers[0].supplier_key.as_deref(), Some("CL-1"), "queda la oferta del renombrado");
        assert_eq!(kept.barcode.as_deref(), Some("7500000000111"));
    }

    /// Deja un producto como «otro» sin clasificar, como llegaba una lista
    /// que no sabía ubicarlo.
    fn sin_ubicar(c: &Connection, p: &Component) {
        c.execute(
            "UPDATE products SET kind = 'other', subcategory = 'unclassified' WHERE id = ?1",
            params![p.id.to_string()],
        )
        .unwrap();
    }

    /// Catálogo de prueba de la reclasificación: productos de lista con una
    /// clasificación vieja y capturas manuales.
    fn montar_caso_de_reclasificacion(c: &Connection) {
        c.execute_batch(
            "INSERT INTO departments (name) VALUES ('PROCESADORES'), ('MOTHER BOARD'),
                 ('DD INTERNO'), ('TARJETA DE VIDEO'), ('CAPTURA MANUAL'), ('GENERAL');",
        )
        .unwrap();
        // Un Xeon guardado como procesador de escritorio.
        let xeon = con_oferta(c, "X-1", "PROCESADORES", "PROCESADOR INTEL XEON SILVER 4210 2.2GHZ", "arroba", 1, None);
        c.execute(
            "UPDATE products SET kind = 'cpu', subcategory = 'cpus' WHERE id = ?1",
            params![xeon.id.to_string()],
        )
        .unwrap();
        // Una tarjeta madre guardada como «otro».
        sin_ubicar(c, &con_oferta(c, "MB-1", "MOTHER BOARD", "MB PRUEBA B760 S-1700 / MICRO ATX", "arroba", 1, None));
        // Un SSD en el departamento «DD INTERNO», guardado como disco duro.
        let dd = con_oferta(c, "DD-1", "DD INTERNO", "SSD DE PRUEBA 480GB SATA", "arroba", 1, None);
        c.execute(
            "UPDATE products SET kind = 'storage', subcategory = 'internal_hdd',
                 specs = '{\"storage_kind\":\"Hdd\",\"internal\":true,\"capacity_gb\":480,\"capacity_raw\":\"480GB\"}'
             WHERE id = ?1",
            params![dd.id.to_string()],
        )
        .unwrap();
        // Una tarjeta de video con la VRAM corregida a mano.
        let gpu = con_oferta(c, "GPU-1", "TARJETA DE VIDEO", "GPU DE PRUEBA RTX 4060 8GB", "arroba", 1, None);
        sin_ubicar(c, &gpu);
        c.execute(
            "UPDATE products SET overrides = '{\"specs\":{\"vram\":\"12GB\"}}' WHERE id = ?1",
            params![gpu.id.to_string()],
        )
        .unwrap();
        // De lista en un departamento que la tabla no conoce.
        sin_ubicar(c, &con_oferta(c, "RARO-1", "GENERAL", "XYZ-123", "arroba", 1, None));
        // Capturas manuales: una sin subcategoría y otra ya puesta a mano.
        let man = con_oferta(c, "MAN-1", "CAPTURA MANUAL", "MEMORIA DE PRUEBA 8GB", "manual", 0, None);
        c.execute(
            "UPDATE products SET kind = 'ram', subcategory = '' WHERE id = ?1",
            params![man.id.to_string()],
        )
        .unwrap();
        con_oferta(c, "MAN-2", "CAPTURA MANUAL", "MOUSE DE PRUEBA", "manual", 0, None);
        c.execute(
            "UPDATE products SET kind = 'other', subcategory = 'mice' WHERE sku = 'MAN-2'",
            [],
        )
        .unwrap();
    }

    /// Simular no escribe nada: ni la base ni un respaldo (RF-09, CA-1).
    #[test]
    fn reclassify_dry_run_writes_nothing() {
        let mut c = conn();
        catalogos_de_prueba(&c);
        montar_caso_de_reclasificacion(&c);
        let antes = foto(&c);
        let archivos_antes = archivos_junto_a_la_base(&c);

        let reporte = reclassify_catalog(&mut c, false).unwrap();
        assert!(!reporte.aplicado);
        assert_eq!(reporte.respaldo, None);
        assert_eq!(reporte.total, 7);
        assert_eq!(reporte.cambian_tipo, 3, "Xeon, tarjeta madre y tarjeta de video: {reporte:?}");
        assert_eq!(reporte.cambian_subcategoria, 5, "cuatro de lista y la captura sin subcategoría");
        assert_eq!(reporte.sin_clasificar, 1, "XYZ-123");
        assert_eq!(reporte.con_correccion_manual, 1);
        assert_eq!(reporte.cambios.len(), 5, "solo los que cambian de tipo o de subcategoría");
        assert_eq!(foto(&c), antes, "la base queda igual");
        assert_eq!(archivos_junto_a_la_base(&c), archivos_antes, "no se crea respaldo");
    }

    /// La reclasificación sale del departamento y la descripción guardados,
    /// rellena lo vacío de la captura manual y no toca las correcciones.
    #[test]
    fn reclassify_uses_department_and_description_and_respects_overrides() {
        let mut c = conn();
        catalogos_de_prueba(&c);
        montar_caso_de_reclasificacion(&c);
        let r = rate(dec!(19));

        let reporte = reclassify_catalog(&mut c, true).unwrap();
        assert!(reporte.aplicado);
        let por_sku = |sku: &str| find_by_sku(&c, sku, &r).unwrap().unwrap();

        // El Xeon ya no es procesador de escritorio.
        let xeon = por_sku("X-1");
        assert_eq!((xeon.kind, xeon.subcategory), (ComponentKind::Other, Subcategory::ServerCpus));
        assert_eq!(xeon.department, "PROCESADORES", "el departamento no se toca");
        // La tarjeta madre gana tipo, subcategoría y lo que dice el texto.
        let mb = por_sku("MB-1");
        assert_eq!((mb.kind, mb.subcategory), (ComponentKind::Motherboard, Subcategory::Motherboards));
        assert_eq!(mb.specs.socket.as_deref(), Some("LGA1700"));
        assert_eq!(mb.specs.form_factor.as_deref(), Some("MICRO ATX"));
        // Un SSD en «DD INTERNO» es SSD interno (RF-08, CA-4) y conserva la
        // capacidad que completa la lista de Excel.
        let dd = por_sku("DD-1");
        assert_eq!((dd.kind, dd.subcategory), (ComponentKind::Storage, Subcategory::InternalSsd));
        assert_eq!(dd.specs.storage_kind, Some(StorageKind::Ssd));
        assert_eq!(dd.specs.internal, Some(true));
        assert_eq!((dd.specs.capacity_gb, dd.specs.capacity_raw.as_deref()), (Some(480), Some("480GB")));
        // La tarjeta de video: la lista dice 8GB, la corrección manual 12GB.
        let gpu = por_sku("GPU-1");
        assert_eq!((gpu.kind, gpu.subcategory), (ComponentKind::Gpu, Subcategory::Gpus));
        assert_eq!(gpu.list_specs.vram.as_deref(), Some("8GB"), "lo que trajo la lista");
        assert_eq!(gpu.specs.vram.as_deref(), Some("12GB"), "la corrección manda al cargar");
        assert_eq!(
            subcolumna(&c, "overrides", "GPU-1"),
            "{\"specs\":{\"vram\":\"12GB\"}}",
            "la corrección se escribe tal cual estaba"
        );
        // Un departamento que la tabla no conoce: solo texto, y aquí nada.
        let raro = por_sku("RARO-1");
        assert_eq!((raro.kind, raro.subcategory), (ComponentKind::Other, Subcategory::Unclassified));
        // Captura manual: no se reclasifica; la que estaba vacía recibe la
        // subcategoría de su tipo y la puesta a mano no se toca.
        let man = por_sku("MAN-1");
        assert_eq!((man.kind, man.subcategory), (ComponentKind::Ram, Subcategory::Ram));
        let man2 = por_sku("MAN-2");
        assert_eq!((man2.kind, man2.subcategory), (ComponentKind::Other, Subcategory::Mice));

        // Aplicar de nuevo no cambia nada: es idempotente.
        let otra = reclassify_catalog(&mut c, true).unwrap();
        assert_eq!((otra.cambian_tipo, otra.cambian_subcategoria), (0, 0), "{otra:?}");
        assert!(otra.cambios.is_empty());
        assert_eq!(otra.con_correccion_manual, 1);
    }

    /// Una subcategoría corregida a mano cuenta como corrección manual y
    /// «Reclasificar» no la pisa.
    #[test]
    fn reclassify_respects_a_manual_subcategory() {
        let mut c = conn();
        catalogos_de_prueba(&c);
        montar_caso_de_reclasificacion(&c);
        c.execute(
            "UPDATE products SET overrides = '{\"subcategory\":\"cables\"}' WHERE sku = 'RARO-1'",
            [],
        )
        .unwrap();

        let reporte = reclassify_catalog(&mut c, true).unwrap();
        assert_eq!(reporte.con_correccion_manual, 2, "la VRAM y la subcategoría");
        assert_eq!(
            subcolumna(&c, "overrides", "RARO-1"),
            "{\"subcategory\":\"cables\"}",
            "la corrección se escribe tal cual estaba"
        );
        let raro = find_by_sku(&c, "RARO-1", &rate(dec!(19))).unwrap().unwrap();
        assert_eq!((raro.kind, raro.subcategory), (ComponentKind::Other, Subcategory::Cables));
    }

    fn subcolumna(c: &Connection, columna: &str, sku: &str) -> String {
        c.query_row(&format!("SELECT {columna} FROM products WHERE sku = ?1"), params![sku], |r| r.get(0))
            .unwrap()
    }

    /// Al aplicar queda una copia `presupuestos.respaldo-<fecha>-<hora>.db`
    /// junto a la base, con el estado de ANTES del cambio (RF-09, CA-2).
    #[test]
    fn maintenance_backup_is_created_next_to_the_database() {
        let mut c = conn();
        catalogos_de_prueba(&c);
        montar_caso_de_fusion(&c);
        let productos_antes = count_products(&c);
        let junto = Path::new(c.path().unwrap()).parent().unwrap().to_path_buf();

        let reporte = merge_duplicate_skus(&mut c, true).unwrap();
        let ruta = PathBuf::from(reporte.respaldo.as_deref().expect("ruta del respaldo"));
        let nombre = ruta.file_name().unwrap().to_string_lossy().into_owned();
        assert!(nombre.starts_with("presupuestos.respaldo-") && nombre.ends_with(".db"), "{nombre}");
        assert_eq!(ruta.parent(), Some(junto.as_path()), "junto a la base");
        assert!(ruta.exists());
        let copia = Connection::open(&ruta).unwrap();
        assert_eq!(count_products(&copia), productos_antes, "el respaldo es de antes");
        assert!(sku_exists(&copia, "ABC-1,7501234567890").unwrap());
        assert_eq!(count_products(&c), productos_antes - 1);

        let reporte = reclassify_catalog(&mut c, true).unwrap();
        let ruta = PathBuf::from(reporte.respaldo.as_deref().expect("ruta del respaldo"));
        assert!(ruta.exists(), "{}", ruta.display());
        assert_eq!(ruta.parent(), Some(junto.as_path()));
        // Dos respaldos dentro del mismo segundo no se pisan.
        let copia = Connection::open(&ruta).unwrap();
        assert_eq!(count_products(&copia), productos_antes - 1);
    }
}
