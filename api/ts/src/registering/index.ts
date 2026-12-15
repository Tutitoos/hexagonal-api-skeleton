// Use case: register an author (write side). Policy: admin only.
import { Author, type AuthorRepository } from "../domain/index.ts";
import { hasRole, requirePrincipal, ForbiddenError, Role } from "../kit/auth.ts";
import type { Command, CommandHandler } from "../kit/command.ts";
import type { Context } from "../kit/context.ts";

export const REGISTER_AUTHOR = "command.registering.author";

export interface RegisterAuthorCommand extends Command {
	readonly type: typeof REGISTER_AUTHOR;
	readonly id: string;
	readonly name: string;
}

export function registerAuthorCommand(id: string, name: string): RegisterAuthorCommand {
	return { type: REGISTER_AUTHOR, id, name };
}

export class AuthorService {
	readonly #authors: AuthorRepository;

	constructor(authors: AuthorRepository) {
		this.#authors = authors;
	}

	async registerAuthor(ctx: Context, id: string, name: string): Promise<void> {
		await this.#authors.save(ctx, Author.create(id, name));
	}
}

export class RegisterAuthorHandler implements CommandHandler {
	readonly #service: AuthorService;

	constructor(service: AuthorService) {
		this.#service = service;
	}

	async handle(ctx: Context, command: Command): Promise<void> {
		const c = command as RegisterAuthorCommand;
		if (!hasRole(requirePrincipal(ctx), Role.Admin)) throw new ForbiddenError();
		await this.#service.registerAuthor(ctx, c.id, c.name);
	}
}
