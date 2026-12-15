// Command workerd claims jobs from the backend and runs them through the enabled sources.
package main

import (
	"context"
	"log/slog"
	"os"
	"os/signal"
	"syscall"

	"github.com/example/worker-skeleton/internal/backend"
	"github.com/example/worker-skeleton/internal/config"
	"github.com/example/worker-skeleton/internal/events"
	"github.com/example/worker-skeleton/internal/retry"
	"github.com/example/worker-skeleton/internal/scheduler"
	"github.com/example/worker-skeleton/internal/sources/example"
)

func main() {
	logger := slog.New(slog.NewJSONHandler(os.Stdout, nil))
	if err := run(logger); err != nil {
		logger.Error("worker stopped", slog.Any("error", err))
		os.Exit(1)
	}
}

func run(logger *slog.Logger) error {
	cfg, err := config.Load()
	if err != nil {
		return err
	}
	client, err := backend.New(backend.Config{BaseURL: cfg.BackendURL, Token: cfg.BackendServiceToken, Timeout: cfg.BackendTimeout})
	if err != nil {
		return err
	}

	policy := retry.DefaultPolicy()
	policy.MaxAttempts = cfg.RetryMaxAttempts

	worker := scheduler.New(scheduler.Config{
		WorkerID:           cfg.WorkerID,
		Workers:            cfg.Workers,
		QueueCapacity:      cfg.QueueCapacity,
		PollInterval:       cfg.PollInterval,
		JobTimeout:         cfg.JobTimeout,
		AutomaticLimit:     cfg.AutomaticLimit,
		QuotaWindow:        cfg.QuotaWindow,
		CancelPollInterval: cfg.CancelPollInterval,
		LeaseRenewInterval: cfg.LeaseRenewInterval,
		SourceConcurrency:  map[string]int{example.SourceName: cfg.SourceConcurrency},
		Retry:              policy,
	}, client, events.NewBackendSink(client, logger), logger)

	// Register a source only when it is enabled and built: never a nil pointer behind the interface.
	if cfg.ExampleEnabled {
		source, err := example.New(example.Config{BaseURL: cfg.ExampleBaseURL, Timeout: cfg.ExampleTimeout}, nil)
		if err != nil {
			return err
		}
		if err := worker.Register(source); err != nil {
			return err
		}
	}

	ctx, stop := signal.NotifyContext(context.Background(), syscall.SIGINT, syscall.SIGTERM)
	defer stop()
	logger.Info("worker started", slog.String("workerId", cfg.WorkerID), slog.Int("workers", cfg.Workers))
	return worker.Run(ctx)
}
