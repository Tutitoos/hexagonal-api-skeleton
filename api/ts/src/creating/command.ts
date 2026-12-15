import { hasRole, requirePrincipal, ForbiddenError, Role } from "../kit/auth.ts";
import type { Command, CommandHandler } from "../kit/command.ts";
import type { Context } from "../kit/context.ts";
import type { CourseService } from "./service.ts";

export const CREATE_COURSE = "command.creating.course";

export interface CreateCourseCommand extends Command {
	readonly type: typeof CREATE_COURSE;
	readonly id: string;
	readonly name: string;
	readonly duration: string;
	readonly authorId: string;
}

export function createCourseCommand(id: string, name: string, duration: string, author: string): CreateCourseCommand {
	return { type: CREATE_COURSE, id, name, duration, authorId: author };
}

export class CreateCourseHandler implements CommandHandler {
	readonly #service: CourseService;

	constructor(service: CourseService) {
		this.#service = service;
	}

	async handle(ctx: Context, command: Command): Promise<void> {
		const c = command as CreateCourseCommand;
		authorize(ctx, c);
		await this.#service.createCourse(ctx, c.id, c.name, c.duration, c.authorId);
	}
}

/** Policy: admins create courses for anyone; authors only for themselves (their JWT `sub` is their author id). Decided before any validation or port call. */
function authorize(ctx: Context, command: CreateCourseCommand): void {
	const principal = requirePrincipal(ctx);
	if (hasRole(principal, Role.Admin)) return;
	if (hasRole(principal, Role.Author) && principal.subject.toLowerCase() === command.authorId.toLowerCase()) return;
	throw new ForbiddenError();
}
