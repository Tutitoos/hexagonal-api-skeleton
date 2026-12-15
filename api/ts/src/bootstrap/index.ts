// Composition root: the only place where concrete types are wired.
import { randomUUID } from "node:crypto";
import { once } from "node:events";
import { pino } from "pino";
import { COURSE_CREATED, type CourseCreatedEvent } from "../domain/index.ts";
import { CourseService, CREATE_COURSE, CreateCourseHandler } from "../creating/index.ts";
import {
	AUTHORS_BY_IDS,
	AuthorsByIdsHandler,
	COURSE_BY_ID,
	COURSES,
	CourseByIdHandler,
	CoursesHandler,
} from "../finding/index.ts";
import { CounterService, IncreaseOnCourseCreated } from "../increasing/index.ts";
import type { Clock, IdGenerator } from "../kit/clock.ts";
import { AuthorService, REGISTER_AUTHOR, RegisterAuthorHandler } from "../registering/index.ts";
import { JwtService } from "../platform/auth/jwt.ts";
import { InMemoryCommandBus, InMemoryEventBus, InMemoryQueryBus } from "../platform/bus/inmemory.ts";
import { createGraphqlHandler } from "../platform/graphql/index.ts";
import { createMcpHandler } from "../platform/mcpserver/index.ts";
import { createApp, serve } from "../platform/server/index.ts";
import {
	createPool,
	Db,
	migrateUp,
	Outbox,
	PgAuthorReader,
	PgAuthorRepository,
	PgCourseReader,
	PgCourseRepository,
	PgTransactor,
	registerOutboxMetrics,
	registerPoolMetrics,
	Relay,
	type DecoderMap,
} from "../platform/storage/postgres/index.ts";
import {
	graphqlTelemetry,
	httpTelemetry,
	instrumentCommandBus,
	instrumentQueryBus,
	setupTelemetry,
	traceLogMixin,
} from "../platform/telemetry/index.ts";
import type { Config } from "./config.ts";

const clock: Clock = { now: () => new Date() };
const ids: IdGenerator = { next: () => randomUUID() };

/** Rebuilds the stored JSON of each event type; the relay needs the Date back. */
const decoders: DecoderMap = {
	[COURSE_CREATED]: (payload): CourseCreatedEvent => {
		const event = payload as CourseCreatedEvent;
		return { ...event, occurredOn: new Date(event.occurredOn) };
	},
};

/** Wires the application, serves until `signal` aborts, then shuts down in order. */
export async function run(config: Config, signal: AbortSignal): Promise<void> {
	const telemetry = setupTelemetry({
		enabled: config.otelEnabled,
		exporter: config.otelExporter,
		sampleRatio: config.otelSampleRatio,
		serviceName: config.serviceName,
		serviceVersion: config.serviceVersion,
	});
	const logger = pino({ level: "info", mixin: traceLogMixin });
	const onError = (error: Error) => logger.error({ err: error }, "storage error");

	const pool = createPool({
		connectionString: config.dbUrl,
		max: config.dbPoolMax,
		dbTimeoutMs: config.dbTimeoutMs,
		onError,
	});
	try {
		if (config.dbMigrate) await migrateUp(pool);

		const db = new Db(pool, telemetry);
		registerPoolMetrics(pool, telemetry);
		registerOutboxMetrics(db, telemetry, onError);
		const transactor = new PgTransactor(db);
		const outbox = new Outbox(db, telemetry);

		const events = new InMemoryEventBus();
		events.subscribe(COURSE_CREATED, new IncreaseOnCourseCreated(new CounterService()));

		const commands = new InMemoryCommandBus();
		commands.register(
			CREATE_COURSE,
			new CreateCourseHandler(
				new CourseService({ courses: new PgCourseRepository(db), publisher: outbox, transactor, clock, ids }),
			),
		);
		commands.register(REGISTER_AUTHOR, new RegisterAuthorHandler(new AuthorService(new PgAuthorRepository(db))));

		const queries = new InMemoryQueryBus();
		const courseReader = new PgCourseReader(db);
		queries.register(COURSE_BY_ID, new CourseByIdHandler(courseReader));
		queries.register(COURSES, new CoursesHandler(courseReader));
		queries.register(AUTHORS_BY_IDS, new AuthorsByIdsHandler(new PgAuthorReader(db)));

		// Telemetry decorates the buses: a new use case is instrumented without touching it.
		const commandBus = instrumentCommandBus(commands, telemetry);
		const queryBus = instrumentQueryBus(queries, telemetry);

		const graphql = createGraphqlHandler({
			commandBus,
			queryBus,
			logger,
			env: config.env,
			complexityLimit: config.gqlComplexityLimit,
			depthLimit: config.gqlDepthLimit,
			requestTimeoutMs: config.gqlRequestTimeoutMs,
			plugins: [graphqlTelemetry(telemetry)],
		});
		const app = createApp({
			env: config.env,
			logger,
			graphql,
			tokens: new JwtService(config.jwt),
			middleware: [httpTelemetry(telemetry)],
			...(config.mcpEnabled ? { mcp: createMcpHandler({ commandBus, queryBus, logger }) } : {}),
		});

		const relayStop = new AbortController();
		const relay = new Relay({
			db,
			transactor,
			publisher: events,
			decoders,
			telemetry,
			intervalMs: config.outboxIntervalMs,
			onError,
		});
		const relayDone = relay.run(relayStop.signal);

		const server = await serve(app, {
			host: config.host,
			port: config.port,
			shutdownTimeoutMs: config.shutdownTimeoutMs,
		});
		logger.info({ url: server.url, env: config.env, mcp: config.mcpEnabled }, "listening");

		if (!signal.aborted) await once(signal, "abort");
		logger.info("shutting down");
		await server.close();
		relayStop.abort();
		await relayDone;
		// Telemetry before the pool: the outbox gauges query the database.
		await telemetry.shutdown();
	} finally {
		await pool.end();
	}
}
