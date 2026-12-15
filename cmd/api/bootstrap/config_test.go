package bootstrap_test

import (
	"strings"
	"testing"

	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"

	"github.com/example/hexagonal-api-skeleton/cmd/api/bootstrap"
)

func TestJWTConfig(t *testing.T) {
	long := strings.Repeat("s", 32)
	base := bootstrap.Config{JwtIssuer: "i", JwtAudience: "a"}

	tests := []struct {
		name    string
		mutate  func(*bootstrap.Config)
		wantErr bool
	}{
		{"local without secret uses the dev secret", func(c *bootstrap.Config) { c.Env = "local" }, false},
		{"production without secret refuses to start", func(c *bootstrap.Config) { c.Env = "production" }, true},
		{"production with strong secret", func(c *bootstrap.Config) { c.Env = "production"; c.JwtSecret = long }, false},
		{"short secret is rejected even locally", func(c *bootstrap.Config) { c.Env = "local"; c.JwtSecret = "short" }, true},
		{"missing issuer", func(c *bootstrap.Config) { c.Env = "local"; c.JwtIssuer = "" }, true},
	}
	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			cfg := base
			tt.mutate(&cfg)

			_, err := cfg.JWTConfig()

			if tt.wantErr {
				assert.Error(t, err)
				return
			}
			require.NoError(t, err)
		})
	}
}
