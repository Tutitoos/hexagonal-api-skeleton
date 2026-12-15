package jwt_test

import (
	"strings"
	"testing"
	"time"

	golangjwt "github.com/golang-jwt/jwt/v5"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"

	platformjwt "github.com/example/hexagonal-api-skeleton/internal/platform/auth/jwt"
	"github.com/example/hexagonal-api-skeleton/kit/auth"
)

var cfg = platformjwt.Config{
	Secret:   []byte("0123456789abcdef0123456789abcdef"),
	Issuer:   "issuer",
	Audience: "audience",
}

func verifier(t *testing.T) *platformjwt.Verifier {
	t.Helper()
	v, err := platformjwt.NewVerifier(cfg)
	require.NoError(t, err)
	return v
}

func TestVerify_AcceptsAValidToken(t *testing.T) {
	token, err := platformjwt.Issue(cfg, auth.Principal{Subject: "u1", Roles: []string{"admin", "author"}}, time.Minute)
	require.NoError(t, err)

	p, err := verifier(t).Verify(token)

	require.NoError(t, err)
	assert.Equal(t, auth.Principal{Subject: "u1", Roles: []string{"admin", "author"}}, p)
}

// sign builds a token with arbitrary claims/method to prove each check really rejects.
func sign(t *testing.T, method golangjwt.SigningMethod, secret any, c golangjwt.MapClaims) string {
	t.Helper()
	s, err := golangjwt.NewWithClaims(method, c).SignedString(secret)
	require.NoError(t, err)
	return s
}

func claims(mut func(golangjwt.MapClaims)) golangjwt.MapClaims {
	c := golangjwt.MapClaims{
		"sub": "u1", "iss": cfg.Issuer, "aud": cfg.Audience,
		"exp": time.Now().Add(time.Minute).Unix(),
	}
	if mut != nil {
		mut(c)
	}
	return c
}

func TestVerify_RejectsEverythingElse(t *testing.T) {
	hs256 := golangjwt.SigningMethodHS256
	tests := []struct {
		name  string
		token string
	}{
		{"expired", sign(t, hs256, cfg.Secret, claims(func(c golangjwt.MapClaims) { c["exp"] = time.Now().Add(-time.Hour).Unix() }))},
		{"no expiry", sign(t, hs256, cfg.Secret, claims(func(c golangjwt.MapClaims) { delete(c, "exp") }))},
		{"wrong secret", sign(t, hs256, []byte("another-secret-another-secret-0000"), claims(nil))},
		{"wrong issuer", sign(t, hs256, cfg.Secret, claims(func(c golangjwt.MapClaims) { c["iss"] = "evil" }))},
		{"wrong audience", sign(t, hs256, cfg.Secret, claims(func(c golangjwt.MapClaims) { c["aud"] = "other" }))},
		{"missing subject", sign(t, hs256, cfg.Secret, claims(func(c golangjwt.MapClaims) { delete(c, "sub") }))},
		{"alg none", sign(t, golangjwt.SigningMethodNone, golangjwt.UnsafeAllowNoneSignatureType, claims(nil))},
		{"other HMAC algorithm", sign(t, golangjwt.SigningMethodHS512, cfg.Secret, claims(nil))},
		{"tampered payload", func() string {
			parts := strings.Split(sign(t, hs256, cfg.Secret, claims(nil)), ".")
			parts[1] = parts[1][:len(parts[1])-2] + "xx"
			return strings.Join(parts, ".")
		}()},
		{"garbage", "not-a-jwt"},
	}
	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			_, err := verifier(t).Verify(tt.token)
			assert.ErrorIs(t, err, platformjwt.ErrInvalidToken)
		})
	}
}

func TestConfigValidate(t *testing.T) {
	assert.Error(t, platformjwt.Config{Secret: []byte("short"), Issuer: "i", Audience: "a"}.Validate(), "short secret")
	assert.Error(t, platformjwt.Config{Secret: cfg.Secret, Audience: "a"}.Validate(), "missing issuer")
	assert.Error(t, platformjwt.Config{Secret: cfg.Secret, Issuer: "i"}.Validate(), "missing audience")
	assert.NoError(t, cfg.Validate())
}
