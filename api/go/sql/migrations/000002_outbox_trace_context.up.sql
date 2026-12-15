-- W3C trace context of the request that produced the event, so the relay can link its span to the producer's trace.
ALTER TABLE outbox ADD COLUMN trace_context jsonb NOT NULL DEFAULT '{}'::jsonb;
