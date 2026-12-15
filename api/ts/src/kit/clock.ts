/** Time and ids are injected so business rules stay deterministic in tests. */
export interface Clock {
	now(): Date;
}

export interface IdGenerator {
	next(): string;
}
