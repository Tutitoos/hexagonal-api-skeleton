// Query cost limits as validation rules: a rejected query never reaches a resolver or a bus.
// Imports graphql's CJS entry, the instance graphql-yoga uses (see errors.ts).
import {
	GraphQLError,
	Kind,
	type SelectionSetNode,
	type ValidationContext,
	type ValidationRule,
} from "graphql/index.js";

/** How a selection set is folded: `field` wraps a field's measured sub-selection, `combine` joins siblings. */
interface Measure {
	field(inner: number): number;
	combine(left: number, right: number): number;
}

const FIELD_COUNT: Measure = { field: (inner) => 1 + inner, combine: (left, right) => left + right };
const DEPTH: Measure = { field: (inner) => 1 + inner, combine: Math.max };

/** Caps the fields an operation executes; a fragment counts once per spread, as it runs once per spread. */
export function complexityRule(limit: number): ValidationRule {
	return limitRule(FIELD_COUNT, limit, `query complexity exceeds the limit of ${limit}`);
}

/** Caps the nesting of fields. */
export function depthRule(limit: number): ValidationRule {
	return limitRule(DEPTH, limit, `query depth exceeds the limit of ${limit}`);
}

function limitRule(measure: Measure, limit: number, message: string): ValidationRule {
	return (context) => {
		const memo = new Map<string, number>();
		return {
			OperationDefinition(operation) {
				if (measureSet(operation.selectionSet, context, measure, memo) > limit) {
					context.reportError(new GraphQLError(message, { nodes: operation }));
				}
			},
		};
	};
}

function measureSet(
	set: SelectionSetNode,
	context: ValidationContext,
	measure: Measure,
	memo: Map<string, number>,
): number {
	let total = 0;
	for (const selection of set.selections) {
		const value =
			selection.kind === Kind.FIELD
				? measure.field(selection.selectionSet ? measureSet(selection.selectionSet, context, measure, memo) : 0)
				: selection.kind === Kind.INLINE_FRAGMENT
					? measureSet(selection.selectionSet, context, measure, memo)
					: measureFragment(selection.name.value, context, measure, memo);
		total = measure.combine(total, value);
	}
	return total;
}

// Memoised: a fragment reused many times is measured once, so an abusive document cannot blow up the walk.
function measureFragment(
	name: string,
	context: ValidationContext,
	measure: Measure,
	memo: Map<string, number>,
): number {
	const known = memo.get(name);
	if (known !== undefined) return known;
	memo.set(name, 0); // a cycle is reported by NoFragmentCycles; it must not recurse forever here
	const fragment = context.getFragment(name);
	const value = fragment ? measureSet(fragment.selectionSet, context, measure, memo) : 0;
	memo.set(name, value);
	return value;
}
