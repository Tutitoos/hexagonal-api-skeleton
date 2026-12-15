// Package auth carries the authenticated caller through the context.
// The transport (Gin middleware) puts the Principal in; application handlers take it out and decide.
package auth

import (
	"context"
	"errors"
	"slices"
)

var (
	// ErrUnauthenticated means the request carries no valid identity.
	ErrUnauthenticated = errors.New("unauthenticated")
	// ErrForbidden means the caller is known but not allowed to do this.
	ErrForbidden = errors.New("forbidden")
)

// Roles known to the application.
const (
	RoleAdmin  = "admin"
	RoleAuthor = "author"
)

// Principal is the authenticated caller.
type Principal struct {
	Subject string
	Roles   []string
}

// HasRole reports whether the principal has the role.
func (p Principal) HasRole(role string) bool { return slices.Contains(p.Roles, role) }

// HasAnyRole reports whether the principal has at least one of the roles.
func (p Principal) HasAnyRole(roles ...string) bool {
	return slices.ContainsFunc(roles, p.HasRole)
}

type ctxKey struct{}

// WithPrincipal returns a context carrying p.
func WithPrincipal(ctx context.Context, p Principal) context.Context {
	return context.WithValue(ctx, ctxKey{}, p)
}

// FromContext returns the principal stored by WithPrincipal.
func FromContext(ctx context.Context) (Principal, bool) {
	p, ok := ctx.Value(ctxKey{}).(Principal)
	return p, ok
}

// Require returns the principal or ErrUnauthenticated. Every application handler starts with it.
func Require(ctx context.Context) (Principal, error) {
	p, ok := FromContext(ctx)
	if !ok || p.Subject == "" {
		return Principal{}, ErrUnauthenticated
	}
	return p, nil
}
