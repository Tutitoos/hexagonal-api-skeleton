//! The JSON logger: trace ids appear on a line only while a span is active.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::io::{self, Write};
use std::sync::{Arc, Mutex, PoisonError};

use opentelemetry::Context;
use opentelemetry::trace::{Span as _, TraceContextExt as _, Tracer as _};
use serde_json::Value;
use telemetry::logging;
use telemetry::testing::TelemetryRecorder;
use tracing_subscriber::fmt::MakeWriter;

#[derive(Clone, Default)]
struct Buffer(Arc<Mutex<Vec<u8>>>);

impl Buffer {
    fn lines(&self) -> Vec<Value> {
        let bytes = self.0.lock().unwrap_or_else(PoisonError::into_inner).clone();
        String::from_utf8(bytes)
            .expect("utf-8 logs")
            .lines()
            .map(|line| serde_json::from_str(line).expect("each line is JSON"))
            .collect()
    }
}

impl Write for Buffer {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl<'writer> MakeWriter<'writer> for Buffer {
    type Writer = Buffer;

    fn make_writer(&'writer self) -> Self::Writer {
        self.clone()
    }
}

#[test]
fn a_line_written_inside_a_span_carries_its_trace_and_span_ids() {
    let recorder = TelemetryRecorder::new();
    let buffer = Buffer::default();
    let span = recorder.telemetry().tracer().start("request");
    let trace_id = span.span_context().trace_id().to_string();
    let span_id = span.span_context().span_id().to_string();
    let cx = Context::current_with_span(span);

    tracing::subscriber::with_default(logging(recorder.telemetry(), buffer.clone()), || {
        let _attached = cx.clone().attach();
        tracing::info!(order = 7, "inside");
    });

    let [line] = buffer.lines().try_into().expect("one line");
    assert_eq!(line["fields"]["message"], "inside");
    assert_eq!(line["fields"]["order"], 7);
    assert_eq!(line["trace_id"], trace_id);
    assert_eq!(line["span_id"], span_id);
}

#[test]
fn a_line_written_outside_any_span_carries_no_trace_ids() {
    let recorder = TelemetryRecorder::new();
    let buffer = Buffer::default();

    tracing::subscriber::with_default(logging(recorder.telemetry(), buffer.clone()), || {
        tracing::info!("outside");
    });

    let [line] = buffer.lines().try_into().expect("one line");
    assert_eq!(line["fields"]["message"], "outside");
    assert!(line.get("trace_id").is_none());
    assert!(line.get("span_id").is_none());
}
