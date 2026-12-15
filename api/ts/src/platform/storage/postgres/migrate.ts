import { readdir, readFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import type { Pool, PoolClient } from "pg";
import { toError } from "./errors.ts";

/** The project's sql/migrations folder, resolved from this file so it works from any working directory. */
export const MIGRATIONS_DIR = fileURLToPath(new URL("../../../../sql/migrations", import.meta.url));

// Constant shared by every process that migrates this database: concurrent boots queue instead of racing.
const LOCK_KEY = 7_283_644_001;

const FILE = /^(\d{6})_(.+)\.(up|down)\.sql$/;

interface Migration {
	readonly version: number;
	readonly name: string;
	readonly up: string;
	readonly down: string;
}

async function load(dir: string): Promise<Migration[]> {
	const files = new Map<number, { name: string; up?: string; down?: string }>();
	for (const file of await readdir(dir)) {
		const match = FILE.exec(file);
		if (!match) continue;
		const [, digits = "", name = "", direction = ""] = match;
		const version = Number(digits);
		const entry = files.get(version) ?? { name };
		const sql = await readFile(path.join(dir, file), "utf8");
		if (direction === "up") entry.up = sql;
		else entry.down = sql;
		files.set(version, entry);
	}
	return [...files]
		.sort(([a], [b]) => a - b)
		.map(([version, { name, up, down }]) => {
			if (up === undefined || down === undefined) {
				throw new Error(`migration ${version}_${name} needs both an .up.sql and a .down.sql file`);
			}
			return { version, name, up, down };
		});
}

/** Runs `work` on one connection holding the advisory lock. The lock is a session lock, so it is released explicitly. */
async function locked<T>(pool: Pool, work: (client: PoolClient) => Promise<T>): Promise<T> {
	const client = await pool.connect();
	try {
		await client.query("SELECT pg_advisory_lock($1)", [LOCK_KEY]);
		await client.query(
			"CREATE TABLE IF NOT EXISTS schema_migrations (version integer PRIMARY KEY, name text NOT NULL, applied_at timestamptz NOT NULL DEFAULT now())",
		);
		return await work(client);
	} finally {
		try {
			await client.query("SELECT pg_advisory_unlock($1)", [LOCK_KEY]);
			client.release();
		} catch (error) {
			// A connection that can not unlock would keep the lock for the whole pool: discard it.
			client.release(toError(error));
		}
	}
}

async function inTransaction(client: PoolClient, label: string, statements: () => Promise<void>): Promise<void> {
	await client.query("BEGIN");
	try {
		await statements();
		await client.query("COMMIT");
	} catch (error) {
		await client.query("ROLLBACK");
		throw new Error(`migration ${label} failed`, { cause: error });
	}
}

/**
 * Applies every pending `NNNNNN_name.up.sql` in version order, each in its own transaction, and records it in
 * `schema_migrations`. Applied files are never re-run: change the schema with a new migration.
 * Returns the versions applied by this call.
 */
export async function migrateUp(pool: Pool, dir: string = MIGRATIONS_DIR): Promise<number[]> {
	const migrations = await load(dir);
	return locked(pool, async (client) => {
		const done = await client.query<{ version: number }>("SELECT version FROM schema_migrations");
		const applied = new Set(done.rows.map((row) => row.version));
		const ran: number[] = [];
		for (const m of migrations) {
			if (applied.has(m.version)) continue;
			await inTransaction(client, `${m.version}_${m.name}`, async () => {
				await client.query(m.up);
				await client.query("INSERT INTO schema_migrations (version, name) VALUES ($1, $2)", [m.version, m.name]);
			});
			ran.push(m.version);
		}
		return ran;
	});
}

/** Reverts the newest `steps` applied migrations, newest first. Used by tests and local resets; boot never calls it. */
export async function migrateDown(pool: Pool, dir: string = MIGRATIONS_DIR, steps = 1): Promise<number[]> {
	const migrations = await load(dir);
	return locked(pool, async (client) => {
		const newest = await client.query<{ version: number }>(
			"SELECT version FROM schema_migrations ORDER BY version DESC LIMIT $1",
			[steps],
		);
		const reverted: number[] = [];
		for (const { version } of newest.rows) {
			const m = migrations.find((candidate) => candidate.version === version);
			if (!m) throw new Error(`migration ${version} is applied but its files are missing`);
			await inTransaction(client, `${m.version}_${m.name} (down)`, async () => {
				await client.query(m.down);
				await client.query("DELETE FROM schema_migrations WHERE version = $1", [version]);
			});
			reverted.push(version);
		}
		return reverted;
	});
}
