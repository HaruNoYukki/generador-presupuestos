//! Dominio puro del generador de presupuestos: componentes, dinero, reglas
//! de ensamble y cálculo de costo. Este módulo no depende de Tauri ni del
//! sistema de archivos.

pub mod assembly;
pub mod cart;
// El clasificador lo llaman las importaciones de listas desde que se cablean (tarea 8 del plan).
#[allow(dead_code)]
pub mod classification;
#[allow(dead_code)]
pub mod classification_rules;
pub mod component;
pub mod cost;
pub mod direct_quote;
pub mod money;
pub mod profit;
pub mod quote;
pub mod sale;
pub mod taxonomy;
