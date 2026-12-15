package config

import (
	"testing"

	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
)

func setValid(t *testing.T) {
	t.Helper()
	t.Setenv("BACKEND_URL", "https://backend.example")
	t.Setenv("BACKEND_SERVICE_TOKEN", "0123456789abcdef")
}

func TestLoadAppliesDefaults(t *testing.T) {
	setValid(t)

	cfg, err := Load()

	require.NoError(t, err)
	assert.Equal(t, 2, cfg.Workers)
	assert.Equal(t, 10, cfg.AutomaticLimit)
	assert.NotEmpty(t, cfg.WorkerID, "falls back to the hostname")
}

func TestLoadRefusesUnsafeOrIncompleteConfiguration(t *testing.T) {
	tests := []struct {
		name string
		env  map[string]string
	}{
		{"missing token", map[string]string{"BACKEND_SERVICE_TOKEN": ""}},
		{"short token", map[string]string{"BACKEND_SERVICE_TOKEN": "short"}},
		{"clear text without opt-in", map[string]string{"BACKEND_URL": "http://backend:8080"}},
		{"relative backend url", map[string]string{"BACKEND_URL": "/internal"}},
		{"no workers", map[string]string{"WORKERS": "0"}},
		{"example enabled without url", map[string]string{"EXAMPLE_SOURCE_ENABLED": "true"}},
		{"example over clear text", map[string]string{"EXAMPLE_SOURCE_ENABLED": "true", "EXAMPLE_SOURCE_URL": "http://provider.example"}},
	}
	for _, tc := range tests {
		t.Run(tc.name, func(t *testing.T) {
			setValid(t)
			for key, value := range tc.env {
				t.Setenv(key, value)
			}
			_, err := Load()
			require.Error(t, err)
			assert.NotContains(t, err.Error(), "0123456789abcdef", "errors never echo the token")
		})
	}
}

func TestClearTextBackendIsAllowedOnlyWhenExplicit(t *testing.T) {
	setValid(t)
	t.Setenv("BACKEND_URL", "http://backend:8080")
	t.Setenv("BACKEND_ALLOW_INSECURE", "true")

	_, err := Load()

	require.NoError(t, err)
}
