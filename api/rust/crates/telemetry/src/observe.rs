//! Shared by the bus and GraphQL instrumentation: one duration histogram shape, one outcome vocabulary and one failure
//! rule. Outcomes are the lowercase error category, so a dashboard reads the same labels the clients see.

use errcode::Code;
use opentelemetry::KeyValue;
use opentelemetry::metrics::Histogram;
use opentelemetry::trace::{SpanRef, Status};

use crate::setup::Telemetry;

pub(crate) const OK: &str = "ok";
pub(crate) const INTERNAL: &str = "internal";

const DURATION_BUCKETS: [f64; 11] = [0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0];

const CODES: [Code; 6] = [
    Code::BadUserInput,
    Code::NotFound,
    Code::Conflict,
    Code::Unauthenticated,
    Code::Forbidden,
    Code::Internal,
];

pub(crate) fn duration_histogram(
    telemetry: &Telemetry,
    name: &'static str,
    description: &'static str,
) -> Histogram<f64> {
    telemetry
        .meter()
        .f64_histogram(name)
        .with_unit("s")
        .with_description(description)
        .with_boundaries(DURATION_BUCKETS.to_vec())
        .build()
}

pub(crate) const fn outcome_of(code: Code) -> &'static str {
    match code {
        Code::BadUserInput => "bad_user_input",
        Code::NotFound => "not_found",
        Code::Conflict => "conflict",
        Code::Unauthenticated => "unauthenticated",
        Code::Forbidden => "forbidden",
        Code::Internal => INTERNAL,
    }
}

/// The outcome of a wire code such as `NOT_FOUND`; an unknown or missing code is internal.
pub(crate) fn outcome_of_wire(code: &str) -> &'static str {
    CODES
        .iter()
        .find(|candidate| candidate.as_str() == code)
        .map_or(INTERNAL, |candidate| outcome_of(*candidate))
}

/// Records the outcome on the span and ends it. Only an internal outcome fails the span: business errors are answers
/// the caller asked for, not faults. The error text is not recorded, since internal messages can carry secrets.
pub(crate) fn finish(span: &SpanRef<'_>, outcome: &'static str) {
    span.set_attribute(KeyValue::new("app.outcome", outcome));
    if outcome == INTERNAL {
        span.set_status(Status::error("internal error"));
    }
    span.end();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_codes_map_to_the_same_outcomes_as_the_error_categories() {
        assert_eq!(outcome_of_wire("NOT_FOUND"), "not_found");
        assert_eq!(outcome_of_wire("BAD_USER_INPUT"), "bad_user_input");
    }

    #[test]
    fn a_missing_or_unknown_wire_code_is_internal() {
        assert_eq!(outcome_of_wire("SOMETHING_NEW"), INTERNAL);
        assert_eq!(outcome_of_wire(""), INTERNAL);
    }
}
