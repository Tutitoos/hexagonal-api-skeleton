// Public surface of the PostgreSQL adapter. The composition root constructs these with `new`.
export { createPool, Db, registerPoolMetrics, type PoolOptions } from "./pool.ts";
export { PgTransactor } from "./tx.ts";
export { migrateDown, migrateUp, MIGRATIONS_DIR } from "./migrate.ts";
export { PgAuthorRepository, PgCourseRepository } from "./repository.ts";
export { PgAuthorReader, PgCourseReader } from "./reader.ts";
export { Outbox, Relay, registerOutboxMetrics, type DecoderMap, type RelayOptions } from "./outbox.ts";
