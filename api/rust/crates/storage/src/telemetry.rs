use std::collections::BTreeMap;
use std::sync::Arc;

use opentelemetry::metrics::Meter;
use opentelemetry::propagation::{Extractor, Injector, TextMapPropagator};

/// The OpenTelemetry API handles the adapter records through. The composition root builds them from its SDK setup.
#[derive(Clone)]
pub struct Telemetry {
    pub meter: Meter,
    /// Injects and extracts the W3C trace context stored with each outbox event.
    pub propagator: Arc<dyn TextMapPropagator + Send + Sync>,
}

/// Propagator headers as text, stored as a JSON object in `outbox.trace_context`.
#[derive(Debug, Default)]
pub(crate) struct Carrier(BTreeMap<String, String>);

impl Carrier {
    pub(crate) fn to_json(&self) -> serde_json::Value {
        serde_json::Value::Object(
            self.0
                .iter()
                .map(|(key, value)| (key.clone(), serde_json::Value::String(value.clone())))
                .collect(),
        )
    }

    /// Anything that is not a string-valued object carries no context.
    pub(crate) fn from_json(value: &serde_json::Value) -> Self {
        let Some(object) = value.as_object() else {
            return Self::default();
        };
        Self(
            object
                .iter()
                .filter_map(|(key, value)| Some((key.clone(), value.as_str()?.to_owned())))
                .collect(),
        )
    }
}

impl Injector for Carrier {
    fn set(&mut self, key: &str, value: String) {
        self.0.insert(key.to_owned(), value);
    }
}

impl Extractor for Carrier {
    fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).map(String::as_str)
    }

    fn keys(&self) -> Vec<&str> {
        self.0.keys().map(String::as_str).collect()
    }
}
