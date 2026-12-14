//! Dominio puro del generador de presupuestos: componentes, dinero, reglas
//! de ensamble y cálculo de costo. Este módulo no depende de Tauri ni del
//! sistema de archivos.

pub mod assembly;
pub mod cart;
pub mod classification;
pub mod classification_rules;
pub mod component;
pub mod cost;
pub mod direct_quote;
pub mod money;
pub mod profit;
pub mod quote;
pub mod quote_modules;
pub mod sale;
pub mod taxonomy;
