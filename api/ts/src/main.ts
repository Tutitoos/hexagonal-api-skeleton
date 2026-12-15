import { run } from "./bootstrap/index.ts";
import { loadConfig } from "./bootstrap/config.ts";

const controller = new AbortController();
for (const signal of ["SIGINT", "SIGTERM"] as const) process.once(signal, () => controller.abort());

try {
	await run(loadConfig(process.env), controller.signal);
} catch (error) {
	// The logger may not exist yet (configuration errors): print once and fail the process.
	process.stderr.write(`${error instanceof Error ? error.message : String(error)}\n`);
	process.exitCode = 1;
}
