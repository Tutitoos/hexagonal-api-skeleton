// Package config loads the worker's settings from the environment and refuses to start with a
// configuration that would leave it unauthenticated, unbounded or talking in clear text by accident.
package config

import (
	"errors"
	"fmt"
	"net/url"
	"os"
	"time"

	"github.com/kelseyhightower/envconfig"
)

type Config struct {
	BackendURL           string        `envconfig:"BACKEND_URL" required:"true"`
	BackendServiceToken  string        `envconfig:"BACKEND_SERVICE_TOKEN" required:"true"`
	BackendAllowInsecure bool          `envconfig:"BACKEND_ALLOW_INSECURE" default:"false"`
	BackendTimeout       time.Duration `envconfig:"BACKEND_TIMEOUT" default:"15s"`

	WorkerID           string        `envconfig:"WORKER_ID"`
	Workers            int           `envconfig:"WORKERS" default:"2"`
	QueueCapacity      int           `envconfig:"QUEUE_CAPACITY" default:"0"`
	PollInterval       time.Duration `envconfig:"POLL_INTERVAL" default:"5s"`
	JobTimeout         time.Duration `envconfig:"JOB_TIMEOUT" default:"3m"`
	LeaseRenewInterval time.Duration `envconfig:"LEASE_RENEW_INTERVAL" default:"30s"`
	CancelPollInterval time.Duration `envconfig:"CANCEL_POLL_INTERVAL" default:"1s"`
	AutomaticLimit     int           `envconfig:"AUTOMATIC_LIMIT" default:"10"`
	QuotaWindow        time.Duration `envconfig:"QUOTA_WINDOW" default:"1h"`
	RetryMaxAttempts   int           `envconfig:"RETRY_MAX_ATTEMPTS" default:"3"`
	SourceConcurrency  int           `envconfig:"SOURCE_CONCURRENCY" default:"2"`

	ExampleEnabled bool          `envconfig:"EXAMPLE_SOURCE_ENABLED" default:"false"`
	ExampleBaseURL string        `envconfig:"EXAMPLE_SOURCE_URL"`
	ExampleTimeout time.Duration `envconfig:"EXAMPLE_SOURCE_TIMEOUT" default:"20s"`
}

const minTokenLength = 16

// Load reads and validates the environment. The service token is never part of any error.
func Load() (Config, error) {
	var cfg Config
	if err := envconfig.Process("", &cfg); err != nil {
		return Config{}, fmt.Errorf("read environment: %w", err)
	}
	if cfg.WorkerID == "" {
		host, err := os.Hostname()
		if err != nil || host == "" {
			host = "worker"
		}
		cfg.WorkerID = host
	}
	if err := cfg.validate(); err != nil {
		return Config{}, err
	}
	return cfg, nil
}

func (c Config) validate() error {
	if len(c.BackendServiceToken) < minTokenLength {
		return fmt.Errorf("BACKEND_SERVICE_TOKEN must be at least %d characters", minTokenLength)
	}
	backend, err := url.Parse(c.BackendURL)
	if err != nil || backend.Host == "" {
		return errors.New("BACKEND_URL must be an absolute URL")
	}
	if backend.Scheme != "https" && (backend.Scheme != "http" || !c.BackendAllowInsecure) {
		return errors.New("BACKEND_URL must be https (set BACKEND_ALLOW_INSECURE=true only for a private network)")
	}
	if c.Workers < 1 || c.AutomaticLimit < 1 || c.RetryMaxAttempts < 1 || c.SourceConcurrency < 1 {
		return errors.New("WORKERS, AUTOMATIC_LIMIT, RETRY_MAX_ATTEMPTS and SOURCE_CONCURRENCY must be at least 1")
	}
	if c.PollInterval <= 0 || c.JobTimeout <= 0 || c.LeaseRenewInterval <= 0 || c.CancelPollInterval <= 0 {
		return errors.New("durations must be positive")
	}
	if c.ExampleEnabled {
		source, err := url.Parse(c.ExampleBaseURL)
		if err != nil || source.Scheme != "https" || source.Host == "" {
			return errors.New("EXAMPLE_SOURCE_URL must be an absolute https URL when the example source is enabled")
		}
	}
	return nil
}
