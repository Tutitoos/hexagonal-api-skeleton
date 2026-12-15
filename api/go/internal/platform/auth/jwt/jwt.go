// Package jwt verifies (and, for tests and local tooling, issues) HS256 access tokens.
// shortcut: one shared HS256 secret; switch to RS256/ES256 with a JWKS endpoint when an external IdP signs the tokens.
package jwt

import (
	"errors"
	"fmt"
	"time"

	golangjwt "github.com/golang-jwt/jwt/v5"

	"github.com/example/hexagonal-api-skeleton/kit/auth"
)

// MinSecretBytes is the minimum HS256 secret length accepted.
const MinSecretBytes = 32

// ErrInvalidToken wraps every verification failure (bad signature, expired, wrong issuer/audience...).
var ErrInvalidToken = errors.New("invalid token")

type claims struct {
	golangjwt.RegisteredClaims
	Roles []string `json:"roles"`
}

// Config configures verification and issuing.
type Config struct {
	Secret   []byte
	Issuer   string
	Audience string
}

// Validate checks the config is safe to use.
func (c Config) Validate() error {
	if len(c.Secret) < MinSecretBytes {
		return fmt.Errorf("jwt secret must be at least %d bytes", MinSecretBytes)
	}
	if c.Issuer == "" || c.Audience == "" {
		return errors.New("jwt issuer and audience are required")
	}
	return nil
}

// Verifier validates tokens and returns the Principal they carry.
type Verifier struct {
	cfg    Config
	parser *golangjwt.Parser
}

// NewVerifier builds a Verifier. Only HS256 is accepted, so "alg: none" and algorithm confusion fail.
func NewVerifier(cfg Config) (*Verifier, error) {
	if err := cfg.Validate(); err != nil {
		return nil, err
	}
	return &Verifier{cfg: cfg, parser: golangjwt.NewParser(
		golangjwt.WithValidMethods([]string{golangjwt.SigningMethodHS256.Alg()}),
		golangjwt.WithIssuer(cfg.Issuer),
		golangjwt.WithAudience(cfg.Audience),
		golangjwt.WithExpirationRequired(),
		golangjwt.WithLeeway(5*time.Second),
	)}, nil
}

// Verify returns the principal of a valid token.
func (v *Verifier) Verify(token string) (auth.Principal, error) {
	var c claims
	if _, err := v.parser.ParseWithClaims(token, &c, func(*golangjwt.Token) (any, error) { return v.cfg.Secret, nil }); err != nil {
		return auth.Principal{}, fmt.Errorf("%w: %w", ErrInvalidToken, err)
	}
	if c.Subject == "" {
		return auth.Principal{}, fmt.Errorf("%w: missing sub", ErrInvalidToken)
	}
	return auth.Principal{Subject: c.Subject, Roles: c.Roles}, nil
}

// Issue signs a token for tests and local tooling. Production tokens come from the identity provider.
func Issue(cfg Config, p auth.Principal, ttl time.Duration) (string, error) {
	now := time.Now()
	return golangjwt.NewWithClaims(golangjwt.SigningMethodHS256, claims{
		RegisteredClaims: golangjwt.RegisteredClaims{
			Subject:   p.Subject,
			Issuer:    cfg.Issuer,
			Audience:  golangjwt.ClaimStrings{cfg.Audience},
			IssuedAt:  golangjwt.NewNumericDate(now),
			ExpiresAt: golangjwt.NewNumericDate(now.Add(ttl)),
		},
		Roles: p.Roles,
	}).SignedString(cfg.Secret)
}
