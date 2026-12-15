// Thin resolvers: input -> command or query -> bus -> read model. No business rule lives here.
import { createCourseCommand } from "../../creating/index.ts";
import { courseByIdQuery, coursesQuery } from "../../finding/index.ts";
import type { CommandBus } from "../../kit/command.ts";
import type { QueryBus } from "../../kit/query.ts";
import { registerAuthorCommand } from "../../registering/index.ts";
import type { GraphqlContext } from "./context.ts";
import type { Resolvers } from "./generated/types.ts";

export function createResolvers(commandBus: CommandBus, queryBus: QueryBus): Resolvers<GraphqlContext> {
	return {
		Query: {
			course: (_parent, { id }, { ctx }) => queryBus.ask(ctx, courseByIdQuery(id)),
			courses: async (_parent, { first, after }, { ctx }) => {
				const page = await queryBus.ask(ctx, coursesQuery(first, after ?? ""));
				return {
					nodes: [...page.items],
					pageInfo: { endCursor: page.endCursor, hasNextPage: page.hasNextPage },
				};
			},
		},
		Mutation: {
			createCourse: async (_parent, { input }, { ctx }) => {
				await commandBus.dispatch(ctx, createCourseCommand(input.id, input.name, input.duration, input.authorId));
				return { id: input.id };
			},
			registerAuthor: async (_parent, { input }, { ctx }) => {
				await commandBus.dispatch(ctx, registerAuthorCommand(input.id, input.name));
				return { id: input.id };
			},
		},
		Course: {
			author: (course, _args, { authors }) => authors.load(course.authorId),
		},
	};
}
