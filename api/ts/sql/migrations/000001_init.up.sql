CREATE TABLE authors (
    id   uuid PRIMARY KEY,
    name text NOT NULL CHECK (name <> '')
);

CREATE TABLE courses (
    id         uuid PRIMARY KEY,
    name       text NOT NULL CHECK (name <> ''),
    duration   text NOT NULL CHECK (duration <> ''),
    author_id  uuid NOT NULL REFERENCES authors (id),
    created_at timestamptz NOT NULL DEFAULT now()
);

-- Transactional outbox: written in the same transaction as the aggregate, drained by the relay.
CREATE TABLE outbox (
    id           bigserial PRIMARY KEY,
    event_id     uuid NOT NULL UNIQUE,
    event_type   text NOT NULL,
    payload      jsonb NOT NULL,
    occurred_on  timestamptz NOT NULL,
    published_at timestamptz
);

CREATE INDEX outbox_pending_idx ON outbox (id) WHERE published_at IS NULL;
