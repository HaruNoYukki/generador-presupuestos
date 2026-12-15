Generado por `scripts/docs/inventario.py`. No editar.

Lo que el script encontró en el fuente, sin interpretarlo. Es el listado contra el que se compara la documentación escrita a mano: si aquí hay un comando, una tabla o una prueba sin nodo en `docs/tecnica/`, falta documentarlo.

## Conteos

| Qué | Conteo |
|---|---|
| Comandos Tauri | 77 |
| Pruebas `#[test]` | 232 (1 ignorada) |
| Tablas vigentes | 18 |
| Tablas creadas con sufijo `_v` | 7 |
| Índices | 12 |
| Llaves de ajustes | 17 |
| Direcciones de red en el fuente | 6 |
| Vistas `create…View` | 9 |
| Archivos fuente | 52 |
| Líneas de fuente | 36162 |

## Comandos Tauri

Todos en `commands.rs`, todos con `#[tauri::command(async)]`, en el orden del archivo. Los argumentos van con su nombre y tipo de Rust; desde JavaScript Tauri los espera en camelCase (el inventario hace la conversión). «Estado» dice si el comando recibe el estado compartido (el candado); los cinco que no, son puros.

| UID | Nombre | Declaración | Asíncrono | Argumentos (sin el estado) | Devuelve | Estado | Registrado en `lib.rs` | Método en `src/api.ts` | Lo llaman |
|---|---|---|---|---|---|---|---|---|---|
| API-001 | `catalog_taxonomy` | src-tauri/src/commands.rs:175 | sí | — | `Vec<CategoryDto>` | no (puro) | sí | `src/api.ts:117` | assembly.ts, catalog.ts, product_form.ts, settings.ts, taxonomy.ts |
| API-002 | `suggest_classification` | src-tauri/src/commands.rs:198 | sí | descripcion: String | `ClassificationSuggestion` | no (puro) | sí | `src/api.ts:128` | product_form.ts |
| API-003 | `catalog_overview` | src-tauri/src/commands.rs:215 | sí | — | `CmdResult<CatalogOverview>` | sí | sí | `src/api.ts:100` | main.ts, settings.ts |
| API-004 | `list_components` | src-tauri/src/commands.rs:233 | sí | kind: Option<String>; search: Option<String>; include_other: Option<bool> | `CmdResult<Vec<ComponentRow>>` | sí | sí | `src/api.ts:152` | main.ts |
| API-005 | `get_component` | src-tauri/src/commands.rs:261 | sí | id: String | `CmdResult<ComponentDto>` | sí | sí | `src/api.ts:159` | catalog.ts |
| API-006 | `get_component_row` | src-tauri/src/commands.rs:274 | sí | id: String | `CmdResult<ComponentRow>` | sí | sí | `src/api.ts:162` | main.ts |
| API-007 | `add_manual_component` | src-tauri/src/commands.rs:285 | sí | input: NewComponentInput | `CmdResult<ComponentDto>` | sí | sí | `src/api.ts:165` | product_form.ts |
| API-008 | `remove_manual_component` | src-tauri/src/commands.rs:296 | sí | id: String | `CmdResult<bool>` | sí | sí | `src/api.ts:193` | — |
| API-009 | `update_component` | src-tauri/src/commands.rs:306 | sí | id: String; input: UpdateComponentInput | `CmdResult<ComponentDto>` | sí | sí | `src/api.ts:168` | product_form.ts |
| API-010 | `clear_offer_override` | src-tauri/src/commands.rs:321 | sí | id: String; supplier: String | `CmdResult<ComponentDto>` | sí | sí | `src/api.ts:172` | product_form.ts |
| API-011 | `get_cva_feed_config` | src-tauri/src/commands.rs:344 | sí | — | `CmdResult<CvaFeedConfigDto>` | sí | sí | `src/api.ts:175` | settings.ts |
| API-012 | `set_cva_feed_config` | src-tauri/src/commands.rs:355 | sí | config: crate::cva_feed::FeedConfig | `CmdResult<()>` | sí | sí | `src/api.ts:178` | settings.ts |
| API-013 | `cva_feed_query` | src-tauri/src/commands.rs:364 | sí | sku: String | `CmdResult<Vec<crate::cva_feed::FeedQuote>>` | sí | sí | `src/api.ts:182` | — |
| API-014 | `import_catalog_cva` | src-tauri/src/commands.rs:391 | sí | grupos: Vec<String>; marca: Option<String> | `CmdResult<CvaImportSummary>` | sí | sí | `src/api.ts:187` | settings.ts |
| API-015 | `get_rate` | src-tauri/src/commands.rs:448 | sí | — | `CmdResult<RateInfo>` | sí | sí | `src/api.ts:195` | settings.ts |
| API-016 | `set_rate` | src-tauri/src/commands.rs:454 | sí | rate: String | `CmdResult<RateInfo>` | sí | sí | `src/api.ts:197` | settings.ts |
| API-017 | `list_assemblies` | src-tauri/src/commands.rs:466 | sí | include_archived: Option<bool> | `CmdResult<Vec<crate::store::AssemblySummary>>` | sí | sí | `src/api.ts:215` | assembly.ts, quote.ts |
| API-018 | `archive_assembly` | src-tauri/src/commands.rs:483 | sí | assembly_id: String; archived: bool | `CmdResult<Assembly>` | sí | sí | `src/api.ts:235` | assembly.ts |
| API-019 | `archive_expired_assemblies` | src-tauri/src/commands.rs:495 | sí | — | `CmdResult<usize>` | sí | sí | `src/api.ts:238` | assembly.ts |
| API-020 | `assembly_tick` | src-tauri/src/commands.rs:503 | sí | assembly_id: String | `CmdResult<crate::store::AssemblyTick>` | sí | sí | `src/api.ts:220` | assembly.ts |
| API-021 | `create_assembly` | src-tauri/src/commands.rs:515 | sí | name: String; quote_type: Option<String>; client_name: Option<String>; attended_by: Option<String> | `CmdResult<Assembly>` | sí | sí | `src/api.ts:200` | assembly.ts |
| API-022 | `set_assembly_client` | src-tauri/src/commands.rs:533 | sí | id: String; client_name: Option<String> | `CmdResult<Assembly>` | sí | sí | `src/api.ts:227` | quote.ts |
| API-023 | `set_assembly_item_used` | src-tauri/src/commands.rs:545 | sí | assembly_id: String; slot: String; component_id: String; used: bool | `CmdResult<Assembly>` | sí | sí | `src/api.ts:273` | assembly.ts |
| API-024 | `duplicate_assembly` | src-tauri/src/commands.rs:561 | sí | id: String | `CmdResult<Assembly>` | sí | sí | `src/api.ts:207` | assembly.ts |
| API-025 | `set_fabrication` | src-tauri/src/commands.rs:569 | sí | id: String; in_fabrication: bool | `CmdResult<Assembly>` | sí | sí | `src/api.ts:210` | assembly.ts |
| API-026 | `assign_quote_number` | src-tauri/src/commands.rs:581 | sí | id: String | `CmdResult<String>` | sí | sí | `src/api.ts:212` | quote.ts |
| API-027 | `get_assembly` | src-tauri/src/commands.rs:588 | sí | id: String | `CmdResult<Assembly>` | sí | sí | `src/api.ts:217` | main.ts |
| API-028 | `rename_assembly` | src-tauri/src/commands.rs:595 | sí | id: String; name: String | `CmdResult<Assembly>` | sí | sí | `src/api.ts:223` | assembly.ts, quote.ts |
| API-029 | `set_assembly_attended_by` | src-tauri/src/commands.rs:607 | sí | assembly_id: String; attended_by: Option<String> | `CmdResult<Assembly>` | sí | sí | `src/api.ts:231` | quote.ts |
| API-030 | `delete_assembly` | src-tauri/src/commands.rs:618 | sí | id: String | `CmdResult<bool>` | sí | sí | `src/api.ts:240` | assembly.ts |
| API-031 | `set_assembly_item` | src-tauri/src/commands.rs:625 | sí | assembly_id: String; slot: String; component_id: String; quantity: u32; supplier: Option<String> | `CmdResult<Assembly>` | sí | sí | `src/api.ts:260` | assembly.ts |
| API-032 | `clear_assembly_slot` | src-tauri/src/commands.rs:641 | sí | assembly_id: String; slot: String | `CmdResult<Assembly>` | sí | sí | `src/api.ts:269` | assembly.ts |
| API-033 | `validate_assembly` | src-tauri/src/commands.rs:653 | sí | assembly_id: String | `CmdResult<ValidationReport>` | sí | sí | `src/api.ts:276` | — |
| API-034 | `assembly_cost` | src-tauri/src/commands.rs:665 | sí | assembly_id: String | `CmdResult<crate::domain::cost::CostBreakdown>` | sí | sí | `src/api.ts:279` | — |
| API-035 | `next_quote_number` | src-tauri/src/commands.rs:680 | sí | — | `CmdResult<String>` | sí | sí | `src/api.ts:291` | — |
| API-036 | `save_export` | src-tauri/src/commands.rs:687 | sí | path: String; bytes_base64: String | `CmdResult<String>` | sí | sí | `src/api.ts:434` | hoja.ts, sale.ts |
| API-037 | `import_catalog` | src-tauri/src/commands.rs:705 | sí | path: String | `CmdResult<ImportSummary>` | sí | sí | `src/api.ts:339` | settings.ts |
| API-038 | `import_catalog_xlsx` | src-tauri/src/commands.rs:742 | sí | path: String | `CmdResult<XlsxImportSummary>` | sí | sí | `src/api.ts:345` | assembly.ts, settings.ts |
| API-039 | `catalog_filters` | src-tauri/src/commands.rs:770 | sí | — | `CmdResult<CatalogFilters>` | sí | sí | `src/api.ts:104` | assembly.ts, direct_cart.ts, product_form.ts, settings.ts |
| API-040 | `set_zai_key` | src-tauri/src/commands.rs:782 | sí | key: String | `CmdResult<()>` | sí | sí | `src/api.ts:143` | settings.ts |
| API-041 | `ai_normalize_titles` | src-tauri/src/commands.rs:796 | sí | limit: u32 | `CmdResult<AiTitlesSummary>` | sí | sí | `src/api.ts:146` | settings.ts |
| API-042 | `merge_duplicate_skus` | src-tauri/src/commands.rs:816 | sí | dry_run: bool | `CmdResult<crate::db::MergeReport>` | sí | sí | `src/api.ts:132` | settings.ts |
| API-043 | `reclassify_catalog` | src-tauri/src/commands.rs:824 | sí | dry_run: bool | `CmdResult<crate::db::ReclassifyReport>` | sí | sí | `src/api.ts:133` | settings.ts |
| API-044 | `list_spec_options` | src-tauri/src/commands.rs:832 | sí | kind: String | `CmdResult<Vec<String>>` | sí | sí | `src/api.ts:135` | product_form.ts, settings.ts |
| API-045 | `add_spec_option` | src-tauri/src/commands.rs:842 | sí | kind: String; value: String | `CmdResult<bool>` | sí | sí | `src/api.ts:138` | settings.ts |
| API-046 | `add_brand` | src-tauri/src/commands.rs:861 | sí | name: String | `CmdResult<()>` | sí | sí | `src/api.ts:141` | settings.ts |
| API-047 | `get_component_by_sku` | src-tauri/src/commands.rs:868 | sí | sku: String | `CmdResult<Option<ComponentDto>>` | sí | sí | `src/api.ts:348` | — |
| API-048 | `next_sale_note_number` | src-tauri/src/commands.rs:878 | sí | — | `CmdResult<String>` | sí | sí | `src/api.ts:350` | direct_note.ts, sale.ts |
| API-049 | `record_sale_note` | src-tauri/src/commands.rs:894 | sí | number: String; quote_number: Option<String>; assembly_id: Option<String>; direct_quote_id: Option<String>; lines: Vec<crate::domain::sale::SaleNoteLine> | `CmdResult<crate::domain::sale::SaleNoteRecord>` | sí | sí | `src/api.ts:372` | direct_note.ts, sale.ts |
| API-050 | `cart_profit` | src-tauri/src/commands.rs:954 | sí | items: Vec<crate::domain::cart::CartItem>; percent: String; target: Option<String> | `CmdResult<crate::domain::profit::ProfitReport>` | sí | sí | `src/api.ts:353` | direct_cart.ts |
| API-051 | `create_direct_quote` | src-tauri/src/commands.rs:971 | sí | client_name: Option<String>; attended_by: Option<String> | `CmdResult<DirectQuote>` | sí | sí | `src/api.ts:389` | direct_cart.ts |
| API-052 | `list_direct_quotes` | src-tauri/src/commands.rs:982 | sí | include_archived: Option<bool> | `CmdResult<Vec<DirectQuoteSummary>>` | sí | sí | `src/api.ts:395` | direct_cart.ts |
| API-053 | `archive_direct_quote` | src-tauri/src/commands.rs:992 | sí | quote_id: String; archived: bool | `CmdResult<DirectQuote>` | sí | sí | `src/api.ts:399` | direct_cart.ts |
| API-054 | `get_direct_quote` | src-tauri/src/commands.rs:1003 | sí | id: String | `CmdResult<DirectQuote>` | sí | sí | `src/api.ts:401` | direct_cart.ts, main.ts |
| API-055 | `set_direct_quote_item` | src-tauri/src/commands.rs:1013 | sí | direct_quote_id: String; component_id: String; quantity: u32 | `CmdResult<DirectQuote>` | sí | sí | `src/api.ts:405` | direct_cart.ts |
| API-056 | `set_direct_quote_item_used` | src-tauri/src/commands.rs:1027 | sí | direct_quote_id: String; component_id: String; used: bool | `CmdResult<DirectQuote>` | sí | sí | `src/api.ts:409` | — |
| API-057 | `set_direct_quote_client` | src-tauri/src/commands.rs:1041 | sí | id: String; client_name: Option<String> | `CmdResult<DirectQuote>` | sí | sí | `src/api.ts:413` | direct_quote_view.ts |
| API-058 | `set_direct_quote_attended_by` | src-tauri/src/commands.rs:1053 | sí | id: String; attended_by: Option<String> | `CmdResult<DirectQuote>` | sí | sí | `src/api.ts:417` | direct_quote_view.ts |
| API-059 | `assign_direct_quote_number` | src-tauri/src/commands.rs:1066 | sí | id: String | `CmdResult<String>` | sí | sí | `src/api.ts:420` | direct_quote_view.ts |
| API-060 | `delete_direct_quote` | src-tauri/src/commands.rs:1074 | sí | id: String | `CmdResult<bool>` | sí | sí | `src/api.ts:423` | direct_cart.ts |
| API-061 | `direct_quote_data` | src-tauri/src/commands.rs:1127 | sí | direct_quote_id: String; percent: String; target: Option<String> | `CmdResult<QuoteData>` | sí | sí | `src/api.ts:427` | direct_note.ts, direct_quote_view.ts |
| API-062 | `get_quote_modulos` | src-tauri/src/commands.rs:1157 | sí | — | `CmdResult<ModulosHojaDto>` | sí | sí | `src/api.ts:310` | settings.ts |
| API-063 | `set_quote_modulos` | src-tauri/src/commands.rs:1163 | sí | modulos: crate::domain::quote_modules::ModulosHoja | `CmdResult<ModulosHojaDto>` | sí | sí | `src/api.ts:314` | settings.ts |
| API-064 | `quote_modules_vista` | src-tauri/src/commands.rs:1173 | sí | modulos: crate::domain::quote_modules::ModulosHoja; variante: Option<String>; trato: Option<String>; con_msi: bool | `CmdResult<Vec<crate::domain::quote_modules::BloqueHoja>>` | no (puro) | sí | `src/api.ts:323` | quote_modules_ui.ts |
| API-065 | `list_sale_notes` | src-tauri/src/commands.rs:1192 | sí | — | `CmdResult<Vec<crate::domain::sale::SaleNoteRecord>>` | sí | sí | `src/api.ts:380` | — |
| API-066 | `confirm_assembly` | src-tauri/src/commands.rs:1199 | sí | assembly_id: String | `CmdResult<Assembly>` | sí | sí | `src/api.ts:282` | assembly.ts |
| API-067 | `renew_assembly` | src-tauri/src/commands.rs:1211 | sí | assembly_id: String | `CmdResult<Assembly>` | sí | sí | `src/api.ts:243` | assembly.ts |
| API-068 | `refresh_assembly_feed` | src-tauri/src/commands.rs:1223 | sí | assembly_id: String; marca: Option<String> | `CmdResult<crate::store::AssemblyRefreshReport>` | sí | sí | `src/api.ts:248` | assembly.ts |
| API-069 | `assembly_profit` | src-tauri/src/commands.rs:1242 | sí | assembly_id: String; percent: String; target: Option<String> | `CmdResult<crate::domain::profit::ProfitReport>` | sí | sí | `src/api.ts:285` | profit.ts |
| API-070 | `quote_preview` | src-tauri/src/commands.rs:1315 | sí | settings: QuoteSettings | `CmdResult<PrecioLista>` | no (puro) | sí | `src/api.ts:302` | settings.ts |
| API-071 | `get_quote_settings` | src-tauri/src/commands.rs:1320 | sí | — | `CmdResult<QuoteSettingsDto>` | sí | sí | `src/api.ts:295` | assembly.ts, direct_cart.ts, settings.ts |
| API-072 | `set_quote_settings` | src-tauri/src/commands.rs:1326 | sí | settings: QuoteSettings | `CmdResult<QuoteSettingsDto>` | sí | sí | `src/api.ts:298` | settings.ts |
| API-073 | `quote_data` | src-tauri/src/commands.rs:1407 | sí | assembly_id: String; percent: String; target: Option<String> | `CmdResult<QuoteData>` | sí | sí | `src/api.ts:307` | quote.ts, sale.ts |
| API-074 | `convert_money` | src-tauri/src/commands.rs:1420 | sí | amount: String; currency: String | `CmdResult<Money>` | sí | sí | — | — |
| API-075 | `iva_breakdown` | src-tauri/src/commands.rs:1440 | sí | total: String | `CmdResult<crate::domain::profit::DesgloseIva>` | no (puro) | sí | `src/api.ts:332` | — |
| API-076 | `list_load_status` | src-tauri/src/commands.rs:1449 | sí | — | `CmdResult<ListLoadStatus>` | sí | sí | `src/api.ts:335` | assembly.ts |
| API-077 | `perf_snapshot` | src-tauri/src/commands.rs:1456 | sí | — | `CmdResult<Vec<crate::store::PerfEntry>>` | sí | sí | `src/api.ts:437` | settings.ts |

## Pruebas

Pruebas `#[test]` de `src-tauri/src/`, por archivo y en el orden en que aparecen. Subtotal por archivo al final de cada grupo.

| Archivo | Pruebas | Ignoradas |
|---|---|---|
| `src-tauri/src/catalog/mod.rs` | 5 | — |
| `src-tauri/src/commands.rs` | 5 | — |
| `src-tauri/src/cva_feed.rs` | 19 | — |
| `src-tauri/src/db.rs` | 37 | — |
| `src-tauri/src/domain/assembly.rs` | 25 | — |
| `src-tauri/src/domain/cart.rs` | 1 | — |
| `src-tauri/src/domain/classification.rs` | 8 | — |
| `src-tauri/src/domain/cost.rs` | 5 | — |
| `src-tauri/src/domain/direct_quote.rs` | 3 | — |
| `src-tauri/src/domain/money.rs` | 4 | — |
| `src-tauri/src/domain/profit.rs` | 10 | — |
| `src-tauri/src/domain/quote.rs` | 20 | — |
| `src-tauri/src/domain/quote_modules.rs` | 8 | — |
| `src-tauri/src/domain/taxonomy.rs` | 5 | — |
| `src-tauri/src/store.rs` | 60 | 1 |
| `src-tauri/src/suppliers.rs` | 17 | — |

| Archivo | Línea | Prueba | Ignorada |
|---|---|---|---|
| `src-tauri/src/catalog/mod.rs` | 326 | `loads_seed_and_ceils_rate` |  |
| `src-tauri/src/catalog/mod.rs` | 335 | `lookup_by_id_and_search` |  |
| `src-tauri/src/catalog/mod.rs` | 349 | `add_manual_used_component` |  |
| `src-tauri/src/catalog/mod.rs` | 377 | `counts_by_kind_uses_snake_keys` |  |
| `src-tauri/src/catalog/mod.rs` | 389 | `real_embedded_seed_loads` |  |
| `src-tauri/src/commands.rs` | 1470 | `rate_info_never_leaks_the_zai_key` |  |
| `src-tauri/src/commands.rs` | 1491 | `taxonomy_dto_follows_the_display_order` |  |
| `src-tauri/src/commands.rs` | 1520 | `suggestion_classifies_by_text` |  |
| `src-tauri/src/commands.rs` | 1582 | `component_row_drops_what_no_list_reads` |  |
| `src-tauri/src/commands.rs` | 1647 | `list_components_payload_stays_small` |  |
| `src-tauri/src/cva_feed.rs` | 939 | `parses_items_promos_and_branches` |  |
| `src-tauri/src/cva_feed.rs` | 964 | `classification_and_conversion` |  |
| `src-tauri/src/cva_feed.rs` | 1010 | `assembly_stock_sums_disponible_cd_mexico_and_retail_cdmx` |  |
| `src-tauri/src/cva_feed.rs` | 1036 | `negative_feed_stock_is_clamped_to_zero` |  |
| `src-tauri/src/cva_feed.rs` | 1064 | `xml_offer_stocks_include_disp_and_disp_cd` |  |
| `src-tauri/src/cva_feed.rs` | 1088 | `solo_cd_when_nothing_for_assembly_but_something_for_sale` |  |
| `src-tauri/src/cva_feed.rs` | 1117 | `feed_items_classify_by_group_subgrupo_and_solucion` |  |
| `src-tauri/src/cva_feed.rs` | 1149 | `feed_department_is_the_cva_group` |  |
| `src-tauri/src/cva_feed.rs` | 1160 | `brand_rule_and_helpers` |  |
| `src-tauri/src/cva_feed.rs` | 1174 | `url_building` |  |
| `src-tauri/src/cva_feed.rs` | 1192 | `empty_feed_parses_to_zero_items` |  |
| `src-tauri/src/cva_feed.rs` | 1224 | `repeated_code_same_description_keeps_cheapest_in_stock` |  |
| `src-tauri/src/cva_feed.rs` | 1247 | `repeated_code_without_stock_keeps_cheapest` |  |
| `src-tauri/src/cva_feed.rs` | 1288 | `repeated_code_with_mixed_currencies_prefers_pesos` |  |
| `src-tauri/src/cva_feed.rs` | 1304 | `repeated_code_with_two_descriptions_gets_the_clave_in_the_sku` |  |
| `src-tauri/src/cva_feed.rs` | 1334 | `resolve_repeated_skips_codeless_articles` |  |
| `src-tauri/src/cva_feed.rs` | 1367 | `pick_publication_prefers_the_clave` |  |
| `src-tauri/src/cva_feed.rs` | 1390 | `query_code_strips_the_comma_and_the_clave` |  |
| `src-tauri/src/cva_feed.rs` | 1408 | `comma_codes_split_into_sku_barcode_and_key` |  |
| `src-tauri/src/db.rs` | 3043 | `upsert_by_sku_updates_fields_and_keeps_id` |  |
| `src-tauri/src/db.rs` | 3072 | `new_sku_inserts_and_finds` |  |
| `src-tauri/src/db.rs` | 3089 | `same_sku_two_suppliers_best_price_wins` |  |
| `src-tauri/src/db.rs` | 3124 | `find_by_sku_matches_load_products_and_respects_overrides` |  |
| `src-tauri/src/db.rs` | 3168 | `best_offer_compares_prices_in_mxp` |  |
| `src-tauri/src/db.rs` | 3202 | `title_source_lifecycle` |  |
| `src-tauri/src/db.rs` | 3237 | `upsert_master_does_not_classify_when_told_not_to` |  |
| `src-tauri/src/db.rs` | 3274 | `has_offer_of_sees_the_supplier_of_the_sku` |  |
| `src-tauri/src/db.rs` | 3289 | `spec_options_catalog_and_auto_registration` |  |
| `src-tauri/src/db.rs` | 3318 | `assemblies_roundtrip_with_slots` |  |
| `src-tauri/src/db.rs` | 3353 | `upsert_assembly_writes_all_items_in_one_transaction` |  |
| `src-tauri/src/db.rs` | 3378 | `direct_quotes_and_their_sale_notes_roundtrip` |  |
| `src-tauri/src/db.rs` | 3443 | `counters_and_settings_roundtrip` |  |
| `src-tauri/src/db.rs` | 3457 | `migration_v13_removes_orphans_and_enforces_integrity` |  |
| `src-tauri/src/db.rs` | 3517 | `migration_v13_keeps_only_the_oldest_duplicate_folio` |  |
| `src-tauri/src/db.rs` | 3550 | `migration_v13_is_idempotent_and_creates_indexes` |  |
| `src-tauri/src/db.rs` | 3598 | `migration_v14_adds_subcategory_and_supplier_key` |  |
| `src-tauri/src/db.rs` | 3659 | `migration_v14_fills_subcategory_by_kind` |  |
| `src-tauri/src/db.rs` | 3723 | `migracion_v15_agrega_atiende_y_archivado` |  |
| `src-tauri/src/db.rs` | 3795 | `assemblies_roundtrip_con_atiende_y_archivado` |  |
| `src-tauri/src/db.rs` | 3817 | `direct_quotes_roundtrip_con_archivado` |  |
| `src-tauri/src/db.rs` | 3835 | `load_products_falls_back_to_the_kind_subcategory` |  |
| `src-tauri/src/db.rs` | 3883 | `load_products_reads_the_stored_subcategory_and_the_override_wins` |  |
| `src-tauri/src/db.rs` | 3917 | `manual_subcategory_is_protected_as_an_override` |  |
| `src-tauri/src/db.rs` | 4009 | `upsert_offer_keeps_the_supplier_key` |  |
| `src-tauri/src/db.rs` | 4043 | `cva_stock_rule_is_one_for_both_origins` |  |
| `src-tauri/src/db.rs` | 4088 | `insert_sale_note_with_quote_rolls_back_on_mid_write_failure` |  |
| `src-tauri/src/db.rs` | 4306 | `merge_dry_run_writes_nothing` |  |
| `src-tauri/src/db.rs` | 4328 | `merge_moves_offers_and_repoints_quote_lines` |  |
| `src-tauri/src/db.rs` | 4388 | `merge_renames_the_sku_when_there_is_no_twin` |  |
| `src-tauri/src/db.rs` | 4437 | `merge_keeps_barcode_and_manual_correction` |  |
| `src-tauri/src/db.rs` | 4497 | `merge_adds_quantities_when_both_are_in_the_same_slot` |  |
| `src-tauri/src/db.rs` | 4540 | `merge_simulation_sees_the_twin_created_by_an_earlier_rename` |  |
| `src-tauri/src/db.rs` | 4651 | `reclassify_dry_run_writes_nothing` |  |
| `src-tauri/src/db.rs` | 4674 | `reclassify_uses_department_and_description_and_respects_overrides` |  |
| `src-tauri/src/db.rs` | 4730 | `reclassify_respects_a_manual_subcategory` |  |
| `src-tauri/src/db.rs` | 4759 | `maintenance_backup_is_created_next_to_the_database` |  |
| `src-tauri/src/domain/assembly.rs` | 873 | `empty_assembly_reports_all_missing_minimums` |  |
| `src-tauri/src/domain/assembly.rs` | 895 | `complete_build_with_dedicated_psu_and_cpu_box_is_valid` |  |
| `src-tauri/src/domain/assembly.rs` | 913 | `extra_slot_is_last_accepts_every_kind_and_round_trips` |  |
| `src-tauri/src/domain/assembly.rs` | 948 | `sodimm_rule_applies_to_equipment_slots_but_not_to_extras` |  |
| `src-tauri/src/domain/assembly.rs` | 966 | `extras_do_not_replace_the_minimums` |  |
| `src-tauri/src/domain/assembly.rs` | 992 | `extra_stock_follows_the_individual_rule_and_never_triggers_compatibility` |  |
| `src-tauri/src/domain/assembly.rs` | 1028 | `set_quantity_keeps_each_item_in_place` |  |
| `src-tauri/src/domain/assembly.rs` | 1055 | `out_of_stock_component_invalidates_assembly` |  |
| `src-tauri/src/domain/assembly.rs` | 1103 | `case_with_included_psu_covers_the_psu_slot` |  |
| `src-tauri/src/domain/assembly.rs` | 1122 | `dedicated_psu_discards_included_one_with_info` |  |
| `src-tauri/src/domain/assembly.rs` | 1133 | `cpu_without_cooler_requires_cooling` |  |
| `src-tauri/src/domain/assembly.rs` | 1154 | `unknown_cpu_cooler_spec_treated_as_no_cooler` |  |
| `src-tauri/src/domain/assembly.rs` | 1165 | `wrong_kind_in_slot_is_rejected` |  |
| `src-tauri/src/domain/assembly.rs` | 1173 | `sodimm_ram_is_rejected_as_laptop_memory` |  |
| `src-tauri/src/domain/assembly.rs` | 1204 | `used_mark_belongs_to_the_item_and_survives_quantity_changes` |  |
| `src-tauri/src/domain/assembly.rs` | 1223 | `client_name_is_trimmed_and_blank_clears_it` |  |
| `src-tauri/src/domain/assembly.rs` | 1233 | `kit_fills_keyboard_and_mouse_slots` |  |
| `src-tauri/src/domain/assembly.rs` | 1243 | `optional_slots_are_not_required` |  |
| `src-tauri/src/domain/assembly.rs` | 1258 | `preensamble_expires_first_day_of_next_month` |  |
| `src-tauri/src/domain/assembly.rs` | 1274 | `preensamble_last_day_of_month_gets_15_days` |  |
| `src-tauri/src/domain/assembly.rs` | 1290 | `personalizado_expires_15_natural_days_after_creation` |  |
| `src-tauri/src/domain/assembly.rs` | 1299 | `status_transitions_and_fabrication_blocks_expiry` |  |
| `src-tauri/src/domain/assembly.rs` | 1321 | `compatibility_socket_ddr_and_case_warnings` |  |
| `src-tauri/src/domain/assembly.rs` | 1357 | `quantity_zero_removes_item` |  |
| `src-tauri/src/domain/assembly.rs` | 1368 | `component_price_mxp_uses_ceiled_rate` |  |
| `src-tauri/src/domain/cart.rs` | 92 | `cart_profit_matches_component_rules` |  |
| `src-tauri/src/domain/classification.rs` | 249 | `normalize_key_strips_accents_and_separators` |  |
| `src-tauri/src/domain/classification.rs` | 257 | `first_matching_rule_of_the_scope_wins` |  |
| `src-tauri/src/domain/classification.rs` | 376 | `subgrupo_and_solucion_only_break_ties` |  |
| `src-tauri/src/domain/classification.rs` | 400 | `department_table_drives_list_products` |  |
| `src-tauri/src/domain/classification.rs` | 503 | `text_only_path` |  |
| `src-tauri/src/domain/classification.rs` | 517 | `kind_of_maps_the_assembly_kind` |  |
| `src-tauri/src/domain/classification.rs` | 527 | `rules_reference_existing_subcategories_and_scopes` |  |
| `src-tauri/src/domain/classification.rs` | 551 | `cross_check_with_prototype` |  |
| `src-tauri/src/domain/cost.rs` | 112 | `empty_assembly_costs_zero` |  |
| `src-tauri/src/domain/cost.rs` | 123 | `usd_prices_convert_with_ceiled_rate_before_summing` |  |
| `src-tauri/src/domain/cost.rs` | 140 | `mxp_prices_are_added_untouched` |  |
| `src-tauri/src/domain/cost.rs` | 155 | `mixed_currencies_and_quantities` |  |
| `src-tauri/src/domain/cost.rs` | 179 | `missing_components_are_ignored_not_counted` |  |
| `src-tauri/src/domain/direct_quote.rs` | 153 | `quantity_changes_keep_the_used_mark` |  |
| `src-tauri/src/domain/direct_quote.rs` | 178 | `items_keep_the_order_they_were_added_in` |  |
| `src-tauri/src/domain/direct_quote.rs` | 191 | `optional_text_is_trimmed_and_blank_clears_it` |  |
| `src-tauri/src/domain/money.rs` | 102 | `effective_rate_rounds_up_to_integer` |  |
| `src-tauri/src/domain/money.rs` | 112 | `usd_converts_with_effective_rate` |  |
| `src-tauri/src/domain/money.rs` | 120 | `mxp_money_stays_untouched` |  |
| `src-tauri/src/domain/money.rs` | 127 | `usd_money_converts_to_mxp` |  |
| `src-tauri/src/domain/profit.rs` | 316 | `preset_profit_and_iva_per_line` |  |
| `src-tauri/src/domain/profit.rs` | 339 | `presets_20_and_30_scale_profit` |  |
| `src-tauri/src/domain/profit.rs` | 348 | `iva_is_applied_once_not_on_totals_compound` |  |
| `src-tauri/src/domain/profit.rs` | 359 | `target_up_distributes_equally_recalcs_iva_and_closes_exact` |  |
| `src-tauri/src/domain/profit.rs` | 387 | `target_down_can_make_negative_profit` |  |
| `src-tauri/src/domain/profit.rs` | 402 | `quote_sums_always_match_with_target` |  |
| `src-tauri/src/domain/profit.rs` | 415 | `target_equal_to_current_is_noop` |  |
| `src-tauri/src/domain/profit.rs` | 426 | `empty_assembly_is_zero` |  |
| `src-tauri/src/domain/profit.rs` | 435 | `desglose_iva_exact_cases` |  |
| `src-tauri/src/domain/profit.rs` | 449 | `desglose_iva_invariant_holds_for_every_cent` |  |
| `src-tauri/src/domain/quote.rs` | 515 | `ejemplo_del_documento` |  |
| `src-tauri/src/domain/quote.rs` | 537 | `cada_renglon_se_carga_por_separado` |  |
| `src-tauri/src/domain/quote.rs` | 557 | `los_pagos_suman_el_total_y_el_descuento_regresa_a_la_base` |  |
| `src-tauri/src/domain/quote.rs` | 601 | `el_recargo_es_la_comision_sobre_uno_menos_la_comision` |  |
| `src-tauri/src/domain/quote.rs` | 621 | `el_plazo_mas_largo_activo_define_la_comision` |  |
| `src-tauri/src/domain/quote.rs` | 634 | `sumar_y_descontar_el_mismo_porcentaje_no_regresa_a_la_base` |  |
| `src-tauri/src/domain/quote.rs` | 645 | `el_redondeo_es_mitad_hacia_fuera_de_cero` |  |
| `src-tauri/src/domain/quote.rs` | 653 | `ceil_centena_casos_borde` |  |
| `src-tauri/src/domain/quote.rs` | 666 | `redondeo_centena_ejemplos_exactos` |  |
| `src-tauri/src/domain/quote.rs` | 697 | `redondeo_centena_prorratea_y_respeta_renglones_en_cero` |  |
| `src-tauri/src/domain/quote.rs` | 721 | `redondeo_centena_invariantes_multiples_casos` |  |
| `src-tauri/src/domain/quote.rs` | 774 | `aplica_redondeo_respeta_tipo_y_encendido` |  |
| `src-tauri/src/domain/quote.rs` | 818 | `precio_lista_con_redondeo_respeta_bandera_explicita` |  |
| `src-tauri/src/domain/quote.rs` | 833 | `validaciones_de_captura` |  |
| `src-tauri/src/domain/quote.rs` | 865 | `sin_meses_la_hoja_va_al_precio_base` |  |
| `src-tauri/src/domain/quote.rs` | 888 | `sin_meses_el_redondeo_no_aplica` |  |
| `src-tauri/src/domain/quote.rs` | 903 | `comision_cero_se_conserva_al_guardar_y_al_cargar` |  |
| `src-tauri/src/domain/quote.rs` | 926 | `meses_vacios_se_guardan_como_apagados` |  |
| `src-tauri/src/domain/quote.rs` | 953 | `comision_cargada_de_cien_o_mas_se_rechaza_al_capturar` |  |
| `src-tauri/src/domain/quote.rs` | 973 | `ajustes_guardan_y_cargan` |  |
| `src-tauri/src/domain/quote_modules.rs` | 490 | `por_defecto_reproduce_los_textos_de_hoja` |  |
| `src-tauri/src/domain/quote_modules.rs` | 553 | `promocion_de_dos_anos_cambia_garantia_lista_y_usadas` |  |
| `src-tauri/src/domain/quote_modules.rs` | 581 | `solo_msi_desaparece_sin_meses` |  |
| `src-tauri/src/domain/quote_modules.rs` | 595 | `modulo_apagado_o_fuera_de_alcance_no_se_imprime` |  |
| `src-tauri/src/domain/quote_modules.rs` | 608 | `la_tabla_parte_el_texto` |  |
| `src-tauri/src/domain/quote_modules.rs` | 624 | `aviso_de_usadas_solo_con_piezas_usadas` |  |
| `src-tauri/src/domain/quote_modules.rs` | 634 | `validacion_rechaza_modulos_incompletos` |  |
| `src-tauri/src/domain/quote_modules.rs` | 690 | `normalizada_recompone_los_fijos_que_faltan` |  |
| `src-tauri/src/domain/taxonomy.rs` | 996 | `taxonomy_has_16_categories_and_123_subcategories` |  |
| `src-tauri/src/domain/taxonomy.rs` | 1004 | `codes_are_unique_and_round_trip` |  |
| `src-tauri/src/domain/taxonomy.rs` | 1033 | `subcategories_belong_to_one_category` |  |
| `src-tauri/src/domain/taxonomy.rs` | 1061 | `twenty_four_subcategories_have_an_assembly_kind` |  |
| `src-tauri/src/domain/taxonomy.rs` | 1092 | `every_assembly_kind_has_a_default_subcategory` |  |
| `src-tauri/src/store.rs` | 2227 | `full_assembly_flow_with_real_seed` |  |
| `src-tauri/src/store.rs` | 2292 | `confirm_requires_valid_and_persists` |  |
| `src-tauri/src/store.rs` | 2340 | `quote_number_is_consecutive_and_persistent` |  |
| `src-tauri/src/store.rs` | 2363 | `sale_note_number_and_record_persist` |  |
| `src-tauri/src/store.rs` | 2399 | `record_sale_note_links_direct_quote_atomically` |  |
| `src-tauri/src/store.rs` | 2444 | `exchange_rate_override_persists` |  |
| `src-tauri/src/store.rs` | 2464 | `first_run_registers_all_products_queryable_by_sku` |  |
| `src-tauri/src/store.rs` | 2478 | `import_catalog_upserts_by_sku` |  |
| `src-tauri/src/store.rs` | 2529 | `duplicate_from_preensamble_records_origin` |  |
| `src-tauri/src/store.rs` | 2561 | `import_xlsx_upserts_by_sku` |  |
| `src-tauri/src/store.rs` | 2598 | `list_load_status_tracks_arroba_imports` |  |
| `src-tauri/src/store.rs` | 2650 | `import_cva_real` | sí |
| `src-tauri/src/store.rs` | 2687 | `ai_titles_skip_already_normalized` |  |
| `src-tauri/src/store.rs` | 2753 | `cva_wins_over_arroba_for_a_shared_sku` |  |
| `src-tauri/src/store.rs` | 2789 | `arroba_still_classifies_its_own_skus` |  |
| `src-tauri/src/store.rs` | 2816 | `manual_kind_override_survives_both_imports` |  |
| `src-tauri/src/store.rs` | 2847 | `ai_titles_do_not_touch_classification` |  |
| `src-tauri/src/store.rs` | 2890 | `manual_capture_takes_the_kind_of_its_subcategory` |  |
| `src-tauri/src/store.rs` | 2933 | `update_component_keeps_the_subcategory_when_not_sent` |  |
| `src-tauri/src/store.rs` | 2959 | `manual_subcategory_override_survives_both_imports` |  |
| `src-tauri/src/store.rs` | 2992 | `manual_capture_gets_the_subcategory_of_its_kind` |  |
| `src-tauri/src/store.rs` | 3043 | `merge_keeps_open_quotes_on_the_kept_product` |  |
| `src-tauri/src/store.rs` | 3100 | `pch_products_roundtrip` |  |
| `src-tauri/src/store.rs` | 3173 | `remove_manual_component_rejects_products_used_in_quotes` |  |
| `src-tauri/src/store.rs` | 3240 | `manual_sku_rules_over_existing` |  |
| `src-tauri/src/store.rs` | 3312 | `legacy_state_json_migrates_once` |  |
| `src-tauri/src/store.rs` | 3371 | `manual_spec_override_survives_arroba_reimport` |  |
| `src-tauri/src/store.rs` | 3407 | `update_component_manual_offer_and_list_price_rules` |  |
| `src-tauri/src/store.rs` | 3476 | `pch_offer_over_existing_sku_is_visible_without_reloading` |  |
| `src-tauri/src/store.rs` | 3523 | `update_component_creates_pch_offer_over_imported_sku` |  |
| `src-tauri/src/store.rs` | 3573 | `list_offer_override_survives_reimport_and_reverts` |  |
| `src-tauri/src/store.rs` | 3621 | `cva_feed_import_stores_promo_branches_and_kind` |  |
| `src-tauri/src/store.rs` | 3716 | `cva_import_absorbs_repeated_publications` |  |
| `src-tauri/src/store.rs` | 3798 | `renew_assembly_redates_caducado` |  |
| `src-tauri/src/store.rs` | 3831 | `renew_assembly_rejects_vigente_and_personalizado` |  |
| `src-tauri/src/store.rs` | 3847 | `assembly_cva_skus_resolves_chosen_supplier` |  |
| `src-tauri/src/store.rs` | 3908 | `xlsx_import_reports_live_assemblies_out_of_stock` |  |
| `src-tauri/src/store.rs` | 3940 | `cva_import_plan_lleva_lo_que_la_descarga_necesita` |  |
| `src-tauri/src/store.rs` | 3984 | `assembly_tick_reune_la_cotizacion_su_validacion_su_costo_y_la_lista` |  |
| `src-tauri/src/store.rs` | 4011 | `create_assembly_guarda_quien_atiende_y_rechaza_plantilla_sin_nombre` |  |
| `src-tauri/src/store.rs` | 4044 | `duplicate_desde_preensamble_nace_sin_cliente` |  |
| `src-tauri/src/store.rs` | 4065 | `duplicate_de_un_personalizado_hereda_cliente_y_atiende` |  |
| `src-tauri/src/store.rs` | 4099 | `rename_permite_referencia_vacia_solo_en_personalizados` |  |
| `src-tauri/src/store.rs` | 4122 | `set_assembly_attended_by_recorta_y_vacio_limpia` |  |
| `src-tauri/src/store.rs` | 4140 | `modulos_se_guardan_y_se_releen_completos` |  |
| `src-tauri/src/store.rs` | 4170 | `set_quote_modules_rechaza_invalidos_y_no_guarda` |  |
| `src-tauri/src/store.rs` | 4194 | `quote_data_trae_los_bloques_resueltos` |  |
| `src-tauri/src/store.rs` | 4252 | `perf_log_keeps_the_latest_entries` |  |
| `src-tauri/src/store.rs` | 4265 | `set_assembly_item_respects_available_stock` |  |
| `src-tauri/src/store.rs` | 4290 | `quote_data_persists_client_and_used_marks` |  |
| `src-tauri/src/store.rs` | 4348 | `direct_quote_persists_shares_folio_counter_and_links_its_note` |  |
| `src-tauri/src/store.rs` | 4449 | `quote_settings_redondear_centena_persists` |  |
| `src-tauri/src/store.rs` | 4506 | `extras_persist_and_reach_every_report` |  |
| `src-tauri/src/store.rs` | 4579 | `extras_follow_the_individual_stock_rule` |  |
| `src-tauri/src/store.rs` | 4666 | `archived_assemblies_leave_the_main_list_and_reports` |  |
| `src-tauri/src/store.rs` | 4705 | `archive_expired_only_takes_caducados_personales` |  |
| `src-tauri/src/store.rs` | 4739 | `delete_rejects_assembly_with_sale_note` |  |
| `src-tauri/src/store.rs` | 4771 | `archived_and_caducada_block_confirm_folio_and_note` |  |
| `src-tauri/src/store.rs` | 4814 | `archived_blocks_fabrication_but_caducada_does_not` |  |
| `src-tauri/src/store.rs` | 4846 | `archived_direct_quotes_leave_the_list_and_block_their_note` |  |
| `src-tauri/src/suppliers.rs` | 1038 | `cva_adapter_parses_xlsx_upload` |  |
| `src-tauri/src/suppliers.rs` | 1069 | `cva_adapter_parses_disp_and_cd` |  |
| `src-tauri/src/suppliers.rs` | 1099 | `nykniu_adapter_parses_format_and_specs` |  |
| `src-tauri/src/suppliers.rs` | 1124 | `generic_adapter_classifies_from_text_alone` |  |
| `src-tauri/src/suppliers.rs` | 1159 | `software_department_classifies_as_software` |  |
| `src-tauri/src/suppliers.rs` | 1171 | `arroba_excel_classifies_by_department` |  |
| `src-tauri/src/suppliers.rs` | 1203 | `cva_excel_classifies_by_group_and_text` |  |
| `src-tauri/src/suppliers.rs` | 1241 | `split_code_keeps_the_text_before_the_first_comma` |  |
| `src-tauri/src/suppliers.rs` | 1285 | `codeless_codes_are_detected` |  |
| `src-tauri/src/suppliers.rs` | 1302 | `cva_excel_splits_comma_codes` |  |
| `src-tauri/src/suppliers.rs` | 1341 | `socket_reads_the_cva_form` |  |
| `src-tauri/src/suppliers.rs` | 1363 | `socket_from_chipset_on_motherboards` |  |
| `src-tauri/src/suppliers.rs` | 1387 | `socket_from_intel_desktop_generation_only` |  |
| `src-tauri/src/suppliers.rs` | 1420 | `storage_kind_follows_the_subcategory` |  |
| `src-tauri/src/suppliers.rs` | 1433 | `case_with_and_without_psu` |  |
| `src-tauri/src/suppliers.rs` | 1452 | `specs_keep_their_current_behavior` |  |
| `src-tauri/src/suppliers.rs` | 1488 | `motherboard_and_card_specs_keep_their_current_behavior` |  |

## Tablas

Las sentencias `CREATE TABLE` de `db.rs`, en el orden en que las corre `migrate_to`. Las que se recrean dejan de contar; las vigentes son las que quedan al terminar la migración 15. Las referencias se escriben como están en su `CREATE`: las que apuntan a una tabla `_v` apuntan hoy a la tabla con su nombre final.

| Tabla al crearse | Migración | Líneas del `CREATE TABLE` | Qué fue de ella |
|---|---|---|---|
| `products` | v1 (`create_v1`) | `db.rs:62-78` | se borra |
| `assemblies` | v1 (`create_v1`) | `db.rs:79-89` | se borra |
| `sale_notes` | v1 (`create_v1`) | `db.rs:90-96` | se borra |
| `counters` | v1 (`create_v1`) | `db.rs:97-102` | vigente como `counters` |
| `settings` | v1 (`create_v1`) | `db.rs:103-106` | vigente como `settings` |
| `sale_notes_v2` | v2 (`migrate_v2_sale_notes_nullable`) | `db.rs:604-610` | se borra · sale_notes_v2 → sale_notes (db.rs:614); sale_notes → sale_notes_old (db.rs:902) |
| `products_v4` | v4 (`migrate_v4_offers`) | `db.rs:650-661` | se borra · products_v4 → products (db.rs:697) |
| `product_offers` | v4 (`migrate_v4_offers`) | `db.rs:666-679` | se borra |
| `suppliers` | v5 (`migrate_v5_normalized`) | `db.rs:720-720` | vigente como `suppliers` |
| `brands` | v5 (`migrate_v5_normalized`) | `db.rs:727-727` | vigente como `brands` |
| `departments` | v5 (`migrate_v5_normalized`) | `db.rs:728-728` | vigente como `departments` |
| `warehouses` | v5 (`migrate_v5_normalized`) | `db.rs:732-732` | vigente como `warehouses` |
| `products_v5` | v5 (`migrate_v5_normalized`) | `db.rs:736-747` | vigente como `products` · products_v5 → products (db.rs:898) |
| `product_offers_v5` | v5 (`migrate_v5_normalized`) | `db.rs:756-766` | vigente como `product_offers` · product_offers_v5 → product_offers (db.rs:899) |
| `offer_stock` | v5 (`migrate_v5_normalized`) | `db.rs:772-779` | vigente como `offer_stock` |
| `assemblies_v5` | v5 (`migrate_v5_normalized`) | `db.rs:794-804` | vigente como `assemblies` · assemblies_v5 → assemblies (db.rs:901) |
| `assembly_items` | v5 (`migrate_v5_normalized`) | `db.rs:808-815` | se borra |
| `sale_note_lines` | v5 (`migrate_v5_normalized`) | `db.rs:816-826` | se borra |
| `sale_notes` | v5 (`migrate_v5_normalized`) | `db.rs:903-908` | vigente como `sale_notes` |
| `spec_options` | v7 (`migrate_v7_spec_options`) | `db.rs:574-579` | vigente como `spec_options` |
| `offer_overrides` | v9 (`migrate_v9_offer_overrides`) | `db.rs:435-445` | vigente como `offer_overrides` |
| `offer_promos` | v10 (`migrate_v10_offer_promos`) | `db.rs:403-416` | vigente como `offer_promos` |
| `direct_quotes` | v12 (`migrate_v12_direct_quotes`) | `db.rs:194-202` | vigente como `direct_quotes` |
| `direct_quote_items` | v12 (`migrate_v12_direct_quotes`) | `db.rs:203-210` | vigente como `direct_quote_items` |
| `assembly_items_v13` | v13 (`migrate_v13_integrity`) | `db.rs:301-309` | vigente como `assembly_items` · assembly_items_v13 → assembly_items (db.rs:313) |
| `sale_note_lines_v13` | v13 (`migrate_v13_integrity`) | `db.rs:315-325` | vigente como `sale_note_lines` · sale_note_lines_v13 → sale_note_lines (db.rs:331) |

### Columnas de las tablas vigentes

Tipo tal como está en el `CREATE TABLE`; `(+L)` es una columna agregada después con `ALTER TABLE … ADD COLUMN` en esa línea de `db.rs`.

| Tabla | Columna | Tipo | Clave | Nulo | Defecto | Referencia | Origen |
|---|---|---|---|---|---|---|---|
| `counters` | `scope` | `TEXT` | PK | no |  |  | `create_v1` |
| `counters` | `day` | `TEXT` | PK | no |  |  | `create_v1` |
| `counters` | `value` | `INTEGER` |  | no | `0` |  | `create_v1` |
| `settings` | `key` | `TEXT` | PK | no |  |  | `create_v1` |
| `settings` | `value` | `TEXT` |  | no |  |  | `create_v1` |
| `suppliers` | `id` | `TEXT` | PK | no |  |  | `migrate_v5_normalized` |
| `suppliers` | `name` | `TEXT` |  | no |  |  | `migrate_v5_normalized` |
| `brands` | `id` | `INTEGER` | PK | no |  |  | `migrate_v5_normalized` |
| `brands` | `name` | `TEXT` | UNIQUE | no |  |  | `migrate_v5_normalized` |
| `departments` | `id` | `INTEGER` | PK | no |  |  | `migrate_v5_normalized` |
| `departments` | `name` | `TEXT` | UNIQUE | no |  |  | `migrate_v5_normalized` |
| `warehouses` | `id` | `INTEGER` | PK | no |  |  | `migrate_v5_normalized` |
| `warehouses` | `name` | `TEXT` | UNIQUE | no |  |  | `migrate_v5_normalized` |
| `offer_stock` | `sku` | `TEXT` | PK | no |  | → `product_offers_v5(sku, supplier)` | `migrate_v5_normalized` |
| `offer_stock` | `supplier` | `TEXT` | PK | no |  | → `product_offers_v5(sku, supplier)` | `migrate_v5_normalized` |
| `offer_stock` | `warehouse_id` | `INTEGER` | PK | no |  | → `warehouses(id)` | `migrate_v5_normalized` |
| `offer_stock` | `quantity` | `INTEGER` |  | no | `0` |  | `migrate_v5_normalized` |
| `products` | `id` | `TEXT` | PK | no |  |  | `migrate_v5_normalized` |
| `products` | `sku` | `TEXT` | UNIQUE | no |  |  | `migrate_v5_normalized` |
| `products` | `barcode` | `TEXT` |  | sí |  |  | `migrate_v5_normalized` |
| `products` | `description` | `TEXT` |  | no |  |  | `migrate_v5_normalized` |
| `products` | `brand_id` | `INTEGER` |  | no |  | → `brands(id)` | `migrate_v5_normalized` |
| `products` | `department_id` | `INTEGER` |  | no |  | → `departments(id)` | `migrate_v5_normalized` |
| `products` | `kind` | `TEXT` |  | no |  |  | `migrate_v5_normalized` |
| `products` | `condition` | `TEXT` |  | no |  |  | `migrate_v5_normalized` |
| `products` | `specs` | `TEXT` |  | no | `'{}'` |  | `migrate_v5_normalized` |
| `products` | `updated_at` | `TEXT` |  | no | `(datetime('now'))` |  | `migrate_v5_normalized` |
| `products` | `title_source` | `TEXT` |  | no | `'raw'` |  | +`db.rs:930` |
| `products` | `overrides` | `TEXT` |  | no | `'{}'` |  | +`db.rs:465` |
| `products` | `subcategory` | `TEXT` |  | no | `''` |  | +`db.rs:495` |
| `product_offers` | `sku` | `TEXT` | PK | no |  | → `products_v5(sku)` | `migrate_v5_normalized` |
| `product_offers` | `supplier` | `TEXT` | PK | no |  | → `suppliers(id)` | `migrate_v5_normalized` |
| `product_offers` | `barcode` | `TEXT` |  | sí |  |  | `migrate_v5_normalized` |
| `product_offers` | `price_amount` | `TEXT` |  | no |  |  | `migrate_v5_normalized` |
| `product_offers` | `price_currency` | `TEXT` |  | no |  |  | `migrate_v5_normalized` |
| `product_offers` | `on_promotion` | `INTEGER` |  | no | `0` |  | `migrate_v5_normalized` |
| `product_offers` | `cd_only` | `INTEGER` |  | no | `0` |  | `migrate_v5_normalized` |
| `product_offers` | `updated_at` | `TEXT` |  | no | `(datetime('now'))` |  | `migrate_v5_normalized` |
| `product_offers` | `supplier_key` | `TEXT` |  | sí |  |  | +`db.rs:521` |
| `assemblies` | `id` | `TEXT` | PK | no |  |  | `migrate_v5_normalized` |
| `assemblies` | `name` | `TEXT` |  | no |  |  | `migrate_v5_normalized` |
| `assemblies` | `created_at` | `TEXT` |  | no |  |  | `migrate_v5_normalized` |
| `assemblies` | `updated_at` | `TEXT` |  | no |  |  | `migrate_v5_normalized` |
| `assemblies` | `confirmed_at` | `TEXT` |  | sí |  |  | `migrate_v5_normalized` |
| `assemblies` | `quote_type` | `TEXT` |  | no | `'personalizado'` |  | `migrate_v5_normalized` |
| `assemblies` | `in_fabrication` | `INTEGER` |  | no | `0` |  | `migrate_v5_normalized` |
| `assemblies` | `quote_number` | `TEXT` |  | sí |  |  | `migrate_v5_normalized` |
| `assemblies` | `based_on` | `TEXT` |  | sí |  |  | `migrate_v5_normalized` |
| `assemblies` | `client_name` | `TEXT` |  | sí |  |  | +`db.rs:378` |
| `assemblies` | `attended_by` | `TEXT` |  | sí |  |  | +`db.rs:540` |
| `assemblies` | `archived_at` | `TEXT` |  | sí |  |  | +`db.rs:543` |
| `sale_notes` | `number` | `TEXT` | PK | no |  |  | `migrate_v5_normalized` |
| `sale_notes` | `quote_number` | `TEXT` |  | sí |  |  | `migrate_v5_normalized` |
| `sale_notes` | `assembly_id` | `TEXT` |  | sí |  |  | `migrate_v5_normalized` |
| `sale_notes` | `created_at` | `TEXT` |  | no |  |  | `migrate_v5_normalized` |
| `sale_notes` | `direct_quote_id` | `TEXT` |  | sí |  | → `direct_quotes(id)` | +`db.rs:222` |
| `spec_options` | `id` | `INTEGER` | PK | no |  |  | `migrate_v7_spec_options` |
| `spec_options` | `kind` | `TEXT` | UNIQUE | no |  |  | `migrate_v7_spec_options` |
| `spec_options` | `value` | `TEXT` | UNIQUE | no |  |  | `migrate_v7_spec_options` |
| `offer_overrides` | `sku` | `TEXT` | PK | no |  | → `product_offers(sku, supplier)` | `migrate_v9_offer_overrides` |
| `offer_overrides` | `supplier` | `TEXT` | PK | no |  | → `product_offers(sku, supplier)` | `migrate_v9_offer_overrides` |
| `offer_overrides` | `price_amount` | `TEXT` |  | sí |  |  | `migrate_v9_offer_overrides` |
| `offer_overrides` | `price_currency` | `TEXT` |  | sí |  |  | `migrate_v9_offer_overrides` |
| `offer_overrides` | `stock` | `INTEGER` |  | sí |  |  | `migrate_v9_offer_overrides` |
| `offer_overrides` | `updated_at` | `TEXT` |  | sí |  |  | `migrate_v9_offer_overrides` |
| `offer_promos` | `sku` | `TEXT` | PK | no |  | → `product_offers(sku, supplier)` | `migrate_v10_offer_promos` |
| `offer_promos` | `supplier` | `TEXT` | PK | no |  | → `product_offers(sku, supplier)` | `migrate_v10_offer_promos` |
| `offer_promos` | `clave` | `TEXT` |  | sí |  |  | `migrate_v10_offer_promos` |
| `offer_promos` | `descripcion` | `TEXT` |  | sí |  |  | `migrate_v10_offer_promos` |
| `offer_promos` | `vencimiento` | `TEXT` |  | sí |  |  | `migrate_v10_offer_promos` |
| `offer_promos` | `precio_descuento` | `TEXT` |  | sí |  |  | `migrate_v10_offer_promos` |
| `offer_promos` | `moneda` | `TEXT` |  | sí |  |  | `migrate_v10_offer_promos` |
| `offer_promos` | `disponible` | `INTEGER` |  | sí |  |  | `migrate_v10_offer_promos` |
| `offer_promos` | `updated_at` | `TEXT` |  | sí |  |  | `migrate_v10_offer_promos` |
| `direct_quotes` | `id` | `TEXT` | PK | no |  |  | `migrate_v12_direct_quotes` |
| `direct_quotes` | `quote_number` | `TEXT` | UNIQUE | sí |  |  | `migrate_v12_direct_quotes` |
| `direct_quotes` | `client_name` | `TEXT` |  | sí |  |  | `migrate_v12_direct_quotes` |
| `direct_quotes` | `attended_by` | `TEXT` |  | sí |  |  | `migrate_v12_direct_quotes` |
| `direct_quotes` | `note_number` | `TEXT` |  | sí |  |  | `migrate_v12_direct_quotes` |
| `direct_quotes` | `created_at` | `TEXT` |  | no |  |  | `migrate_v12_direct_quotes` |
| `direct_quotes` | `updated_at` | `TEXT` |  | no |  |  | `migrate_v12_direct_quotes` |
| `direct_quotes` | `archived_at` | `TEXT` |  | sí |  |  | +`db.rs:546` |
| `direct_quote_items` | `quote_id` | `TEXT` | PK | no |  | → `direct_quotes(id)` | `migrate_v12_direct_quotes` |
| `direct_quote_items` | `component_id` | `TEXT` | PK | no |  |  | `migrate_v12_direct_quotes` |
| `direct_quote_items` | `quantity` | `INTEGER` |  | no | `1` |  | `migrate_v12_direct_quotes` |
| `direct_quote_items` | `used` | `INTEGER` |  | no | `0` |  | `migrate_v12_direct_quotes` |
| `direct_quote_items` | `position` | `INTEGER` |  | no | `0` |  | `migrate_v12_direct_quotes` |
| `assembly_items` | `assembly_id` | `TEXT` | PK | no |  | → `assemblies(id)` | `migrate_v13_integrity` |
| `assembly_items` | `slot` | `TEXT` | PK | no |  |  | `migrate_v13_integrity` |
| `assembly_items` | `component_id` | `TEXT` | PK | no |  |  | `migrate_v13_integrity` |
| `assembly_items` | `quantity` | `INTEGER` |  | no | `1` |  | `migrate_v13_integrity` |
| `assembly_items` | `supplier` | `TEXT` |  | sí |  |  | `migrate_v13_integrity` |
| `assembly_items` | `used` | `INTEGER` |  | no | `0` |  | `migrate_v13_integrity` |
| `sale_note_lines` | `note_number` | `TEXT` | PK | no |  | → `sale_notes(number)` | `migrate_v13_integrity` |
| `sale_note_lines` | `line_no` | `INTEGER` | PK | no |  |  | `migrate_v13_integrity` |
| `sale_note_lines` | `component_id` | `TEXT` |  | sí |  |  | `migrate_v13_integrity` |
| `sale_note_lines` | `sku` | `TEXT` |  | no |  |  | `migrate_v13_integrity` |
| `sale_note_lines` | `description` | `TEXT` |  | no |  |  | `migrate_v13_integrity` |
| `sale_note_lines` | `kind` | `TEXT` |  | no |  |  | `migrate_v13_integrity` |
| `sale_note_lines` | `serial` | `TEXT` |  | no | `''` |  | `migrate_v13_integrity` |
| `sale_note_lines` | `price_amount` | `TEXT` |  | no |  |  | `migrate_v13_integrity` |

## Índices

`CREATE INDEX` de `db.rs`. Un índice que se crea en dos migraciones (v3 y v13) lleva sus dos líneas.

| Nombre | Tabla | Columnas | Único | Parcial (WHERE) | Líneas |
|---|---|---|---|---|---|
| `idx_assemblies_quote_number_unique` | `assemblies` | `quote_number` | sí | `WHERE quote_number IS NOT NULL` | `db.rs:333`, `db.rs:633` |
| `idx_products_brand` | `products` | `brand_id` | no | — | `db.rs:335` |
| `idx_products_department` | `products` | `department_id` | no | — | `db.rs:336` |
| `idx_products_kind` | `products` | `kind` | no | — | `db.rs:337` |
| `idx_products_title_source` | `products` | `title_source` | no | — | `db.rs:338` |
| `idx_product_offers_supplier` | `product_offers` | `supplier` | no | — | `db.rs:339` |
| `idx_assembly_items_component` | `assembly_items` | `component_id` | no | — | `db.rs:340` |
| `idx_assembly_items_assembly` | `assembly_items` | `assembly_id` | no | — | `db.rs:341` |
| `idx_direct_quote_items_component` | `direct_quote_items` | `component_id` | no | — | `db.rs:342` |
| `idx_sale_notes_assembly` | `sale_notes` | `assembly_id` | no | — | `db.rs:343` |
| `idx_sale_notes_direct_quote` | `sale_notes` | `direct_quote_id` | no | — | `db.rs:344` |
| `idx_sale_notes_created_at` | `sale_notes` | `created_at` | no | — | `db.rs:345` |

## Llaves de ajustes

Constantes `KEY_*` y `SETTING_*` y literales pasados a `get_setting` / `set_setting`, fuera de pruebas. Cada llave aparece con todos los lugares donde se usa.

| Llave | Constante | Para qué | Dónde se usa |
|---|---|---|---|
| `zai_api_key` | — |  | src-tauri/src/commands.rs:785 · set_zai_key()<br>src-tauri/src/store.rs:464 · db_query_zai() |
| `cva_feed_cliente` | `SETTING_CLIENTE` | Clave de la tabla `settings` con el número de cliente. | src-tauri/src/cva_feed.rs:32 · constante<br>src-tauri/src/cva_feed.rs:205 · get_config()<br>src-tauri/src/cva_feed.rs:210 · set_config() |
| `quote_tasa_mensual` | `KEY_TASA` | Llaves de la tabla `settings` (una por campo). | src-tauri/src/domain/quote.rs:59 · constante<br>src-tauri/src/domain/quote.rs:152 · load()<br>src-tauri/src/domain/quote.rs:203 · to_settings() |
| `quote_meses` | `KEY_MESES` |  | src-tauri/src/domain/quote.rs:60 · constante<br>src-tauri/src/domain/quote.rs:157 · load()<br>src-tauri/src/domain/quote.rs:204 · to_settings() |
| `quote_trato` | `KEY_TRATO` |  | src-tauri/src/domain/quote.rs:61 · constante<br>src-tauri/src/domain/quote.rs:170 · load()<br>src-tauri/src/domain/quote.rs:206 · to_settings() |
| `empresa_razon_social` | `KEY_RAZON_SOCIAL` |  | src-tauri/src/domain/quote.rs:62 · constante<br>src-tauri/src/domain/quote.rs:175 · load()<br>src-tauri/src/domain/quote.rs:212 · to_settings() |
| `empresa_rfc` | `KEY_RFC` |  | src-tauri/src/domain/quote.rs:63 · constante<br>src-tauri/src/domain/quote.rs:179 · load()<br>src-tauri/src/domain/quote.rs:213 · to_settings() |
| `empresa_atiende` | `KEY_ATIENDE` |  | src-tauri/src/domain/quote.rs:64 · constante<br>src-tauri/src/db.rs:549 · migrate_v15_cotizaciones()<br>src-tauri/src/domain/quote.rs:183 · load()<br>src-tauri/src/domain/quote.rs:214 · to_settings() |
| `quote_redondear_centena` | `KEY_REDONDEAR_CENTENA` |  | src-tauri/src/domain/quote.rs:65 · constante<br>src-tauri/src/domain/quote.rs:186 · load()<br>src-tauri/src/domain/quote.rs:216 · to_settings() |
| `quote_redondear_alcance` | `KEY_REDONDEAR_ALCANCE` |  | src-tauri/src/domain/quote.rs:66 · constante<br>src-tauri/src/domain/quote.rs:189 · load()<br>src-tauri/src/domain/quote.rs:220 · to_settings() |
| `quote_modulos` | `KEY_MODULOS` | Llave de `settings` donde se guardan, como JSON. | src-tauri/src/domain/quote_modules.rs:16 · constante<br>src-tauri/src/domain/quote_modules.rs:244 · por_defecto()<br>src-tauri/src/domain/quote_modules.rs:247 · load()<br>src-tauri/src/store.rs:520 · set_quote_modules() |
| `list_rate` | — |  | src-tauri/src/store.rs:332 · load()<br>src-tauri/src/store.rs:379 · load()<br>src-tauri/src/store.rs:843 · apply_import()<br>src-tauri/src/store.rs:847 · apply_import() |
| `list_date` | — |  | src-tauri/src/store.rs:333 · load()<br>src-tauri/src/store.rs:394 · load()<br>src-tauri/src/store.rs:854 · apply_import() |
| `source_file` | — |  | src-tauri/src/store.rs:334 · load()<br>src-tauri/src/store.rs:393 · load()<br>src-tauri/src/store.rs:855 · apply_import() |
| `rate_override` | — |  | src-tauri/src/store.rs:369 · load()<br>src-tauri/src/store.rs:384 · load()<br>src-tauri/src/store.rs:483 · set_rate() |
| `list_loaded_arroba` | — |  | src-tauri/src/store.rs:862 · apply_import()<br>src-tauri/src/store.rs:2075 · list_load_status() |
| `list_arroba_fecha` | — |  | src-tauri/src/store.rs:864 · apply_import()<br>src-tauri/src/store.rs:2076 · list_load_status() |

## Direcciones de red en el fuente

Todo `http://` o `https://` de `src-tauri/src/` y `src/`, fuera de pruebas y comentarios. El script no distingue un servicio de un espacio de nombres XML: eso lo dice la documentación de cada uno.

| Dirección | Dónde |
|---|---|
| `http://www.w3.org/2000/svg` | `src/styles.css:143` |
| `http://www.w3.org/2000/svg` | `src/styles.css:375` |
| `http://www.w3.org/2000/svg` | `src/styles.css:381` |
| `http://www.w3.org/2000/svg` | `src/styles.css:1166` |
| `https://api.z.ai/api/paas/v4/chat/completions` | `src-tauri/src/ai.rs:35` |
| `https://www.grupocva.com/catalogo_clientes_xml/lista_precios.xml` | `src-tauri/src/cva_feed.rs:29` |

## Vistas de la interfaz

Funciones `create…View` de `src/views/` y `src/main.ts`, con su extensión en líneas.

| Función | Archivo:líneas |
|---|---|
| `createAssemblyView` | `src/views/assembly.ts:29-1417` |
| `createCatalogView` | `src/views/catalog.ts:25-334` |
| `createDirectCartView` | `src/views/direct_cart.ts:26-560` |
| `createDirectNoteView` | `src/views/direct_note.ts:44-398` |
| `createDirectQuoteView` | `src/views/direct_quote_view.ts:21-215` |
| `createProfitView` | `src/views/profit.ts:18-235` |
| `createQuoteView` | `src/views/quote.ts:55-341` |
| `createSaleView` | `src/views/sale.ts:61-542` |
| `createSettingsView` | `src/views/settings.ts:112-1213` |

## Archivos fuente

Archivos de `src-tauri/src/`, `src/` y `scripts/` con `.rs`, `.ts`, `.css`, `.html` y `.py`.

| Archivo | Líneas |
|---|---|
| `scripts/docs/inventario.py` | 845 |
| `scripts/docs/verificar_docs.py` | 668 |
| `scripts/extract_catalog.py` | 248 |
| `src-tauri/src/ai.rs` | 72 |
| `src-tauri/src/catalog/mod.rs` | 421 |
| `src-tauri/src/commands.rs` | 1688 |
| `src-tauri/src/cva_feed.rs` | 1483 |
| `src-tauri/src/db.rs` | 4785 |
| `src-tauri/src/domain/assembly.rs` | 1375 |
| `src-tauri/src/domain/cart.rs` | 115 |
| `src-tauri/src/domain/classification.rs` | 590 |
| `src-tauri/src/domain/classification_rules.rs` | 365 |
| `src-tauri/src/domain/component.rs` | 358 |
| `src-tauri/src/domain/cost.rs` | 187 |
| `src-tauri/src/domain/direct_quote.rs` | 200 |
| `src-tauri/src/domain/mod.rs` | 17 |
| `src-tauri/src/domain/money.rs` | 134 |
| `src-tauri/src/domain/profit.rs` | 459 |
| `src-tauri/src/domain/quote.rs` | 1036 |
| `src-tauri/src/domain/quote_modules.rs` | 718 |
| `src-tauri/src/domain/sale.rs` | 38 |
| `src-tauri/src/domain/taxonomy.rs` | 1130 |
| `src-tauri/src/lib.rs` | 141 |
| `src-tauri/src/main.rs` | 6 |
| `src-tauri/src/store.rs` | 4880 |
| `src-tauri/src/suppliers.rs` | 1502 |
| `src/api.ts` | 438 |
| `src/icons.ts` | 23 |
| `src/main.ts` | 338 |
| `src/meta.ts` | 114 |
| `src/mock.ts` | 2034 |
| `src/mockTaxonomy.ts` | 226 |
| `src/perf.ts` | 19 |
| `src/styles.css` | 1488 |
| `src/taxonomy.ts` | 117 |
| `src/types.ts` | 685 |
| `src/ui.ts` | 218 |
| `src/views/assembly.ts` | 1417 |
| `src/views/catalog.ts` | 334 |
| `src/views/direct_cart.ts` | 560 |
| `src/views/direct_note.ts` | 398 |
| `src/views/direct_quote_view.ts` | 215 |
| `src/views/hoja.ts` | 451 |
| `src/views/product_form.ts` | 558 |
| `src/views/profit.ts` | 235 |
| `src/views/quote.ts` | 341 |
| `src/views/quote_list.ts` | 270 |
| `src/views/quote_modules_ui.ts` | 330 |
| `src/views/quote_text.ts` | 127 |
| `src/views/sale.ts` | 542 |
| `src/views/settings.ts` | 1213 |
| `src/vite-env.d.ts` | 10 |

## Avisos

- Comandos declarados y no registrados en `lib.rs`: ninguno.
- Comandos que la interfaz no invoca desde `src/api.ts`: `convert_money`.
- Comandos con método en `src/api.ts` que ninguna vista usa: `remove_manual_component`, `cva_feed_query`, `validate_assembly`, `assembly_cost`, `next_quote_number`, `get_component_by_sku`, `set_direct_quote_item_used`, `list_sale_notes`, `iva_breakdown`.
