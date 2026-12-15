// Package bootstrap is the composition root: the only place where concrete types are wired.
package bootstrap

import (
	"context"
	"fmt"
	"log/slog"
	"net"
	"net/url"
	"os"
	"strconv"
	"time"

	"github.com/kelseyhightower/envconfig"
	"golang.org/x/sync/errgroup"

	mooc "github.com/example/hexagonal-api-skeleton/internal"
	"github.com/example/hexagonal-api-skeleton/internal/creating"
	"github.com/example/hexagonal-api-skeleton/internal/finding"
	"github.com/example/hexagonal-api-skeleton/internal/increasing"
	platformjwt "github.com/example/hexagonal-api-skeleton/internal/platform/auth/jwt"
	"github.com/example/hexagonal-api-skeleton/internal/platform/bus/inmemory"
	"github.com/example/hexagonal-api-skeleton/internal/platform/graphql"
	"github.com/example/hexagonal-api-skeleton/internal/platform/mcpserver"
	"github.com/example/hexagonal-api-skeleton/internal/platform/server"
	"github.com/example/hexagonal-api-skeleton/internal/platform/storage/postgres"
	"github.com/example/hexagonal-api-skeleton/internal/platform/telemetry"
	"github.com/example/hexagonal-api-skeleton/internal/registering"
	"github.com/example/hexagonal-api-skeleton/kit/event"
)

// Config is read from APP_* environment variables.
type Config struct {
	Env             string        `default:"local"` // local | production
	Host            string        `default:"0.0.0.0"`
	Port            uint          `default:"8080"`
	ShutdownTimeout time.Duration `default:"10s"`

	DbUser    string        `default:"app"`
	DbPass    string        `default:"app"`
	DbHost    string        `default:"localhost"`
	DbPort    uint          `default:"5432"`
	DbName    string        `default:"app"`
	DbSSLMode string        `default:"disable"`
	DbTimeout time.Duration `default:"5s"`
	DbMigrate bool          `default:"false"`

	GqlComplexityLimit int           `default:"200"`
	GqlRequestTimeout  time.Duration `default:"10s"`

	OutboxInterval time.Duration `default:"500ms"`

	// McpEnabled serves the MCP endpoint at /mcp (tools over the same buses and JWT as GraphQL). Off by default.
	McpEnabled bool `default:"false"`

	// Telemetry is off by default. When on, the OTLP endpoint/headers/TLS come from the standard
	// OTEL_EXPORTER_OTLP_* variables (for a local collector: OTEL_EXPORTER_OTLP_ENDPOINT=http://localhost:4317).
	OtelEnabled     bool    `default:"false"`
	OtelExporter    string  `default:"otlp"` // otlp | stdout
	OtelSampleRatio float64 `default:"1.0"`
	ServiceName     string  `default:"hexagonal-api"`
	ServiceVersion  string  `default:"dev"`

	// JwtSecret must be set outside local (>= 32 bytes). Locally an insecure dev secret is used when empty.
	JwtSecret   string
	JwtIssuer   string `default:"hexagonal-api"`
	JwtAudience string `default:"hexagonal-api"`
}

// DevJWTSecret is used only when APP_ENV=local and APP_JWTSECRET is empty.
const DevJWTSecret = "local-dev-secret-change-me-0123456789"

// JWTConfig resolves the JWT settings; outside local the secret is mandatory.
func (c Config) JWTConfig() (platformjwt.Config, error) {
	secret := c.JwtSecret
	if secret == "" && c.Env == "local" {
		secret = DevJWTSecret
	}
	cfg := platformjwt.Config{Secret: []byte(secret), Issuer: c.JwtIssuer, Audience: c.JwtAudience}
	return cfg, cfg.Validate()
}

func (c Config) dsn(scheme string) string {
	u := url.URL{
		Scheme:   scheme,
		User:     url.UserPassword(c.DbUser, c.DbPass),
		Host:     net.JoinHostPort(c.DbHost, strconv.FormatUint(uint64(c.DbPort), 10)),
		Path:     c.DbName,
		RawQuery: url.Values{"sslmode": {c.DbSSLMode}}.Encode(),
	}
	return u.String()
}

// Run wires the application and blocks until ctx is cancelled.
func Run(ctx context.Context) error {
	var cfg Config
	if err := envconfig.Process("APP", &cfg); err != nil {
		return fmt.Errorf("config: %w", err)
	}
	local := cfg.Env == "local"
	log := slog.New(telemetry.NewSlogHandler(slog.NewJSONHandler(os.Stdout, nil)))

	tel, shutdownTelemetry, err := telemetry.Setup(ctx, telemetry.Config{
		Enabled: cfg.OtelEnabled, Exporter: cfg.OtelExporter, SampleRatio: cfg.OtelSampleRatio,
		ServiceName: cfg.ServiceName, ServiceVersion: cfg.ServiceVersion, Environment: cfg.Env,
	}, log)
	if err != nil {
		return fmt.Errorf("telemetry: %w", err)
	}

	jwtCfg, err := cfg.JWTConfig()
	if err != nil {
		return fmt.Errorf("jwt config (set APP_JWTSECRET): %w", err)
	}
	verifier, err := platformjwt.NewVerifier(jwtCfg)
	if err != nil {
		return err
	}

	if cfg.DbMigrate {
		if err := postgres.Migrate(cfg.dsn("pgx5")); err != nil {
			return err
		}
	}

	pool, err := postgres.NewPool(ctx, cfg.dsn("postgres"), tel)
	if err != nil {
		return err
	}
	defer pool.Close()
	// Registered after the pool so it runs first: the final metric flush still queries the outbox gauges.
	defer func() { // the run context is already cancelled, so flush with a fresh one
		flushCtx, cancel := context.WithTimeout(context.Background(), cfg.ShutdownTimeout)
		defer cancel()
		if err := shutdownTelemetry(flushCtx); err != nil {
			log.Error("telemetry shutdown", "error", err)
		}
	}()
	if err := pool.Ping(ctx); err != nil {
		return fmt.Errorf("postgres ping: %w", err)
	}

	// Buses are decorated with spans and duration metrics; handlers registered on the decorator reach the inner bus.
	commandBus, err := telemetry.InstrumentCommandBus(inmemory.NewCommandBus(), tel)
	if err != nil {
		return err
	}
	queryBus, err := telemetry.InstrumentQueryBus(inmemory.NewQueryBus(), tel)
	if err != nil {
		return err
	}
	eventBus := inmemory.NewEventBus()

	// Write side.
	var (
		txManager        = postgres.NewTxManager(pool)
		outbox           = postgres.NewOutbox(pool, cfg.DbTimeout, tel)
		courseRepository = postgres.NewCourseRepository(pool, cfg.DbTimeout)
		authorRepository = postgres.NewAuthorRepository(pool, cfg.DbTimeout)
	)
	commandBus.Register(creating.CourseCommandType,
		creating.NewCourseCommandHandler(creating.NewCourseService(courseRepository, outbox, txManager)))
	commandBus.Register(registering.AuthorCommandType,
		registering.NewAuthorCommandHandler(registering.NewAuthorService(authorRepository)))

	// Read side.
	var (
		courseReader = postgres.NewCourseReader(pool, cfg.DbTimeout)
		authorReader = postgres.NewAuthorReader(pool, cfg.DbTimeout)
	)
	queryBus.Register(finding.CourseByIDQueryType, finding.NewCourseByIDQueryHandler(courseReader))
	queryBus.Register(finding.CoursesQueryType, finding.NewCoursesQueryHandler(courseReader))
	queryBus.Register(finding.AuthorsByIDsType, finding.NewAuthorsByIDsQueryHandler(authorReader))

	// Event subscribers, fed by the outbox relay.
	counter := increasing.NewCounterService()
	eventBus.Subscribe(mooc.CourseCreatedEventType, increasing.NewIncreaseOnCourseCreated(counter))
	relay, err := postgres.NewRelay(pool, eventBus, map[event.Type]postgres.Decoder{
		mooc.CourseCreatedEventType: postgres.JSONDecoder[mooc.CourseCreatedEvent](),
	}, cfg.OutboxInterval, tel, log)
	if err != nil {
		return err
	}
	if err := postgres.RegisterOutboxMetrics(pool, tel); err != nil {
		return fmt.Errorf("outbox metrics: %w", err)
	}

	gqlHandler, err := graphql.NewHandler(commandBus, queryBus, graphql.Config{
		ComplexityLimit: cfg.GqlComplexityLimit,
		RequestTimeout:  cfg.GqlRequestTimeout,
		Introspection:   local,
	}, tel, log)
	if err != nil {
		return err
	}
	srv := server.New(server.Config{
		Host: cfg.Host, Port: cfg.Port, ShutdownTimeout: cfg.ShutdownTimeout, Local: local,
	}, gqlHandler, verifier, tel, log)
	if cfg.McpEnabled {
		srv.MountMCP(mcpserver.NewHandler(mcpserver.Config{Name: cfg.ServiceName, Version: cfg.ServiceVersion}, commandBus, queryBus, log))
		log.Info("mcp enabled", "path", "/mcp")
	}

	g, ctx := errgroup.WithContext(ctx)
	g.Go(func() error { return relay.Run(ctx) })
	g.Go(func() error { return srv.Run(ctx) })
	return g.Wait()
}
