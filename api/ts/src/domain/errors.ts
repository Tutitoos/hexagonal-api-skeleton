// Domain errors. Every validation error extends InvalidArgumentError so one `instanceof` maps the whole category.

export class InvalidArgumentError extends Error {
	override name = "InvalidArgumentError";
}

export class NotFoundError extends Error {
	override name = "NotFoundError";
}

export class AlreadyExistsError extends Error {
	override name = "AlreadyExistsError";
}

export class InvalidCourseIdError extends InvalidArgumentError {
	constructor() {
		super("invalid course id");
	}
}

export class EmptyCourseNameError extends InvalidArgumentError {
	constructor() {
		super("course name can not be empty");
	}
}

export class EmptyCourseDurationError extends InvalidArgumentError {
	constructor() {
		super("course duration can not be empty");
	}
}

export class InvalidAuthorIdError extends InvalidArgumentError {
	constructor() {
		super("invalid author id");
	}
}

export class EmptyAuthorNameError extends InvalidArgumentError {
	constructor() {
		super("author name can not be empty");
	}
}

export class CourseNotFoundError extends NotFoundError {
	constructor() {
		super("course not found");
	}
}

export class AuthorNotFoundError extends NotFoundError {
	constructor() {
		super("author not found");
	}
}

export class CourseAlreadyExistsError extends AlreadyExistsError {
	constructor() {
		super("course already exists");
	}
}

export class AuthorAlreadyExistsError extends AlreadyExistsError {
	constructor() {
		super("author already exists");
	}
}
