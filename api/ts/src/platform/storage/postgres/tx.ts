import type { Context } from "../../../kit/context.ts";
import type { Transactor } from "../../../kit/transaction.ts";
import { toError } from "./errors.ts";
import type { Db } from "./pool.ts";

/** The transaction travels in the async context, not in `ctx`, so use cases stay free of database types. */
export class PgTransactor implements Transactor {
	readonly #db: Db;

	constructor(db: Db) {
		this.#db = db;
	}

	/** Nested calls join the outer transaction: only the outermost `do` commits or rolls back. */
	async do<T>(ctx: Context, work: (ctx: Context) => Promise<T>): Promise<T> {
		if (this.#db.transaction.getStore()) return work(ctx);

		const client = await this.#db.pool.connect();
		let broken: Error | undefined;
		try {
			await client.query("BEGIN");
			const result = await this.#db.transaction.run(client, () => work(ctx));
			await client.query("COMMIT");
			return result;
		} catch (error) {
			try {
				await client.query("ROLLBACK");
			} catch (rollbackError) {
				// A connection that can not roll back must not return to the pool with an open transaction.
				broken = toError(rollbackError);
			}
			throw error;
		} finally {
			client.release(broken);
		}
	}
}
