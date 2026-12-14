//! Cotización individual (flujo de ventas): un carrito de cualquier producto
//! con cliente y folio propios.
//!
//! A diferencia de un ensamble, no tiene slots mínimos ni confirmación y no
//! caduca: se guarda para reabrirla y para ligar su nota de venta. Las reglas
//! económicas son las mismas (ganancia %, IVA recalculado con el objetivo, vía
//! `cart.rs` y `profit.rs`) y el precio de su hoja sale de `quote.rs`.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Una partida del carrito: producto, cantidad y marca de usado.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DirectQuoteItem {
    pub component_id: Uuid,
    pub quantity: u32,
    /// Pieza usada o reacondicionada: la hoja imprime su marca.
    #[serde(default)]
    pub used: bool,
}

/// Cotización individual.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DirectQuote {
    pub id: Uuid,
    /// Folio DDMMYY-N del contador compartido de cotizaciones.
    #[serde(default)]
    pub quote_number: Option<String>,
    /// Cliente al que va dirigida la hoja.
    #[serde(default)]
    pub client_name: Option<String>,
    /// Quién atiende la venta; se imprime bajo «Atiende:».
    #[serde(default)]
    pub attended_by: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    /// Partidas en el orden en que se agregaron.
    #[serde(default)]
    pub items: Vec<DirectQuoteItem>,
    /// Última nota de venta emitida a partir de esta cotización.
    #[serde(default)]
    pub note_number: Option<String>,
    /// Fecha de archivado; `None` = no está archivada. Las individuales no
    /// caducan: solo se archivan.
    #[serde(default)]
    pub archived_at: Option<DateTime<Utc>>,
}

/// Texto opcional sin espacios sobrantes; vacío equivale a `None`.
pub(crate) fn texto_opcional(texto: Option<String>) -> Option<String> {
    texto
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
}

impl DirectQuote {
    pub fn new(client_name: Option<String>, attended_by: Option<String>) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            quote_number: None,
            client_name: texto_opcional(client_name),
            attended_by: texto_opcional(attended_by),
            created_at: now,
            updated_at: now,
            items: Vec::new(),
            note_number: None,
            archived_at: None,
        }
    }

    pub fn item(&self, component_id: Uuid) -> Option<&DirectQuoteItem> {
        self.items.iter().find(|i| i.component_id == component_id)
    }

    /// Productos distintos en el carrito.
    pub fn item_count(&self) -> usize {
        self.items.len()
    }

    /// Unidades en total.
    pub fn total_quantity(&self) -> u32 {
        self.items.iter().map(|i| i.quantity).sum()
    }

    /// Fija la cantidad de un producto (0 lo quita). La partida se actualiza
    /// EN SU LUGAR —la hoja lista el carrito en el orden de alta y cambiar
    /// una cantidad no debe recorrer el producto al final— y la marca de
    /// usado se conserva.
    pub fn set_quantity(&mut self, component_id: Uuid, quantity: u32) {
        match self
            .items
            .iter()
            .position(|i| i.component_id == component_id)
        {
            Some(pos) => {
                if quantity > 0 {
                    self.items[pos].quantity = quantity;
                } else {
                    self.items.remove(pos);
                }
            }
            // Partida nueva: sin marca; el estado marca antes de llamar si
            // el producto fue dado de alta como USADO.
            None if quantity > 0 => self.items.push(DirectQuoteItem {
                component_id,
                quantity,
                used: false,
            }),
            None => {}
        }
        self.touch();
    }

    /// Marca (o desmarca) una partida como usada / reacondicionada.
    /// Devuelve `false` si el producto no está en el carrito.
    pub fn set_item_used(&mut self, component_id: Uuid, used: bool) -> bool {
        let Some(item) = self
            .items
            .iter_mut()
            .find(|i| i.component_id == component_id)
        else {
            return false;
        };
        item.used = used;
        self.touch();
        true
    }

    /// Cliente al que va dirigida la hoja; vacío lo quita.
    pub fn set_client_name(&mut self, name: Option<String>) {
        self.client_name = texto_opcional(name);
        self.touch();
    }

    /// Quién atiende; vacío lo quita.
    pub fn set_attended_by(&mut self, name: Option<String>) {
        self.attended_by = texto_opcional(name);
        self.touch();
    }

    fn touch(&mut self) {
        self.updated_at = Utc::now();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quantity_changes_keep_the_used_mark() {
        let mut dq = DirectQuote::new(Some("María López".into()), None);
        let (a, b) = (Uuid::new_v4(), Uuid::new_v4());
        dq.set_quantity(a, 1);
        dq.set_quantity(b, 2);
        assert_eq!(dq.item_count(), 2);
        assert_eq!(dq.total_quantity(), 3);
        assert!(!dq.item(a).unwrap().used, "sin marca por defecto");

        assert!(dq.set_item_used(a, true));
        dq.set_quantity(a, 3);
        assert!(
            dq.item(a).unwrap().used,
            "la marca sobrevive al cambio de cantidad"
        );
        // Quitar el producto y volverlo a agregar sí lo arranca de cero.
        dq.set_quantity(a, 0);
        assert!(dq.item(a).is_none());
        dq.set_quantity(a, 1);
        assert!(!dq.item(a).unwrap().used);
        // Marcar un producto que no está en el carrito no hace nada.
        assert!(!dq.set_item_used(Uuid::new_v4(), true));
    }

    #[test]
    fn items_keep_the_order_they_were_added_in() {
        let mut dq = DirectQuote::new(None, None);
        let (a, b, c) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
        dq.set_quantity(a, 1);
        dq.set_quantity(b, 1);
        dq.set_quantity(c, 1);
        // Cambiar una cantidad no recorre el producto al final.
        dq.set_quantity(a, 2);
        let orden: Vec<Uuid> = dq.items.iter().map(|i| i.component_id).collect();
        assert_eq!(orden, vec![a, b, c]);
    }

    #[test]
    fn optional_text_is_trimmed_and_blank_clears_it() {
        let mut dq = DirectQuote::new(Some("  María López ".into()), Some("   ".into()));
        assert_eq!(dq.client_name.as_deref(), Some("María López"));
        assert_eq!(dq.attended_by, None);
        dq.set_attended_by(Some(" Ana ".into()));
        assert_eq!(dq.attended_by.as_deref(), Some("Ana"));
        dq.set_client_name(Some("".into()));
        assert_eq!(dq.client_name, None);
    }
}
