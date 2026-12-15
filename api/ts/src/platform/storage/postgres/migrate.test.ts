import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import type { Pool } from "pg";
import { afterAll, beforeAll, beforeEach, describe, expect, it } from "vitest";
import { MIGRATIONS_DIR, migrateDown, migrateUp } from "./migrate.ts";
import { startTestDatabase, type TestDatabase } from "./testkit.ts";

const SKIP = !!process.env.SHORT;

async function tables(pool: Pool): Promise<string[]> {
	const { rows } = await pool.query<{ table_name: string }>(
		"SELECT table_name FROM information_schema.tables WHERE table_schema = 'public' ORDER BY table_name",
	);
	return rows.map((row) => row.table_name);
}

describe.skipIf(SKIP)("migrations", () => {
	let db: TestDatabase;

	beforeAll(async () => {
		db = await startTestDatabase();
	}, 120_000);

	afterAll(async () => {
		await db.stop();
	});

	// Every test starts from an empty schema: the real migrations are reverted, not the tables dropped by hand.
	beforeEach(async () => {
		await migrateDown(db.pool, MIGRATIONS_DIR, 2);
	});

	it("applies every migration to an empty database", async () => {
		expect(await migrateUp(db.pool)).toEqual([1, 2]);

		expect(await tables(db.pool)).toEqual(
			expect.arrayContaining(["authors", "courses", "outbox", "schema_migrations"]),
		);
		const { rows } = await db.pool.query<{ column_name: string }>(
			"SELECT column_name FROM information_schema.columns WHERE table_name = 'outbox'",
		);
		expect(rows.map((row) => row.column_name)).toContain("trace_context");
	});

	it("does nothing when run again", async () => {
		await migrateUp(db.pool);

		expect(await migrateUp(db.pool)).toEqual([]);
	});

	it("reverts and re-applies to the same schema", async () => {
		await migrateUp(db.pool);

		expect(await migrateDown(db.pool, MIGRATIONS_DIR, 2)).toEqual([2, 1]);
		expect(await tables(db.pool)).not.toContain("outbox");
		expect(await migrateUp(db.pool)).toEqual([1, 2]);
		expect(await tables(db.pool)).toContain("outbox");
	});

	it("applies each migration once when two instances boot together", async () => {
		const [first, second] = await Promise.all([migrateUp(db.pool), migrateUp(db.pool)]);

		expect([...first, ...second].sort()).toEqual([1, 2]);
	});

	it("rolls back the failing migration and keeps the ones before it", async () => {
		const dir = await mkdtemp(path.join(tmpdir(), "migrations-"));
		try {
			await writeFile(path.join(dir, "000101_good.up.sql"), "CREATE TABLE tmp_good (id int);");
			await writeFile(path.join(dir, "000101_good.down.sql"), "DROP TABLE tmp_good;");
			await writeFile(path.join(dir, "000102_bad.up.sql"), "CREATE TABLE tmp_bad (id int); SELECT broken syntax;");
			await writeFile(path.join(dir, "000102_bad.down.sql"), "DROP TABLE tmp_bad;");

			await expect(migrateUp(db.pool, dir)).rejects.toThrow("migration 102_bad failed");

			expect(await tables(db.pool)).toEqual(expect.arrayContaining(["tmp_good"]));
			expect(await tables(db.pool)).not.toContain("tmp_bad");
			const { rows } = await db.pool.query<{ version: number }>(
				"SELECT version FROM schema_migrations WHERE version > 100 ORDER BY version",
			);
			expect(rows.map((row) => row.version)).toEqual([101]);
		} finally {
			await db.pool.query("DROP TABLE IF EXISTS tmp_good, tmp_bad");
			await db.pool.query("DELETE FROM schema_migrations WHERE version > 100");
			await rm(dir, { recursive: true, force: true });
		}
	});
});
